use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::{MySql, MySqlPool, Transaction};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        checkout::{Area, AreaRow, CheckoutSummary, City, DeliveryAddress, InvoiceContact, Region},
        order::OrderDetail,
    },
    schemas::checkout::{
        ApplyPromoRequest, CheckoutOrderRequest, CheckoutSummaryRequest, CreateAddressRequest,
        UpdateAddressRequest, UpdateInvoiceContactRequest,
    },
    services::{cart, order, tax},
};

/// Flat delivery charge (Rs. 100.00).
pub const FLAT_DELIVERY_FEE_CENTS: i64 = 10_000;

const ADDRESS_SELECT: &str = "
SELECT
    a.id, a.user_id, a.full_name, a.phone_number,
    a.region_id, r.name AS region_name,
    a.city_id, c.name AS city_name,
    a.area_id, ar.name AS area_name,
    a.building_house_floor_street,
    a.colony_suburb_locality_landmark,
    a.address_line,
    a.label,
    a.is_default,
    a.created_at,
    a.updated_at
FROM delivery_addresses a
INNER JOIN regions r ON r.id = a.region_id
INNER JOIN cities c ON c.id = a.city_id
INNER JOIN areas ar ON ar.id = a.area_id";

fn format_cents(cents: i64) -> String {
    let dollars = cents / 100;
    let rem = (cents % 100).abs();
    format!("{dollars}.{rem:02}")
}

fn validate_label(raw: Option<&str>) -> Result<String, AppError> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok("HOME".to_string()),
        Some(s) => match s.to_ascii_uppercase().as_str() {
            "HOME" => Ok("HOME".to_string()),
            "OFFICE" => Ok("OFFICE".to_string()),
            _ => Err(AppError::BadRequest(
                "label must be HOME or OFFICE".to_string(),
            )),
        },
    }
}

