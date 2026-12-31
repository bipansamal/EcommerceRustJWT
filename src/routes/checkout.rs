use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppJson, AppQuery},
    middleware::auth::AuthUser,
    schemas::checkout::{
        ApplyPromoRequest, AreaQuery, CheckoutOrderRequest, CheckoutSummaryRequest, CityQuery,
        CreateAddressRequest, UpdateAddressRequest, UpdateInvoiceContactRequest,
    },
    services::checkout,
    state::AppState,
};

// ==============================
// LOCATIONS
// ==============================

pub async fn list_regions(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let regions = checkout::list_regions(&state.pool).await?;
    Ok(Json(json!({ "success": true, "data": regions })))
}

pub async fn list_cities(
    State(state): State<AppState>,
    AppQuery(query): AppQuery<CityQuery>,
) -> Result<Json<Value>, AppError> {
    let cities = checkout::list_cities(&state.pool, &query.region_id).await?;
    Ok(Json(json!({ "success": true, "data": cities })))
}

pub async fn list_areas(
    State(state): State<AppState>,
    AppQuery(query): AppQuery<AreaQuery>,
) -> Result<Json<Value>, AppError> {
    let areas = checkout::list_areas(&state.pool, &query.city_id).await?;
    Ok(Json(json!({ "success": true, "data": areas })))
}

// ==============================
// DELIVERY ADDRESSES
// ==============================

pub async fn list_addresses(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, AppError> {
    let addresses = checkout::list_addresses(&state.pool, &user.id).await?;
    Ok(Json(json!({ "success": true, "data": addresses })))
}

pub async fn get_address(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let address = checkout::get_address(&state.pool, &user.id, &id).await?;
    Ok(Json(json!({ "success": true, "data": address })))
}

pub async fn create_address(
    State(state): State<AppState>,
    user: AuthUser,
    AppJson(request): AppJson<CreateAddressRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let address = checkout::create_address(&state.pool, &user.id, request).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Address saved successfully",
            "data": address,
        })),
    ))
}

pub async fn update_address(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    AppJson(request): AppJson<UpdateAddressRequest>,
) -> Result<Json<Value>, AppError> {
    let address = checkout::update_address(&state.pool, &user.id, &id, request).await?;
    Ok(Json(json!({
        "success": true,
        "message": "Address updated successfully",
        "data": address,
    })))
}

pub async fn delete_address(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    checkout::delete_address(&state.pool, &user.id, &id).await?;
    Ok(Json(json!({
        "success": true,
        "message": "Address deleted successfully",
    })))
}

// ==============================
// INVOICE CONTACT
// ==============================

pub async fn get_invoice_contact(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, AppError> {
    let contact = checkout::get_invoice_contact(&state.pool, &user.id).await?;
    Ok(Json(json!({ "success": true, "data": contact })))
}

pub async fn update_invoice_contact(
    State(state): State<AppState>,
    user: AuthUser,
    AppJson(request): AppJson<UpdateInvoiceContactRequest>,
) -> Result<Json<Value>, AppError> {
    let contact = checkout::update_invoice_contact(&state.pool, &user.id, request).await?;
    Ok(Json(json!({
        "success": true,
        "message": "Invoice contact updated successfully",
        "data": contact,
    })))
}

// ==============================
// PROMO, SUMMARY & CHECKOUT ORDER
// ==============================

pub async fn apply_promo(
    State(state): State<AppState>,
    user: AuthUser,
    AppJson(request): AppJson<ApplyPromoRequest>,
) -> Result<Json<Value>, AppError> {
    let summary = checkout::apply_promo(&state.pool, &user.id, request).await?;
    Ok(Json(json!({ "success": true, "data": summary })))
}

pub async fn checkout_summary(
    State(state): State<AppState>,
    user: AuthUser,
    AppJson(request): AppJson<CheckoutSummaryRequest>,
) -> Result<Json<Value>, AppError> {
    let summary = checkout::calculate_checkout_summary(&state.pool, &user.id, request).await?;
    Ok(Json(json!({ "success": true, "data": summary })))
}

pub async fn checkout_order(
    State(state): State<AppState>,
    user: AuthUser,
    AppJson(request): AppJson<CheckoutOrderRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let order = checkout::checkout_order(&state.pool, &user.id, request).await?;

    let pool = state.pool.clone();
    let email_sender = state.email_sender.clone();
    let user_id = user.id.clone();
    let order_detail = order.clone();
    tokio::spawn(async move {
        match crate::services::auth::get_user_profile(&pool, &user_id).await {
            Ok(customer) => {
                let email = crate::services::email::build_order_confirmation_email(
                    &customer.email,
                    &customer.name,
                    &order_detail,
                );
                if let Err(err) = email_sender.send_order_confirmation(email).await {
                    tracing::error!(
                        order_id = %order_detail.order.id,
                        error = %err,
                        "Failed to send order confirmation email"
                    );
                }
            }
            Err(err) => {
                tracing::error!(
                    order_id = %order_detail.order.id,
                    error = ?err,
                    "Failed to load customer email for order confirmation"
                );
            }
        }
    });

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Order placed successfully",
            "data": order,
        })),
    ))
}
