use std::collections::HashMap;

use sqlx::{MySql, MySqlPool, QueryBuilder};
use uuid::Uuid;

use crate::{
    error::{is_unique_violation, AppError},
    models::product::{Product, ProductRow},
    schemas::product::{
        CreateProductRequest, PaginationMeta, ProductListQuery, UpdateProductRequest,
    },
    services::upload::{insert_image_in_tx, ParsedUpload},
};

const PRODUCT_SELECT_ALL: &str = "SELECT id, name, description, CAST(price AS CHAR) AS price_str, stock, category, image_url, sku, is_active, tax_enabled, tax_rate_id, tax_type, CAST(tax_percentage AS CHAR) AS tax_percentage_str, price_includes_tax, created_by, created_at, updated_at FROM products";
const PRODUCT_SELECT_BY_ID_ADMIN: &str = "SELECT id, name, description, CAST(price AS CHAR) AS price_str, stock, category, image_url, sku, is_active, tax_enabled, tax_rate_id, tax_type, CAST(tax_percentage AS CHAR) AS tax_percentage_str, price_includes_tax, created_by, created_at, updated_at FROM products WHERE id = ?";
const PRODUCT_SELECT_BY_ID_PUBLIC: &str = "SELECT id, name, description, CAST(price AS CHAR) AS price_str, stock, category, image_url, sku, is_active, tax_enabled, tax_rate_id, tax_type, CAST(tax_percentage AS CHAR) AS tax_percentage_str, price_includes_tax, created_by, created_at, updated_at FROM products WHERE id = ? AND is_active = TRUE";

const MAX_PRICE_CENTS: i64 = 999_999_999_999; // 9,999,999,999.99 for DECIMAL(12, 2)

fn format_price_decimal(price: f64, allow_zero: bool) -> Result<String, AppError> {
    if !price.is_finite() {
        return Err(AppError::BadRequest(
            "Price must be a valid finite number".to_string(),
        ));
    }

    if allow_zero {
        if price < 0.0 {
            return Err(AppError::BadRequest("Price cannot be negative".to_string()));
        }
    } else if price <= 0.0 {
        return Err(AppError::BadRequest(
            "Price must be greater than 0".to_string(),
        ));
    }

    let scaled = price * 100.0;
    let rounded = scaled.round();
    let tolerance = 1e-6_f64.max(scaled.abs() * 1e-14);
    if (scaled - rounded).abs() > tolerance {
        return Err(AppError::BadRequest(
            "Price can have at most 2 decimal places".to_string(),
        ));
    }

    let cents = rounded as i64;
    if cents > MAX_PRICE_CENTS {
        return Err(AppError::BadRequest(
            "Price exceeds maximum allowed value (9999999999.99)".to_string(),
        ));
    }

    let dollars = cents / 100;
    let rem_cents = cents % 100;
    Ok(format!("{dollars}.{rem_cents:02}"))
}

fn validate_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 150 {
        return Err(AppError::BadRequest(
            "Product name must be between 1 and 150 characters".to_string(),
        ));
    }
    Ok(name.to_string())
}

fn validate_category(raw: &str) -> Result<String, AppError> {
    let category = raw.trim();
    if category.is_empty() || category.chars().count() > 100 {
        return Err(AppError::BadRequest(
            "Category must be between 1 and 100 characters".to_string(),
        ));
    }
    Ok(category.to_string())
}

fn validate_stock(stock: i32) -> Result<i32, AppError> {
    if stock < 0 {
        return Err(AppError::BadRequest("Stock cannot be negative".to_string()));
    }
    Ok(stock)
}

fn validate_optional_text(
    raw: Option<String>,
    field_name: &str,
    max_len: usize,
) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else if trimmed.chars().count() > max_len {
                Err(AppError::BadRequest(format!(
                    "{field_name} must be at most {max_len} characters"
                )))
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
    }
}

