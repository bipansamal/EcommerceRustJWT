use std::time::{SystemTime, UNIX_EPOCH};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use sha2::{Digest, Sha256};
use sqlx::MySqlPool;
use uuid::Uuid;

use crate::{
    config::AppConfig,
    error::{is_unique_violation, AppError},
    middleware::auth::Claims,
    models::user::{User, UserProfile, UserSummary},
    schemas::auth::{
        AuthResponse, ForgotPasswordRequest, LoginRequest, LogoutRequest, RefreshTokenRequest,
        RegisterRequest, ResetPasswordRequest,
    },
    services::email::{build_password_reset_email, enqueue_email, enqueue_event, OutboundEmail},
};

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

fn validate_email(email: &str) -> Result<(), AppError> {
    if email.is_empty() || email.len() > 255 {
        return Err(AppError::BadRequest(
            "Email must be between 1 and 255 characters".to_string(),
        ));
    }

    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some()
        || local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || email.chars().any(char::is_whitespace)
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err(AppError::BadRequest(
            "Please provide a valid email address".to_string(),
        ));
    }

    Ok(())
}

// ==============================
// REGISTER USER
// ==============================

pub async fn register_user(
    pool: &MySqlPool,
    email_outbox_encryption_key: &str,
    request: RegisterRequest,
) -> Result<UserSummary, AppError> {
    let name = request.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(AppError::BadRequest(
            "Name must be between 1 and 100 characters".to_string(),
        ));
    }

    let email = normalize_email(&request.email);
    validate_email(&email)?;

    if request.password.len() < 8 {
        return Err(AppError::BadRequest(
            "Password must be at least 8 characters long".to_string(),
        ));
    }
    if request.password.len() > 128 {
        return Err(AppError::BadRequest(
            "Password must be at most 128 characters long".to_string(),
        ));
    }

    let existing_user = sqlx::query("SELECT id FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?;

    if existing_user.is_some() {
        return Err(AppError::Conflict("Email already registered".to_string()));
    }

    let password = request.password;
    let password_hash = tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| AppError::internal("Password hashing task failed", e))?
    .map_err(|e| AppError::internal("Password hashing failed", e))?;

    let user_id = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;
    sqlx::query(
        "INSERT INTO users (id, name, email, password_hash, role)
         VALUES (?, ?, ?, ?, 'user')",
    )
    .bind(&user_id)
    .bind(&name)
    .bind(&email)
    .bind(&password_hash)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict("Email already registered".to_string())
        } else {
            AppError::internal_db(err)
        }
    })?;

    enqueue_event(
        &mut tx,
        "welcome",
        &user_id,
        email_outbox_encryption_key,
    )
        .await
        .map_err(AppError::internal_db)?;
    tx.commit().await.map_err(AppError::internal_db)?;

    Ok(UserSummary {
        id: user_id,
        name,
        email,
        role: "user".to_string(),
    })
}

// ==============================
// JWT & TOKEN HELPERS
// ==============================

fn generate_access_token(
    config: &AppConfig,
    user_id: &str,
    email: &str,
    role: &str,
) -> Result<String, AppError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| AppError::internal("System clock error", e))?
        .as_secs();

    let expiration = now
        .checked_add(config.jwt_expires_in)
        .ok_or_else(|| AppError::Internal("JWT expiration overflow".to_string()))?;

    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        role: role.to_string(),
        iat: now,
        exp: expiration,
    };

    let encoding_key = EncodingKey::from_secret(config.jwt_secret.as_bytes())
        .map_err(|e| AppError::internal("Failed to create JWT encoding key", e))?;

    encode(&Header::new(Algorithm::HS256), &claims, &encoding_key)
        .map_err(|e| AppError::internal("Failed to encode JWT", e))
}

