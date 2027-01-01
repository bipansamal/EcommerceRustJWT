use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::AppError;

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard RFC 2104 HMAC-SHA256 using the existing `sha2` crate.
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = [0x36u8; BLOCK_SIZE];
    let mut outer = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        inner[i] ^= key_block[i];
        outer[i] ^= key_block[i];
    }

    let mut inner_hasher = Sha256::new();
    inner_hasher.update(inner);
    inner_hasher.update(message);
    let inner_hash = inner_hasher.finalize();

    let mut outer_hasher = Sha256::new();
    outer_hasher.update(outer);
    outer_hasher.update(inner_hash);
    let outer_hash = outer_hasher.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&outer_hash);
    out
}

fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_CHARS[((n >> 18) & 63) as usize] as char);
        out.push(B64_CHARS[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_CHARS[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_CHARS[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn base64_decode(input: &str) -> Result<Vec<u8>, AppError> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.len() % 4 != 0 {
        return Err(AppError::BadRequest(
            "Invalid base64 eSewa callback payload".to_string(),
        ));
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks(4) {
        let a = base64_decode_val(chunk[0])
            .ok_or_else(|| AppError::BadRequest("Invalid base64 character".to_string()))?;
        let b = base64_decode_val(chunk[1])
            .ok_or_else(|| AppError::BadRequest("Invalid base64 character".to_string()))?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = base64_decode_val(chunk[2])
                .ok_or_else(|| AppError::BadRequest("Invalid base64 character".to_string()))?;
            out.push(((b & 0x0f) << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = base64_decode_val(chunk[3])
                    .ok_or_else(|| AppError::BadRequest("Invalid base64 character".to_string()))?;
                out.push(((c & 0x03) << 6) | d);
            }
        }
    }
    Ok(out)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn sign_message(message: &str, secret_key: &str) -> String {
    let mac = hmac_sha256(secret_key.as_bytes(), message.as_bytes());
    base64_encode(&mac)
}

pub fn sign_payment_request(
    total_amount: &str,
    transaction_uuid: &str,
    product_code: &str,
    secret_key: &str,
) -> String {
    let message = format!(
        "total_amount={total_amount},transaction_uuid={transaction_uuid},product_code={product_code}"
    );
    sign_message(&message, secret_key)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EsewaFormFields {
    pub amount: String,
    pub tax_amount: String,
    pub total_amount: String,
    pub transaction_uuid: String,
    pub product_code: String,
    pub product_service_charge: String,
    pub product_delivery_charge: String,
    pub success_url: String,
    pub failure_url: String,
    pub signed_field_names: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EsewaCallbackPayload {
    pub transaction_code: String,
    pub status: String,
    pub total_amount: String,
    pub transaction_uuid: String,
    pub product_code: String,
    pub signed_field_names: String,
    pub signature: String,
}

/// Decodes and cryptographically verifies the base64 `data` payload returned by eSewa v2.
pub fn verify_callback(encoded_data: &str, secret_key: &str) -> Result<EsewaCallbackPayload, AppError> {
    let decoded_bytes = base64_decode(encoded_data.trim())?;
    let raw_json: Value = serde_json::from_slice(&decoded_bytes)
        .map_err(|_| AppError::BadRequest("Invalid JSON in eSewa callback payload".to_string()))?;

    let signed_field_names = raw_json
        .get("signed_field_names")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::BadRequest("Missing signed_field_names".to_string()))?;

    let provided_signature = raw_json
        .get("signature")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::BadRequest("Missing signature".to_string()))?;

    let mut message_parts = Vec::new();
    for field in signed_field_names.split(',').map(str::trim) {
        let value = match raw_json.get(field) {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string().trim_matches('"').to_string(),
            None => {
                return Err(AppError::BadRequest(format!(
                    "Missing signed field '{field}' in eSewa callback"
                )));
            }
        };
        message_parts.push(format!("{field}={value}"));
    }
    let message = message_parts.join(",");
    let expected_signature = sign_message(&message, secret_key);

    if !constant_time_eq(expected_signature.as_bytes(), provided_signature.as_bytes()) {
        return Err(AppError::BadRequest(
            "Invalid eSewa payment signature".to_string(),
        ));
    }

    let payload: EsewaCallbackPayload = serde_json::from_value(raw_json)
        .map_err(|e| AppError::BadRequest(format!("Invalid eSewa callback fields: {e}")))?;

    Ok(payload)
}

/// Builds a validly signed base64 callback payload for local mock testing.
pub fn create_mock_callback_data(
    transaction_code: &str,
    total_amount: &str,
    transaction_uuid: &str,
    product_code: &str,
    secret_key: &str,
) -> String {
    let signed_field_names =
        "transaction_code,status,total_amount,transaction_uuid,product_code,signed_field_names";
    let status = "COMPLETE";
    let message = format!(
        "transaction_code={transaction_code},status={status},total_amount={total_amount},transaction_uuid={transaction_uuid},product_code={product_code},signed_field_names={signed_field_names}"
    );
    let signature = base64_encode(&hmac_sha256(secret_key.as_bytes(), message.as_bytes()));
    let json = serde_json::json!({
        "transaction_code": transaction_code,
        "status": status,
        "total_amount": total_amount,
        "transaction_uuid": transaction_uuid,
        "product_code": product_code,
        "signed_field_names": signed_field_names,
        "signature": signature,
    });
    base64_encode(json.to_string().as_bytes())
}