fn validate_image_url(raw: Option<String>) -> Result<Option<String>, AppError> {
    let url = validate_optional_text(raw, "Image URL", 500)?;
    if let Some(ref u) = url {
        if !u.starts_with("http://") && !u.starts_with("https://") && !u.starts_with("/uploads/") {
            return Err(AppError::BadRequest(
                "Image URL must start with http://, https://, or /uploads/".to_string(),
            ));
        }
    }
    Ok(url)
}

fn escape_like_pattern(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn resolve_sort_clause(sort: Option<&str>) -> Result<&'static str, AppError> {
    match sort.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("newest") => Ok("created_at DESC, id DESC"),
        Some("oldest") => Ok("created_at ASC, id ASC"),
        Some("price_asc") => Ok("price ASC, id ASC"),
        Some("price_desc") => Ok("price DESC, id DESC"),
        Some("name_asc") => Ok("name ASC, id ASC"),
        Some("name_desc") => Ok("name DESC, id DESC"),
        Some(_) => Err(AppError::BadRequest(
            "Invalid sort option. Allowed: newest, oldest, price_asc, price_desc, name_asc, name_desc"
                .to_string(),
        )),
    }
}

fn push_product_filters(
    qb: &mut QueryBuilder<MySql>,
    query: &ProductListQuery,
    include_inactive_flag: bool,
) -> Result<(), AppError> {
    let mut has_where = false;
    let mut add_cond = |qb: &mut QueryBuilder<MySql>| {
        if has_where {
            qb.push(" AND ");
        } else {
            qb.push(" WHERE ");
            has_where = true;
        }
    };

    if include_inactive_flag {
        if let Some(is_active) = query.is_active {
            add_cond(qb);
            qb.push("is_active = ");
            qb.push_bind(is_active);
        }
    } else {
        add_cond(qb);
        qb.push("is_active = TRUE");
    }

    if let Some(category) = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        add_cond(qb);
        qb.push("category = ");
        qb.push_bind(category.to_string());
    }

    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like_pattern(search));
        add_cond(qb);
        qb.push("(name LIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR description LIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR sku LIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }

    if let Some(min_price) = query.min_price {
        let formatted = format_price_decimal(min_price, true)?;
        add_cond(qb);
        qb.push("price >= ");
        qb.push_bind(formatted);
    }

    if let Some(max_price) = query.max_price {
        let formatted = format_price_decimal(max_price, true)?;
        add_cond(qb);
        qb.push("price <= ");
        qb.push_bind(formatted);
    }

    if let (Some(min_p), Some(max_p)) = (query.min_price, query.max_price) {
        if min_p > max_p {
            return Err(AppError::BadRequest(
                "min_price cannot be greater than max_price".to_string(),
            ));
        }
    }

    if query.in_stock == Some(true) {
        add_cond(qb);
        qb.push("stock > 0");
    }

    Ok(())
}

// ==============================
// LIST PRODUCTS
// ==============================

pub async fn list_products(
    pool: &MySqlPool,
    query: ProductListQuery,
    is_admin_view: bool,
) -> Result<(Vec<Product>, PaginationMeta), AppError> {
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

    let sort_clause = resolve_sort_clause(query.sort.as_deref())?;
    let offset = (page - 1) as i64 * limit as i64;

    // Count total matching rows
    let mut count_qb: QueryBuilder<MySql> = QueryBuilder::new("SELECT COUNT(*) FROM products");
    push_product_filters(&mut count_qb, &query, is_admin_view)?;

    let (total,): (i64,) = count_qb
        .build_query_as()
        .fetch_one(pool)
        .await
        .map_err(AppError::internal_db)?;

    // Fetch paginated rows
    let mut data_qb: QueryBuilder<MySql> = QueryBuilder::new(PRODUCT_SELECT_ALL);
    push_product_filters(&mut data_qb, &query, is_admin_view)?;
    data_qb.push(" ORDER BY ");
    data_qb.push(sort_clause);
    data_qb.push(" LIMIT ");
    data_qb.push_bind(limit as i64);
    data_qb.push(" OFFSET ");
    data_qb.push_bind(offset);

    let rows: Vec<ProductRow> = data_qb
        .build_query_as()
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)?;

    let products = rows.into_iter().map(ProductRow::into_product).collect();

    let total_pages = if total == 0 {
        0
    } else {
        ((total as u64 + limit as u64 - 1) / limit as u64) as u32
    };

    Ok((
        products,
        PaginationMeta {
            page,
            limit,
            total,
            total_pages,
        },
    ))
}