fn generate_refresh_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn hash_refresh_token(token: &str) -> String {
    let hash = Sha256::digest(token.as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn refresh_expiration(config: &AppConfig) -> chrono::NaiveDateTime {
    (Utc::now() + Duration::seconds(config.refresh_token_expires_in)).naive_utc()
}

// ==============================
// LOGIN USER
// ==============================

pub async fn login_user(
    pool: &MySqlPool,
    config: &AppConfig,
    request: LoginRequest,
) -> Result<AuthResponse, AppError> {
    let email = normalize_email(&request.email);
    if email.is_empty() || request.password.is_empty() {
        return Err(AppError::BadRequest(
            "Email and password are required".to_string(),
        ));
    }

    let user = sqlx::query_as::<_, User>(
        "SELECT id, name, email, password_hash, role
         FROM users
         WHERE email = ?",
    )
    .bind(&email)
    .fetch_optional(pool)
    .await
    .map_err(AppError::internal_db)?;

    let user =
        user.ok_or_else(|| AppError::Unauthorized("Invalid email or password".to_string()))?;

    let password = request.password;
    let stored_hash = user.password_hash.clone();
    let password_valid = tokio::task::spawn_blocking(move || {
        let parsed_hash = PasswordHash::new(&stored_hash).map_err(|e| e.to_string())?;
        Ok::<bool, String>(
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed_hash)
                .is_ok(),
        )
    })
    .await
    .map_err(|e| AppError::internal("Password verification task failed", e))?
    .map_err(|e| AppError::internal("Stored password hash is invalid", e))?;

    if !password_valid {
        return Err(AppError::Unauthorized(
            "Invalid email or password".to_string(),
        ));
    }

    let access_token = generate_access_token(config, &user.id, &user.email, &user.role)?;
    let refresh_token = generate_refresh_token();
    let refresh_token_hash = hash_refresh_token(&refresh_token);
    let expires_at = refresh_expiration(config);

    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&user.id)
    .bind(&refresh_token_hash)
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(AuthResponse {
        message: "Login successful".to_string(),
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: config.jwt_expires_in,
        role: user.role.clone(),
        user: UserSummary {
            id: user.id,
            name: user.name,
            email: user.email,
            role: user.role,
        },
    })
}

// ==============================
// GET USER PROFILE
// ==============================

