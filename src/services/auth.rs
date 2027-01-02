use std::time::{SystemTime, UNIX_EPOCH};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use ring::rand::{SecureRandom, SystemRandom};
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
        RegisterRequest, ResendOtpRequest, ResetPasswordRequest, VerifyEmailRequest,
    },
    services::email::{build_password_reset_email, enqueue_email, OutboundEmail},
};

const RESERVED_EXAMPLE_DOMAINS: &[&str] = &["example.com", "example.org", "example.net"];

const PLACEHOLDER_EMAILS: &[&str] = &[
    "test@example.com",
    "user@example.com",
    "example@gmail.com",
];

const DISPOSABLE_EMAIL_DOMAINS: &[&str] = &[
    "mailinator.com",
    "guerrillamail.com",
    "guerrillamail.net",
    "guerrillamail.org",
    "sharklasers.com",
    "10minutemail.com",
    "10minutemail.net",
    "tempmail.com",
    "temp-mail.org",
    "throwawaymail.com",
    "yopmail.com",
    "yopmail.fr",
    "yopmail.net",
    "trashmail.com",
    "trashmail.net",
    "getnada.com",
    "dispostable.com",
    "fakeinbox.com",
    "maildrop.cc",
    "mohmal.com",
    "mintemail.com",
    "emailondeck.com",
];

pub const OTP_EXPIRATION_SECONDS: i64 = 5 * 60;
pub const OTP_MAX_FAILED_ATTEMPTS: u32 = 5;
pub const OTP_RESEND_COOLDOWN_SECONDS: i64 = 60;

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

fn validate_email(email: &str) -> Result<(), AppError> {
    if email.is_empty() || email.len() > 254 {
        return Err(AppError::BadRequest(
            "Please provide a valid email address.".to_string(),
        ));
    }

    if PLACEHOLDER_EMAILS.contains(&email) {
        return Err(AppError::BadRequest(
            "Please provide a valid email address.".to_string(),
        ));
    }

    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some()
        || local.is_empty()
        || local.len() > 64
        || domain.is_empty()
        || domain.len() > 253
        || !domain.contains('.')
        || email.chars().any(char::is_whitespace)
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
        || domain.starts_with('-')
        || domain.ends_with('-')
    {
        return Err(AppError::BadRequest(
            "Please provide a valid email address.".to_string(),
        ));
    }

    let tld = domain.rsplit('.').next().unwrap_or("");
    if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(AppError::BadRequest(
            "Please provide a valid email address.".to_string(),
        ));
    }

    if !local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c))
        || !domain
            .split('.')
            .all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
    {
        return Err(AppError::BadRequest(
            "Please provide a valid email address.".to_string(),
        ));
    }

    if RESERVED_EXAMPLE_DOMAINS.contains(&domain) {
        return Err(AppError::BadRequest(
            "Reserved example domains are not allowed.".to_string(),
        ));
    }

    if DISPOSABLE_EMAIL_DOMAINS.contains(&domain) {
        return Err(AppError::BadRequest(
            "Temporary or disposable email addresses are not allowed.".to_string(),
        ));
    }

    Ok(())
}

/// Checks whether a domain has mail delivery (MX/host) records.
/// Note: DNS validity does NOT guarantee that an individual mailbox exists.
async fn verify_domain_dns(domain: &str) -> Result<(), AppError> {
    match tokio::net::lookup_host((domain, 25)).await {
        Ok(mut addrs) => {
            if addrs.next().is_some() {
                Ok(())
            } else {
                Err(AppError::BadRequest(
                    "Email domain does not appear to accept mail.".to_string(),
                ))
            }
        }
        Err(err) => {
            tracing::warn!(domain = %domain, error = %err, "DNS lookup failed for email domain");
            Err(AppError::BadRequest(
                "Could not verify email domain DNS records.".to_string(),
            ))
        }
    }
}

fn generate_otp() -> Result<String, AppError> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 4];
    rng.fill(&mut bytes)
        .map_err(|_| AppError::Internal("Failed to generate verification code".to_string()))?;
    let value = u32::from_be_bytes(bytes) % 1_000_000;
    Ok(format!("{value:06}"))
}