// ==============================
// LIST CATEGORIES
// ==============================

pub async fn list_categories(pool: &MySqlPool) -> Result<Vec<String>, AppError> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT category
         FROM products
         WHERE is_active = TRUE
         ORDER BY category ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(rows.into_iter().map(|(c,)| c).collect())
}

// ==============================
// GET SINGLE PRODUCT
// ==============================

pub async fn get_product_by_id(
    pool: &MySqlPool,
    product_id: &str,
    include_inactive: bool,
) -> Result<Product, AppError> {
    let sql = if include_inactive {
        PRODUCT_SELECT_BY_ID_ADMIN
    } else {
        PRODUCT_SELECT_BY_ID_PUBLIC
    };

    let row = sqlx::query_as::<_, ProductRow>(sql)
        .bind(product_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?
        .ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    Ok(row.into_product())
}

fn parse_bool_field(field: &str, raw: &str) -> Result<bool, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        _ => Err(AppError::BadRequest(format!(
            "Invalid boolean value for '{field}'. Use true or false"
        ))),
    }
}

pub fn parse_create_product_form(
    fields: &HashMap<String, String>,
) -> Result<CreateProductRequest, AppError> {
    let name = fields
        .get("name")
        .cloned()
        .ok_or_else(|| AppError::BadRequest("Field 'name' is required".to_string()))?;

    let price_str = fields
        .get("price")
        .ok_or_else(|| AppError::BadRequest("Field 'price' is required".to_string()))?;
    let price = price_str
        .trim()
        .parse::<f64>()
        .map_err(|_| AppError::BadRequest("Field 'price' must be a valid number".to_string()))?;

    let stock_str = fields
        .get("stock")
        .ok_or_else(|| AppError::BadRequest("Field 'stock' is required".to_string()))?;
    let stock = stock_str
        .trim()
        .parse::<i32>()
        .map_err(|_| AppError::BadRequest("Field 'stock' must be a valid integer".to_string()))?;

    let category = fields
        .get("category")
        .cloned()
        .ok_or_else(|| AppError::BadRequest("Field 'category' is required".to_string()))?;

    let description = fields.get("description").cloned();
    let image_url = fields.get("image_url").cloned();
    let sku = fields.get("sku").cloned();

    let is_active = match fields.get("is_active") {
        Some(raw) if !raw.trim().is_empty() => Some(parse_bool_field("is_active", raw)?),
        _ => None,
    };

    let tax_enabled = match fields.get("tax_enabled") {
        Some(raw) if !raw.trim().is_empty() => Some(parse_bool_field("tax_enabled", raw)?),
        _ => None,
    };
    let tax_rate_id = fields.get("tax_rate_id").cloned();
    let tax_type = fields.get("tax_type").cloned();
    let tax_percentage = match fields.get("tax_percentage") {
        Some(raw) if !raw.trim().is_empty() => Some(raw.trim().parse::<f64>().map_err(|_| {
            AppError::BadRequest("Field 'tax_percentage' must be a valid number".to_string())
        })?),
        _ => None,
    };
    let price_includes_tax = match fields.get("price_includes_tax") {
        Some(raw) if !raw.trim().is_empty() => Some(parse_bool_field("price_includes_tax", raw)?),
        _ => None,
    };

    Ok(CreateProductRequest {
        name,
        description,
        price,
        stock,
        category,
        image_url,
        sku,
        is_active,
        tax_enabled,
        tax_rate_id,
        tax_type,
        tax_percentage,
        price_includes_tax,
    })
}

