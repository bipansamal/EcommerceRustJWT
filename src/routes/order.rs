use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppJson, AppQuery},
    middleware::{admin::AdminUser, auth::AuthUser},
    schemas::order::{
        CreateOrderRequest, OrderListQuery, UpdateOrderItemRequest, UpdateOrderStatusRequest,
    },
    services::order,
    state::AppState,
};

// ==============================
// CUSTOMER ORDER ENDPOINTS
// ==============================

pub async fn create_order(
    auth_user: AuthUser,
    State(state): State<AppState>,
    AppJson(payload): AppJson<CreateOrderRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let created = order::create_order_from_cart(
        &state.pool,
        &auth_user.id,
        &state.config.email_outbox_encryption_key,
        payload,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Order created successfully",
            "data": created,
        })),
    ))
}

pub async fn list_my_orders(
    auth_user: AuthUser,
    State(state): State<AppState>,
    AppQuery(query): AppQuery<OrderListQuery>,
) -> Result<Json<Value>, AppError> {
    let (orders, pagination) = order::list_orders(&state.pool, query, Some(&auth_user.id)).await?;

    Ok(Json(json!({
        "success": true,
        "data": orders,
        "pagination": pagination,
    })))
}

pub async fn get_my_order(
    auth_user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let owner_scope = if auth_user.role == "admin" {
        None
    } else {
        Some(auth_user.id.as_str())
    };
    let detail = order::get_order_detail(&state.pool, &id, owner_scope).await?;

    Ok(Json(json!({
        "success": true,
        "data": detail,
    })))
}

pub async fn cancel_my_order(
    auth_user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let detail = order::cancel_order(&state.pool, &id, &auth_user.id).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Order cancelled successfully",
        "data": detail,
    })))
}

// ==============================
// ADMIN ORDER ENDPOINTS
// ==============================

pub async fn admin_list_orders(
    _admin: AdminUser,
    State(state): State<AppState>,
    AppQuery(query): AppQuery<OrderListQuery>,
) -> Result<Json<Value>, AppError> {
    let (orders, pagination) = order::list_orders(&state.pool, query, None).await?;

    Ok(Json(json!({
        "success": true,
        "data": orders,
        "pagination": pagination,
    })))
}

pub async fn admin_get_order(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let detail = order::get_order_detail(&state.pool, &id, None).await?;

    Ok(Json(json!({
        "success": true,
        "data": detail,
    })))
}

pub async fn admin_update_status(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    AppJson(payload): AppJson<UpdateOrderStatusRequest>,
) -> Result<Json<Value>, AppError> {
    let detail = order::update_order_status(&state.pool, &id, &admin.id, payload).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Order status updated",
        "data": detail,
    })))
}

pub async fn admin_update_item(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path((id, item_id)): Path<(String, String)>,
    AppJson(payload): AppJson<UpdateOrderItemRequest>,
) -> Result<Json<Value>, AppError> {
    let detail = order::update_order_item(&state.pool, &id, &item_id, payload).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Order item updated",
        "data": detail,
    })))
}

pub async fn admin_delete_item(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path((id, item_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    let detail = order::delete_order_item(&state.pool, &id, &item_id).await?;

    Ok(Json(json!({
        "success": true,
        "message": "Order item removed",
        "data": detail,
    })))
}
