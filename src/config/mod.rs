use std::env;

use axum::http::HeaderValue;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_expires_in: u64,
    pub refresh_token_expires_in: i64,
    pub password_reset_token_expires_in: i64,
    pub frontend_url: String,
    pub password_reset_rate_limit_max: usize,
    pub password_reset_rate_limit_window_secs: u64,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_security: String,
    pub smtp_username: String,
    pub smtp_password: String,
    pub smtp_from_email: String,
    pub smtp_from_name: String,
    pub email_outbox_encryption_key: String,
    pub esewa_product_code: String,
    pub esewa_secret_key: String,
    pub esewa_payment_url: String,
    pub esewa_status_url: String,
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

        let password_reset_token_expires_in = env::var("PASSWORD_RESET_TOKEN_EXPIRES_IN")
            .unwrap_or_else(|_| "1800".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid PASSWORD_RESET_TOKEN_EXPIRES_IN: {e}"))?;

        if password_reset_token_expires_in <= 0 {
            return Err("PASSWORD_RESET_TOKEN_EXPIRES_IN must be greater than 0".to_string());
        }

        let frontend_url = env::var("FRONTEND_URL")
            .unwrap_or_else(|_| "http://localhost:5173".to_string())
            .trim_end_matches('/')
            .to_string();

        let password_reset_rate_limit_max = env::var("PASSWORD_RESET_RATE_LIMIT_MAX")
            .unwrap_or_else(|_| "5".to_string())
            .parse::<usize>()
            .map_err(|e| format!("Invalid PASSWORD_RESET_RATE_LIMIT_MAX: {e}"))?;

        if password_reset_rate_limit_max == 0 {
            return Err("PASSWORD_RESET_RATE_LIMIT_MAX must be greater than 0".to_string());
        }

        let password_reset_rate_limit_window_secs =
            env::var("PASSWORD_RESET_RATE_LIMIT_WINDOW_SECS")
                .unwrap_or_else(|_| "900".to_string())
                .parse::<u64>()
                .map_err(|e| format!("Invalid PASSWORD_RESET_RATE_LIMIT_WINDOW_SECS: {e}"))?;

        if password_reset_rate_limit_window_secs == 0 {
            return Err("PASSWORD_RESET_RATE_LIMIT_WINDOW_SECS must be greater than 0".to_string());
        }

        let smtp_host = env::var("SMTP_HOST")
            .unwrap_or_else(|_| "smtp.gmail.com".to_string())
            .trim()
            .to_string();

        let smtp_port = env::var("SMTP_PORT")
            .unwrap_or_else(|_| "465".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid SMTP_PORT: {e}"))?;

        let smtp_security = env::var("SMTP_SECURITY")
            .unwrap_or_else(|_| "SSL".to_string())
            .trim()
            .to_uppercase();

        let smtp_username = env::var("SMTP_USERNAME")
            .map_err(|_| "SMTP_USERNAME must be set in environment".to_string())?
            .trim()
            .to_string();

        let smtp_password = env::var("SMTP_PASSWORD")
            .map_err(|_| "SMTP_PASSWORD must be set in environment".to_string())?;

        let smtp_from_email = env::var("SMTP_FROM_EMAIL")
            .unwrap_or_else(|_| smtp_username.clone())
            .trim()
            .to_string();

        let smtp_from_name = env::var("SMTP_FROM_NAME")
            .unwrap_or_else(|_| "SMPT".to_string())
            .trim()
            .to_string();

        let email_outbox_encryption_key = env::var("EMAIL_OUTBOX_ENCRYPTION_KEY")
            .unwrap_or_else(|_| jwt_secret.clone());
        if email_outbox_encryption_key.len() < 32 {
            return Err(
                "EMAIL_OUTBOX_ENCRYPTION_KEY must be at least 32 characters long".to_string(),
            );
        }

        let esewa_product_code = env::var("ESEWA_PRODUCT_CODE")
            .unwrap_or_else(|_| "EPAYTEST".to_string())
            .trim()
            .to_string();

        let esewa_secret_key = env::var("ESEWA_SECRET_KEY")
            .unwrap_or_else(|_| "8gBm/:&EnhH.1/q".to_string());

        let esewa_payment_url = env::var("ESEWA_PAYMENT_URL")
            .unwrap_or_else(|_| "https://rc-epay.esewa.com.np/api/epay/main/v2/form".to_string())
            .trim()
            .to_string();

        let esewa_status_url = env::var("ESEWA_STATUS_URL")
            .unwrap_or_else(|_| {
                "https://rc-epay.esewa.com.np/api/epay/transaction/status/".to_string()
            })
            .trim()
            .to_string();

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
            password_reset_token_expires_in,
            frontend_url,
            password_reset_rate_limit_max,
            password_reset_rate_limit_window_secs,
            smtp_host,
            smtp_port,
            smtp_security,
            smtp_username,
            smtp_password,
            smtp_from_email,
            smtp_from_name,
            email_outbox_encryption_key,
            esewa_product_code,
            esewa_secret_key,
            esewa_payment_url,
            esewa_status_url,
            allowed_origins,
            port,
        })
    }
}
