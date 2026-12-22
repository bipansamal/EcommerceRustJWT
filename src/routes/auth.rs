
use axum::{
    extract::State,
    http::StatusCode,
    Json,
};

use sqlx::MySqlPool;
use crate::schemas::auth::RefreshTokenRequest;
use crate::services::auth::refresh_access_token;

use crate::schemas::auth::{RegisterRequest, LoginRequest};
use crate::services::auth::{register_user, login_user};
use crate::middleware::auth::AuthUser;
// REGISTER
pub async fn register(
    State(pool): State<MySqlPool>,
    Json(request): Json<RegisterRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {

    match register_user(&pool, request).await {
        Ok(message) => Ok(Json(serde_json::json!({
            "success": true,
            "message": message
        }))),

        Err(message) => Err((
            StatusCode::BAD_REQUEST,
            message
        )),
    }
}

// LOGIN
// LOGIN
pub async fn login(
    State(pool): State<MySqlPool>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {

    match login_user(&pool, request).await {
        Ok(response) => Ok(Json(serde_json::json!({
            "success": true,
            "message": response.message,
            "access_token": response.access_token,
            "refresh_token": response.refresh_token,
            "token_type": response.token_type,
            "role": response.role
        }))),

        Err(message) => Err((
            StatusCode::UNAUTHORIZED,
            message
        )),
    }
}

pub async fn profile(
    auth_user: AuthUser,
) -> Json<serde_json::Value> {

    Json(serde_json::json!({
        "success": true,
        "message": "Authenticated successfully",
        "user": {
            "id": auth_user.id,
            "email": auth_user.email
        }
    }))
}


pub async fn refresh(
    State(pool): State<MySqlPool>,
    Json(request): Json<RefreshTokenRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {

    match refresh_access_token(&pool, request).await {
        Ok(response) => Ok(Json(serde_json::json!({
            "success": true,
            "message": response.message,
            "access_token": response.access_token,
            "refresh_token": response.refresh_token,
            "token_type": response.token_type
        }))),

        Err(error) => Err((
            StatusCode::UNAUTHORIZED,
            error,
        )),
    }
}