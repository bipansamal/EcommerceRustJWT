use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppJson},
    middleware::auth::AuthUser,
    schemas::auth::{LoginRequest, LogoutRequest, RefreshTokenRequest, RegisterRequest},
    services::auth::{
        get_user_profile, login_user, logout_user, refresh_access_token, register_user,
    },
    state::AppState,
};

pub async fn register(
    State(state): State<AppState>,
    AppJson(request): AppJson<RegisterRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let user = register_user(&state.pool, request).await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "User registered successfully",
            "user": user,
        })),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    AppJson(request): AppJson<LoginRequest>,
) -> Result<Json<Value>, AppError> {
    let response = login_user(&state.pool, &state.config, request).await?;

    Ok(Json(json!({
        "success": true,
        "message": response.message,
        "access_token": response.access_token,
        "refresh_token": response.refresh_token,
        "token_type": response.token_type,
        "expires_in": response.expires_in,
        "role": response.role,
        "user": response.user,
    })))
}

pub async fn profile(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<Value>, AppError> {
    let user = get_user_profile(&state.pool, &auth_user.id).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Authenticated successfully",
        "user": user,
    })))
}

pub async fn refresh(
    State(state): State<AppState>,
    AppJson(request): AppJson<RefreshTokenRequest>,
) -> Result<Json<Value>, AppError> {
    let response = refresh_access_token(&state.pool, &state.config, request).await?;

    Ok(Json(json!({
        "success": true,
        "message": response.message,
        "access_token": response.access_token,
        "refresh_token": response.refresh_token,
        "token_type": response.token_type,
        "expires_in": response.expires_in,
        "role": response.role,
        "user": response.user,
    })))
}

pub async fn logout(
    State(state): State<AppState>,
    AppJson(request): AppJson<LogoutRequest>,
) -> Result<Json<Value>, AppError> {
    logout_user(&state.pool, request).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Logged out successfully",
    })))
}
