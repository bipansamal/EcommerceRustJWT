use std::env;

use axum::http::HeaderValue;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_expires_in: u64,
    pub refresh_token_expires_in: i64,
    pub allowed_origins: Vec<HeaderValue>,
    pub port: u16,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL must be set in environment".to_string())?;

        let jwt_secret = env::var("JWT_SECRET")
            .map_err(|_| "JWT_SECRET must be set in environment".to_string())?;

        if jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 characters long".to_string());
        }

        let jwt_expires_in = env::var("JWT_EXPIRES_IN")
            .unwrap_or_else(|_| "3600".to_string())
            .parse::<u64>()
            .map_err(|e| format!("Invalid JWT_EXPIRES_IN: {e}"))?;

        if jwt_expires_in == 0 {
            return Err("JWT_EXPIRES_IN must be greater than 0".to_string());
        }

        let refresh_token_expires_in = env::var("REFRESH_TOKEN_EXPIRES_IN")
            .unwrap_or_else(|_| "604800".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid REFRESH_TOKEN_EXPIRES_IN: {e}"))?;

        if refresh_token_expires_in <= 0 {
            return Err("REFRESH_TOKEN_EXPIRES_IN must be greater than 0".to_string());
        }

        let origins_raw = env::var("ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".to_string());

        let allowed_origins: Vec<HeaderValue> = origins_raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|origin| {
                origin
                    .parse::<HeaderValue>()
                    .map_err(|e| format!("Invalid origin '{origin}' in ALLOWED_ORIGINS: {e}"))
            })
            .collect::<Result<Vec<_>, _>>()?;

        if allowed_origins.is_empty() {
            return Err("ALLOWED_ORIGINS must contain at least one valid origin".to_string());
        }

        let port = env::var("PORT")
            .unwrap_or_else(|_| "3000".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid PORT: {e}"))?;

        Ok(Self {
            database_url,
            jwt_secret,
            jwt_expires_in,
            refresh_token_expires_in,
            allowed_origins,
            port,
        })
    }
}