pub fn parse_update_product_form(
    fields: &HashMap<String, String>,
) -> Result<UpdateProductRequest, AppError> {
    let price = match fields.get("price") {
        Some(raw) if !raw.trim().is_empty() => Some(raw.trim().parse::<f64>().map_err(|_| {
            AppError::BadRequest("Field 'price' must be a valid number".to_string())
        })?),
        _ => None,
    };

    let stock = match fields.get("stock") {
        Some(raw) if !raw.trim().is_empty() => Some(raw.trim().parse::<i32>().map_err(|_| {
            AppError::BadRequest("Field 'stock' must be a valid integer".to_string())
        })?),
        _ => None,
    };

    let is_active = match fields.get("is_active") {
        Some(raw) if !raw.trim().is_empty() => Some(parse_bool_field("is_active", raw)?),
        _ => None,
    };

    let tax_enabled = match fields.get("tax_enabled") {
        Some(raw) if !raw.trim().is_empty() => Some(parse_bool_field("tax_enabled", raw)?),
        _ => None,
    };
    let tax_rate_id = match fields.get("tax_rate_id") {
        Some(raw) if raw.trim().is_empty() || raw.trim().eq_ignore_ascii_case("null") => Some(None),
        Some(raw) => Some(Some(raw.clone())),
        None => None,
    };
    let tax_type = match fields.get("tax_type") {
        Some(raw) if raw.trim().is_empty() || raw.trim().eq_ignore_ascii_case("null") => Some(None),
        Some(raw) => Some(Some(raw.clone())),
        None => None,
    };
    let tax_percentage = match fields.get("tax_percentage") {
        Some(raw) if raw.trim().is_empty() || raw.trim().eq_ignore_ascii_case("null") => Some(None),
        Some(raw) => Some(Some(raw.trim().parse::<f64>().map_err(|_| {
            AppError::BadRequest("Field 'tax_percentage' must be a valid number".to_string())
        })?)),
        None => None,
    };
    let price_includes_tax = match fields.get("price_includes_tax") {
        Some(raw) if raw.trim().is_empty() || raw.trim().eq_ignore_ascii_case("null") => Some(None),
        Some(raw) => Some(Some(parse_bool_field("price_includes_tax", raw)?)),
        None => None,
    };

    Ok(UpdateProductRequest {
        name: fields.get("name").cloned(),
        description: fields.get("description").cloned(),
        price,
        stock,
        category: fields.get("category").cloned(),
        image_url: fields.get("image_url").cloned(),
        sku: fields.get("sku").cloned(),
        is_active,
        tax_enabled,
        tax_rate_id,
        tax_type,
        tax_percentage,
        price_includes_tax,
    })
}

// ==============================
// CREATE PRODUCT (ADMIN)
// ==============================

pub async fn create_product(
    pool: &MySqlPool,
    admin_id: &str,
    request: CreateProductRequest,
) -> Result<Product, AppError> {
    create_product_with_image(pool, admin_id, request, None, "").await
}

/// Atomically stores an optional uploaded image in `product_images`, assigns its URL
/// automatically to `image_url`, and inserts the product in a single MySQL transaction.
pub async fn create_product_with_image(
    pool: &MySqlPool,
    admin_id: &str,
    request: CreateProductRequest,
    image_file: Option<ParsedUpload>,
    base_url: &str,
) -> Result<Product, AppError> {
    let name = validate_name(&request.name)?;
    let description = validate_optional_text(request.description, "Description", 5000)?;
    let price = format_price_decimal(request.price, false)?;
    let stock = validate_stock(request.stock)?;
    let category = validate_category(&request.category)?;
    let manual_image_url = if image_file.is_some() {
        None
    } else {
        validate_image_url(request.image_url)?
    };
    let sku = validate_optional_text(request.sku, "SKU", 64)?;
    let is_active = request.is_active.unwrap_or(true);
    let tax_enabled = request.tax_enabled.unwrap_or(true);
    let tax_rate_id = validate_optional_text(request.tax_rate_id, "Tax rate ID", 36)?;
    let tax_type = validate_optional_text(request.tax_type, "Tax type", 100)?;
    let tax_percentage = match request.tax_percentage {
        Some(p) => Some(crate::services::tax::validate_tax_rate(p)?),
        None => None,
    };
    let price_includes_tax = request.price_includes_tax;

    let product_id = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let image_url = match image_file {
        Some(file) => {
            let (_img_id, url) =
                insert_image_in_tx(&mut tx, admin_id, Some(&file.filename), &file.data, base_url)
                    .await?;
            Some(url)
        }
        None => manual_image_url,
    };

    sqlx::query(
        "INSERT INTO products
            (id, name, description, price, stock, category, image_url, sku, is_active,
             tax_enabled, tax_rate_id, tax_type, tax_percentage, price_includes_tax, created_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&product_id)
    .bind(&name)
    .bind(&description)
    .bind(&price)
    .bind(stock)
    .bind(&category)
    .bind(&image_url)
    .bind(&sku)
    .bind(is_active)
    .bind(tax_enabled)
    .bind(&tax_rate_id)
    .bind(&tax_type)
    .bind(&tax_percentage)
    .bind(price_includes_tax)
    .bind(admin_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict("A product with this SKU already exists".to_string())
        } else {
            AppError::internal_db(err)
        }
    })?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_product_by_id(pool, &product_id, true).await
}

