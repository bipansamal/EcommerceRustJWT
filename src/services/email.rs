use async_trait::async_trait;
use chrono::FixedOffset;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::Mailbox,
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use sha2::Digest;
use sqlx::{FromRow, MySql, MySqlPool, Transaction};
use std::{sync::Arc, time::Duration};
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    config::AppConfig,
    models::order::OrderDetail,
    services::{auth, order},
};

#[derive(Debug, Clone)]
pub struct OutboundEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub message_id: String,
}

#[derive(Debug, Clone)]
pub struct PasswordResetEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub reset_link: String,
    pub expires_in_minutes: i64,
    pub message_id: String,
}

#[derive(Debug, Clone)]
pub struct WelcomeEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub message_id: String,
}

#[derive(Debug, Clone)]
pub struct OrderConfirmationEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub order_id: String,
    pub message_id: String,
}

#[async_trait]
pub trait EmailSender: Send + Sync {
    async fn send_email(&self, email: OutboundEmail) -> Result<(), String>;
}

fn message_id_for_key(key: &str) -> String {
    let digest = sha2::Sha256::digest(key.as_bytes());
    format!("<{}@notifications.local>", hex::encode(digest))
}

fn encrypt_body(encryption_key: &str, dedupe_key: &str, body: &str) -> Result<String, String> {
    let key_bytes = sha2::Sha256::digest(encryption_key.as_bytes());
    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "Could not initialize email outbox encryption".to_string())?;
    let key = LessSafeKey::new(unbound);
    let mut nonce_bytes = [0u8; 12];
    SystemRandom::new()
        .fill(&mut nonce_bytes)
        .map_err(|_| "Could not create email outbox encryption nonce".to_string())?;

    let mut ciphertext = body.as_bytes().to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce_bytes),
        Aad::from(dedupe_key.as_bytes()),
        &mut ciphertext,
    )
    .map_err(|_| "Could not encrypt email outbox body".to_string())?;

    let mut stored = nonce_bytes.to_vec();
    stored.extend_from_slice(&ciphertext);
    Ok(hex::encode(stored))
}

fn decrypt_body(encryption_key: &str, dedupe_key: &str, encrypted: &str) -> Result<String, String> {
    let mut stored = hex::decode(encrypted)
        .map_err(|_| "Email outbox body is not valid ciphertext".to_string())?;
    if stored.len() < 12 {
        return Err("Email outbox ciphertext is too short".to_string());
    }
    let nonce_bytes: [u8; 12] = stored[..12]
        .try_into()
        .map_err(|_| "Email outbox nonce is invalid".to_string())?;
    let unbound = UnboundKey::new(
        &AES_256_GCM,
        &sha2::Sha256::digest(encryption_key.as_bytes()),
    )
    .map_err(|_| "Could not initialize email outbox decryption".to_string())?;
    let key = LessSafeKey::new(unbound);
    let plaintext = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(dedupe_key.as_bytes()),
            &mut stored[12..],
        )
        .map_err(|_| "Could not decrypt email outbox body".to_string())?;
    String::from_utf8(plaintext.to_vec())
        .map_err(|_| "Email outbox body is not valid UTF-8".to_string())
}

impl From<PasswordResetEmail> for OutboundEmail {
    fn from(email: PasswordResetEmail) -> Self {
        Self {
            to: email.to,
            subject: email.subject,
            body: email.body,
            message_id: email.message_id,
        }
    }
}

impl From<WelcomeEmail> for OutboundEmail {
    fn from(email: WelcomeEmail) -> Self {
        Self {
            to: email.to,
            subject: email.subject,
            body: email.body,
            message_id: email.message_id,
        }
    }
}

impl From<OrderConfirmationEmail> for OutboundEmail {
    fn from(email: OrderConfirmationEmail) -> Self {
        Self {
            to: email.to,
            subject: email.subject,
            body: email.body,
            message_id: email.message_id,
        }
    }
}

/// Builds a standardized password reset email containing a clear message,
/// the secure reset link, expiration details, and an ignore notice.
pub fn build_password_reset_email(
    to: &str,
    reset_link: &str,
    expires_in_minutes: i64,
    idempotency_key: &str,
) -> PasswordResetEmail {
    let subject = "Password Reset Request".to_string();
    let body = format!(
        "Hello,\n\n\
         We received a request to reset your password.\n\n\
         Click the link below to reset your password:\n\
         {reset_link}\n\n\
         This link will expire in {expires_in_minutes} minutes and can only be used once.\n\n\
         If you did not request a password reset, you can safely ignore this email. \
         Your password will remain unchanged.\n"
    );

    PasswordResetEmail {
        to: to.to_string(),
        subject,
        body,
        reset_link: reset_link.to_string(),
        expires_in_minutes,
        message_id: message_id_for_key(idempotency_key),
    }
}

