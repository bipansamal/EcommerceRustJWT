use async_trait::async_trait;
use lettre::{
    message::Mailbox,
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};

use crate::{config::AppConfig, models::order::OrderDetail};

#[derive(Debug, Clone)]
pub struct PasswordResetEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub reset_link: String,
    pub expires_in_minutes: i64,
}

#[derive(Debug, Clone)]
pub struct WelcomeEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct OrderConfirmationEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub order_id: String,
}

#[async_trait]
pub trait EmailSender: Send + Sync {
    async fn send_password_reset(&self, email: PasswordResetEmail) -> Result<(), String>;
    async fn send_welcome_email(&self, email: WelcomeEmail) -> Result<(), String>;
    async fn send_order_confirmation(&self, email: OrderConfirmationEmail) -> Result<(), String>;
}

/// Builds a standardized password reset email containing a clear message,
/// the secure reset link, expiration details, and an ignore notice.
pub fn build_password_reset_email(
    to: &str,
    reset_link: &str,
    expires_in_minutes: i64,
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
    }
}

/// Builds a simple, professional welcome email for newly registered customers.
pub fn build_welcome_email(to: &str, name: &str) -> WelcomeEmail {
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
    }
}

/// Builds an order confirmation email containing order ID, items (product name,
/// quantity, product price), total amount, and order date.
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
    let order_date = order.created_at.format("%Y-%m-%d %H:%M:%S UTC");
    let subject = format!("Order Confirmation - {}", order.id);

    let mut items_text = String::new();
    for item in &order_detail.items {
        items_text.push_str(&format!(
            "- {} | Qty: {} | Price: {:.2}\n",
            item.product_name, item.quantity, item.unit_price
        ));
    }

    let body = format!(
        "Hello {display_name},\n\n\
         Thank you for your order! Your order has been placed successfully.\n\n\
         Order ID: {}\n\
         Order Date: {order_date}\n\n\
         Items:\n\
         {items_text}\n\
         Total Amount: {:.2}\n\n\
         Thank you for shopping with us!\n\n\
         Best regards,\n\
         The Store Team\n",
        order.id, order.total_amount
    );

    OrderConfirmationEmail {
        to: to.to_string(),
        subject,
        body,
        order_id: order.id.clone(),
    }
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

        let credentials = Credentials::new(
            config.smtp_username.clone(),
            config.smtp_password.clone(),
        );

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
    async fn send_password_reset(&self, email: PasswordResetEmail) -> Result<(), String> {
        let to_addr = email
            .to
            .parse()
            .map_err(|e| format!("Invalid recipient email address: {e}"))?;
        let to = Mailbox::new(None, to_addr);

        let message = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(email.subject)
            .body(email.body)
            .map_err(|e| format!("Failed to build password reset email: {e}"))?;

        let recipient_domain = email.to.split('@').nth(1).unwrap_or("unknown").to_string();

        self.mailer
            .send(message)
            .await
            .map_err(|e| {
                tracing::error!(
                    recipient_domain = %recipient_domain,
                    "SMTP delivery failed for password reset email"
                );
                format!("SMTP delivery failed: {e}")
            })?;

        tracing::info!(
            recipient_domain = %recipient_domain,
            expires_in_minutes = email.expires_in_minutes,
            "Password reset email accepted by SMTP server"
        );

        Ok(())
    }

    async fn send_welcome_email(&self, email: WelcomeEmail) -> Result<(), String> {
        let to_addr = email
            .to
            .parse()
            .map_err(|e| format!("Invalid recipient email address: {e}"))?;
        let to = Mailbox::new(None, to_addr);

        let message = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(email.subject)
            .body(email.body)
            .map_err(|e| format!("Failed to build welcome email: {e}"))?;

        let recipient_domain = email.to.split('@').nth(1).unwrap_or("unknown").to_string();

        self.mailer.send(message).await.map_err(|e| {
            tracing::error!(
                recipient_domain = %recipient_domain,
                "SMTP delivery failed for welcome email"
            );
            format!("SMTP delivery failed: {e}")
        })?;

        tracing::info!(
            recipient_domain = %recipient_domain,
            "Welcome email accepted by SMTP server"
        );

        Ok(())
    }

    async fn send_order_confirmation(&self, email: OrderConfirmationEmail) -> Result<(), String> {
        let to_addr = email
            .to
            .parse()
            .map_err(|e| format!("Invalid recipient email address: {e}"))?;
        let to = Mailbox::new(None, to_addr);

        let message = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(email.subject)
            .body(email.body)
            .map_err(|e| format!("Failed to build order confirmation email: {e}"))?;

        let recipient_domain = email.to.split('@').nth(1).unwrap_or("unknown").to_string();

        self.mailer.send(message).await.map_err(|e| {
            tracing::error!(
                recipient_domain = %recipient_domain,
                order_id = %email.order_id,
                "SMTP delivery failed for order confirmation email"
            );
            format!("SMTP delivery failed: {e}")
        })?;

        tracing::info!(
            recipient_domain = %recipient_domain,
            order_id = %email.order_id,
            "Order confirmation email accepted by SMTP server"
        );

        Ok(())
    }
}