pub async fn get_user_profile(pool: &MySqlPool, user_id: &str) -> Result<UserProfile, AppError> {
    sqlx::query_as::<_, UserProfile>(
        "SELECT id, name, email, role, created_at
         FROM users
         WHERE id = ?",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::internal_db)?
    .ok_or_else(|| AppError::Unauthorized("Account no longer exists".to_string()))
}

// ==============================
// REFRESH ACCESS TOKEN
// ==============================

pub async fn refresh_access_token(
    pool: &MySqlPool,
    config: &AppConfig,
    request: RefreshTokenRequest,
) -> Result<AuthResponse, AppError> {
    let raw_token = request.refresh_token.trim();
    if raw_token.is_empty() {
        return Err(AppError::BadRequest(
            "Refresh token is required".to_string(),
        ));
    }

    let token_hash = hash_refresh_token(raw_token);

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let user = sqlx::query_as::<_, (String, String, String, String)>(
        "SELECT users.id, users.name, users.email, users.role
         FROM refresh_tokens
         JOIN users ON users.id = refresh_tokens.user_id
         WHERE refresh_tokens.token_hash = ?
         AND refresh_tokens.revoked_at IS NULL
         AND refresh_tokens.expires_at > UTC_TIMESTAMP()
         FOR UPDATE",
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let (user_id, name, email, role) = user.ok_or_else(|| {
        AppError::Unauthorized("Invalid, expired, or revoked refresh token".to_string())
    })?;

    let access_token = generate_access_token(config, &user_id, &email, &role)?;
    let new_refresh_token = generate_refresh_token();
    let new_token_hash = hash_refresh_token(&new_refresh_token);
    let expires_at = refresh_expiration(config);

    let result = sqlx::query(
        "UPDATE refresh_tokens
         SET revoked_at = UTC_TIMESTAMP()
         WHERE token_hash = ?
         AND revoked_at IS NULL",
    )
    .bind(&token_hash)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    if result.rows_affected() != 1 {
        return Err(AppError::Unauthorized(
            "Refresh token has already been revoked".to_string(),
        ));
    }

    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&user_id)
    .bind(&new_token_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;

    Ok(AuthResponse {
        message: "Token refreshed successfully".to_string(),
        access_token,
        refresh_token: new_refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: config.jwt_expires_in,
        role: role.clone(),
        user: UserSummary {
            id: user_id,
            name,
            email,
            role,
        },
    })
}

// ==============================
// LOGOUT USER
// ==============================

pub async fn logout_user(pool: &MySqlPool, request: LogoutRequest) -> Result<(), AppError> {
    let raw_token = request.refresh_token.trim();
    if raw_token.is_empty() {
        return Err(AppError::BadRequest(
            "Refresh token is required".to_string(),
        ));
    }

    let token_hash = hash_refresh_token(raw_token);

    sqlx::query(
        "UPDATE refresh_tokens
         SET revoked_at = UTC_TIMESTAMP()
         WHERE token_hash = ?
         AND revoked_at IS NULL",
    )
    .bind(&token_hash)
    .execute(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(())
}

// ==============================
// FORGOT PASSWORD / RESET PASSWORD
// ==============================

fn validate_password_policy(password: &str) -> Result<(), AppError> {
    if password.len() < 8 {
        return Err(AppError::BadRequest(
            "Password must be at least 8 characters long".to_string(),
        ));
    }
    if password.len() > 128 {
        return Err(AppError::BadRequest(
            "Password must be at most 128 characters long".to_string(),
        ));
    }
    Ok(())
}

fn generate_reset_token() -> String {
    use argon2::password_hash::rand_core::RngCore;
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn password_reset_expiration(config: &AppConfig) -> chrono::NaiveDateTime {
    (Utc::now() + Duration::seconds(config.password_reset_token_expires_in)).naive_utc()
}

pub async fn request_password_reset(
    pool: &MySqlPool,
    config: &AppConfig,
    request: ForgotPasswordRequest,
) -> Result<(), AppError> {
    let email = normalize_email(&request.email);
    validate_email(&email)?;

    let user: Option<(String,)> = sqlx::query_as("SELECT id FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?;

    let user_id = user
        .as_ref()
        .map(|(user_id,)| user_id.clone())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    // Clean up expired or previously unused reset tokens for this user
    sqlx::query(
        "DELETE FROM password_reset_tokens
         WHERE user_id = ?
         AND (used_at IS NOT NULL OR expires_at <= UTC_TIMESTAMP())",
    )
    .bind(&user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    // Invalidate any remaining active unused tokens for this user
    sqlx::query(
        "UPDATE password_reset_tokens
         SET used_at = UTC_TIMESTAMP()
         WHERE user_id = ?
         AND used_at IS NULL",
    )
    .bind(&user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let raw_token = generate_reset_token();
    let token_hash = hash_refresh_token(&raw_token);
    let expires_at = password_reset_expiration(config);

    let reset_link = format!("{}/reset-password?token={raw_token}", config.frontend_url);
    let expires_in_minutes = (config.password_reset_token_expires_in / 60).max(1);
    let dedupe_key = format!("password-reset:{token_hash}");
    let message = build_password_reset_email(
        &email,
        &reset_link,
        expires_in_minutes,
        &dedupe_key,
    );

    if user.is_some() {
        sqlx::query(
            "INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at)
             VALUES (?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&user_id)
        .bind(&token_hash)
        .bind(expires_at)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

        enqueue_email(
            &mut tx,
            &dedupe_key,
            OutboundEmail::from(message),
            &config.email_outbox_encryption_key,
        )
            .await
            .map_err(AppError::internal_db)?;
    }

    tx.commit().await.map_err(AppError::internal_db)?;

    Ok(())
}

pub async fn reset_password(
    pool: &MySqlPool,
    request: ResetPasswordRequest,
) -> Result<(), AppError> {
    let raw_token = request.token.trim();
    if raw_token.is_empty() {
        return Err(AppError::BadRequest(
            "Password reset token is required".to_string(),
        ));
    }

    validate_password_policy(&request.new_password)?;

    let token_hash = hash_refresh_token(raw_token);

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let record: Option<(String, String, chrono::NaiveDateTime, Option<chrono::NaiveDateTime>)> =
        sqlx::query_as(
            "SELECT id, user_id, expires_at, used_at
             FROM password_reset_tokens
             WHERE token_hash = ?
             FOR UPDATE",
        )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    let (token_id, user_id, expires_at, used_at) = record.ok_or_else(|| {
        AppError::BadRequest("Invalid or expired password reset token".to_string())
    })?;

    if used_at.is_some() {
        return Err(AppError::BadRequest(
            "Password reset token has already been used".to_string(),
        ));
    }

    if expires_at <= Utc::now().naive_utc() {
        return Err(AppError::BadRequest(
            "Password reset token has expired".to_string(),
        ));
    }

    let password = request.new_password;
    let password_hash = tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| AppError::internal("Password hashing task failed", e))?
    .map_err(|e| AppError::internal("Password hashing failed", e))?;

    // Update user's password atomically
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(&password_hash)
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    // Mark reset token as used immediately (single-use guarantee)
    let mark_used = sqlx::query(
        "UPDATE password_reset_tokens
         SET used_at = UTC_TIMESTAMP()
         WHERE id = ?
         AND used_at IS NULL",
    )
    .bind(&token_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    if mark_used.rows_affected() != 1 {
        return Err(AppError::BadRequest(
            "Password reset token has already been used".to_string(),
        ));
    }

    // Revoke all active refresh tokens for this user so existing sessions are invalidated
    sqlx::query(
        "UPDATE refresh_tokens
         SET revoked_at = UTC_TIMESTAMP()
         WHERE user_id = ?
         AND revoked_at IS NULL",
    )
    .bind(&user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_normalization_and_validation() {
        assert_eq!(normalize_email("  Alice@Example.COM "), "alice@example.com");
        assert!(validate_email("alice@example.com").is_ok());
        assert!(validate_email("").is_err());
        assert!(validate_email("not-an-email").is_err());
        assert!(validate_email("alice@localhost").is_err());
        assert!(validate_email("a @example.com").is_err());
        assert!(validate_email("alice@.example.com").is_err());
        assert!(validate_email("alice@example.com.").is_err());
        assert!(validate_email("a@b@c.com").is_err());
    }

    #[test]
    fn refresh_token_is_long_and_unique_and_hashes_to_64_hex() {
        let t1 = generate_refresh_token();
        let t2 = generate_refresh_token();
        assert_ne!(t1, t2);
        assert_eq!(t1.len(), 64);
        let hash = hash_refresh_token(&t1);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, t1);
    }

    #[test]
    fn reset_token_is_cryptographically_random_and_hashes_to_64_hex() {
        let t1 = generate_reset_token();
        let t2 = generate_reset_token();
        assert_ne!(t1, t2);
        assert_eq!(t1.len(), 64);
        let hash = hash_refresh_token(&t1);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, t1);
    }

    #[test]
    fn password_policy_enforces_length_bounds() {
        assert!(validate_password_policy("short").is_err());
        assert!(validate_password_policy("validpass1").is_ok());
        assert!(validate_password_policy(&"a".repeat(129)).is_err());
    }

    #[test]
    fn password_reset_email_contains_required_details() {
        let email = build_password_reset_email(
            "user@example.com",
            "http://localhost:5173/reset-password?token=abc123",
            30,
            "password-reset:test",
        );
        assert_eq!(email.to, "user@example.com");
        assert!(email.body.contains("http://localhost:5173/reset-password?token=abc123"));
        assert!(email.body.contains("30 minutes"));
        assert!(email.body.contains("ignore this email"));
    }
}
