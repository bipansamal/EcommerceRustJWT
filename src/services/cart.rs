use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::cart::{CartItem, CartItemRow, CartSummary},
    schemas::cart::{AddToCartRequest, UpdateCartItemRequest},
};

const CART_SELECT_BY_USER: &str = "
SELECT
    ci.id,
    ci.product_id,
    p.name AS product_name,
    CAST(p.price AS TEXT) AS unit_price_str,
    p.stock,
    p.image_url,
    p.is_active,
    ci.quantity,
    p.tax_enabled,
    COALESCE(p.tax_type, tr.name) AS tax_type,
    CAST(COALESCE(p.tax_percentage, tr.rate) AS TEXT) AS tax_percentage_str,
    p.price_includes_tax,
    ci.created_at,
    ci.updated_at
FROM cart_items ci
INNER JOIN products p ON p.id = ci.product_id
LEFT JOIN tax_rates tr ON tr.id = p.tax_rate_id
WHERE ci.user_id = $1
ORDER BY ci.created_at ASC, ci.id ASC";

fn validate_quantity(quantity: i32) -> Result<i32, AppError> {
    if quantity <= 0 {
        return Err(AppError::BadRequest(
            "Quantity must be at least 1".to_string(),
        ));
    }
    if quantity > 10_000 {
        return Err(AppError::BadRequest(
            "Quantity cannot exceed 10000".to_string(),
        ));
    }
    Ok(quantity)
}

fn build_cart_summary(items: Vec<CartItem>) -> CartSummary {
    let item_count = items.len();
    let total_quantity: i64 = items.iter().map(|i| i.quantity as i64).sum();
    let subtotal_cents: i64 = items
        .iter()
        .map(|i| (i.subtotal * 100.0).round() as i64)
        .sum();
    let tax_cents: i64 = items
        .iter()
        .map(|i| (i.tax_amount * 100.0).round() as i64)
        .sum();
    let total_cents: i64 = items
        .iter()
        .map(|i| (i.line_total * 100.0).round() as i64)
        .sum();

    CartSummary {
        items,
        item_count,
        total_quantity,
        subtotal: subtotal_cents as f64 / 100.0,
        tax_amount: tax_cents as f64 / 100.0,
        total: total_cents as f64 / 100.0,
    }
}

pub async fn get_cart(pool: &PgPool, user_id: &str) -> Result<CartSummary, AppError> {
    let settings = crate::services::tax::get_tax_settings(pool).await?;
    let rows: Vec<CartItemRow> = sqlx::query_as(CART_SELECT_BY_USER)
        .bind(user_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)?;

    let items = rows
        .into_iter()
        .map(|row| {
            let unit_price = row.unit_price_str.parse::<f64>().unwrap_or(0.0);
            let unit_price_cents = (unit_price * 100.0).round() as i64;
            let effective_enabled = settings.tax_enabled && row.tax_enabled;
            let effective_rate = row
                .tax_percentage_str
                .as_deref()
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(settings.default_tax_rate);
            let effective_inclusive = row
                .price_includes_tax
                .unwrap_or(settings.price_includes_tax);

            let tax_res = crate::services::tax::calculate_line_tax(
                unit_price_cents,
                row.quantity,
                effective_enabled,
                effective_rate,
                effective_inclusive,
            );

            CartItem {
                id: row.id,
                product_id: row.product_id,
                product_name: row.product_name,
                unit_price,
                stock: row.stock,
                image_url: row.image_url,
                is_active: row.is_active,
                quantity: row.quantity,
                subtotal: tax_res.subtotal_cents as f64 / 100.0,
                tax_enabled: effective_enabled,
                tax_name: row.tax_type.or_else(|| Some("VAT".to_string())),
                tax_rate: if effective_enabled {
                    effective_rate
                } else {
                    0.0
                },
                price_includes_tax: effective_inclusive,
                tax_amount: tax_res.tax_cents as f64 / 100.0,
                line_total: tax_res.total_cents as f64 / 100.0,
                created_at: row.created_at,
                updated_at: row.updated_at,
            }
        })
        .collect();
    Ok(build_cart_summary(items))
}