/// Builds a simple, professional welcome email for newly registered customers.
pub fn build_welcome_email(to: &str, name: &str, idempotency_key: &str) -> WelcomeEmail {
    let display_name = if name.trim().is_empty() {
        "Customer"
    } else {
        name.trim()
    };
    let subject = "Welcome to Our Store!".to_string();
    let body = format!(
        "Hello {display_name},\n\n\
         Welcome! Your account has been successfully created.\n\n\
         Thank you for registering with us. You can now browse our products and place orders anytime.\n\n\
         Best regards,\n\
         The Store Team\n"
    );

    WelcomeEmail {
        to: to.to_string(),
        subject,
        body,
        message_id: message_id_for_key(idempotency_key),
    }
}

/// Builds an order confirmation from the persisted order and line-item amounts.
pub fn build_order_confirmation_email(
    to: &str,
    customer_name: &str,
    order_detail: &OrderDetail,
) -> OrderConfirmationEmail {
    let display_name = if customer_name.trim().is_empty() {
        "Customer"
    } else {
        customer_name.trim()
    };
    let order = &order_detail.order;
    let nepal_offset =
        FixedOffset::east_opt(5 * 60 * 60 + 45 * 60).expect("Nepal's UTC offset is valid");
    let order_date = order
        .created_at
        .with_timezone(&nepal_offset)
        .format("%Y-%m-%d %H:%M:%S NPT (Asia/Kathmandu, UTC+05:45)");
    let subject = format!("Order Confirmation - {}", order.id);

    let mut items_text = String::new();
    for item in &order_detail.items {
        items_text.push_str(&format!(
            "- {} | Qty: {} | Unit price: {:.2} | Subtotal: {:.2} | Tax: {:.2} | Line total: {:.2}\n",
            item.product_name,
            item.quantity,
            item.unit_price,
            item.subtotal,
            item.tax_amount,
            item.line_total,
        ));
    }

    let body = format!(
        "Hello {display_name},\n\n\
         Thank you for your order! Your order has been placed successfully.\n\n\
         Order ID: {}\n\
         Order Date: {order_date}\n\
         Payment Method: {}\n\n\
         Items:\n\
         {items_text}\n\
         Order Summary:\n\
         Subtotal: {:.2}\n\
         Tax: {:.2}\n\
         Delivery Fee: {:.2}\n\
         Discount{}: -{:.2}\n\
         Total: {:.2}\n\
         Calculation: Subtotal + Tax + Delivery Fee - Discount = Total\n\n\
         Thank you for shopping with us!\n\n\
         Best regards,\n\
         The Store Team\n",
        order.id,
        order.payment_method,
        order.subtotal_amount,
        order.tax_amount,
        order.delivery_fee,
        order
            .promo_code
            .as_deref()
            .map(|code| format!(" ({code})"))
            .unwrap_or_default(),
        order.discount_amount,
        order.total_amount
    );

    OrderConfirmationEmail {
        to: to.to_string(),
        subject,
        body,
        order_id: order.id.clone(),
        message_id: message_id_for_key(&format!("order-confirmation:{}", order.id)),
    }
}

const MAX_DELIVERY_ATTEMPTS: u32 = 8;
const RETRY_DELAYS_SECONDS: [i64; 7] = [30, 60, 120, 240, 480, 900, 1800];
const OUTBOX_LEASE_MINUTES: i64 = 10;

fn event_dedupe_key(event_type: &str, reference_id: &str) -> String {
    format!("{event_type}:{reference_id}")
}

#[cfg(test)]
fn lease_is_expired(claimed_at: chrono::NaiveDateTime, now: chrono::NaiveDateTime) -> bool {
    now - claimed_at >= chrono::Duration::minutes(OUTBOX_LEASE_MINUTES)
}

#[derive(Debug, FromRow)]
struct OutboxRow {
    id: String,
    dedupe_key: String,
    message_id: String,
    event_type: Option<String>,
    reference_id: Option<String>,
    to_email: Option<String>,
    subject: Option<String>,
    body: Option<String>,
    attempts: u32,
    expires_at: Option<chrono::NaiveDateTime>,
}

