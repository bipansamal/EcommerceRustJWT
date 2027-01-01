use std::sync::Arc;

use axum::extract::FromRef;
use sqlx::PgPool;

use crate::{
    config::AppConfig,
    services::{email::EmailSender, rate_limit::RateLimiter},
};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<AppConfig>,
    pub email_sender: Arc<dyn EmailSender>,
    pub reset_rate_limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(pool: PgPool, config: AppConfig, email_sender: Arc<dyn EmailSender>) -> Self {
        let reset_rate_limiter = Arc::new(RateLimiter::new(
            config.password_reset_rate_limit_max,
            config.password_reset_rate_limit_window_secs,
        ));
        Self {
            pool,
            config: Arc::new(config),
            email_sender,
            reset_rate_limiter,
        }
    }
}

impl FromRef<AppState> for PgPool {
    fn from_ref(state: &AppState) -> Self {
        state.pool.clone()
    }
}

impl FromRef<AppState> for Arc<AppConfig> {
    fn from_ref(state: &AppState) -> Self {
        state.config.clone()
    }
}