// ==============================
// FULL UPDATE PRODUCT (ADMIN PUT)
// ==============================

pub async fn replace_product(
    pool: &MySqlPool,
    product_id: &str,
    request: CreateProductRequest,
) -> Result<Product, AppError> {
    let name = validate_name(&request.name)?;
    let description = validate_optional_text(request.description, "Description", 5000)?;
    let price = format_price_decimal(request.price, false)?;
    let stock = validate_stock(request.stock)?;
    let category = validate_category(&request.category)?;
    let image_url = validate_image_url(request.image_url)?;
    let sku = validate_optional_text(request.sku, "SKU", 64)?;
    let is_active = request.is_active.unwrap_or(true);

    let result = sqlx::query(
        "UPDATE products
         SET name = ?, description = ?, price = ?, stock = ?, category = ?, image_url = ?, sku = ?, is_active = ?
         WHERE id = ?",
    )
    .bind(&name)
    .bind(&description)
    .bind(&price)
    .bind(stock)
    .bind(&category)
    .bind(&image_url)
    .bind(&sku)
    .bind(is_active)
    .bind(product_id)
    .execute(pool)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict("A product with this SKU already exists".to_string())
        } else {
            AppError::internal_db(err)
        }
    })?;

    if result.rows_affected() == 0 {
        // Distinguish "not found" from "matched but values identical"
        let exists = sqlx::query("SELECT id FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_optional(pool)
            .await
            .map_err(AppError::internal_db)?;
        if exists.is_none() {
            return Err(AppError::NotFound("Product not found".to_string()));
        }
    }

    get_product_by_id(pool, product_id, true).await
}

// ==============================
// PARTIAL UPDATE PRODUCT (ADMIN PATCH)
// ==============================