pub async fn enqueue_event(
    tx: &mut Transaction<'_, MySql>,
    event_type: &str,
    reference_id: &str,
    encryption_key: &str,
) -> Result<(), sqlx::Error> {
    let dedupe_key = event_dedupe_key(event_type, reference_id);
    insert_outbox(
        tx,
        &dedupe_key,
        &message_id_for_key(&dedupe_key),
        Some(event_type),
        Some(reference_id),
        None,
        None,
        encryption_key,
    )
    .await
}

pub async fn enqueue_email(
    tx: &mut Transaction<'_, MySql>,
    dedupe_key: &str,
    email: OutboundEmail,
    encryption_key: &str,
    expires_at: Option<chrono::NaiveDateTime>,
) -> Result<(), sqlx::Error> {
    let message_id = email.message_id.clone();
    insert_outbox(
        tx,
        dedupe_key,
        &message_id,
        None,
        None,
        Some(email),
        expires_at,
        encryption_key,
    )
    .await
}

async fn insert_outbox(
    tx: &mut Transaction<'_, MySql>,
    dedupe_key: &str,
    message_id: &str,
    event_type: Option<&str>,
    reference_id: Option<&str>,
    email: Option<OutboundEmail>,
    expires_at: Option<chrono::NaiveDateTime>,
    encryption_key: &str,
) -> Result<(), sqlx::Error> {
    let encrypted_body = email
        .as_ref()
        .map(|message| encrypt_body(encryption_key, dedupe_key, &message.body))
        .transpose()
        .map_err(sqlx::Error::Protocol)?;
    sqlx::query(
        "INSERT INTO email_outbox
            (id, dedupe_key, message_id, event_type, reference_id, to_email, subject, body, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE dedupe_key = VALUES(dedupe_key)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(dedupe_key)
    .bind(message_id)
    .bind(event_type)
    .bind(reference_id)
    .bind(email.as_ref().map(|message| message.to.as_str()))
    .bind(email.as_ref().map(|message| message.subject.as_str()))
    .bind(encrypted_body)
    .bind(expires_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn retry_delay_seconds(attempts: u32) -> Option<i64> {
    if attempts >= MAX_DELIVERY_ATTEMPTS {
        None
    } else {
        RETRY_DELAYS_SECONDS
            .get(attempts.saturating_sub(1) as usize)
            .copied()
    }
}

fn email_expired(expires_at: Option<chrono::NaiveDateTime>, now: chrono::NaiveDateTime) -> bool {
    expires_at.is_some_and(|expires_at| expires_at <= now)
}

async fn claim_next(pool: &MySqlPool) -> Result<Option<OutboxRow>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query_as::<_, OutboxRow>(
        "SELECT id, dedupe_key, message_id, event_type, reference_id,
                to_email, subject, body, attempts, expires_at
         FROM email_outbox
         WHERE (status = 'pending' AND
                  (next_attempt_at <= UTC_TIMESTAMP() OR expires_at <= UTC_TIMESTAMP()))
            OR (status = 'sending' AND claimed_at <=
                DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE))
         ORDER BY created_at ASC
         LIMIT 1
         FOR UPDATE SKIP LOCKED",
    )
    .bind(OUTBOX_LEASE_MINUTES)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(row) = row {
        sqlx::query(
            "UPDATE email_outbox
             SET status = 'sending', attempts = attempts + 1,
                 claimed_at = UTC_TIMESTAMP(), updated_at = UTC_TIMESTAMP()
             WHERE id = ?",
        )
        .bind(&row.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(OutboxRow {
            attempts: row.attempts + 1,
            ..row
        }))
    } else {
        tx.commit().await?;
        Ok(None)
    }
}

async fn materialize_event(
    pool: &MySqlPool,
    row: &OutboxRow,
    encryption_key: &str,
) -> Result<OutboundEmail, String> {
    match row.event_type.as_deref() {
        Some("order_confirmation") => {
            let reference_id = row
                .reference_id
                .as_deref()
                .ok_or_else(|| "Email outbox event is missing its reference".to_string())?;
            let detail = order::get_order_detail(pool, reference_id, None)
                .await
                .map_err(|error| format!("Could not load order for email: {error:?}"))?;
            let user = auth::get_user_profile(pool, &detail.order.user_id)
                .await
                .map_err(|error| format!("Could not load order customer for email: {error:?}"))?;
            Ok(build_order_confirmation_email(&user.email, &user.name, &detail).into())
        }
        Some("welcome") => {
            let reference_id = row
                .reference_id
                .as_deref()
                .ok_or_else(|| "Email outbox event is missing its reference".to_string())?;
            let user = auth::get_user_profile(pool, reference_id)
                .await
                .map_err(|error| format!("Could not load new customer for email: {error:?}"))?;
            Ok(build_welcome_email(&user.email, &user.name, &row.dedupe_key).into())
        }
        Some(other) => Err(format!("Unsupported email outbox event '{other}'")),
        None => {
            let (Some(to), Some(subject), Some(body)) = (&row.to_email, &row.subject, &row.body)
            else {
                return Err("Email outbox message is missing its payload".to_string());
            };
            Ok(OutboundEmail {
                to: to.clone(),
                subject: subject.clone(),
                body: decrypt_body(encryption_key, &row.dedupe_key, body)?,
                message_id: row.message_id.clone(),
            })
        }
    }
}

async fn persist_materialized_email(
    pool: &MySqlPool,
    id: &str,
    email: &OutboundEmail,
    encryption_key: &str,
    dedupe_key: &str,
) -> Result<(), sqlx::Error> {
    let encrypted_body =
        encrypt_body(encryption_key, dedupe_key, &email.body).map_err(sqlx::Error::Protocol)?;
    sqlx::query(
        "UPDATE email_outbox
         SET event_type = NULL, reference_id = NULL, to_email = ?, subject = ?, body = ?
         WHERE id = ? AND status = 'sending'",
    )
    .bind(&email.to)
    .bind(&email.subject)
    .bind(encrypted_body)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

async fn mark_sent(pool: &MySqlPool, id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE email_outbox
         SET status = 'sent', to_email = NULL, subject = NULL, body = NULL,
             last_error = NULL, updated_at = UTC_TIMESTAMP()
         WHERE id = ? AND status = 'sending'",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

async fn mark_terminal_failure(
    pool: &MySqlPool,
    row: &OutboxRow,
    error: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE email_outbox
         SET status = 'failed', event_type = NULL, reference_id = NULL,
             to_email = NULL, subject = NULL, body = NULL, last_error = ?,
             updated_at = UTC_TIMESTAMP()
         WHERE id = ? AND status = 'sending'",
    )
    .bind(error)
    .bind(&row.id)
    .execute(pool)
    .await?;
    tracing::error!(
        email_job_id = %row.id,
        "Email delivery reached a terminal failure"
    );
    Ok(())
}

async fn mark_failed_attempt(
    pool: &MySqlPool,
    row: &OutboxRow,
    error: &str,
) -> Result<(), sqlx::Error> {
    if let Some(delay_seconds) = retry_delay_seconds(row.attempts) {
        sqlx::query(
            "UPDATE email_outbox
             SET status = 'pending', next_attempt_at = DATE_ADD(UTC_TIMESTAMP(), INTERVAL ? SECOND),
                 last_error = ?, updated_at = UTC_TIMESTAMP()
             WHERE id = ? AND status = 'sending'",
        )
        .bind(delay_seconds)
        .bind(error)
        .bind(&row.id)
        .execute(pool)
        .await?;
    } else {
        mark_terminal_failure(pool, row, error).await?;
    }
    Ok(())
}

async fn dispatch_next(
    pool: &MySqlPool,
    sender: &dyn EmailSender,
    encryption_key: &str,
) -> Result<bool, String> {
    let Some(row) = claim_next(pool)
        .await
        .map_err(|error| format!("Could not claim email outbox row: {error}"))?
    else {
        return Ok(false);
    };

    if email_expired(row.expires_at, chrono::Utc::now().naive_utc()) {
        mark_terminal_failure(pool, &row, "Email expired before it could be delivered")
            .await
            .map_err(|error| format!("Could not record expired email: {error}"))?;
        return Ok(true);
    }

    let email = match materialize_event(pool, &row, encryption_key).await {
        Ok(email) => email,
        Err(error) => {
            mark_failed_attempt(pool, &row, &error)
                .await
                .map_err(|db_error| format!("Could not record email failure: {db_error}"))?;
            return Ok(true);
        }
    };

    if row.event_type.is_some() {
        if let Err(error) =
            persist_materialized_email(pool, &row.id, &email, encryption_key, &row.dedupe_key).await
        {
            let error = format!("Could not persist email payload: {error}");
            mark_failed_attempt(pool, &row, &error)
                .await
                .map_err(|db_error| format!("Could not record email failure: {db_error}"))?;
            return Ok(true);
        }
    }

    match sender.send_email(email).await {
        Ok(()) => mark_sent(pool, &row.id)
            .await
            .map_err(|error| format!("Email sent but outbox status update failed: {error}"))?,
        Err(error) => mark_failed_attempt(pool, &row, &error)
            .await
            .map_err(|db_error| format!("Could not record email failure: {db_error}"))?,
    }

    Ok(true)
}

pub fn start_outbox_worker(pool: MySqlPool, sender: Arc<dyn EmailSender>, encryption_key: String) {
    tokio::spawn(async move {
        loop {
            match dispatch_next(&pool, sender.as_ref(), &encryption_key).await {
                Ok(true) => continue,
                Ok(false) => sleep(Duration::from_secs(5)).await,
                Err(error) => {
                    tracing::error!(error = %error, "Email outbox worker iteration failed");
                    sleep(Duration::from_secs(5)).await;
                }
            }
        }
    });
}

/// Gmail SMTP email sender using implicit TLS (SSL) on port 465.
/// Never logs SMTP credentials, raw reset tokens, or reset links.
pub struct SmtpEmailSender {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl SmtpEmailSender {
    pub fn from_config(config: &AppConfig) -> Result<Self, String> {
        let from_addr = config
            .smtp_from_email
            .parse()
            .map_err(|e| format!("Invalid SMTP_FROM_EMAIL: {e}"))?;
        let from = Mailbox::new(
            if config.smtp_from_name.is_empty() {
                None
            } else {
                Some(config.smtp_from_name.clone())
            },
            from_addr,
        );

        let credentials =
            Credentials::new(config.smtp_username.clone(), config.smtp_password.clone());

        let tls_parameters = TlsParameters::new(config.smtp_host.clone())
            .map_err(|e| format!("Failed to initialize SMTP TLS parameters: {e}"))?;

        let builder = match config.smtp_security.as_str() {
            "SSL" | "TLS" | "SMTPS" => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.smtp_host)
                    .port(config.smtp_port)
                    .tls(Tls::Wrapper(tls_parameters))
            }
            "STARTTLS" => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.smtp_host)
                    .port(config.smtp_port)
                    .tls(Tls::Required(tls_parameters))
            }
            other => {
                return Err(format!(
                    "Unsupported SMTP_SECURITY '{other}'. Use SSL (port 465) or STARTTLS (port 587)."
                ));
            }
        };

        let mailer = builder.credentials(credentials).build();

        Ok(Self { mailer, from })
    }
}

