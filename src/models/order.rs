use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct OrderRow {
    pub id: String,
    pub user_id: String,
    pub status: String,
    pub subtotal_amount_str: String,
    pub tax_amount_str: String,
    pub discount_amount_str: String,
    pub delivery_fee_str: String,
    pub promo_code: Option<String>,
    pub total_amount_str: String,
    pub payment_method: String,
    pub shipping_address: String,
    pub shipping_address_snapshot_str: Option<String>,
    pub invoice_contact_snapshot_str: Option<String>,
    pub customer_name: Option<String>,
    pub customer_email: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Order {
    pub id: String,
    pub user_id: String,
    pub status: String,
    pub subtotal_amount: f64,
    pub tax_amount: f64,
    pub discount_amount: f64,
    pub delivery_fee: f64,
    pub promo_code: Option<String>,
    pub total_amount: f64,
    pub payment_method: String,
    pub shipping_address: String,
    pub shipping_address_snapshot: Option<serde_json::Value>,
    pub invoice_contact_snapshot: Option<serde_json::Value>,
    pub customer_name: Option<String>,
    pub customer_email: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl OrderRow {
    pub fn into_order(self) -> Order {
        Order {
            id: self.id,
            user_id: self.user_id,
            status: self.status,
            subtotal_amount: self.subtotal_amount_str.parse::<f64>().unwrap_or(0.0),
            tax_amount: self.tax_amount_str.parse::<f64>().unwrap_or(0.0),
            discount_amount: self.discount_amount_str.parse::<f64>().unwrap_or(0.0),
            delivery_fee: self.delivery_fee_str.parse::<f64>().unwrap_or(0.0),
            promo_code: self.promo_code,
            total_amount: self.total_amount_str.parse::<f64>().unwrap_or(0.0),
            payment_method: self.payment_method,
            shipping_address: self.shipping_address,
            shipping_address_snapshot: self
                .shipping_address_snapshot_str
                .and_then(|s| serde_json::from_str(&s).ok()),
            invoice_contact_snapshot: self
                .invoice_contact_snapshot_str
                .and_then(|s| serde_json::from_str(&s).ok()),
            customer_name: self.customer_name,
            customer_email: self.customer_email,
            notes: self.notes,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, FromRow)]
pub struct OrderItemRow {
    pub id: String,
    pub order_id: String,
    pub product_id: Option<String>,
    pub product_name: String,
    pub unit_price_str: String,
    pub quantity: i32,
    pub tax_enabled: bool,
    pub tax_name: Option<String>,
    pub tax_rate_str: String,
    pub price_includes_tax: bool,
    pub subtotal_str: String,
    pub tax_amount_str: String,
    pub line_total_str: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderItem {
    pub id: String,
    pub order_id: String,
    pub product_id: Option<String>,
    pub product_name: String,
    pub unit_price: f64,
    pub quantity: i32,
    pub tax_enabled: bool,
    pub tax_name: Option<String>,
    pub tax_rate: f64,
    pub price_includes_tax: bool,
    pub subtotal: f64,
    pub tax_amount: f64,
    pub line_total: f64,
    pub created_at: DateTime<Utc>,
}

impl OrderItemRow {
    pub fn into_order_item(self) -> OrderItem {
        OrderItem {
            id: self.id,
            order_id: self.order_id,
            product_id: self.product_id,
            product_name: self.product_name,
            unit_price: self.unit_price_str.parse::<f64>().unwrap_or(0.0),
            quantity: self.quantity,
            tax_enabled: self.tax_enabled,
            tax_name: self.tax_name,
            tax_rate: self.tax_rate_str.parse::<f64>().unwrap_or(0.0),
            price_includes_tax: self.price_includes_tax,
            subtotal: self.subtotal_str.parse::<f64>().unwrap_or(0.0),
            tax_amount: self.tax_amount_str.parse::<f64>().unwrap_or(0.0),
            line_total: self.line_total_str.parse::<f64>().unwrap_or(0.0),
            created_at: self.created_at,
        }
    }
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct OrderStatusHistory {
    pub id: String,
    pub order_id: String,
    pub old_status: Option<String>,
    pub new_status: String,
    pub changed_by: Option<String>,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderDetail {
    #[serde(flatten)]
    pub order: Order,
    pub items: Vec<OrderItem>,
    pub history: Vec<OrderStatusHistory>,
}
