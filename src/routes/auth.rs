use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppJson},
    middleware::auth::AuthUser,
    schemas::auth::{
        ForgotPasswordRequest, LoginRequest, LogoutRequest, RefreshTokenRequest, RegisterRequest,
        ResetPasswordRequest,
    },
    services::auth::{
        get_user_profile, login_user, logout_user, refresh_access_token, register_user,
        request_password_reset, reset_password as reset_user_password,
    },
    state::AppState,
};

pub async fn register(
    State(state): State<AppState>,
    AppJson(request): AppJson<RegisterRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let user = register_user(&state.pool, request).await?;

    let email_sender = state.email_sender.clone();
    let welcome_email = crate::services::email::build_welcome_email(&user.email, &user.name);
    tokio::spawn(async move {
        if let Err(err) = email_sender.send_welcome_email(welcome_email).await {
            tracing::error!(error = %err, "Failed to send welcome email after registration");
        }
    });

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

pub async fn forgot_password(
    State(state): State<AppState>,
    AppJson(request): AppJson<ForgotPasswordRequest>,
) -> Result<Json<Value>, AppError> {
    let rate_limit_key = request.email.trim().to_lowercase();
    if !state.reset_rate_limiter.check(&rate_limit_key) {
        return Err(AppError::TooManyRequests(
            "Too many password reset requests. Please try again later.".to_string(),
        ));
    }

    request_password_reset(
        &state.pool,
        &state.config,
        state.email_sender.as_ref(),
        request,
    )
    .await?;

    Ok(Json(json!({
        "success": true,
        "message": "If an account with that email exists, a password reset link has been sent.",
    })))
}

pub async fn reset_password(
    State(state): State<AppState>,
    AppJson(request): AppJson<ResetPasswordRequest>,
) -> Result<Json<Value>, AppError> {
    reset_user_password(&state.pool, request).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Password has been reset successfully. Please log in with your new password.",
    })))
}