#[async_trait]
impl EmailSender for SmtpEmailSender {
    async fn send_email(&self, email: OutboundEmail) -> Result<(), String> {
        let recipient_domain = email.to.split('@').nth(1).unwrap_or("unknown").to_string();
        let to_addr = email
            .to
            .parse()
            .map_err(|e| format!("Invalid recipient email address: {e}"))?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(None, to_addr))
            .message_id(Some(email.message_id))
            .subject(email.subject)
            .body(email.body)
            .map_err(|e| format!("Failed to build email: {e}"))?;

        self.mailer.send(message).await.map_err(|error| {
            tracing::error!(
                recipient_domain = %recipient_domain,
                "SMTP delivery failed"
            );
            format!("SMTP delivery failed: {error}")
        })?;
        tracing::info!(recipient_domain = %recipient_domain, "Email accepted by SMTP server");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::order::{Order, OrderDetail, OrderItem, OrderStatusHistory};
    use chrono::{DateTime, Utc};

    #[test]
    fn retry_schedule_is_bounded_and_exponential() {
        assert_eq!(retry_delay_seconds(1), Some(30));
        assert_eq!(retry_delay_seconds(2), Some(60));
        assert_eq!(retry_delay_seconds(7), Some(1800));
        assert_eq!(retry_delay_seconds(8), None);
        assert_eq!(retry_delay_seconds(9), None);
    }