fn validate_phone(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let digits = trimmed.chars().filter(|c| c.is_ascii_digit()).count();
    if digits < 7 || digits > 15 || trimmed.len() > 30 {
        return Err(AppError::BadRequest(
            "Invalid phone_number. Must contain 7 to 15 digits".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_required(raw: &str, field: &str, max_len: usize) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max_len {
        return Err(AppError::BadRequest(format!(
            "{field} must be between 1 and {max_len} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_payment_method(raw: Option<&str>) -> Result<String, AppError> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok("COD".to_string()),
        Some(s) => match s.to_ascii_uppercase().as_str() {
            "COD" | "CASH_ON_DELIVERY" | "CASH ON DELIVERY" => Ok("COD".to_string()),
            "ESEWA" | "E-SEWA" | "E_SEWA" | "E SEWA" => Ok("ESEWA".to_string()),
            _ => Err(AppError::BadRequest(
                "Supported payment methods are: COD (Cash on Delivery) and ESEWA (eSewa)".to_string(),
            )),
        },
    }
}

/// Validates cascading location hierarchy: city.region_id == region_id and area.city_id == city_id.
async fn validate_location_hierarchy(
    pool: &MySqlPool,
    region_id: &str,
    city_id: &str,
    area_id: &str,
) -> Result<(), AppError> {
    let city_region: Option<(String,)> =
        sqlx::query_as("SELECT region_id FROM cities WHERE id = ?")
            .bind(city_id)
            .fetch_optional(pool)
            .await
            .map_err(AppError::internal_db)?;
    let (actual_region_id,) =
        city_region.ok_or_else(|| AppError::BadRequest("Invalid city_id".to_string()))?;
    if actual_region_id != region_id {
        return Err(AppError::BadRequest(
            "Selected city does not belong to the selected region".to_string(),
        ));
    }

    let area_city: Option<(String,)> = sqlx::query_as("SELECT city_id FROM areas WHERE id = ?")
        .bind(area_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?;
    let (actual_city_id,) =
        area_city.ok_or_else(|| AppError::BadRequest("Invalid area_id".to_string()))?;
    if actual_city_id != city_id {
        return Err(AppError::BadRequest(
            "Selected area does not belong to the selected city".to_string(),
        ));
    }

    Ok(())
}

// ==============================
// LOCATIONS
// ==============================

pub async fn list_regions(pool: &MySqlPool) -> Result<Vec<Region>, AppError> {
    sqlx::query_as("SELECT id, name FROM regions ORDER BY name ASC")
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)
}

pub async fn list_cities(pool: &MySqlPool, region_id: &str) -> Result<Vec<City>, AppError> {
    sqlx::query_as("SELECT id, region_id, name FROM cities WHERE region_id = ? ORDER BY name ASC")
        .bind(region_id.trim())
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)
}

pub async fn list_areas(pool: &MySqlPool, city_id: &str) -> Result<Vec<Area>, AppError> {
    let rows: Vec<AreaRow> = sqlx::query_as(
        "SELECT id, city_id, name, CAST(delivery_fee AS CHAR) AS delivery_fee_str
         FROM areas
         WHERE city_id = ?
         ORDER BY name ASC",
    )
    .bind(city_id.trim())
    .fetch_all(pool)
    .await
    .map_err(AppError::internal_db)?;
    Ok(rows.into_iter().map(AreaRow::into_area).collect())
}

// ==============================
// DELIVERY ADDRESSES
// ==============================

pub async fn list_addresses(
    pool: &MySqlPool,
    user_id: &str,
) -> Result<Vec<DeliveryAddress>, AppError> {
    let sql = format!("{ADDRESS_SELECT} WHERE a.user_id = ? ORDER BY a.is_default DESC, a.updated_at DESC");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)
}

pub async fn get_address(
    pool: &MySqlPool,
    user_id: &str,
    address_id: &str,
) -> Result<DeliveryAddress, AppError> {
    let sql = format!("{ADDRESS_SELECT} WHERE a.id = ? AND a.user_id = ?");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(address_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?
        .ok_or_else(|| AppError::NotFound("Delivery address not found".to_string()))
}

pub async fn create_address(
    pool: &MySqlPool,
    user_id: &str,
    req: CreateAddressRequest,
) -> Result<DeliveryAddress, AppError> {
    let full_name = validate_required(&req.full_name, "full_name", 150)?;
    let phone_number = validate_phone(&req.phone_number)?;
    let region_id = validate_required(&req.region_id, "region_id", 36)?;
    let city_id = validate_required(&req.city_id, "city_id", 36)?;
    let area_id = validate_required(&req.area_id, "area_id", 36)?;
    let building = validate_required(
        &req.building_house_floor_street,
        "building_house_floor_street",
        255,
    )?;
    let address_line = validate_required(&req.address_line, "address_line", 255)?;
    let label = validate_label(req.label.as_deref())?;
    let is_default = req.is_default.unwrap_or(false);

    validate_location_hierarchy(pool, &region_id, &city_id, &area_id).await?;

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;
    if is_default {
        sqlx::query("UPDATE delivery_addresses SET is_default = FALSE WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;
    }

    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO delivery_addresses
            (id, user_id, full_name, phone_number, region_id, city_id, area_id,
             building_house_floor_street, colony_suburb_locality_landmark, address_line, label, is_default)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(user_id)
    .bind(&full_name)
    .bind(&phone_number)
    .bind(&region_id)
    .bind(&city_id)
    .bind(&area_id)
    .bind(&building)
    .bind(&req.colony_suburb_locality_landmark)
    .bind(&address_line)
    .bind(&label)
    .bind(is_default)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;
    get_address(pool, user_id, &id).await
}

pub async fn update_address(
    pool: &MySqlPool,
    user_id: &str,
    address_id: &str,
    req: UpdateAddressRequest,
) -> Result<DeliveryAddress, AppError> {
    let existing = get_address(pool, user_id, address_id).await?;

    let full_name = match req.full_name {
        Some(v) => validate_required(&v, "full_name", 150)?,
        None => existing.full_name,
    };
    let phone_number = match req.phone_number {
        Some(v) => validate_phone(&v)?,
        None => existing.phone_number,
    };
    let region_id = req.region_id.unwrap_or(existing.region_id);
    let city_id = req.city_id.unwrap_or(existing.city_id);
    let area_id = req.area_id.unwrap_or(existing.area_id);
    validate_location_hierarchy(pool, &region_id, &city_id, &area_id).await?;

    let building = match req.building_house_floor_street {
        Some(v) => validate_required(&v, "building_house_floor_street", 255)?,
        None => existing.building_house_floor_street,
    };
    let colony = req
        .colony_suburb_locality_landmark
        .or(existing.colony_suburb_locality_landmark);
    let address_line = match req.address_line {
        Some(v) => validate_required(&v, "address_line", 255)?,
        None => existing.address_line,
    };
    let label = match req.label {
        Some(v) => validate_label(Some(&v))?,
        None => existing.label,
    };
    let is_default = req.is_default.unwrap_or(existing.is_default);

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;
    if is_default {
        sqlx::query("UPDATE delivery_addresses SET is_default = FALSE WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;
    }

    sqlx::query(
        "UPDATE delivery_addresses
         SET full_name = ?, phone_number = ?, region_id = ?, city_id = ?, area_id = ?,
             building_house_floor_street = ?, colony_suburb_locality_landmark = ?,
             address_line = ?, label = ?, is_default = ?
         WHERE id = ? AND user_id = ?",
    )
    .bind(&full_name)
    .bind(&phone_number)
    .bind(&region_id)
    .bind(&city_id)
    .bind(&area_id)
    .bind(&building)
    .bind(&colony)
    .bind(&address_line)
    .bind(&label)
    .bind(is_default)
    .bind(address_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::internal_db)?;

    tx.commit().await.map_err(AppError::internal_db)?;
    get_address(pool, user_id, address_id).await
}

pub async fn delete_address(
    pool: &MySqlPool,
    user_id: &str,
    address_id: &str,
) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM delivery_addresses WHERE id = ? AND user_id = ?")
        .bind(address_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(AppError::internal_db)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Delivery address not found".to_string()));
    }
    Ok(())
}

// ==============================
// INVOICE CONTACT
// ==============================

pub async fn get_invoice_contact(
    pool: &MySqlPool,
    user_id: &str,
) -> Result<InvoiceContact, AppError> {
    let row: Option<InvoiceContact> = sqlx::query_as(
        "SELECT user_id, full_name, email, phone_number, pan_number, updated_at
         FROM invoice_contacts
         WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(row.unwrap_or(InvoiceContact {
        user_id: user_id.to_string(),
        full_name: None,
        email: None,
        phone_number: None,
        pan_number: None,
        updated_at: None,
    }))
}

pub async fn update_invoice_contact(
    pool: &MySqlPool,
    user_id: &str,
    req: UpdateInvoiceContactRequest,
) -> Result<InvoiceContact, AppError> {
    let existing = get_invoice_contact(pool, user_id).await?;
    let full_name = req.full_name.or(existing.full_name);
    let email = req.email.or(existing.email);
    let phone_number = match req.phone_number {
        Some(ref p) if !p.trim().is_empty() => Some(validate_phone(p)?),
        Some(_) => None,
        None => existing.phone_number,
    };
    let pan_number = req.pan_number.or(existing.pan_number);

    sqlx::query(
        "INSERT INTO invoice_contacts (user_id, full_name, email, phone_number, pan_number)
         VALUES (?, ?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE
            full_name = VALUES(full_name),
            email = VALUES(email),
            phone_number = VALUES(phone_number),
            pan_number = VALUES(pan_number)",
    )
    .bind(user_id)
    .bind(&full_name)
    .bind(&email)
    .bind(&phone_number)
    .bind(&pan_number)
    .execute(pool)
    .await
    .map_err(AppError::internal_db)?;

    get_invoice_contact(pool, user_id).await
}

// ==============================
// PROMO & CHECKOUT SUMMARY
// ==============================

async fn compute_promo_discount_in_tx(
    tx: Option<&mut Transaction<'_, MySql>>,
    pool: &MySqlPool,
    code_raw: &str,
    order_subtotal_cents: i64,
) -> Result<(String, i64, String), AppError> {
    let code = code_raw.trim().to_ascii_uppercase();
    if code.is_empty() {
        return Err(AppError::BadRequest("Promo code is required".to_string()));
    }

    let row: Option<(
        String,
        String,
        String,
        String,
        Option<i32>,
        i32,
        bool,
        Option<DateTime<Utc>>,
    )> = if let Some(t) = tx {
        sqlx::query_as(
            "SELECT id, discount_type, CAST(discount_value AS CHAR), CAST(min_order_amount AS CHAR),
                    max_uses, used_count, active, expires_at
             FROM promo_codes
             WHERE code = ?
             FOR UPDATE",
        )
        .bind(&code)
        .fetch_optional(&mut **t)
        .await
        .map_err(AppError::internal_db)?
    } else {
        sqlx::query_as(
            "SELECT id, discount_type, CAST(discount_value AS CHAR), CAST(min_order_amount AS CHAR),
                    max_uses, used_count, active, expires_at
             FROM promo_codes
             WHERE code = ?",
        )
        .bind(&code)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?
    };

    let (id, discount_type, discount_value_str, min_order_str, max_uses, used_count, active, expires_at) =
        row.ok_or_else(|| AppError::BadRequest("Invalid promo code".to_string()))?;

    if !active {
        return Err(AppError::BadRequest("Promo code is inactive".to_string()));
    }
    if let Some(exp) = expires_at {
        if Utc::now() > exp {
            return Err(AppError::BadRequest("Promo code has expired".to_string()));
        }
    }
    if let Some(max) = max_uses {
        if used_count >= max {
            return Err(AppError::BadRequest(
                "Promo code usage limit reached".to_string(),
            ));
        }
    }

    let min_order_cents = (min_order_str.parse::<f64>().unwrap_or(0.0) * 100.0).round() as i64;
    if order_subtotal_cents < min_order_cents {
        return Err(AppError::BadRequest(format!(
            "Minimum order amount for promo code '{code}' is Rs. {}",
            format_cents(min_order_cents)
        )));
    }

    let discount_value = discount_value_str.parse::<f64>().unwrap_or(0.0);
    let discount_cents = if discount_type == "percentage" {
        ((order_subtotal_cents as f64) * discount_value / 100.0).round() as i64
    } else {
        (discount_value * 100.0).round() as i64
    }
    .min(order_subtotal_cents);

    Ok((id, discount_cents, code))
}

pub async fn calculate_checkout_summary(
    pool: &MySqlPool,
    user_id: &str,
    req: CheckoutSummaryRequest,
) -> Result<CheckoutSummary, AppError> {
    let summary = cart::get_cart(pool, user_id).await?;
    if summary.items.is_empty() {
        return Err(AppError::BadRequest("Your cart is empty".to_string()));
    }

    let items_subtotal_cents = (summary.subtotal * 100.0).round() as i64;
    let tax_cents = (summary.tax_amount * 100.0).round() as i64;
    let items_total_cents = (summary.total * 100.0).round() as i64;
    let delivery_fee_cents = FLAT_DELIVERY_FEE_CENTS;

    let (promo_code, discount_cents) = match req.promo_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(code) => {
            let (_id, disc, normalized) =
                compute_promo_discount_in_tx(None, pool, code, items_subtotal_cents).await?;
            (Some(normalized), disc)
        }
        None => (None, 0),
    };

    let grand_total_cents = (items_total_cents - discount_cents + delivery_fee_cents).max(0);

    Ok(CheckoutSummary {
        items_total: items_subtotal_cents as f64 / 100.0,
        tax_amount: tax_cents as f64 / 100.0,
        delivery_fee: delivery_fee_cents as f64 / 100.0,
        promo_code,
        discount_amount: discount_cents as f64 / 100.0,
        grand_total: grand_total_cents as f64 / 100.0,
    })
}

pub async fn apply_promo(
    pool: &MySqlPool,
    user_id: &str,
    req: ApplyPromoRequest,
) -> Result<CheckoutSummary, AppError> {
    calculate_checkout_summary(
        pool,
        user_id,
        CheckoutSummaryRequest {
            address_id: req.address_id,
            promo_code: Some(req.code),
        },
    )
    .await
}

// ==============================
// PROCEED TO PAY (TRANSACTIONAL)
// ==============================

pub async fn checkout_order(
    pool: &MySqlPool,
    user_id: &str,
    email_outbox_encryption_key: &str,
    req: CheckoutOrderRequest,
) -> Result<OrderDetail, AppError> {
    let payment_method = validate_payment_method(req.payment_method.as_deref())?;
    let address = get_address(pool, user_id, req.address_id.trim()).await?;
    let invoice_contact = get_invoice_contact(pool, user_id).await?;
    let tax_settings = tax::get_tax_settings(pool).await?;

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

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
    let mut order_items_total_cents: i64 = 0;

    let mut prepared_items = Vec::new();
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

        let unit_cents = (price_str.parse::<f64>().unwrap_or(0.0) * 100.0).round() as i64;
        let effective_tax_enabled = tax_settings.tax_enabled && prod_tax_enabled;
        let effective_rate = prod_tax_pct_str
            .as_deref()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(tax_settings.default_tax_rate);
        let effective_inclusive = prod_price_includes_tax.unwrap_or(tax_settings.price_includes_tax);
        let tax_name = prod_tax_type.or_else(|| Some("VAT".to_string()));

        let tax_res = tax::calculate_line_tax(
            unit_cents,
            quantity,
            effective_tax_enabled,
            effective_rate,
            effective_inclusive,
        );

        order_subtotal_cents += tax_res.subtotal_cents;
        order_tax_cents += tax_res.tax_cents;
        order_items_total_cents += tax_res.total_cents;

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

    let (promo_code, discount_cents) = match req.promo_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(code) => {
            let (promo_id, disc, normalized) =
                compute_promo_discount_in_tx(Some(&mut tx), pool, code, order_subtotal_cents).await?;
            sqlx::query("UPDATE promo_codes SET used_count = used_count + 1 WHERE id = ?")
                .bind(&promo_id)
                .execute(&mut *tx)
                .await
                .map_err(AppError::internal_db)?;
            (Some(normalized), disc)
        }
        None => (None, 0),
    };

    let delivery_fee_cents = FLAT_DELIVERY_FEE_CENTS;
    let grand_total_cents = (order_items_total_cents - discount_cents + delivery_fee_cents).max(0);

    let shipping_address_text = format!(
        "{}, {}, {}, {}, {}",
        address.building_house_floor_street,
        address.address_line,
        address.area_name,
        address.city_name,
        address.region_name
    );
    let address_snapshot = json!(address).to_string();
    let invoice_snapshot = json!(invoice_contact).to_string();

    sqlx::query(
        "INSERT INTO orders
            (id, user_id, status, subtotal_amount, tax_amount, discount_amount, delivery_fee,
             total_amount, payment_method, promo_code, delivery_address_id, shipping_address,
             shipping_address_snapshot, invoice_contact_snapshot, notes)
         VALUES (?, ?, 'pending', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&order_id)
    .bind(user_id)
    .bind(format_cents(order_subtotal_cents))
    .bind(format_cents(order_tax_cents))
    .bind(format_cents(discount_cents))
    .bind(format_cents(delivery_fee_cents))
    .bind(format_cents(grand_total_cents))
    .bind(&payment_method)
    .bind(&promo_code)
    .bind(&address.id)
    .bind(&shipping_address_text)
    .bind(&address_snapshot)
    .bind(&invoice_snapshot)
    .bind(&req.notes)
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
        sqlx::query(
            "INSERT INTO order_items
                (id, order_id, product_id, product_name, unit_price, quantity,
                 tax_enabled, tax_name, tax_rate, price_includes_tax, subtotal, tax_amount, line_total)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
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

    sqlx::query(
        "INSERT INTO order_status_history (id, order_id, old_status, new_status, changed_by, note)
         VALUES (?, ?, NULL, 'pending', ?, 'Order placed via checkout')",
    )
    .bind(Uuid::new_v4().to_string())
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

    order::get_order_detail(pool, &order_id, None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_address_labels_and_phones() {
        assert_eq!(validate_label(None).unwrap(), "HOME");
        assert_eq!(validate_label(Some("office")).unwrap(), "OFFICE");
        assert_eq!(validate_label(Some("HOME")).unwrap(), "HOME");
        assert!(validate_label(Some("WAREHOUSE")).is_err());

        assert!(validate_phone("9841234567").is_ok());
        assert!(validate_phone("+977-9841234567").is_ok());
        assert!(validate_phone("123").is_err());
    }

    #[test]
    fn allows_only_cod_and_esewa_payment_methods() {
        assert_eq!(validate_payment_method(None).unwrap(), "COD");
        assert_eq!(validate_payment_method(Some("COD")).unwrap(), "COD");
        assert_eq!(validate_payment_method(Some("ESEWA")).unwrap(), "ESEWA");
        assert!(validate_payment_method(Some("KHALTI")).is_err());
    }
}
