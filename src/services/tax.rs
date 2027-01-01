use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{is_unique_violation, AppError},
    models::tax::{LineTaxResult, TaxRate, TaxRateRow, TaxSettings, TaxSettingsRow},
    schemas::tax::{
        ApplyGlobalTaxRequest, CreateTaxRateRequest, UpdateTaxRateRequest, UpdateTaxSettingsRequest,
    },
};

const TAX_RATE_LIST_SQL: &str =
    "SELECT id, name, CAST(rate AS TEXT) AS rate_str, is_default, is_active, created_at, updated_at FROM tax_rates ORDER BY is_default DESC, name ASC";
const TAX_RATE_BY_ID_SQL: &str =
    "SELECT id, name, CAST(rate AS TEXT) AS rate_str, is_default, is_active, created_at, updated_at FROM tax_rates WHERE id = $1";
const TAX_SETTINGS_SELECT: &str =
    "SELECT id, tax_enabled, default_tax_rate_id, CAST(default_tax_rate AS TEXT) AS default_tax_rate_str, price_includes_tax, updated_at FROM tax_settings WHERE id = 1";

pub fn validate_tax_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 100 {
        return Err(AppError::BadRequest(
            "Tax name must be between 1 and 100 characters".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_tax_rate(rate: f64) -> Result<String, AppError> {
    if !rate.is_finite() || rate < 0.0 || rate > 100.0 {
        return Err(AppError::BadRequest(
            "Tax percentage must be between 0 and 100".to_string(),
        ));
    }
    Ok(format!("{rate:.2}"))
}

/// Calculates subtotal, tax, and total in integer cents.
/// Never double-charges VAT when `price_includes_tax` is true.
pub fn calculate_line_tax(
    unit_price_cents: i64,
    quantity: i32,
    tax_enabled: bool,
    rate_pct: f64,
    price_includes_tax: bool,
) -> LineTaxResult {
    let gross_cents = unit_price_cents.saturating_mul(quantity as i64);
    if !tax_enabled || !rate_pct.is_finite() || rate_pct <= 0.0 {
        return LineTaxResult {
            subtotal_cents: gross_cents,
            tax_cents: 0,
            total_cents: gross_cents,
        };
    }

    if price_includes_tax {
        let subtotal_cents = ((gross_cents as f64) * 100.0 / (100.0 + rate_pct)).round() as i64;
        let tax_cents = gross_cents - subtotal_cents;
        LineTaxResult {
            subtotal_cents,
            tax_cents,
            total_cents: gross_cents,
        }
    } else {
        let tax_cents = ((gross_cents as f64) * rate_pct / 100.0).round() as i64;
        LineTaxResult {
            subtotal_cents: gross_cents,
            tax_cents,
            total_cents: gross_cents + tax_cents,
        }
    }
}

pub async fn get_tax_settings(pool: &PgPool) -> Result<TaxSettings, AppError> {
    let row: TaxSettingsRow = sqlx::query_as(TAX_SETTINGS_SELECT)
        .fetch_one(pool)
        .await
        .map_err(AppError::internal_db)?;
    Ok(row.into_tax_settings())
}

pub async fn update_tax_settings(
    pool: &PgPool,
    request: UpdateTaxSettingsRequest,
) -> Result<TaxSettings, AppError> {
    let current = get_tax_settings(pool).await?;

    let tax_enabled = request.tax_enabled.unwrap_or(current.tax_enabled);
    let price_includes_tax = request
        .price_includes_tax
        .unwrap_or(current.price_includes_tax);

    let (default_tax_rate_id, default_tax_rate) = if let Some(ref rid) = request.default_tax_rate_id
    {
        let trimmed = rid.trim();
        if trimmed.is_empty() {
            (None, request.default_tax_rate.unwrap_or(current.default_tax_rate))
        } else {
            let rate = get_tax_rate_by_id(pool, trimmed).await?;
            (Some(rate.id), request.default_tax_rate.unwrap_or(rate.rate))
        }
    } else {
        (
            current.default_tax_rate_id,
            request.default_tax_rate.unwrap_or(current.default_tax_rate),
        )
    };

    let rate_str = validate_tax_rate(default_tax_rate)?;

    sqlx::query(
        "UPDATE tax_settings
         SET tax_enabled = $1, default_tax_rate_id = $2, default_tax_rate = $3::NUMERIC, price_includes_tax = $4
         WHERE id = 1",
    )
    .bind(tax_enabled)
    .bind(&default_tax_rate_id)
    .bind(&rate_str)
    .bind(price_includes_tax)
    .execute(pool)
    .await
    .map_err(AppError::internal_db)?;

    get_tax_settings(pool).await
}

pub async fn list_tax_rates(pool: &PgPool) -> Result<Vec<TaxRate>, AppError> {
    let rows: Vec<TaxRateRow> = sqlx::query_as(TAX_RATE_LIST_SQL)
        .fetch_all(pool)
        .await
        .map_err(AppError::internal_db)?;
    Ok(rows.into_iter().map(TaxRateRow::into_tax_rate).collect())
}

pub async fn get_tax_rate_by_id(pool: &PgPool, id: &str) -> Result<TaxRate, AppError> {
    let row: TaxRateRow = sqlx::query_as(TAX_RATE_BY_ID_SQL)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::internal_db)?
        .ok_or_else(|| AppError::NotFound("Tax rate not found".to_string()))?;
    Ok(row.into_tax_rate())
}

pub async fn create_tax_rate(
    pool: &PgPool,
    request: CreateTaxRateRequest,
) -> Result<TaxRate, AppError> {
    let name = validate_tax_name(&request.name)?;
    let rate_str = validate_tax_rate(request.rate)?;
    let is_default = request.is_default.unwrap_or(false);
    let is_active = request.is_active.unwrap_or(true);
    let id = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    if is_default {
        sqlx::query("UPDATE tax_rates SET is_default = FALSE")
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;
    }

    sqlx::query(
        "INSERT INTO tax_rates (id, name, rate, is_default, is_active)
         VALUES ($1, $2, $3::NUMERIC, $4, $5)",
    )
    .bind(&id)
    .bind(&name)
    .bind(&rate_str)
    .bind(is_default)
    .bind(is_active)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict("A tax rate with this name already exists".to_string())
        } else {
            AppError::internal_db(err)
        }
    })?;

    if is_default {
        sqlx::query(
            "UPDATE tax_settings SET default_tax_rate_id = $1, default_tax_rate = $2::NUMERIC WHERE id = 1",
        )
        .bind(&id)
        .bind(&rate_str)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;
    }

    tx.commit().await.map_err(AppError::internal_db)?;

    get_tax_rate_by_id(pool, &id).await
}

