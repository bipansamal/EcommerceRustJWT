use sqlx::{MySql, MySqlPool, QueryBuilder};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::order::{Order, OrderDetail, OrderItemRow, OrderRow, OrderStatusHistory},
    schemas::{
        order::{
            CreateOrderRequest, OrderListQuery, UpdateOrderItemRequest, UpdateOrderStatusRequest,
        },
        product::PaginationMeta,
    },
};

const ORDER_SELECT: &str = "SELECT o.id, o.user_id, o.status, CAST(o.subtotal_amount AS CHAR) AS subtotal_amount_str, CAST(o.tax_amount AS CHAR) AS tax_amount_str, CAST(o.discount_amount AS CHAR) AS discount_amount_str, CAST(o.delivery_fee AS CHAR) AS delivery_fee_str, o.promo_code, CAST(o.total_amount AS CHAR) AS total_amount_str, o.payment_method, o.shipping_address, CAST(o.shipping_address_snapshot AS CHAR) AS shipping_address_snapshot_str, CAST(o.invoice_contact_snapshot AS CHAR) AS invoice_contact_snapshot_str, u.name AS customer_name, u.email AS customer_email, o.notes, o.created_at, o.updated_at FROM orders o LEFT JOIN users u ON u.id = o.user_id";
const ORDER_SELECT_BY_ID: &str = "SELECT o.id, o.user_id, o.status, CAST(o.subtotal_amount AS CHAR) AS subtotal_amount_str, CAST(o.tax_amount AS CHAR) AS tax_amount_str, CAST(o.discount_amount AS CHAR) AS discount_amount_str, CAST(o.delivery_fee AS CHAR) AS delivery_fee_str, o.promo_code, CAST(o.total_amount AS CHAR) AS total_amount_str, o.payment_method, o.shipping_address, CAST(o.shipping_address_snapshot AS CHAR) AS shipping_address_snapshot_str, CAST(o.invoice_contact_snapshot AS CHAR) AS invoice_contact_snapshot_str, u.name AS customer_name, u.email AS customer_email, o.notes, o.created_at, o.updated_at FROM orders o LEFT JOIN users u ON u.id = o.user_id WHERE o.id = ?";
const ORDER_ITEM_SELECT_BY_ORDER: &str = "SELECT id, order_id, product_id, product_name, CAST(unit_price AS CHAR) AS unit_price_str, quantity, tax_enabled, tax_name, CAST(tax_rate AS CHAR) AS tax_rate_str, price_includes_tax, CAST(subtotal AS CHAR) AS subtotal_str, CAST(tax_amount AS CHAR) AS tax_amount_str, CAST(line_total AS CHAR) AS line_total_str, created_at FROM order_items WHERE order_id = ? ORDER BY created_at ASC, id ASC";
const ORDER_HISTORY_SELECT_BY_ORDER: &str = "SELECT id, order_id, old_status, new_status, changed_by, note, created_at FROM order_status_history WHERE order_id = ? ORDER BY created_at ASC, id ASC";

const VALID_STATUSES: &[&str] = &[
    "pending",
    "confirmed",
    "processing",
    "shipped",
    "delivered",
    "cancelled",
];

fn validate_status(raw: &str) -> Result<String, AppError> {
    let status = raw.trim().to_ascii_lowercase();
    if VALID_STATUSES.contains(&status.as_str()) {
        Ok(status)
    } else {
        Err(AppError::BadRequest(format!(
            "Invalid status '{raw}'. Allowed: {}",
            VALID_STATUSES.join(", ")
        )))
    }
}

fn is_valid_transition(from: &str, to: &str) -> bool {
    if from == to {
        return false;
    }
    matches!(
        (from, to),
        ("pending", "confirmed")
            | ("pending", "cancelled")
            | ("confirmed", "processing")
            | ("confirmed", "cancelled")
            | ("processing", "shipped")
            | ("processing", "cancelled")
            | ("shipped", "delivered")
    )
}

fn is_editable_status(status: &str) -> bool {
    matches!(status, "pending" | "confirmed")
}

fn format_cents(cents: i64) -> String {
    let dollars = cents / 100;
    let rem = (cents % 100).abs();
    format!("{dollars}.{rem:02}")
}

