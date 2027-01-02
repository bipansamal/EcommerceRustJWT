use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub name: String,
    pub description: Option<String>,
    pub price: f64,
    pub stock: i32,
    pub category: String,
    pub image_url: Option<String>,
    pub sku: Option<String>,
    pub is_active: Option<bool>,
    pub tax_enabled: Option<bool>,
    pub tax_rate_id: Option<String>,
    pub tax_type: Option<String>,
    pub tax_percentage: Option<f64>,
    pub price_includes_tax: Option<bool>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub price: Option<f64>,
    pub stock: Option<i32>,
    pub category: Option<String>,
    pub image_url: Option<String>,
    pub sku: Option<String>,
    pub is_active: Option<bool>,
    pub tax_enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub tax_rate_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub tax_type: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub tax_percentage: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub price_includes_tax: Option<Option<bool>>,
}

#[derive(Debug, Deserialize)]
pub struct ProductListQuery {
    pub page: Option<u32>,
    pub limit: Option<u32>,
    pub category: Option<String>,
    pub search: Option<String>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
    pub in_stock: Option<bool>,
    pub is_active: Option<bool>,
    pub sort: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PaginationMeta {
    pub page: u32,
    pub limit: u32,
    pub total: i64,
    pub total_pages: u32,
}