pub async fn update_tax_rate(
    pool: &PgPool,
    id: &str,
    request: UpdateTaxRateRequest,
) -> Result<TaxRate, AppError> {
    let existing = get_tax_rate_by_id(pool, id).await?;

    let name = match request.name {
        Some(n) => validate_tax_name(&n)?,
        None => existing.name,
    };
    let rate_str = match request.rate {
        Some(r) => validate_tax_rate(r)?,
        None => format!("{:.2}", existing.rate),
    };
    let is_default = request.is_default.unwrap_or(existing.is_default);
    let is_active = request.is_active.unwrap_or(existing.is_active);

    let mut tx = pool.begin().await.map_err(AppError::internal_db)?;

    if is_default {
        sqlx::query("UPDATE tax_rates SET is_default = FALSE")
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;
    }

    sqlx::query(
        "UPDATE tax_rates
         SET name = $1, rate = $2::NUMERIC, is_default = $3, is_active = $4
         WHERE id = $5",
    )
    .bind(&name)
    .bind(&rate_str)
    .bind(is_default)
    .bind(is_active)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict("A tax rate with this name already exists".to_string())
        } else {
            AppError::internal_db(err)
        }
    })?;

    if is_default {
        sqlx::query(
            "UPDATE tax_settings SET default_tax_rate_id = $1, default_tax_rate = $2::NUMERIC WHERE id = 1",
        )
        .bind(id)
        .bind(&rate_str)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;
    }

    tx.commit().await.map_err(AppError::internal_db)?;

    get_tax_rate_by_id(pool, id).await
}

