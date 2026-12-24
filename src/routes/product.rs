use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppQuery},
    schemas::product::ProductListQuery,
    services::product,
    state::AppState,
};

pub async fn list_products(
    State(state): State<AppState>,
    AppQuery(query): AppQuery<ProductListQuery>,
) -> Result<Json<Value>, AppError> {
    let (products, pagination) = product::list_products(&state.pool, query, false).await?;

    Ok(Json(json!({
        "success": true,
        "data": products,
        "pagination": pagination,
    })))
}

pub async fn list_categories(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let categories = product::list_categories(&state.pool).await?;

    Ok(Json(json!({
        "success": true,
        "data": categories,
    })))
}

pub async fn get_product(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let item = product::get_product_by_id(&state.pool, &id, false).await?;

    Ok(Json(json!({
        "success": true,
        "data": item,
    })))
}
