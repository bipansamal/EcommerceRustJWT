mod config;
mod database;
mod error;
mod middleware;
mod models;
mod routes;
mod schemas;
mod services;
mod state;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, Method},
    routing::{delete, get, patch, post},
    Json, Router,
};
use serde_json::json;
use tower_http::cors::CorsLayer;

use config::AppConfig;
use state::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load environment variables from .env (optional in Docker/production)
    dotenvy::dotenv().ok();

    // Initialize structured logging
    tracing_subscriber::fmt::init();

    // Load and validate configuration at startup
    let app_config = AppConfig::from_env().map_err(|e| format!("Configuration error: {e}"))?;

    // Connect to MySQL and ensure tables exist
    let pool = database::connect_database(&app_config.database_url).await?;
    database::initialize_schema(&pool).await?;

    // Configure CORS for React frontend
    let cors = CorsLayer::new()
        .allow_origin(app_config.allowed_origins.clone())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
        ])
        .allow_credentials(true);

    let email_sender = std::sync::Arc::new(
        services::email::SmtpEmailSender::from_config(&app_config)
            .map_err(|e| format!("SMTP configuration error: {e}"))?,
    );
    services::email::start_outbox_worker(
        pool.clone(),
        email_sender.clone(),
        app_config.email_outbox_encryption_key.clone(),
    );

    let port = app_config.port;
    let state = AppState::new(pool, app_config, email_sender);

    // Build API router
    let app = Router::new()
        .route(
            "/health",
            get(|| async {
                Json(json!({
                    "success": true,
                    "message": "E-commerce API is running!"
                }))
            }),
        )
        // Auth routes
        .route("/auth/register", post(routes::auth::register))
        .route(
            "/auth/verify-email",
            get(routes::auth::verify_email_link).post(routes::auth::verify_email),
        )
        .route("/auth/resend-otp", post(routes::auth::resend_otp))
        .route("/auth/login", post(routes::auth::login))
        .route("/auth/refresh", post(routes::auth::refresh))
        .route("/auth/logout", post(routes::auth::logout))
        .route("/auth/profile", get(routes::auth::profile))
        .route("/auth/forgot-password", post(routes::auth::forgot_password))
        .route("/auth/reset-password", post(routes::auth::reset_password))
        // Public product routes (for storefront)
        .route("/products", get(routes::product::list_products))
        .route(
            "/products/categories",
            get(routes::product::list_categories),
        )
        .route("/products/{id}", get(routes::product::get_product))
        // Public product image route (used directly in <img src="...">)
        .route("/uploads/{id}", get(routes::upload::serve_image))
        // Shopping Cart routes (authenticated users)
        .route(
            "/cart",
            get(routes::cart::get_cart).delete(routes::cart::clear_cart),
        )
        .route("/cart/items", post(routes::cart::add_item))
        .route(
            "/cart/items/{product_id}",
            patch(routes::cart::update_item).delete(routes::cart::remove_item),
        )
        // Order routes (authenticated users)
        .route(
            "/orders",
            get(routes::order::list_my_orders).post(routes::order::create_order),
        )
        .route("/orders/{id}", get(routes::order::get_my_order))
        .route("/orders/{id}/cancel", post(routes::order::cancel_my_order))
        // Admin image upload routes (stored in MySQL, admin only)
        .route(
            "/admin/uploads",
            post(routes::upload::upload_image)
                .layer(DefaultBodyLimit::max(services::upload::MAX_UPLOAD_BODY_BYTES))
                .get(routes::upload::list_images),
        )
        .route("/admin/uploads/{id}", delete(routes::upload::delete_image))
        // Admin routes (require valid JWT + live admin role)
        .route("/admin/dashboard", get(routes::admin::dashboard))
        .route(
            "/admin/products",
            get(routes::admin::list_products)
                .post(routes::admin::create_product)
                .layer(DefaultBodyLimit::max(services::upload::MAX_UPLOAD_BODY_BYTES)),
        )
        .route(
            "/admin/products/{id}",
            get(routes::admin::get_product)
                .put(routes::admin::replace_product)
                .patch(routes::admin::update_product)
                .delete(routes::admin::delete_product)
                .layer(DefaultBodyLimit::max(services::upload::MAX_UPLOAD_BODY_BYTES)),
        )
        // Public tax settings route
        .route("/tax/settings", get(routes::tax::get_public_settings))
        // Checkout, Locations, Addresses & Promo routes
        .route("/api/locations/regions", get(routes::checkout::list_regions))
        .route("/api/locations/cities", get(routes::checkout::list_cities))
        .route("/api/locations/areas", get(routes::checkout::list_areas))
        .route(
            "/api/addresses",
            get(routes::checkout::list_addresses).post(routes::checkout::create_address),
        )
        .route(
            "/api/addresses/{id}",
            get(routes::checkout::get_address)
                .put(routes::checkout::update_address)
                .patch(routes::checkout::update_address)
                .delete(routes::checkout::delete_address),
        )
        .route(
            "/api/checkout/invoice-contact",
            get(routes::checkout::get_invoice_contact)
                .patch(routes::checkout::update_invoice_contact),
        )
        .route(
            "/api/checkout/apply-promo",
            post(routes::checkout::apply_promo),
        )
        .route(
            "/api/checkout/summary",
            post(routes::checkout::checkout_summary),
        )
        .route(
            "/api/orders/checkout",
            post(routes::checkout::checkout_order),
        )
        // eSewa v2 payment routes
        .route(
            "/api/payments/esewa/initiate",
            post(routes::esewa::initiate),
        )
        .route("/api/payments/esewa/verify", post(routes::esewa::verify))
        .route("/api/payments/esewa/mock", post(routes::esewa::mock_page))
        // Admin tax management routes
        .route(
            "/admin/tax/settings",
            get(routes::tax::get_settings)
                .put(routes::tax::update_settings)
                .patch(routes::tax::update_settings),
        )
        .route("/admin/tax/apply-global", post(routes::tax::apply_global))
        .route(
            "/admin/tax/rates",
            get(routes::tax::list_rates).post(routes::tax::create_rate),
        )
        .route(
            "/admin/tax/rates/{id}",
            axum::routing::put(routes::tax::update_rate)
                .patch(routes::tax::update_rate)
                .delete(routes::tax::delete_rate),
        )
        // Admin order management routes
        .route("/admin/orders", get(routes::order::admin_list_orders))
        .route("/admin/orders/{id}", get(routes::order::admin_get_order))
        .route(
            "/admin/orders/{id}/status",
            patch(routes::order::admin_update_status),
        )
        .route(
            "/admin/orders/{id}/items/{item_id}",
            patch(routes::order::admin_update_item).delete(routes::order::admin_delete_item),
        )
        .layer(cors)
        .with_state(state);

    let bind_addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;

    tracing::info!("Server running at http://127.0.0.1:{port}");

    axum::serve(listener, app).await?;

    Ok(())
}