fn hash_otp(otp: &str) -> String {
    let hash = Sha256::digest(otp.as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn build_otp_email(to_email: &str, name: &str, otp: &str, message_id: &str) -> OutboundEmail {
    let subject = "Verify your email address".to_string();
    let base_url = std::env::var("BACKEND_PUBLIC_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3000".to_string());
    let verify_link = format!(
        "{}/auth/verify-email?email={}&otp={}",
        base_url.trim_end_matches('/'),
        to_email,
        otp
    );
    let body = format!(
        "Hello {name},\n\nThank you for registering! Please verify your email address by clicking the link below:\n\n{verify_link}\n\nOr enter this 6-digit verification code:\n{otp}\n\nThis code and link will expire in 5 minutes.\nIf you did not request this, you can safely ignore this email.\n"
    );
    let digest = Sha256::digest(message_id.as_bytes());
    let formatted_message_id = format!("<{}@notifications.local>", hex::encode(digest));
    OutboundEmail {
        to: to_email.to_string(),
        subject,
        body,
        message_id: formatted_message_id,
    }
}

pub async fn verify_email_otp(
    pool: &MySqlPool,
    request: VerifyEmailRequest,
) -> Result<(), AppError> {
    let email = normalize_email(&request.email);
    let otp = request.otp.trim();
    if otp.len() != 6 || !otp.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "Invalid or expired verification code.".to_string(),
        ));
    }

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let user_row: Option<(String, bool)> =
        sqlx::query_as("SELECT id, email_verified FROM users WHERE email = ? FOR UPDATE")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let (user_id, email_verified) = user_row.ok_or_else(|| {
        AppError::BadRequest("Invalid or expired verification code.".to_string())
    })?;

    if email_verified {
        return Ok(());
    }

    let otp_row: Option<(String, String, chrono::NaiveDateTime, u32)> = sqlx::query_as(
        "SELECT id, otp_hash, expires_at, failed_attempts
         FROM email_verification_otps
         WHERE user_id = ?
         ORDER BY created_at DESC
         LIMIT 1
         FOR UPDATE",
    )
    .bind(&user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let (otp_id, stored_hash, expires_at, failed_attempts) = otp_row.ok_or_else(|| {
        AppError::BadRequest("Invalid or expired verification code.".to_string())
    })?;

    if failed_attempts >= OTP_MAX_FAILED_ATTEMPTS || expires_at < Utc::now().naive_utc() {
        return Err(AppError::BadRequest(
            "Invalid or expired verification code.".to_string(),
        ));
    }

    let submitted_hash = hash_otp(otp);
    if submitted_hash != stored_hash {
        sqlx::query(
            "UPDATE email_verification_otps
             SET failed_attempts = failed_attempts + 1
             WHERE id = ?",
        )
        .bind(&otp_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;
        tx.commit().await.map_err(AppError::internal_db)?;
        return Err(AppError::BadRequest(
            "Invalid or expired verification code.".to_string(),
        ));
    }

    sqlx::query("UPDATE users SET email_verified = TRUE WHERE id = ?")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    sqlx::query("DELETE FROM email_verification_otps WHERE user_id = ?")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;
    Ok(())
}

pub async fn resend_verification_otp(
    pool: &MySqlPool,
    email_outbox_encryption_key: &str,
    request: ResendOtpRequest,
) -> Result<(), AppError> {
    let email = normalize_email(&request.email);
    validate_email(&email)?;

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let user_row: Option<(String, String, bool)> =
        sqlx::query_as("SELECT id, name, email_verified FROM users WHERE email = ? FOR UPDATE")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let Some((user_id, name, email_verified)) = user_row else {
        // Generic response to avoid account enumeration
        return Ok(());
    };

    if email_verified {
        return Ok(());
    }

    let latest_created: Option<(chrono::NaiveDateTime,)> = sqlx::query_as(
        "SELECT created_at
         FROM email_verification_otps
         WHERE user_id = ?
         ORDER BY created_at DESC
         LIMIT 1
         FOR UPDATE",
    )
    .bind(&user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    if let Some((created_at,)) = latest_created {
        let elapsed = (Utc::now().naive_utc() - created_at).num_seconds();
        if elapsed < OTP_RESEND_COOLDOWN_SECONDS {
            return Err(AppError::TooManyRequests(
                "Please wait before requesting a new verification code.".to_string(),
            ));
        }
    }

    sqlx::query("DELETE FROM email_verification_otps WHERE user_id = ?")
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    let otp = generate_otp()?;
    let otp_hash = hash_otp(&otp);
    let expires_at = (Utc::now() + Duration::seconds(OTP_EXPIRATION_SECONDS)).naive_utc();
    let otp_id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO email_verification_otps (id, user_id, otp_hash, expires_at, failed_attempts)
         VALUES (?, ?, ?, ?, 0)",
    )
    .bind(&otp_id)
    .bind(&user_id)
    .bind(&otp_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let dedupe_key = format!("email-otp:{otp_id}");
    enqueue_email(
        &mut tx,
        &dedupe_key,
        build_otp_email(&email, &name, &otp, &dedupe_key),
        email_outbox_encryption_key,
        Some(expires_at),
    )
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;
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
    if let Some(domain) = email.split('@').nth(1) {
        let _ = verify_domain_dns(domain).await;
    }

    if request.password.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Password cannot be empty or whitespace only".to_string(),
        ));
    }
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
        "INSERT INTO users (id, name, email, password_hash, role, email_verified)
         VALUES (?, ?, ?, ?, 'user', FALSE)",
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

    let otp = generate_otp()?;
    let otp_hash = hash_otp(&otp);
    let expires_at = (Utc::now() + Duration::seconds(OTP_EXPIRATION_SECONDS)).naive_utc();
    let otp_id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO email_verification_otps (id, user_id, otp_hash, expires_at, failed_attempts)
         VALUES (?, ?, ?, ?, 0)",
    )
    .bind(&otp_id)
    .bind(&user_id)
    .bind(&otp_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let dedupe_key = format!("email-otp:{otp_id}");
    enqueue_email(
        &mut tx,
        &dedupe_key,
        build_otp_email(&email, &name, &otp, &dedupe_key),
        email_outbox_encryption_key,
        Some(expires_at),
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
        "SELECT id, name, email, password_hash, role, email_verified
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

    if !user.email_verified {
        return Err(AppError::Forbidden(
            "Please verify your email before logging in.".to_string(),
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
    if password.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Password cannot be empty or whitespace only".to_string(),
        ));
    }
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
    if let Some(domain) = email.split('@').nth(1) {
        let _ = verify_domain_dns(domain).await;
    }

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
            Some(expires_at),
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
        assert_eq!(normalize_email("  Alice@Gmail.COM "), "alice@gmail.com");
        assert!(validate_email("alice@gmail.com").is_ok());
        assert!(validate_email("bob@outlook.com").is_ok());
        assert!(validate_email("carol@company.io").is_ok());
        assert!(validate_email("").is_err());
        assert!(validate_email("not-an-email").is_err());
        assert!(validate_email("alice@localhost").is_err());
        assert!(validate_email("a @gmail.com").is_err());
        assert!(validate_email("alice@.gmail.com").is_err());
        assert!(validate_email("alice@gmail.com.").is_err());
        assert!(validate_email("a@b@c.com").is_err());
        assert!(validate_email("alice@example.com").is_err());
        assert!(validate_email("alice@example.org").is_err());
        assert!(validate_email("alice@example.net").is_err());
        assert!(validate_email("test@example.com").is_err());
        assert!(validate_email("user@example.com").is_err());
        assert!(validate_email("example@gmail.com").is_err());
        assert!(validate_email("throwaway@mailinator.com").is_err());
        assert!(validate_email("temp@10minutemail.com").is_err());
    }

    #[test]
    fn otp_generation_is_six_digits_and_hashed() {
        let otp = generate_otp().unwrap();
        assert_eq!(otp.len(), 6);
        assert!(otp.chars().all(|c| c.is_ascii_digit()));
        let hash = hash_otp(&otp);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, otp);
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
