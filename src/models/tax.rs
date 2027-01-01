use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct TaxRateRow {
    pub id: String,
    pub name: String,
    pub rate_str: String,
    pub is_default: bool,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaxRate {
    pub id: String,
    pub name: String,
    pub rate: f64,
    pub is_default: bool,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TaxRateRow {
    pub fn into_tax_rate(self) -> TaxRate {
        TaxRate {
            id: self.id,
            name: self.name,
            rate: self.rate_str.parse::<f64>().unwrap_or(0.0),
            is_default: self.is_default,
            is_active: self.is_active,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, FromRow)]
pub struct TaxSettingsRow {
    pub id: i16,
    pub tax_enabled: bool,
    pub default_tax_rate_id: Option<String>,
    pub default_tax_rate_str: String,
    pub price_includes_tax: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaxSettings {
    pub tax_enabled: bool,
    pub default_tax_rate_id: Option<String>,
    pub default_tax_rate: f64,
    pub price_includes_tax: bool,
    pub updated_at: DateTime<Utc>,
}

impl TaxSettingsRow {
    pub fn into_tax_settings(self) -> TaxSettings {
        TaxSettings {
            tax_enabled: self.tax_enabled,
            default_tax_rate_id: self.default_tax_rate_id,
            default_tax_rate: self.default_tax_rate_str.parse::<f64>().unwrap_or(13.0),
            price_includes_tax: self.price_includes_tax,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LineTaxResult {
    pub subtotal_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
}