pub async fn add_to_cart(
    pool: &PgPool,
    user_id: &str,
    request: AddToCartRequest,
) -> Result<CartSummary, AppError> {
    let product_id = request.product_id.trim();
    if product_id.is_empty() {
        return Err(AppError::BadRequest("product_id is required".to_string()));
    }
    let add_qty = validate_quantity(request.quantity)?;

    let product: Option<(i32, bool)> =
        sqlx::query_as("SELECT stock, is_active FROM products WHERE id = $1")
            .bind(product_id)
            .fetch_optional(pool)
            .await
            .map_err(AppError::internal_db)?;

    let (stock, is_active) =
        product.ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    if !is_active {
        return Err(AppError::BadRequest(
            "Product is currently unavailable".to_string(),
        ));
    }

    let existing: Option<(String, i32)> = sqlx::query_as(
        "SELECT id, quantity FROM cart_items WHERE user_id = $1 AND product_id = $2",
    )
    .bind(user_id)
    .bind(product_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::internal_db)?;

    match existing {
        Some((cart_item_id, current_qty)) => {
            let new_qty = current_qty
                .checked_add(add_qty)
                .ok_or_else(|| AppError::BadRequest("Quantity overflow".to_string()))?;
            if new_qty > stock {
                return Err(AppError::BadRequest(format!(
                    "Insufficient stock. Available: {stock}, requested total: {new_qty}"
                )));
            }

            sqlx::query("UPDATE cart_items SET quantity = $1 WHERE id = $2")
                .bind(new_qty)
                .bind(&cart_item_id)
                .execute(pool)
                .await
                .map_err(AppError::internal_db)?;
        }
        None => {
            if add_qty > stock {
                return Err(AppError::BadRequest(format!(
                    "Insufficient stock. Available: {stock}, requested: {add_qty}"
                )));
            }

            let id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO cart_items (id, user_id, product_id, quantity)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(&id)
            .bind(user_id)
            .bind(product_id)
            .bind(add_qty)
            .execute(pool)
            .await
            .map_err(AppError::internal_db)?;
        }
    }

    get_cart(pool, user_id).await
}

pub async fn update_cart_item(
    pool: &PgPool,
    user_id: &str,
    product_id: &str,
    request: UpdateCartItemRequest,
) -> Result<CartSummary, AppError> {
    let quantity = validate_quantity(request.quantity)?;

    let existing: Option<(String, i32, bool)> = sqlx::query_as(
        "SELECT ci.id, p.stock, p.is_active
         FROM cart_items ci
         INNER JOIN products p ON p.id = ci.product_id
         WHERE ci.user_id = $1 AND ci.product_id = $2",
    )
    .bind(user_id)
    .bind(product_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::internal_db)?;

    let (cart_item_id, stock, is_active) =
        existing.ok_or_else(|| AppError::NotFound("Item not found in cart".to_string()))?;

    if !is_active {
        return Err(AppError::BadRequest(
            "Product is currently unavailable".to_string(),
        ));
    }

    if quantity > stock {
        return Err(AppError::BadRequest(format!(
            "Insufficient stock. Available: {stock}, requested: {quantity}"
        )));
    }

    sqlx::query("UPDATE cart_items SET quantity = $1 WHERE id = $2")
        .bind(quantity)
        .bind(&cart_item_id)
        .execute(pool)
        .await
        .map_err(AppError::internal_db)?;

    get_cart(pool, user_id).await
}

pub async fn remove_cart_item(
    pool: &PgPool,
    user_id: &str,
    product_id: &str,
) -> Result<CartSummary, AppError> {
    let result = sqlx::query("DELETE FROM cart_items WHERE user_id = $1 AND product_id = $2")
        .bind(user_id)
        .bind(product_id)
        .execute(pool)
        .await
        .map_err(AppError::internal_db)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Item not found in cart".to_string()));
    }

    get_cart(pool, user_id).await
}

pub async fn clear_cart(pool: &PgPool, user_id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM cart_items WHERE user_id = $1")
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(AppError::internal_db)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn validates_cart_quantity() {
        assert_eq!(validate_quantity(1).unwrap(), 1);
        assert_eq!(validate_quantity(50).unwrap(), 50);
        assert!(validate_quantity(0).is_err());
        assert!(validate_quantity(-3).is_err());
        assert!(validate_quantity(10_001).is_err());
    }

    #[test]
    fn calculates_cart_totals() {
        let now = Utc::now();
        let items = vec![
            CartItem {
                id: "1".into(),
                product_id: "p1".into(),
                product_name: "Item A".into(),
                unit_price: 19.99,
                stock: 10,
                image_url: None,
                is_active: true,
                quantity: 2,
                subtotal: 39.98,
                tax_enabled: true,
                tax_name: Some("VAT".into()),
                tax_rate: 13.0,
                price_includes_tax: false,
                tax_amount: 5.20,
                line_total: 45.18,
                created_at: now,
                updated_at: now,
            },
            CartItem {
                id: "2".into(),
                product_id: "p2".into(),
                product_name: "Item B".into(),
                unit_price: 5.50,
                stock: 20,
                image_url: None,
                is_active: true,
                quantity: 3,
                subtotal: 16.50,
                tax_enabled: false,
                tax_name: None,
                tax_rate: 0.0,
                price_includes_tax: false,
                tax_amount: 0.0,
                line_total: 16.50,
                created_at: now,
                updated_at: now,
            },
        ];

        let summary = build_cart_summary(items);
        assert_eq!(summary.item_count, 2);
        assert_eq!(summary.total_quantity, 5);
        assert_eq!(summary.subtotal, 56.48);
        assert_eq!(summary.tax_amount, 5.20);
        assert_eq!(summary.total, 61.68);
    }
}