pub async fn update_product_with_image(
    pool: &MySqlPool,
    admin_id: &str,
    product_id: &str,
    request: UpdateProductRequest,
    image_file: Option<ParsedUpload>,
    base_url: &str,
) -> Result<Product, AppError> {
    let existing = get_product_by_id(pool, product_id, true).await?;

    let name = match request.name {
        Some(n) => validate_name(&n)?,
        None => existing.name,
    };

    let description = match request.description {
        Some(d) => validate_optional_text(Some(d), "Description", 5000)?,
        None => existing.description,
    };

    let price = match request.price {
        Some(p) => format_price_decimal(p, false)?,
        None => format_price_decimal(existing.price, false)?,
    };

    let stock = match request.stock {
        Some(s) => validate_stock(s)?,
        None => existing.stock,
    };

    let category = match request.category {
        Some(c) => validate_category(&c)?,
        None => existing.category,
    };

    let manual_image_url = if image_file.is_some() {
        None
    } else {
        match request.image_url {
            Some(u) => validate_image_url(Some(u))?,
            None => existing.image_url,
        }
    };

    let sku = match request.sku {
        Some(s) => validate_optional_text(Some(s), "SKU", 64)?,
        None => existing.sku,
    };

    let is_active = request.is_active.unwrap_or(existing.is_active);
    let tax_enabled = request.tax_enabled.unwrap_or(existing.tax_enabled);
    let tax_rate_id = match request.tax_rate_id {
        Some(Some(v)) => validate_optional_text(Some(v), "Tax rate ID", 36)?,
        Some(None) => None,
        None => existing.tax_rate_id,
    };
    let tax_type = match request.tax_type {
        Some(Some(v)) => validate_optional_text(Some(v), "Tax type", 100)?,
        Some(None) => None,
        None => existing.tax_type,
    };
    let tax_percentage = match request.tax_percentage {
        Some(Some(p)) => Some(crate::services::tax::validate_tax_rate(p)?),
        Some(None) => None,
        None => existing.tax_percentage.map(|p| format!("{p:.2}")),
    };
    let price_includes_tax = match request.price_includes_tax {
        Some(v) => v,
        None => existing.price_includes_tax,
    };

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let image_url = match image_file {
        Some(file) => {
            let (_img_id, url) =
                insert_image_in_tx(&mut tx, admin_id, Some(&file.filename), &file.data, base_url)
                    .await?;
            Some(url)
        }
        None => manual_image_url,
    };

    sqlx::query(
        "UPDATE products
         SET name = ?, description = ?, price = ?, stock = ?, category = ?, image_url = ?, sku = ?, is_active = ?,
             tax_enabled = ?, tax_rate_id = ?, tax_type = ?, tax_percentage = ?, price_includes_tax = ?
         WHERE id = ?",
    )
    .bind(&name)
    .bind(&description)
    .bind(&price)
    .bind(stock)
    .bind(&category)
    .bind(&image_url)
    .bind(&sku)
    .bind(is_active)
    .bind(tax_enabled)
    .bind(&tax_rate_id)
    .bind(&tax_type)
    .bind(&tax_percentage)
    .bind(price_includes_tax)
    .bind(product_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict("A product with this SKU already exists".to_string())
        } else {
            AppError::internal_db(err)
        }
    })?;

    tx.commit().await.map_err(AppError::internal_db)?;

    get_product_by_id(pool, product_id, true).await
}

// ==============================
// DELETE PRODUCT (ADMIN)
// ==============================

fn extract_upload_id(image_url: &str) -> Option<&str> {
    let marker = "/uploads/";
    let idx = image_url.find(marker)?;
    let rest = &image_url[idx + marker.len()..];
    let id = rest.split(['?', '#']).next().unwrap_or("").trim();
    if id.is_empty() || id.contains('/') {
        return None;
    }
    Some(id)
}

