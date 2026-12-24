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
    routing::{delete, get, post},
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

    let port = app_config.port;
    let state = AppState::new(pool, app_config);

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
        .route("/auth/login", post(routes::auth::login))
        .route("/auth/refresh", post(routes::auth::refresh))
        .route("/auth/logout", post(routes::auth::logout))
        .route("/auth/profile", get(routes::auth::profile))
        // Public product routes (for storefront)
        .route("/products", get(routes::product::list_products))
        .route(
            "/products/categories",
            get(routes::product::list_categories),
        )
        .route("/products/{id}", get(routes::product::get_product))
        // Public product image route (used directly in <img src="...">)
        .route("/uploads/{id}", get(routes::upload::serve_image))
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
        .layer(cors)
        .with_state(state);

    let bind_addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;

    tracing::info!("Server running at http://127.0.0.1:{port}");

    axum::serve(listener, app).await?;

    Ok(())
}
