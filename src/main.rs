
mod database;
mod models;
mod schemas;
mod routes;
mod services;
mod middleware;

use axum::{
    http::{header, HeaderValue, Method},
    routing::{get, post},
    Router,
};

use std::env;
use tower_http::cors::CorsLayer;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {

    // Load environment variables
    dotenvy::dotenv().ok();

    // Connect to MySQL database
    let database_url = env::var("DATABASE_URL")?;

    let pool = database::connect_database(&database_url).await?;

    // Configure CORS for React frontend
    let cors = CorsLayer::new()
        .allow_origin(
            "http://localhost:5173"
                .parse::<HeaderValue>()?
        )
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
        ]);

    // Configure API routes
    let app = Router::new()
        .route("/health", get(|| async {
            "E-commerce API is running!"
        }))
        .route("/auth/register", post(routes::auth::register))
        .route("/auth/login", post(routes::auth::login))
        .route("/auth/profile", get(routes::auth::profile))
        .route("/auth/refresh", post(routes::auth::refresh))
        .layer(cors)
        .with_state(pool);

    // Start server
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;

    println!("Server running at http://127.0.0.1:3000");
    println!("CORS enabled for http://localhost:5173");

    axum::serve(listener, app).await?;

    Ok(())
}