pub async fn delete_tax_rate(pool: &PgPool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM tax_rates WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::internal_db)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Tax rate not found".to_string()));
    }

    Ok(())
}

/// Applies tax settings globally to all products in the catalog.
pub async fn apply_global_tax(
    pool: &PgPool,
    request: ApplyGlobalTaxRequest,
) -> Result<u64, AppError> {
    let (tax_rate_id, tax_type, tax_percentage_str) = if let Some(ref rid) = request.tax_rate_id {
        let trimmed = rid.trim();
        if trimmed.is_empty() {
            let pct = match request.tax_percentage {
                Some(p) => Some(validate_tax_rate(p)?),
                None => None,
            };
            (None, request.tax_type.clone(), pct)
        } else {
            let rate = get_tax_rate_by_id(pool, trimmed).await?;
            let pct_str = format!("{:.2}", rate.rate);
            (Some(rate.id), Some(rate.name), Some(pct_str))
        }
    } else {
        let pct = match request.tax_percentage {
            Some(p) => Some(validate_tax_rate(p)?),
            None => None,
        };
        (None, request.tax_type.clone(), pct)
    };

    let result = sqlx::query(
        "UPDATE products
         SET tax_enabled = $1,
             tax_rate_id = $2,
             tax_type = $3,
             tax_percentage = $4::NUMERIC,
             price_includes_tax = $5",
    )
    .bind(request.tax_enabled)
    .bind(&tax_rate_id)
    .bind(&tax_type)
    .bind(&tax_percentage_str)
    .bind(request.price_includes_tax)
    .execute(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_exclusive_vat_accurately() {
        // NPR 1,000 + 13% VAT = NPR 1,130
        let res = calculate_line_tax(100_000, 1, true, 13.0, false);
        assert_eq!(res.subtotal_cents, 100_000);
        assert_eq!(res.tax_cents, 13_000);
        assert_eq!(res.total_cents, 113_000);
    }

    #[test]
    fn calculates_inclusive_vat_without_double_charging() {
        // NPR 1,130 including 13% VAT => subtotal 1,000, VAT 130, total 1,130
        let res = calculate_line_tax(113_000, 1, true, 13.0, true);
        assert_eq!(res.subtotal_cents, 100_000);
        assert_eq!(res.tax_cents, 13_000);
        assert_eq!(res.total_cents, 113_000);
    }

    #[test]
    fn handles_tax_exempt_items() {
        let res = calculate_line_tax(50_000, 2, false, 13.0, false);
        assert_eq!(res.subtotal_cents, 100_000);
        assert_eq!(res.tax_cents, 0);
        assert_eq!(res.total_cents, 100_000);

        let res_zero = calculate_line_tax(50_000, 2, true, 0.0, false);
        assert_eq!(res_zero.subtotal_cents, 100_000);
        assert_eq!(res_zero.tax_cents, 0);
        assert_eq!(res_zero.total_cents, 100_000);
    }

    #[test]
    fn validates_tax_rate_range() {
        assert_eq!(validate_tax_rate(13.0).unwrap(), "13.00");
        assert_eq!(validate_tax_rate(0.0).unwrap(), "0.00");
        assert_eq!(validate_tax_rate(100.0).unwrap(), "100.00");
        assert!(validate_tax_rate(-1.0).is_err());
        assert!(validate_tax_rate(100.5).is_err());
        assert!(validate_tax_rate(f64::NAN).is_err());
    }
}
