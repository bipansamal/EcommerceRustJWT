use std::collections::HashMap;

use axum::{
    extract::{Form, State},
    response::Html,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppJson},
    middleware::auth::AuthUser,
    services::{esewa, order},
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct InitiateEsewaRequest {
    pub order_id: String,
    pub success_url: Option<String>,
    pub failure_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VerifyEsewaRequest {
    pub data: String,
}

fn esewa_mock_enabled(env_value: Option<&str>, debug_build: bool) -> bool {
    env_value
        .map(|value| value.eq_ignore_ascii_case("true") || value == "1")
        .unwrap_or(debug_build)
}

pub async fn initiate(
    auth_user: AuthUser,
    State(state): State<AppState>,
    AppJson(payload): AppJson<InitiateEsewaRequest>,
) -> Result<Json<Value>, AppError> {
    let detail = order::get_order_detail(&state.pool, &payload.order_id, Some(&auth_user.id)).await?;

    if detail.order.payment_method != "ESEWA" {
        return Err(AppError::BadRequest(
            "Order payment method is not set to ESEWA".to_string(),
        ));
    }

    let total_amount = format!("{:.2}", detail.order.total_amount);
    let tax_amount = format!("{:.2}", detail.order.tax_amount);
    let amount = format!("{:.2}", (detail.order.total_amount - detail.order.tax_amount).max(0.0));
    let transaction_uuid = detail.order.id.clone();
    let product_code = state.config.esewa_product_code.clone();

    let signature = esewa::sign_payment_request(
        &total_amount,
        &transaction_uuid,
        &product_code,
        &state.config.esewa_secret_key,
    );

    let success_url = payload
        .success_url
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}/payment/esewa/success", state.config.frontend_url));
    let failure_url = payload
        .failure_url
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{}/payment/esewa/failure", state.config.frontend_url));

    let form_fields = esewa::EsewaFormFields {
        amount,
        tax_amount,
        total_amount,
        transaction_uuid,
        product_code,
        product_service_charge: "0".to_string(),
        product_delivery_charge: "0".to_string(),
        success_url,
        failure_url,
        signed_field_names: "total_amount,transaction_uuid,product_code".to_string(),
        signature,
    };

    let use_mock = esewa_mock_enabled(
        std::env::var("ESEWA_MOCK").ok().as_deref(),
        cfg!(debug_assertions),
    );
    let payment_url = if use_mock {
        "/api/payments/esewa/mock".to_string()
    } else {
        state.config.esewa_payment_url.clone()
    };

    Ok(Json(json!({
        "success": true,
        "payment_url": payment_url,
        "status_url": state.config.esewa_status_url,
        "form_fields": form_fields,
    })))
}

pub async fn verify(
    auth_user: AuthUser,
    State(state): State<AppState>,
    AppJson(payload): AppJson<VerifyEsewaRequest>,
) -> Result<Json<Value>, AppError> {
    let verified = esewa::verify_callback(&payload.data, &state.config.esewa_secret_key)?;

    // Ensure the transaction belongs to the authenticated customer
    let detail =
        order::get_order_detail(&state.pool, &verified.transaction_uuid, Some(&auth_user.id))
            .await?;

    if verified.status != "COMPLETE" {
        return Err(AppError::BadRequest(format!(
            "eSewa payment is not complete (status: {})",
            verified.status
        )));
    }

    let mut order_status = detail.order.status.clone();
    if detail.order.status == "pending" {
        let mut tx = state.pool.begin().await.map_err(AppError::internal_db)?;
        sqlx::query("UPDATE orders SET status = 'confirmed' WHERE id = ? AND status = 'pending'")
            .bind(&detail.order.id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal_db)?;

        let history_id = uuid::Uuid::new_v4().to_string();
        let note = format!(
            "eSewa payment verified (transaction_code: {})",
            verified.transaction_code
        );
        sqlx::query(
            "INSERT INTO order_status_history (id, order_id, old_status, new_status, changed_by, note) VALUES (?, ?, 'pending', 'confirmed', ?, ?)",
        )
        .bind(&history_id)
        .bind(&detail.order.id)
        .bind(&auth_user.id)
        .bind(&note)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal_db)?;

        tx.commit().await.map_err(AppError::internal_db)?;
        order_status = "confirmed".to_string();
    }

    Ok(Json(json!({
        "success": true,
        "message": "eSewa payment verified successfully",
        "order_id": detail.order.id,
        "order_status": order_status,
        "transaction_code": verified.transaction_code,
        "status": verified.status,
        "total_amount": verified.total_amount,
    })))
}

