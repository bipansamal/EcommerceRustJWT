use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    Json,
};
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppJson, AppQuery},
    middleware::admin::AdminUser,
    routes::upload::resolve_base_url,
    schemas::product::{CreateProductRequest, ProductListQuery},
    services::{product, upload},
    state::AppState,
};

pub async fn dashboard(
    State(state): State<AppState>,
    admin: AdminUser,
) -> Result<Json<Value>, AppError> {
    let (total_users, total_products, active_products, low_stock_products) =
        product::get_dashboard_stats(&state.pool).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Welcome to the admin dashboard",
        "admin": admin.to_summary(),
        "stats": {
            "total_users": total_users,
            "total_products": total_products,
            "active_products": active_products,
            "low_stock_products": low_stock_products,
        },
    })))
}

pub async fn list_products(
    State(state): State<AppState>,
    _admin: AdminUser,
    AppQuery(query): AppQuery<ProductListQuery>,
) -> Result<Json<Value>, AppError> {
    let (products, pagination) = product::list_products(&state.pool, query, true).await?;

    Ok(Json(json!({
        "success": true,
        "data": products,
        "pagination": pagination,
    })))
}

pub async fn get_product(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let item = product::get_product_by_id(&state.pool, &id, true).await?;

    Ok(Json(json!({
        "success": true,
        "data": item,
    })))
}

pub async fn create_product(
    State(state): State<AppState>,
    admin: AdminUser,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let item = if content_type
        .to_ascii_lowercase()
        .starts_with("multipart/form-data")
    {
        let form = upload::parse_multipart_form(content_type, &body)?;
        let request = product::parse_create_product_form(&form.fields)?;
        let image_file = form.take_image_file();
        let base_url = resolve_base_url(&headers, state.config.port);

        product::create_product_with_image(&state.pool, &admin.id, request, image_file, &base_url)
            .await?
    } else {
        let request: CreateProductRequest = serde_json::from_slice(&body)
            .map_err(|e| AppError::BadRequest(format!("Invalid JSON body: {e}")))?;

        product::create_product(&state.pool, &admin.id, request).await?
    };

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Product created successfully",
            "data": item,
        })),
    ))
}

pub async fn replace_product(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(id): Path<String>,
    AppJson(request): AppJson<CreateProductRequest>,
) -> Result<Json<Value>, AppError> {
    let item = product::replace_product(&state.pool, &id, request).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Product updated successfully",
        "data": item,
    })))
}

pub async fn update_product(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let (request, image_file, base_url) = if content_type
        .to_ascii_lowercase()
        .starts_with("multipart/form-data")
    {
        let form = upload::parse_multipart_form(content_type, &body)?;
        let req = product::parse_update_product_form(&form.fields)?;
        let file = form.take_image_file();
        let base = resolve_base_url(&headers, state.config.port);
        (req, file, base)
    } else {
        let req = serde_json::from_slice(&body)
            .map_err(|e| AppError::BadRequest(format!("Invalid JSON body: {e}")))?;
        (req, None, String::new())
    };

    let item =
        product::update_product_with_image(&state.pool, &admin.id, &id, request, image_file, &base_url)
            .await?;

    Ok(Json(json!({
        "success": true,
        "message": "Product updated successfully",
        "data": item,
    })))
}

pub async fn delete_product(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    product::delete_product(&state.pool, &id).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Product deleted successfully",
    })))
}
