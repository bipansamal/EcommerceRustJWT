use std::sync::Arc;

use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
};
use sqlx::MySqlPool;

use super::auth::AuthUser;
use crate::{config::AppConfig, error::AppError, models::user::UserSummary};

#[derive(Debug, Clone)]
pub struct AdminUser {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
}

impl<S> FromRequestParts<S> for AdminUser
where
    S: Send + Sync,
    Arc<AppConfig>: FromRef<S>,
    MySqlPool: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth_user = AuthUser::from_request_parts(parts, state).await?;

        if auth_user.role != "admin" {
            return Err(AppError::Forbidden(
                "Access denied. Admin permission required.".to_string(),
            ));
        }

        // Verify the user still exists and still holds the admin role in the database.
        // This ensures demoted or deleted admins lose access immediately.
        let pool = MySqlPool::from_ref(state);

        let record = sqlx::query_as::<_, (String, String, String, String)>(
            "SELECT id, name, email, role FROM users WHERE id = ?",
        )
        .bind(&auth_user.id)
        .fetch_optional(&pool)
        .await
        .map_err(AppError::internal_db)?;

        let (id, name, email, role) = record
            .ok_or_else(|| AppError::Unauthorized("Account no longer exists".to_string()))?;

        if role != "admin" {
            return Err(AppError::Forbidden(
                "Access denied. Admin permission required.".to_string(),
            ));
        }

        Ok(AdminUser {
            id,
            name,
            email,
            role,
        })
    }
}

impl AdminUser {
    pub fn to_summary(&self) -> UserSummary {
        UserSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            email: self.email.clone(),
            role: self.role.clone(),
        }
    }
}