pub async fn mock_page(
    State(state): State<AppState>,
    Form(fields): Form<HashMap<String, String>>,
) -> Html<String> {
    let total_amount = fields.get("total_amount").map(String::as_str).unwrap_or("0.00");
    let transaction_uuid = fields.get("transaction_uuid").map(String::as_str).unwrap_or("");
    let product_code = fields.get("product_code").map(String::as_str).unwrap_or("EPAYTEST");
    let success_url = fields
        .get("success_url")
        .map(String::as_str)
        .unwrap_or("http://localhost:5173/?esewa_status=success");
    let failure_url = fields
        .get("failure_url")
        .map(String::as_str)
        .unwrap_or("http://localhost:5173/?esewa_status=failure");

    let tx_code = format!("MOCK{}", &uuid::Uuid::new_v4().simple().to_string()[..8].to_uppercase());
    let data = esewa::create_mock_callback_data(
        &tx_code,
        total_amount,
        transaction_uuid,
        product_code,
        &state.config.esewa_secret_key,
    );
    let sep = if success_url.contains('?') { '&' } else { '?' };
    let redirect_ok = format!("{success_url}{sep}data={data}");

    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>eSewa Mock Sandbox</title></head>
<body style="font-family:system-ui,sans-serif;background:#f4f7f4;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0">
  <div style="background:#fff;padding:28px;border-radius:12px;box-shadow:0 4px 20px rgba(0,0,0,.08);max-width:420px;width:100%">
    <h2 style="color:#60bb46;margin:0 0 8px">eSewa Mock Sandbox</h2>
    <p style="color:#555;margin:0 0 18px;font-size:14px">Local test mode (external rc-epay.esewa.com.np is unavailable).</p>
    <div style="background:#f9fafb;padding:12px;border-radius:8px;font-size:14px;margin-bottom:20px">
      <div><strong>Order ID:</strong> {transaction_uuid}</div>
      <div><strong>Amount:</strong> NPR {total_amount}</div>
      <div><strong>Product Code:</strong> {product_code}</div>
    </div>
    <div style="display:flex;gap:10px">
      <a href="{redirect_ok}" style="flex:1;text-align:center;background:#60bb46;color:#fff;text-decoration:none;padding:12px;border-radius:8px;font-weight:600">Complete Payment</a>
      <a href="{failure_url}" style="flex:1;text-align:center;background:#e5e7eb;color:#111;text-decoration:none;padding:12px;border-radius:8px;font-weight:600">Cancel</a>
    </div>
  </div>
</body>
</html>"#
    ))
}

#[cfg(test)]
mod tests {
    use super::esewa_mock_enabled;

    #[test]
    fn defaults_to_mock_only_in_debug_builds() {
        assert!(esewa_mock_enabled(None, true));
        assert!(!esewa_mock_enabled(None, false));
    }

    #[test]
    fn explicit_environment_value_overrides_build_default() {
        assert!(!esewa_mock_enabled(Some("false"), true));
        assert!(esewa_mock_enabled(Some("true"), false));
        assert!(esewa_mock_enabled(Some("1"), false));
        assert!(!esewa_mock_enabled(Some("0"), true));
    }
}
