use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

use crate::{
    error::{AppError, AppJson},
    middleware::auth::AuthUser,
    schemas::auth::{
        ForgotPasswordRequest, LoginRequest, LogoutRequest, RefreshTokenRequest, RegisterRequest,
        ResendOtpRequest, ResetPasswordRequest, VerifyEmailRequest,
    },
    services::auth::{
        get_user_profile, login_user, logout_user, refresh_access_token, register_user,
        request_password_reset, resend_verification_otp, reset_password as reset_user_password,
        verify_email_otp,
    },
    state::AppState,
};

const PASSWORD_RESET_RESPONSE_FLOOR: Duration = Duration::from_millis(300);

pub async fn register(
    State(state): State<AppState>,
    AppJson(request): AppJson<RegisterRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let user = register_user(
        &state.pool,
        &state.config.email_outbox_encryption_key,
        request,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Registration successful. Please verify your email using the OTP sent to your inbox.",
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
    let started_at = Instant::now();
    let rate_limit_key = request.email.trim().to_lowercase();
    if !state.reset_rate_limiter.check(&rate_limit_key) {
        return Err(AppError::TooManyRequests(
            "Too many password reset requests. Please try again later.".to_string(),
        ));
    }

    let response =
        forgot_password_response(request_password_reset(&state.pool, &state.config, request).await);

    tokio::time::sleep(password_reset_response_delay(
        started_at.elapsed(),
        PASSWORD_RESET_RESPONSE_FLOOR,
    ))
    .await;

    Ok(response)
}

fn forgot_password_response(queue_result: Result<(), AppError>) -> Json<Value> {
    if let Err(error) = queue_result {
        tracing::error!(error = ?error, "Password reset request could not be queued");
    }

    Json(json!({
        "success": true,
        "message": "If an account with that email exists, a password reset link has been sent.",
    }))
}

fn password_reset_response_delay(elapsed: Duration, minimum: Duration) -> Duration {
    minimum.saturating_sub(elapsed)
}

#[cfg(test)]
mod tests {
    use super::{forgot_password_response, password_reset_response_delay};
    use crate::error::AppError;
    use std::time::Duration;

    #[test]
    fn forgot_password_delay_pads_short_work_and_never_adds_delay_to_long_work() {
        let minimum = super::PASSWORD_RESET_RESPONSE_FLOOR;
        assert_eq!(
            password_reset_response_delay(Duration::from_millis(120), minimum),
            Duration::from_millis(180)
        );
        assert_eq!(
            password_reset_response_delay(Duration::from_millis(400), minimum),
            Duration::ZERO
        );
    }

    #[test]
    fn forgot_password_response_is_generic_on_success_and_queue_failure() {
        let queued = forgot_password_response(Ok(()));
        let failed = forgot_password_response(Err(AppError::BadRequest(
            "synthetic queue error".to_string(),
        )));
        assert_eq!(queued.0["success"], true);
        assert_eq!(queued.0, failed.0);
        assert_eq!(
            queued.0["message"],
            "If an account with that email exists, a password reset link has been sent."
        );
    }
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

pub async fn verify_email(
    State(state): State<AppState>,
    AppJson(request): AppJson<VerifyEmailRequest>,
) -> Result<Json<Value>, AppError> {
    verify_email_otp(&state.pool, request).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Email verified successfully. You can now log in.",
    })))
}

pub async fn verify_email_link(
    State(state): State<AppState>,
    axum::extract::Query(request): axum::extract::Query<VerifyEmailRequest>,
) -> axum::response::Html<String> {
    match verify_email_otp(&state.pool, request).await {
        Ok(()) => axum::response::Html(
            "<html><body style='font-family:sans-serif;text-align:center;padding:60px;'><h2>Email Verified!</h2><p>Your email has been verified successfully. You can now log in to your account.</p></body></html>".to_string(),
        ),
        Err(_) => axum::response::Html(
            "<html><body style='font-family:sans-serif;text-align:center;padding:60px;'><h2>Verification Failed</h2><p>Invalid or expired verification link.</p></body></html>".to_string(),
        ),
    }
}

pub async fn resend_otp(
    State(state): State<AppState>,
    AppJson(request): AppJson<ResendOtpRequest>,
) -> Result<Json<Value>, AppError> {
    resend_verification_otp(
        &state.pool,
        &state.config.email_outbox_encryption_key,
        request,
    )
    .await?;

    Ok(Json(json!({
        "success": true,
        "message": "If an unverified account with that email exists, a new verification code has been sent.",
    })))
}
