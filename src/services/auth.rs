
use argon2::{
    password_hash::{
        rand_core::OsRng,
        PasswordHash,
        PasswordHasher,
        PasswordVerifier,
        SaltString,
    },
    Argon2,
};

use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde::Serialize;
use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::MySqlPool;
use uuid::Uuid;

use crate::models::user::User;
use crate::schemas::auth::{
    AuthResponse,
    LoginRequest,
    RegisterRequest,
    RefreshTokenRequest,
};


// ==============================
// REGISTER USER
// ==============================

pub async fn register_user(
    pool: &MySqlPool,
    request: RegisterRequest,
) -> Result<String, String> {

    let existing_user = sqlx::query(
        "SELECT id FROM users WHERE email = ?"
    )
        .bind(&request.email)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;

    if existing_user.is_some() {
        return Err("Email already registered".to_string());
    }

    let salt = SaltString::generate(&mut OsRng);

    let password_hash = Argon2::default()
        .hash_password(request.password.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string();

    let user_id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO users (id, name, email, password_hash, role)
         VALUES (?, ?, ?, ?, 'user')"
    )
        .bind(&user_id)
        .bind(&request.name)
        .bind(&request.email)
        .bind(&password_hash)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    Ok("User registered successfully".to_string())
}


// ==============================
// JWT CLAIMS
// ==============================

#[derive(Debug, Serialize)]
struct Claims {
    sub: String,
    email: String,
    role: String,
    exp: usize,
}


// ==============================
// GENERATE ACCESS TOKEN
// ==============================

fn generate_access_token(
    user_id: &str,
    email: &str,
    role: &str,
) -> Result<String, String> {

    let secret = env::var("JWT_SECRET")
        .map_err(|_| "JWT_SECRET is not configured".to_string())?;

    let expires_in: u64 = env::var("JWT_EXPIRES_IN")
        .unwrap_or_else(|_| "3600".to_string())
        .parse::<u64>()
        .map_err(|e| format!("Invalid JWT expiration: {}", e))?;

    if expires_in == 0 {
        return Err("JWT expiration must be positive".to_string());
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();

    let expiration = now
        .checked_add(expires_in)
        .ok_or_else(|| "JWT expiration overflow".to_string())?;

    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        role: role.to_string(),
        exp: usize::try_from(expiration)
            .map_err(|e| e.to_string())?,
    };

    // FIX: Handle the Result returned by from_secret()
    let encoding_key = EncodingKey::from_secret(secret.as_bytes())
        .map_err(|e| e.to_string())?;

    // Generate JWT
    encode(
        &Header::default(),
        &claims,
        &encoding_key,
    )
        .map_err(|e| e.to_string())
}


// ==============================
// REFRESH TOKEN HELPERS
// ==============================

fn generate_refresh_token() -> String {
    Uuid::new_v4().to_string()
}


fn hash_refresh_token(token: &str) -> String {
    let hash = Sha256::digest(token.as_bytes());

    hash.iter()
        .map(|byte| format!("{:02x}", byte))
        .collect()
}


fn refresh_expiration() -> Result<chrono::NaiveDateTime, String> {

    let expires_in: i64 =
        env::var("REFRESH_TOKEN_EXPIRES_IN")
            .unwrap_or_else(|_| "604800".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid refresh expiration: {}", e))?;

    if expires_in <= 0 {
        return Err("Refresh expiration must be positive".to_string());
    }

    Ok(
        (Utc::now() + Duration::seconds(expires_in))
            .naive_utc()
    )
}


// ==============================
// LOGIN USER
// ==============================

pub async fn login_user(
    pool: &MySqlPool,
    request: LoginRequest,
) -> Result<AuthResponse, String> {

    let user = sqlx::query_as::<_, User>(
        "SELECT id, name, email, password_hash, role
         FROM users
         WHERE email = ?"
    )
        .bind(&request.email)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;

    let user = user.ok_or_else(|| {
        "Invalid email or password".to_string()
    })?;

    let parsed_hash = PasswordHash::new(&user.password_hash)
        .map_err(|e| e.to_string())?;

    Argon2::default()
        .verify_password(
            request.password.as_bytes(),
            &parsed_hash,
        )
        .map_err(|_| "Invalid email or password".to_string())?;

    // Generate access token
    let access_token = generate_access_token(
        &user.id,
        &user.email,
        &user.role,
    )?;

    // Generate refresh token
    let refresh_token = generate_refresh_token();

    let refresh_token_hash = hash_refresh_token(&refresh_token);

    let expires_at = refresh_expiration()?;

    // Store hashed refresh token
    sqlx::query(
        "INSERT INTO refresh_tokens
         (id, user_id, token_hash, expires_at)
         VALUES (?, ?, ?, ?)"
    )
        .bind(Uuid::new_v4().to_string())
        .bind(&user.id)
        .bind(&refresh_token_hash)
        .bind(expires_at)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    Ok(AuthResponse {
        message: "Login successful".to_string(),
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        role: user.role,
    })
}


// ==============================
// REFRESH ACCESS TOKEN
// ==============================

pub async fn refresh_access_token(
    pool: &MySqlPool,
    request: RefreshTokenRequest,
) -> Result<AuthResponse, String> {

    // 1. Hash the received refresh token
    let token_hash = hash_refresh_token(&request.refresh_token);

    // 2. Start database transaction
    let mut tx = pool.begin()
        .await
        .map_err(|e| e.to_string())?;

    // 3. Find and lock valid refresh token
    let user = sqlx::query_as::<_, (String, String, String)>(
        "SELECT users.id, users.email, users.role
         FROM refresh_tokens
         JOIN users ON users.id = refresh_tokens.user_id
         WHERE refresh_tokens.token_hash = ?
         AND refresh_tokens.revoked_at IS NULL
         AND refresh_tokens.expires_at > UTC_TIMESTAMP()
         FOR UPDATE"
    )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

    let (user_id, email, role) = user.ok_or_else(|| {
        "Invalid, expired, or revoked refresh token".to_string()
    })?;

    // 4. Generate new access token
    // FIXED: Pass all three required arguments
    let access_token = generate_access_token(
        &user_id,
        &email,
        &role,
    )?;

    // 5. Generate new refresh token
    let new_refresh_token = generate_refresh_token();

    let new_token_hash = hash_refresh_token(&new_refresh_token);

    // 6. Calculate expiration
    let expires_at = refresh_expiration()?;

    // 7. Revoke old refresh token
    let result = sqlx::query(
        "UPDATE refresh_tokens
         SET revoked_at = UTC_TIMESTAMP()
         WHERE token_hash = ?
         AND revoked_at IS NULL"
    )
        .bind(&token_hash)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

    if result.rows_affected() != 1 {
        return Err("Refresh token has already been revoked".to_string());
    }

    // 8. Store new refresh token hash
    sqlx::query(
        "INSERT INTO refresh_tokens
         (id, user_id, token_hash, expires_at)
         VALUES (?, ?, ?, ?)"
    )
        .bind(Uuid::new_v4().to_string())
        .bind(&user_id)
        .bind(&new_token_hash)
        .bind(expires_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

    // 9. Commit transaction
    tx.commit()
        .await
        .map_err(|e| e.to_string())?;

    // 10. Return new tokens
    Ok(AuthResponse {
        message: "Token refreshed successfully".to_string(),
        access_token,
        refresh_token: new_refresh_token,
        token_type: "Bearer".to_string(),
        role,
    })
}