    #[test]
    fn outbox_message_id_is_stable_for_the_idempotency_key() {
        assert_eq!(
            message_id_for_key("order_confirmation:order-1"),
            message_id_for_key("order_confirmation:order-1")
        );
        assert_ne!(
            message_id_for_key("order_confirmation:order-1"),
            message_id_for_key("order_confirmation:order-2")
        );
    }

    #[test]
    fn outbox_event_dedupe_key_and_lease_recovery_are_stable() {
        assert_eq!(
            event_dedupe_key("order_confirmation", "order-1"),
            "order_confirmation:order-1"
        );
        assert_eq!(
            event_dedupe_key("order_confirmation", "order-1"),
            event_dedupe_key("order_confirmation", "order-1")
        );
        assert_ne!(
            event_dedupe_key("order_confirmation", "order-1"),
            event_dedupe_key("order_confirmation", "order-2")
        );

        let now = chrono::NaiveDate::from_ymd_opt(2026, 3, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert!(!lease_is_expired(
            now - chrono::Duration::minutes(OUTBOX_LEASE_MINUTES - 1),
            now
        ));
        assert!(lease_is_expired(
            now - chrono::Duration::minutes(OUTBOX_LEASE_MINUTES),
            now
        ));
    }

    #[test]
    fn expiring_reset_email_stops_retrying_after_token_expiration() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 3, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert!(!email_expired(None, now));
        assert!(!email_expired(
            Some(now + chrono::Duration::seconds(1)),
            now
        ));
        assert!(email_expired(Some(now), now));
        assert!(email_expired(Some(now - chrono::Duration::seconds(1)), now));
    }