pub async fn delete_product(pool: &MySqlPool, product_id: &str) -> Result<(), AppError> {
    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT image_url FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

    let Some((image_url,)) = row else {
        return Err(AppError::NotFound("Product not found".to_string()));
    };

    sqlx::query("DELETE FROM products WHERE id = ?")
        .bind(product_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

    if let Some(image_id) = image_url.as_deref().and_then(extract_upload_id) {
        sqlx::query("DELETE FROM product_images WHERE id = ?")
            .bind(image_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;
    }

    tx.commit().await.map_err(AppError::internal_db)?;

    Ok(())
}

// ==============================
// ADMIN DASHBOARD STATS
// ==============================

pub async fn get_dashboard_stats(pool: &MySqlPool) -> Result<(i64, i64, i64, i64), AppError> {
    let (total_users,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .map_err(AppError::internal_db)?;

    let (total_products, active_products, low_stock_products): (i64, i64, i64) = sqlx::query_as(
        "SELECT
            COUNT(*),
            CAST(COALESCE(SUM(CASE WHEN is_active = TRUE THEN 1 ELSE 0 END), 0) AS SIGNED),
            CAST(COALESCE(SUM(CASE WHEN is_active = TRUE AND stock <= 5 THEN 1 ELSE 0 END), 0) AS SIGNED)
         FROM products",
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok((
        total_users,
        total_products,
        active_products,
        low_stock_products,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_formatting_and_validation() {
        assert_eq!(format_price_decimal(19.99, false).unwrap(), "19.99");
        assert_eq!(format_price_decimal(10.5, false).unwrap(), "10.50");
        assert_eq!(format_price_decimal(100.0, false).unwrap(), "100.00");
        assert_eq!(format_price_decimal(0.0, true).unwrap(), "0.00");
        assert!(format_price_decimal(0.0, false).is_err());
        assert!(format_price_decimal(-5.0, false).is_err());
        assert!(format_price_decimal(-0.01, true).is_err());
        assert!(format_price_decimal(f64::NAN, false).is_err());
        assert!(format_price_decimal(f64::INFINITY, false).is_err());
        assert!(format_price_decimal(19.999, false).is_err());
        assert_eq!(
            format_price_decimal(9_999_999_999.99, false).unwrap(),
            "9999999999.99"
        );
        assert_eq!(
            format_price_decimal(123_456_789.99, false).unwrap(),
            "123456789.99"
        );
        assert!(format_price_decimal(10_000_000_000.0, false).is_err());
    }

    #[test]
    fn product_field_validators() {
        assert!(validate_name("  Laptop Pro  ").unwrap() == "Laptop Pro");
        assert!(validate_name("   ").is_err());
        assert!(validate_category("Electronics").is_ok());
        assert!(validate_category("").is_err());
        assert!(validate_stock(0).is_ok());
        assert!(validate_stock(-1).is_err());
        assert!(validate_image_url(Some("https://cdn.example.com/a.png".to_string())).is_ok());
        assert!(validate_image_url(Some("/uploads/1234-5678".to_string())).is_ok());
        assert!(validate_image_url(Some("javascript:alert(1)".to_string())).is_err());
        assert_eq!(validate_image_url(Some("   ".to_string())).unwrap(), None);
        assert_eq!(escape_like_pattern("100%_off\\now"), "100\\%\\_off\\\\now");
    }

    #[test]
    fn sort_clause_allowlist() {
        assert_eq!(resolve_sort_clause(None).unwrap(), "created_at DESC, id DESC");
        assert_eq!(
            resolve_sort_clause(Some("price_asc")).unwrap(),
            "price ASC, id ASC"
        );
        assert!(resolve_sort_clause(Some("DROP TABLE products")).is_err());
    }

    #[test]
    fn parses_product_multipart_fields() {
        let mut fields = HashMap::new();
        fields.insert("name".to_string(), "Smart Watch".to_string());
        fields.insert("price".to_string(), "49.99".to_string());
        fields.insert("stock".to_string(), "15".to_string());
        fields.insert("category".to_string(), "Wearables".to_string());
        fields.insert("is_active".to_string(), "false".to_string());

        let created = parse_create_product_form(&fields).unwrap();
        assert_eq!(created.name, "Smart Watch");
        assert_eq!(created.price, 49.99);
        assert_eq!(created.stock, 15);
        assert_eq!(created.category, "Wearables");
        assert_eq!(created.is_active, Some(false));

        let mut bad = fields.clone();
        bad.insert("price".to_string(), "abc".to_string());
        assert!(parse_create_product_form(&bad).is_err());

        let mut patch_fields = HashMap::new();
        patch_fields.insert("stock".to_string(), "8".to_string());
        let patched = parse_update_product_form(&patch_fields).unwrap();
        assert_eq!(patched.stock, Some(8));
        assert!(patched.name.is_none());
    }

    #[test]
    fn extracts_upload_id_from_image_url() {
        assert_eq!(
            extract_upload_id("http://localhost:3000/uploads/abc-123"),
            Some("abc-123")
        );
        assert_eq!(extract_upload_id("/uploads/def-456?v=1"), Some("def-456"));
        assert_eq!(extract_upload_id("https://cdn.example.com/img.png"), None);
        assert_eq!(extract_upload_id("/uploads/"), None);
        assert_eq!(extract_upload_id("/uploads/a/b"), None);
    }
}
