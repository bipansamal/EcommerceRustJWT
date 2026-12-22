
use axum::{
    extract::FromRequestParts,
    http::{request::Parts, StatusCode},
};

use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use std::env;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub email: String,
    pub exp: usize,
}

pub struct AuthUser {
    pub id: String,
    pub email: String,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, String);

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {

        // 1. Read Authorization header
        let auth_header = parts
            .headers
            .get("Authorization")
            .and_then(|value| value.to_str().ok())
            .ok_or((
                StatusCode::UNAUTHORIZED,
                "Missing authorization header".to_string(),
            ))?;

        // 2. Extract Bearer token
        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or((
                StatusCode::UNAUTHORIZED,
                "Invalid authorization format".to_string(),
            ))?;

        // 3. Read JWT secret
        let secret = env::var("JWT_SECRET")
            .map_err(|_| (
                StatusCode::INTERNAL_SERVER_ERROR,
                "JWT secret is missing".to_string(),
            ))?;

        // 4. Create decoding key
        let decoding_key = DecodingKey::from_secret(secret.as_bytes())
            .map_err(|_| (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to create JWT decoding key".to_string(),
            ))?;

        // 5. Verify JWT
        let token_data = decode::<Claims>(
            token,
            &decoding_key,
            &Validation::default(),
        )
            .map_err(|_| (
                StatusCode::UNAUTHORIZED,
                "Invalid or expired token".to_string(),
            ))?;

        // 6. Return authenticated user
        Ok(AuthUser {
            id: token_data.claims.sub,
            email: token_data.claims.email,
        })
    }
}