    #[test]
    fn outbox_body_is_authenticated_encrypted_and_recoverable() {
        let secret = "a sufficiently long test JWT secret";
        let key = "password-reset:stable-dedupe-key";
        let body = "reset link token=secret-value";
        let encrypted = encrypt_body(secret, key, body).unwrap();
        assert_ne!(encrypted, body);
        assert!(!encrypted.contains("secret-value"));
        assert_eq!(decrypt_body(secret, key, &encrypted).unwrap(), body);
        assert!(decrypt_body("different key", key, &encrypted).is_err());
        assert!(decrypt_body(secret, "different dedupe", &encrypted).is_err());
    }

    #[test]
    fn order_confirmation_itemizes_persisted_amounts_and_nepal_time() {
        let created_at: DateTime<Utc> = "2026-03-01T10:00:00Z".parse().unwrap();
        let detail = OrderDetail {
            order: Order {
                id: "order-1".to_string(),
                user_id: "user-1".to_string(),
                status: "pending".to_string(),
                subtotal_amount: 16898.0,
                tax_amount: 606.94,
                discount_amount: 250.0,
                delivery_fee: 250.0,
                promo_code: Some("SAVE250".to_string()),
                total_amount: 17504.94,
                payment_method: "ESEWA".to_string(),
                shipping_address: "Kathmandu".to_string(),
                shipping_address_snapshot: None,
                invoice_contact_snapshot: None,
                customer_name: None,
                customer_email: None,
                notes: None,
                created_at,
                updated_at: created_at,
            },
            items: vec![OrderItem {
                id: "item-1".to_string(),
                order_id: "order-1".to_string(),
                product_id: None,
                product_name: "Test product".to_string(),
                unit_price: 16898.0,
                quantity: 1,
                tax_enabled: true,
                tax_name: Some("VAT".to_string()),
                tax_rate: 3.59,
                price_includes_tax: false,
                subtotal: 16898.0,
                tax_amount: 606.94,
                line_total: 17504.94,
                created_at,
            }],
            history: vec![OrderStatusHistory {
                id: "history-1".to_string(),
                order_id: "order-1".to_string(),
                old_status: None,
                new_status: "pending".to_string(),
                changed_by: None,
                note: None,
                created_at,
            }],
        };

        let email = build_order_confirmation_email("customer@example.com", "Customer", &detail);
        assert_eq!(
            ((detail.order.subtotal_amount + detail.order.tax_amount + detail.order.delivery_fee
                - detail.order.discount_amount
                - detail.order.total_amount)
                * 100.0)
                .round() as i64,
            0
        );
        assert_eq!(
            ((detail.items[0].subtotal + detail.items[0].tax_amount - detail.items[0].line_total)
                * 100.0)
                .round() as i64,
            0
        );
        assert!(
            email
                .body
                .contains("2026-03-01 15:45:00 NPT (Asia/Kathmandu, UTC+05:45)")
        );
        assert!(email.body.contains("Subtotal: 16898.00"));
        assert!(email.body.contains("Tax: 606.94"));
        assert!(email.body.contains("Delivery Fee: 250.00"));
        assert!(email.body.contains("Discount (SAVE250): -250.00"));
        assert!(email.body.contains("Total: 17504.94"));
        assert!(email.body.contains("Line total: 17504.94"));
    }
}
