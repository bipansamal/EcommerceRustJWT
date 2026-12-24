use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

use crate::{
    error::AppError,
    middleware::admin::AdminUser,
    services::upload,
    state::AppState,
};

pub fn resolve_base_url(headers: &HeaderMap, port: u16) -> String {
    if let Ok(env_url) = std::env::var("PUBLIC_BASE_URL") {
        let trimmed = env_url.trim();
        if !trimmed.is_empty() {
            return trimmed.trim_end_matches('/').to_string();
        }
    }

    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| *s == "http" || *s == "https")
        .unwrap_or("http");

    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("localhost:{port}"));

    format!("{scheme}://{host}")
}

/// POST /admin/uploads — Admin-only image upload stored in MySQL.
/// Supports `multipart/form-data` (field `image` or `file`) and raw binary image uploads.
pub async fn upload_image(
    State(state): State<AppState>,
    admin: AdminUser,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let (raw_filename, image_bytes) =
        if content_type.to_ascii_lowercase().starts_with("multipart/form-data") {
            let parsed = upload::parse_multipart_image(content_type, &body)?;
            (Some(parsed.filename), parsed.data)
        } else if content_type.to_ascii_lowercase().starts_with("image/") {
            (None, body.to_vec())
        } else {
            return Err(AppError::BadRequest(
                "Expected multipart/form-data (with file field 'image') or raw image/* body"
                    .to_string(),
            ));
        };

    let base_url = resolve_base_url(&headers, state.config.port);
    let saved = upload::save_image_to_db(
        &state.pool,
        &admin.id,
        raw_filename.as_deref(),
        image_bytes,
        &base_url,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Image uploaded successfully",
            "data": saved,
        })),
    ))
}

/// GET /admin/uploads — List uploaded image metadata (admin only).
pub async fn list_images(
    State(state): State<AppState>,
    _admin: AdminUser,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let base_url = resolve_base_url(&headers, state.config.port);
    let items = upload::list_images(&state.pool, &base_url).await?;

    Ok(Json(json!({
        "success": true,
        "data": items,
    })))
}

/// DELETE /admin/uploads/{id} — Delete an uploaded image (admin only).
pub async fn delete_image(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    upload::delete_image(&state.pool, &id).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Image deleted successfully",
    })))
}

/// GET /uploads/{id} — Public endpoint to display an uploaded product image in the frontend.
pub async fn serve_image(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let blob = upload::get_image_blob(&state.pool, &id).await?;

    let mut response = (StatusCode::OK, blob.data).into_response();
    let headers = response.headers_mut();

    if let Ok(ct) = HeaderValue::from_str(&blob.content_type) {
        headers.insert(header::CONTENT_TYPE, ct);
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );

    Ok(response)
}
