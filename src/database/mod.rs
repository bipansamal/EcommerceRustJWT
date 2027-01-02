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
        "CREATE TABLE IF NOT EXISTS password_reset_tokens (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            token_hash CHAR(64) NOT NULL,
            expires_at DATETIME NOT NULL,
            used_at DATETIME DEFAULT NULL,
            created_at TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_password_reset_token_hash (token_hash),
            KEY idx_password_reset_user (user_id),
            KEY idx_password_reset_expires (expires_at),
            CONSTRAINT fk_password_reset_user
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
        "CREATE TABLE IF NOT EXISTS email_outbox (
            id CHAR(36) NOT NULL,
            dedupe_key VARCHAR(191) NOT NULL,
            message_id VARCHAR(255) NOT NULL,
            event_type VARCHAR(40) DEFAULT NULL,
            reference_id CHAR(36) DEFAULT NULL,
            to_email VARCHAR(255) DEFAULT NULL,
            subject VARCHAR(255) DEFAULT NULL,
            body MEDIUMTEXT DEFAULT NULL,
            attempts INT UNSIGNED NOT NULL DEFAULT 0,
            status ENUM('pending', 'sending', 'sent', 'failed') NOT NULL DEFAULT 'pending',
            next_attempt_at DATETIME NOT NULL DEFAULT '1970-01-01 00:00:00',
            expires_at DATETIME DEFAULT NULL,
            claimed_at DATETIME DEFAULT NULL,
            last_error TEXT DEFAULT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_email_outbox_dedupe_key (dedupe_key),
            KEY idx_email_outbox_ready (status, next_attempt_at, created_at),
            KEY idx_email_outbox_lease (status, claimed_at)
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

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS cart_items (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            product_id CHAR(36) NOT NULL,
            quantity INT NOT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_cart_user_product (user_id, product_id),
            KEY idx_cart_user (user_id),
            KEY fk_cart_product (product_id),
            CONSTRAINT fk_cart_user
                FOREIGN KEY (user_id)
                REFERENCES users (id)
                ON DELETE CASCADE,
            CONSTRAINT fk_cart_product
                FOREIGN KEY (product_id)
                REFERENCES products (id)
                ON DELETE CASCADE
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS orders (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            status ENUM('pending', 'confirmed', 'processing', 'shipped', 'delivered', 'cancelled') NOT NULL DEFAULT 'pending',
            total_amount DECIMAL(12, 2) NOT NULL,
            shipping_address VARCHAR(500) NOT NULL,
            notes TEXT DEFAULT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            KEY idx_orders_user (user_id),
            KEY idx_orders_status (status),
            CONSTRAINT fk_orders_user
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
        "CREATE TABLE IF NOT EXISTS order_items (
            id CHAR(36) NOT NULL,
            order_id CHAR(36) NOT NULL,
            product_id CHAR(36) DEFAULT NULL,
            product_name VARCHAR(150) NOT NULL,
            unit_price DECIMAL(12, 2) NOT NULL,
            quantity INT NOT NULL,
            line_total DECIMAL(12, 2) NOT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            KEY idx_order_items_order (order_id),
            KEY fk_order_items_product (product_id),
            CONSTRAINT fk_order_items_order
                FOREIGN KEY (order_id)
                REFERENCES orders (id)
                ON DELETE CASCADE,
            CONSTRAINT fk_order_items_product
                FOREIGN KEY (product_id)
                REFERENCES products (id)
                ON DELETE SET NULL
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS order_status_history (
            id CHAR(36) NOT NULL,
            order_id CHAR(36) NOT NULL,
            old_status VARCHAR(32) DEFAULT NULL,
            new_status VARCHAR(32) NOT NULL,
            changed_by CHAR(36) DEFAULT NULL,
            note VARCHAR(255) DEFAULT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            KEY idx_order_history_order (order_id),
            KEY fk_order_history_user (changed_by),
            CONSTRAINT fk_order_history_order
                FOREIGN KEY (order_id)
                REFERENCES orders (id)
                ON DELETE CASCADE,
            CONSTRAINT fk_order_history_user
                FOREIGN KEY (changed_by)
                REFERENCES users (id)
                ON DELETE SET NULL
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS tax_rates (
            id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            rate DECIMAL(5, 2) NOT NULL,
            is_default BOOLEAN NOT NULL DEFAULT FALSE,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_tax_rates_name (name)
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS tax_settings (
            id TINYINT NOT NULL,
            tax_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            default_tax_rate_id CHAR(36) DEFAULT NULL,
            default_tax_rate DECIMAL(5, 2) NOT NULL DEFAULT 13.00,
            price_includes_tax BOOLEAN NOT NULL DEFAULT FALSE,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            CONSTRAINT fk_tax_settings_default_rate
                FOREIGN KEY (default_tax_rate_id)
                REFERENCES tax_rates (id)
                ON DELETE SET NULL
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    // Seed default Nepal standard VAT (13%) if tax_rates is empty
    let (rate_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tax_rates")
        .fetch_one(pool)
        .await?;
    let default_rate_id = if rate_count == 0 {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO tax_rates (id, name, rate, is_default, is_active)
             VALUES (?, 'VAT', 13.00, TRUE, TRUE)",
        )
        .bind(&id)
        .execute(pool)
        .await?;
        Some(id)
    } else {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT id FROM tax_rates WHERE is_default = TRUE LIMIT 1")
                .fetch_optional(pool)
                .await?;
        row.map(|(id,)| id)
    };

    sqlx::query(
        "INSERT IGNORE INTO tax_settings (id, tax_enabled, default_tax_rate_id, default_tax_rate, price_includes_tax)
         VALUES (1, TRUE, ?, 13.00, FALSE)",
    )
    .bind(&default_rate_id)
    .execute(pool)
    .await?;

    // Safely migrate existing tables to add tax columns if missing
    add_column_if_missing(pool, "products", "tax_enabled", "BOOLEAN NOT NULL DEFAULT TRUE").await?;
    add_column_if_missing(pool, "products", "tax_rate_id", "CHAR(36) DEFAULT NULL").await?;
    add_column_if_missing(pool, "products", "tax_type", "VARCHAR(100) DEFAULT NULL").await?;
    add_column_if_missing(pool, "products", "tax_percentage", "DECIMAL(5, 2) DEFAULT NULL").await?;
    add_column_if_missing(pool, "products", "price_includes_tax", "BOOLEAN DEFAULT NULL").await?;

    add_column_if_missing(pool, "orders", "subtotal_amount", "DECIMAL(12, 2) NOT NULL DEFAULT 0.00").await?;
    add_column_if_missing(pool, "orders", "tax_amount", "DECIMAL(12, 2) NOT NULL DEFAULT 0.00").await?;
    add_column_if_missing(pool, "orders", "discount_amount", "DECIMAL(12, 2) NOT NULL DEFAULT 0.00").await?;

    add_column_if_missing(pool, "order_items", "tax_enabled", "BOOLEAN NOT NULL DEFAULT FALSE").await?;
    add_column_if_missing(pool, "order_items", "tax_name", "VARCHAR(100) DEFAULT NULL").await?;
    add_column_if_missing(pool, "order_items", "tax_rate", "DECIMAL(5, 2) NOT NULL DEFAULT 0.00").await?;
    add_column_if_missing(pool, "order_items", "price_includes_tax", "BOOLEAN NOT NULL DEFAULT FALSE").await?;
    add_column_if_missing(pool, "order_items", "subtotal", "DECIMAL(12, 2) NOT NULL DEFAULT 0.00").await?;
    add_column_if_missing(pool, "order_items", "tax_amount", "DECIMAL(12, 2) NOT NULL DEFAULT 0.00").await?;

    // Checkout & Delivery Location Hierarchy tables
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS regions (
            id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_regions_name (name)
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS cities (
            id CHAR(36) NOT NULL,
            region_id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_cities_region_name (region_id, name),
            KEY idx_cities_region (region_id),
            CONSTRAINT fk_cities_region
                FOREIGN KEY (region_id)
                REFERENCES regions (id)
                ON DELETE CASCADE
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS areas (
            id CHAR(36) NOT NULL,
            city_id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            delivery_fee DECIMAL(10, 2) NOT NULL DEFAULT 100.00,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_areas_city_name (city_id, name),
            KEY idx_areas_city (city_id),
            CONSTRAINT fk_areas_city
                FOREIGN KEY (city_id)
                REFERENCES cities (id)
                ON DELETE CASCADE
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS delivery_addresses (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            full_name VARCHAR(150) NOT NULL,
            phone_number VARCHAR(30) NOT NULL,
            region_id CHAR(36) NOT NULL,
            city_id CHAR(36) NOT NULL,
            area_id CHAR(36) NOT NULL,
            building_house_floor_street VARCHAR(255) NOT NULL,
            colony_suburb_locality_landmark VARCHAR(255) DEFAULT NULL,
            address_line VARCHAR(255) NOT NULL,
            label ENUM('OFFICE', 'HOME') NOT NULL DEFAULT 'HOME',
            is_default BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            KEY idx_addresses_user (user_id),
            CONSTRAINT fk_addresses_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
            CONSTRAINT fk_addresses_region FOREIGN KEY (region_id) REFERENCES regions (id),
            CONSTRAINT fk_addresses_city FOREIGN KEY (city_id) REFERENCES cities (id),
            CONSTRAINT fk_addresses_area FOREIGN KEY (area_id) REFERENCES areas (id)
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS promo_codes (
            id CHAR(36) NOT NULL,
            code VARCHAR(50) NOT NULL,
            discount_type ENUM('percentage', 'fixed') NOT NULL,
            discount_value DECIMAL(10, 2) NOT NULL,
            min_order_amount DECIMAL(12, 2) NOT NULL DEFAULT 0.00,
            max_uses INT DEFAULT NULL,
            used_count INT NOT NULL DEFAULT 0,
            active BOOLEAN NOT NULL DEFAULT TRUE,
            expires_at DATETIME DEFAULT NULL,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            UNIQUE KEY uq_promo_code (code)
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS invoice_contacts (
            user_id CHAR(36) NOT NULL,
            full_name VARCHAR(150) DEFAULT NULL,
            email VARCHAR(255) DEFAULT NULL,
            phone_number VARCHAR(30) DEFAULT NULL,
            pan_number VARCHAR(50) DEFAULT NULL,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (user_id),
            CONSTRAINT fk_invoice_contacts_user
                FOREIGN KEY (user_id)
                REFERENCES users (id)
                ON DELETE CASCADE
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    // Order snapshot columns
    add_column_if_missing(pool, "orders", "delivery_fee", "DECIMAL(12, 2) NOT NULL DEFAULT 0.00").await?;
    add_column_if_missing(pool, "orders", "payment_method", "VARCHAR(20) NOT NULL DEFAULT 'COD'").await?;
    add_column_if_missing(pool, "orders", "promo_code", "VARCHAR(50) DEFAULT NULL").await?;
    add_column_if_missing(pool, "orders", "delivery_address_id", "CHAR(36) DEFAULT NULL").await?;
    add_column_if_missing(pool, "orders", "shipping_address_snapshot", "JSON DEFAULT NULL").await?;
    add_column_if_missing(pool, "orders", "invoice_contact_snapshot", "JSON DEFAULT NULL").await?;

    // Seed sample Nepal locations if regions table is empty
    let (region_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM regions")
        .fetch_one(pool)
        .await?;
    if region_count == 0 {
        let bagmati_id = uuid::Uuid::new_v4().to_string();
        let ktm_id = uuid::Uuid::new_v4().to_string();
        let lalitpur_id = uuid::Uuid::new_v4().to_string();

        sqlx::query("INSERT INTO regions (id, name) VALUES (?, 'Bagmati Province')")
            .bind(&bagmati_id)
            .execute(pool)
            .await?;
        sqlx::query("INSERT INTO cities (id, region_id, name) VALUES (?, ?, 'Kathmandu'), (?, ?, 'Lalitpur')")
            .bind(&ktm_id)
            .bind(&bagmati_id)
            .bind(&lalitpur_id)
            .bind(&bagmati_id)
            .execute(pool)
            .await?;

        for (city_id, area_name) in [
            (&ktm_id, "Baneshwor"),
            (&ktm_id, "Lazimpat"),
            (&ktm_id, "Kalanki"),
            (&lalitpur_id, "Jawalakhel"),
            (&lalitpur_id, "Pulchowk"),
        ] {
            sqlx::query("INSERT INTO areas (id, city_id, name, delivery_fee) VALUES (?, ?, ?, 100.00)")
                .bind(uuid::Uuid::new_v4().to_string())
                .bind(city_id)
                .bind(area_name)
                .execute(pool)
                .await?;
        }
    }

    // Backfill historical order items and orders that predate tax/subtotal columns (BUG-052)
    sqlx::query(
        "UPDATE order_items
         SET subtotal = line_total
         WHERE subtotal = 0 AND line_total > 0",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE orders o
         LEFT JOIN (
             SELECT order_id, COALESCE(SUM(subtotal), 0) AS items_subtotal
             FROM order_items
             GROUP BY order_id
         ) oi ON oi.order_id = o.id
         SET o.subtotal_amount = CASE
             WHEN COALESCE(oi.items_subtotal, 0) > 0 THEN oi.items_subtotal
             ELSE o.total_amount
         END
         WHERE o.subtotal_amount = 0 AND o.total_amount > 0",
    )
    .execute(pool)
    .await?;

    // Ensure Gandaki Province / Pokhara exists for delivery (BUG-040 / BUG-044)
    let gandaki_id: String = match sqlx::query_as::<_, (String,)>(
        "SELECT id FROM regions WHERE name = 'Gandaki Province' LIMIT 1",
    )
    .fetch_optional(pool)
    .await?
    {
        Some((id,)) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO regions (id, name) VALUES (?, 'Gandaki Province')")
                .bind(&id)
                .execute(pool)
                .await?;
            id
        }
    };

    let pokhara_id: String = match sqlx::query_as::<_, (String,)>(
        "SELECT id FROM cities WHERE region_id = ? AND name = 'Pokhara' LIMIT 1",
    )
    .bind(&gandaki_id)
    .fetch_optional(pool)
    .await?
    {
        Some((id,)) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO cities (id, region_id, name) VALUES (?, ?, 'Pokhara')")
                .bind(&id)
                .bind(&gandaki_id)
                .execute(pool)
                .await?;
            id
        }
    };

    for (area_name, fee) in [
        ("Lakeside", 150.00_f64),
        ("Mahendrapul", 150.00_f64),
        ("Chipledhunga", 150.00_f64),
        ("New Road", 150.00_f64),
        ("Birauta", 150.00_f64),
    ] {
        sqlx::query(
            "INSERT IGNORE INTO areas (id, city_id, name, delivery_fee)
             VALUES (?, ?, ?, ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&pokhara_id)
        .bind(area_name)
        .bind(fee)
        .execute(pool)
        .await?;
    }

    add_column_if_missing(pool, "users", "email_verified", "BOOLEAN NOT NULL DEFAULT FALSE")
        .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS email_verification_otps (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            otp_hash CHAR(64) NOT NULL,
            expires_at DATETIME NOT NULL,
            failed_attempts INT UNSIGNED NOT NULL DEFAULT 0,
            created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            PRIMARY KEY (id),
            KEY idx_email_otp_user (user_id),
            KEY idx_email_otp_expires (expires_at),
            CONSTRAINT fk_email_otp_user
                FOREIGN KEY (user_id)
                REFERENCES users (id)
                ON DELETE CASCADE
        ) ENGINE=InnoDB
        DEFAULT CHARSET=utf8mb4
        COLLATE=utf8mb4_0900_ai_ci",
    )
    .execute(pool)
    .await?;

    tracing::info!("Database schema initialized");

    Ok(())
}

async fn add_column_if_missing(
    pool: &MySqlPool,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), sqlx::Error> {
    let (exists,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM information_schema.COLUMNS
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = ? AND COLUMN_NAME = ?",
    )
    .bind(table)
    .bind(column)
    .fetch_one(pool)
    .await?;

    if exists == 0 {
        let sql = format!("ALTER TABLE {table} ADD COLUMN {column} {definition}");
        sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await?;
    }

    Ok(())
}