fn parse_cents(decimal_str: &str) -> Result<i64, AppError> {
    let value = decimal_str
        .trim()
        .parse::<f64>()
        .map_err(|_| AppError::Internal("Invalid decimal value in database".to_string()))?;
    Ok((value * 100.0).round() as i64)
}

fn validate_shipping_address(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 500 {
        return Err(AppError::BadRequest(
            "Shipping address must be between 1 and 500 characters".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_optional_note(raw: Option<String>, max_len: usize) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else if trimmed.chars().count() > max_len {
                Err(AppError::BadRequest(format!(
                    "Note must be at most {max_len} characters"
                )))
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
    }
}

pub async fn create_order_from_cart(
    pool: &MySqlPool,
    user_id: &str,
    email_outbox_encryption_key: &str,
    request: CreateOrderRequest,
) -> Result<OrderDetail, AppError> {
    let shipping_address = validate_shipping_address(&request.shipping_address)?;
    let notes = validate_optional_note(request.notes, 2000)?;

    let tax_settings = crate::services::tax::get_tax_settings(pool).await?;

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    // Lock cart rows joined with products and optional tax_rates
    let cart_rows: Vec<(
        String,
        String,
        String,
        i32,
        bool,
        i32,
        bool,
        Option<String>,
        Option<String>,
        Option<bool>,
    )> = sqlx::query_as(
        "SELECT ci.product_id, p.name, CAST(p.price AS CHAR), p.stock, p.is_active, ci.quantity,
                p.tax_enabled, COALESCE(p.tax_type, tr.name), CAST(COALESCE(p.tax_percentage, tr.rate) AS CHAR), p.price_includes_tax
         FROM cart_items ci
         INNER JOIN products p ON p.id = ci.product_id
         LEFT JOIN tax_rates tr ON tr.id = p.tax_rate_id
         WHERE ci.user_id = ?
         FOR UPDATE",
    )
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    if cart_rows.is_empty() {
        return Err(AppError::BadRequest("Your cart is empty".to_string()));
    }

    let order_id = Uuid::new_v4().to_string();
    let mut order_subtotal_cents: i64 = 0;
    let mut order_tax_cents: i64 = 0;
    let mut order_total_cents: i64 = 0;

    let mut prepared_items: Vec<(
        String,
        String,
        String,
        i32,
        bool,
        Option<String>,
        String,
        bool,
        String,
        String,
        String,
    )> = Vec::new();
    for (
        product_id,
        name,
        price_str,
        stock,
        is_active,
        quantity,
        prod_tax_enabled,
        prod_tax_type,
        prod_tax_pct_str,
        prod_price_includes_tax,
    ) in cart_rows
    {
        if !is_active {
            return Err(AppError::BadRequest(format!(
                "Product '{name}' is no longer available"
            )));
        }
        if quantity > stock {
            return Err(AppError::BadRequest(format!(
                "Insufficient stock for '{name}'. Available: {stock}, requested: {quantity}"
            )));
        }

        let unit_cents = parse_cents(&price_str)?;
        let effective_tax_enabled = tax_settings.tax_enabled && prod_tax_enabled;
        let effective_rate = prod_tax_pct_str
            .as_deref()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(tax_settings.default_tax_rate);
        let effective_inclusive = prod_price_includes_tax.unwrap_or(tax_settings.price_includes_tax);
        let tax_name = prod_tax_type.or_else(|| Some("VAT".to_string()));

        let tax_res = crate::services::tax::calculate_line_tax(
            unit_cents,
            quantity,
            effective_tax_enabled,
            effective_rate,
            effective_inclusive,
        );

        order_subtotal_cents = order_subtotal_cents
            .checked_add(tax_res.subtotal_cents)
            .ok_or_else(|| AppError::BadRequest("Order total overflow".to_string()))?;
        order_tax_cents = order_tax_cents
            .checked_add(tax_res.tax_cents)
            .ok_or_else(|| AppError::BadRequest("Order total overflow".to_string()))?;
        order_total_cents = order_total_cents
            .checked_add(tax_res.total_cents)
            .ok_or_else(|| AppError::BadRequest("Order total overflow".to_string()))?;

        // Decrement stock
        sqlx::query("UPDATE products SET stock = stock - ? WHERE id = ?")
            .bind(quantity)
            .bind(&product_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

        let applied_rate = if effective_tax_enabled {
            effective_rate
        } else {
            0.0
        };

        prepared_items.push((
            product_id,
            name,
            format_cents(unit_cents),
            quantity,
            effective_tax_enabled,
            tax_name,
            format!("{applied_rate:.2}"),
            effective_inclusive,
            format_cents(tax_res.subtotal_cents),
            format_cents(tax_res.tax_cents),
            format_cents(tax_res.total_cents),
        ));
    }

    let subtotal_str = format_cents(order_subtotal_cents);
    let tax_str = format_cents(order_tax_cents);
    let total_str = format_cents(order_total_cents);

    sqlx::query(
        "INSERT INTO orders
            (id, user_id, status, subtotal_amount, tax_amount, discount_amount, total_amount, shipping_address, notes)
         VALUES (?, ?, 'pending', ?, ?, '0.00', ?, ?, ?)",
    )
    .bind(&order_id)
    .bind(user_id)
    .bind(&subtotal_str)
    .bind(&tax_str)
    .bind(&total_str)
    .bind(&shipping_address)
    .bind(&notes)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    for (
        product_id,
        product_name,
        unit_price,
        quantity,
        tax_enabled,
        tax_name,
        tax_rate,
        price_includes_tax,
        subtotal,
        tax_amount,
        line_total,
    ) in prepared_items
    {
        let item_id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO order_items
                (id, order_id, product_id, product_name, unit_price, quantity,
                 tax_enabled, tax_name, tax_rate, price_includes_tax, subtotal, tax_amount, line_total)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&item_id)
        .bind(&order_id)
        .bind(&product_id)
        .bind(&product_name)
        .bind(&unit_price)
        .bind(quantity)
        .bind(tax_enabled)
        .bind(&tax_name)
        .bind(&tax_rate)
        .bind(price_includes_tax)
        .bind(&subtotal)
        .bind(&tax_amount)
        .bind(&line_total)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;
    }

    let history_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO order_status_history (id, order_id, old_status, new_status, changed_by, note)
         VALUES (?, ?, NULL, 'pending', ?, 'Order placed')",
    )
    .bind(&history_id)
    .bind(&order_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    crate::services::email::enqueue_event(
        &mut tx,
        "order_confirmation",
        &order_id,
        email_outbox_encryption_key,
    )
        .await
        .map_err(AppError::internal_db)?;

    sqlx::query("DELETE FROM cart_items WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_order_detail(pool, &order_id, None).await
}

pub async fn list_orders(
    pool: &MySqlPool,
    query: OrderListQuery,
    scoped_user_id: Option<&str>,
) -> Result<(Vec<Order>, PaginationMeta), AppError> {
    let page = query.page.unwrap_or(1);
    if page == 0 {
        return Err(AppError::BadRequest("page must be at least 1".to_string()));
    }
    let limit = query.limit.unwrap_or(12);
    if limit == 0 || limit > 100 {
        return Err(AppError::BadRequest(
            "limit must be between 1 and 100".to_string(),
        ));
    }

    let status_filter = match query.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(validate_status(s)?),
        None => None,
    };

    let user_filter = scoped_user_id
        .map(ToString::to_string)
        .or_else(|| query.user_id.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string));

    let push_filters = |qb: &mut QueryBuilder<MySql>, prefix: &str| {
        let mut has_where = false;
        if let Some(ref uid) = user_filter {
            qb.push(if has_where { " AND " } else { " WHERE " });
            has_where = true;
            qb.push(prefix);
            qb.push("user_id = ");
            qb.push_bind(uid.clone());
        }
        if let Some(ref st) = status_filter {
            qb.push(if has_where { " AND " } else { " WHERE " });
            qb.push(prefix);
            qb.push("status = ");
            qb.push_bind(st.clone());
        }
    };

    let mut count_qb: QueryBuilder<MySql> = QueryBuilder::new("SELECT COUNT(*) FROM orders");
    push_filters(&mut count_qb, "");
    let (total,): (i64,) = count_qb
        .build_query_as()
        .fetch_one(pool)
        .await
        .map_err(AppError::internal_db)?;

    let offset = (page - 1) as i64 * limit as i64;
    let mut data_qb: QueryBuilder<MySql> = QueryBuilder::new(ORDER_SELECT);
    push_filters(&mut data_qb, "o.");
    data_qb.push(" ORDER BY o.created_at DESC, o.id DESC LIMIT ");
    data_qb.push_bind(limit as i64);
    data_qb.push(" OFFSET ");
    data_qb.push_bind(offset);

    let rows: Vec<OrderRow> = data_qb
        .build_query_as()
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)?;

    let orders = rows.into_iter().map(OrderRow::into_order).collect();
    let total_pages = if total == 0 {
        0
    } else {
        ((total as u64 + limit as u64 - 1) / limit as u64) as u32
    };

    Ok((
        orders,
        PaginationMeta {
            page,
            limit,
            total,
            total_pages,
        },
    ))
}

pub async fn get_order_detail(
    pool: &MySqlPool,
    order_id: &str,
    required_owner_id: Option<&str>,
) -> Result<OrderDetail, AppError> {
    let order_row: OrderRow = sqlx::query_as(ORDER_SELECT_BY_ID)
        .bind(order_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?
        .ok_or_else(|| AppError::NotFound("Order not found".to_string()))?;

    if let Some(owner_id) = required_owner_id {
        if order_row.user_id != owner_id {
            return Err(AppError::Forbidden(
                "You do not have permission to view this order".to_string(),
            ));
        }
    }

    let item_rows: Vec<OrderItemRow> = sqlx::query_as(ORDER_ITEM_SELECT_BY_ORDER)
        .bind(order_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)?;

    let history: Vec<OrderStatusHistory> = sqlx::query_as(ORDER_HISTORY_SELECT_BY_ORDER)
        .bind(order_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)?;

    Ok(OrderDetail {
        order: order_row.into_order(),
        items: item_rows.into_iter().map(OrderItemRow::into_order_item).collect(),
        history,
    })
}

pub async fn cancel_order(
    pool: &MySqlPool,
    order_id: &str,
    user_id: &str,
) -> Result<OrderDetail, AppError> {
    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let order: Option<(String, String)> =
        sqlx::query_as("SELECT user_id, status FROM orders WHERE id = ? FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let (owner_id, current_status) =
        order.ok_or_else(|| AppError::NotFound("Order not found".to_string()))?;

    if owner_id != user_id {
        return Err(AppError::Forbidden(
            "You do not have permission to cancel this order".to_string(),
        ));
    }

    if !is_editable_status(&current_status) {
        return Err(AppError::BadRequest(format!(
            "Cannot cancel an order in '{current_status}' status"
        )));
    }

    restore_order_stock(&mut tx, order_id).await?;

    sqlx::query("UPDATE orders SET status = 'cancelled' WHERE id = ?")
        .bind(order_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    let history_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO order_status_history (id, order_id, old_status, new_status, changed_by, note)
         VALUES (?, ?, ?, 'cancelled', ?, 'Cancelled by customer')",
    )
    .bind(&history_id)
    .bind(order_id)
    .bind(&current_status)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_order_detail(pool, order_id, None).await
}

pub async fn update_order_status(
    pool: &MySqlPool,
    order_id: &str,
    admin_id: &str,
    request: UpdateOrderStatusRequest,
) -> Result<OrderDetail, AppError> {
    let new_status = validate_status(&request.status)?;
    let note = validate_optional_note(request.note, 255)?;

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let current: Option<(String,)> =
        sqlx::query_as("SELECT status FROM orders WHERE id = ? FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let (old_status,) =
        current.ok_or_else(|| AppError::NotFound("Order not found".to_string()))?;

    if !is_valid_transition(&old_status, &new_status) {
        return Err(AppError::BadRequest(format!(
            "Invalid status transition from '{old_status}' to '{new_status}'"
        )));
    }

    if new_status == "cancelled" {
        restore_order_stock(&mut tx, order_id).await?;
    }

    sqlx::query("UPDATE orders SET status = ? WHERE id = ?")
        .bind(&new_status)
        .bind(order_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    let history_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO order_status_history (id, order_id, old_status, new_status, changed_by, note)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&history_id)
    .bind(order_id)
    .bind(&old_status)
    .bind(&new_status)
    .bind(admin_id)
    .bind(&note)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_order_detail(pool, order_id, None).await
}

pub async fn update_order_item(
    pool: &MySqlPool,
    order_id: &str,
    item_id: &str,
    request: UpdateOrderItemRequest,
) -> Result<OrderDetail, AppError> {
    if request.quantity <= 0 || request.quantity > 10_000 {
        return Err(AppError::BadRequest(
            "Quantity must be between 1 and 10000".to_string(),
        ));
    }

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let order: Option<(String,)> =
        sqlx::query_as("SELECT status FROM orders WHERE id = ? FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let (status,) = order.ok_or_else(|| AppError::NotFound("Order not found".to_string()))?;
    if !is_editable_status(&status) {
        return Err(AppError::BadRequest(format!(
            "Cannot modify items for an order in '{status}' status"
        )));
    }

    let item: Option<(Option<String>, String, i32, bool, String, bool)> = sqlx::query_as(
        "SELECT product_id, CAST(unit_price AS CHAR), quantity,
                tax_enabled, CAST(tax_rate AS CHAR), price_includes_tax
         FROM order_items
         WHERE id = ? AND order_id = ?
         FOR UPDATE",
    )
    .bind(item_id)
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let (product_id, unit_price_str, old_qty, tax_enabled, tax_rate_str, price_includes_tax) =
        item.ok_or_else(|| AppError::NotFound("Order item not found".to_string()))?;

    let diff = request.quantity - old_qty;
    if let Some(pid) = product_id {
        if diff > 0 {
            let stock_row: Option<(i32,)> =
                sqlx::query_as("SELECT stock FROM products WHERE id = ? FOR UPDATE")
                    .bind(&pid)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(AppError::internal_db)?;
            if let Some((stock,)) = stock_row {
                if diff > stock {
                    return Err(AppError::BadRequest(format!(
                        "Insufficient stock to increase quantity. Available additional stock: {stock}"
                    )));
                }
                sqlx::query("UPDATE products SET stock = stock - ? WHERE id = ?")
                    .bind(diff)
                    .bind(&pid)
                    .execute(&mut *tx)
                    .await
                    .map_err(AppError::internal_db)?;
            }
        } else if diff < 0 {
            sqlx::query("UPDATE products SET stock = stock + ? WHERE id = ?")
                .bind(-diff)
                .bind(&pid)
                .execute(&mut *tx)
                .await
                .map_err(AppError::internal_db)?;
        }
    }

    let unit_cents = parse_cents(&unit_price_str)?;
    let tax_rate = tax_rate_str.parse::<f64>().unwrap_or(0.0);
    let tax_res = crate::services::tax::calculate_line_tax(
        unit_cents,
        request.quantity,
        tax_enabled,
        tax_rate,
        price_includes_tax,
    );
    let new_subtotal = format_cents(tax_res.subtotal_cents);
    let new_tax_amount = format_cents(tax_res.tax_cents);
    let new_line_total = format_cents(tax_res.total_cents);

    sqlx::query(
        "UPDATE order_items
         SET quantity = ?, subtotal = ?, tax_amount = ?, line_total = ?
         WHERE id = ?",
    )
    .bind(request.quantity)
    .bind(&new_subtotal)
    .bind(&new_tax_amount)
    .bind(&new_line_total)
    .bind(item_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    recalculate_order_total(&mut tx, order_id).await?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_order_detail(pool, order_id, None).await
}

pub async fn delete_order_item(
    pool: &MySqlPool,
    order_id: &str,
    item_id: &str,
) -> Result<OrderDetail, AppError> {
    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let order: Option<(String,)> =
        sqlx::query_as("SELECT status FROM orders WHERE id = ? FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let (status,) = order.ok_or_else(|| AppError::NotFound("Order not found".to_string()))?;
    if !is_editable_status(&status) {
        return Err(AppError::BadRequest(format!(
            "Cannot remove items from an order in '{status}' status"
        )));
    }

    let (item_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM order_items WHERE order_id = ?")
            .bind(order_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    if item_count <= 1 {
        return Err(AppError::BadRequest(
            "Cannot remove the last item from an order. Cancel the order instead.".to_string(),
        ));
    }

    let item: Option<(Option<String>, i32)> = sqlx::query_as(
        "SELECT product_id, quantity FROM order_items WHERE id = ? AND order_id = ? FOR UPDATE",
    )
    .bind(item_id)
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    let (product_id, qty) =
        item.ok_or_else(|| AppError::NotFound("Order item not found".to_string()))?;

    if let Some(pid) = product_id {
        sqlx::query("UPDATE products SET stock = stock + ? WHERE id = ?")
            .bind(qty)
            .bind(&pid)
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;
    }

    sqlx::query("DELETE FROM order_items WHERE id = ?")
        .bind(item_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    recalculate_order_total(&mut tx, order_id).await?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_order_detail(pool, order_id, None).await
}

async fn restore_order_stock(
    tx: &mut sqlx::Transaction<'_, MySql>,
    order_id: &str,
) -> Result<(), AppError> {
    let items: Vec<(Option<String>, i32)> =
        sqlx::query_as("SELECT product_id, quantity FROM order_items WHERE order_id = ?")
            .bind(order_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(AppError::internal_db)?;

    for (product_id, qty) in items {
        if let Some(pid) = product_id {
            sqlx::query("UPDATE products SET stock = stock + ? WHERE id = ?")
                .bind(qty)
                .bind(&pid)
                .execute(&mut **tx)
                .await
                .map_err(AppError::internal_db)?;
        }
    }

    Ok(())
}

async fn recalculate_order_total(
    tx: &mut sqlx::Transaction<'_, MySql>,
    order_id: &str,
) -> Result<(), AppError> {
    let (subtotal_str, tax_str, sum_str): (String, String, String) = sqlx::query_as(
        "SELECT
            CAST(COALESCE(SUM(subtotal), 0) AS CHAR),
            CAST(COALESCE(SUM(tax_amount), 0) AS CHAR),
            CAST(COALESCE(SUM(line_total), 0) AS CHAR)
         FROM order_items
         WHERE order_id = ?",
    )
    .bind(order_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::internal_db)?;

    let (delivery_fee_str, discount_str): (String, String) = sqlx::query_as(
        "SELECT CAST(delivery_fee AS CHAR), CAST(discount_amount AS CHAR)
         FROM orders
         WHERE id = ?",
    )
    .bind(order_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::internal_db)?;

    let sum_cents = parse_cents(&sum_str)?;
    let delivery_fee_cents = parse_cents(&delivery_fee_str)?;
    let discount_cents = parse_cents(&discount_str)?;
    let total_cents = (sum_cents + delivery_fee_cents - discount_cents).max(0);
    let total_str = format_cents(total_cents);

    sqlx::query(
        "UPDATE orders
         SET subtotal_amount = ?, tax_amount = ?, total_amount = ?
         WHERE id = ?",
    )
    .bind(&subtotal_str)
    .bind(&tax_str)
    .bind(&total_str)
    .bind(order_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::internal_db)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_order_status_and_transitions() {
        assert_eq!(validate_status("Pending").unwrap(), "pending");
        assert!(validate_status("refunded").is_err());

        assert!(is_valid_transition("pending", "confirmed"));
        assert!(is_valid_transition("pending", "cancelled"));
        assert!(is_valid_transition("confirmed", "processing"));
        assert!(is_valid_transition("processing", "shipped"));
        assert!(is_valid_transition("shipped", "delivered"));

        assert!(!is_valid_transition("pending", "delivered"));
        assert!(!is_valid_transition("delivered", "cancelled"));
        assert!(!is_valid_transition("cancelled", "pending"));
        assert!(!is_valid_transition("pending", "pending"));
    }

    #[test]
    fn formats_and_parses_cents() {
        assert_eq!(format_cents(0), "0.00");
        assert_eq!(format_cents(1999), "19.99");
        assert_eq!(parse_cents("19.99").unwrap(), 1999);
        assert_eq!(parse_cents("100.5").unwrap(), 10050);
    }

    #[test]
    fn validates_shipping_address() {
        assert!(validate_shipping_address("123 Main St, Kathmandu").is_ok());
        assert!(validate_shipping_address("   ").is_err());
    }
}
