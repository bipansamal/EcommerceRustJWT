use sqlx::mysql::{MySqlPool, MySqlPoolOptions};

pub async fn connect_database(database_url: &str) -> Result<MySqlPool, sqlx::Error> {
    let pool = MySqlPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;

    tracing::info!("MySQL connected successfully");

    Ok(pool)
}

/// Ensures required tables exist on startup (safe for both fresh and existing databases).
pub async fn initialize_schema(pool: &MySqlPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (
            id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            email VARCHAR(255) NOT NULL,
            password_hash TEXT NOT NULL,
            created_at TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
            role ENUM('user', 'admin') NOT NULL DEFAULT 'user',
            PRIMARY KEY (id),
            UNIQUE KEY email (email)
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS refresh_tokens (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            token_hash CHAR(64) NOT NULL,
            expires_at DATETIME NOT NULL,
            revoked_at DATETIME DEFAULT NULL,
            created_at TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY token_hash (token_hash),
            KEY fk_refresh_user (user_id),
            CONSTRAINT fk_refresh_user
                FOREIGN KEY (user_id)
                REFERENCES users (id)
                ON DELETE CASCADE
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS products (
            id CHAR(36) NOT NULL,
            name VARCHAR(150) NOT NULL,
            description TEXT DEFAULT NULL,
            price DECIMAL(12, 2) NOT NULL,
            stock INT NOT NULL DEFAULT 0,
            category VARCHAR(100) NOT NULL,
            image_url VARCHAR(500) DEFAULT NULL,
            sku VARCHAR(64) DEFAULT NULL,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_by CHAR(36) DEFAULT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_products_sku (sku),
            KEY idx_products_category (category),
            KEY idx_products_is_active (is_active),
            KEY fk_products_created_by (created_by),
            CONSTRAINT fk_products_created_by
                FOREIGN KEY (created_by)
                REFERENCES users (id)
                ON DELETE SET NULL
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS product_images (
            id CHAR(36) NOT NULL,
            filename VARCHAR(255) NOT NULL,
            content_type VARCHAR(50) NOT NULL,
            size_bytes INT UNSIGNED NOT NULL,
            data MEDIUMBLOB NOT NULL,
            uploaded_by CHAR(36) DEFAULT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            KEY fk_product_images_uploaded_by (uploaded_by),
            CONSTRAINT fk_product_images_uploaded_by
                FOREIGN KEY (uploaded_by)
                REFERENCES users (id)
                ON DELETE SET NULL
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    tracing::info!("Database schema initialized");

    Ok(())
}
