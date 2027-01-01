use sqlx::postgres::{PgPool, PgPoolOptions};

pub async fn connect_database(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;

    tracing::info!("PostgreSQL connected successfully");

    Ok(pool)
}

/// Ensures required tables exist on startup (safe for fresh and existing PostgreSQL databases).
/// Timestamps use TIMESTAMPTZ so `chrono::DateTime<Utc>` decodes cleanly.
pub async fn initialize_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    // Trigger function keeps updated_at in sync (replaces MySQL ON UPDATE CURRENT_TIMESTAMP).
    sqlx::query(
        "CREATE OR REPLACE FUNCTION touch_updated_at() RETURNS TRIGGER AS $$
         BEGIN NEW.updated_at = NOW(); RETURN NEW; END;
         $$ LANGUAGE plpgsql",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (
            id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            email VARCHAR(255) NOT NULL,
            password_hash TEXT NOT NULL,
            created_at TIMESTAMPTZ NULL DEFAULT NOW(),
            role TEXT NOT NULL DEFAULT 'user' CHECK (role IN ('user', 'admin')),
            PRIMARY KEY (id),
            UNIQUE (email)
        )",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS refresh_tokens (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            token_hash CHAR(64) NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL,
            revoked_at TIMESTAMPTZ DEFAULT NULL,
            created_at TIMESTAMPTZ NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (token_hash),
            CONSTRAINT fk_refresh_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_refresh_user", "CREATE INDEX IF NOT EXISTS idx_refresh_user ON refresh_tokens (user_id)").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS password_reset_tokens (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            token_hash CHAR(64) NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL,
            used_at TIMESTAMPTZ DEFAULT NULL,
            created_at TIMESTAMPTZ NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (token_hash),
            CONSTRAINT fk_password_reset_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_password_reset_user", "CREATE INDEX IF NOT EXISTS idx_password_reset_user ON password_reset_tokens (user_id)").await?;
    create_index_if_missing(pool, "idx_password_reset_expires", "CREATE INDEX IF NOT EXISTS idx_password_reset_expires ON password_reset_tokens (expires_at)").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS products (
            id CHAR(36) NOT NULL,
            name VARCHAR(150) NOT NULL,
            description TEXT DEFAULT NULL,
            price NUMERIC(12, 2) NOT NULL,
            stock INT NOT NULL DEFAULT 0,
            category VARCHAR(100) NOT NULL,
            image_url VARCHAR(500) DEFAULT NULL,
            sku VARCHAR(64) DEFAULT NULL,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_by CHAR(36) DEFAULT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            tax_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            tax_rate_id CHAR(36) DEFAULT NULL,
            tax_type VARCHAR(100) DEFAULT NULL,
            tax_percentage NUMERIC(5, 2) DEFAULT NULL,
            price_includes_tax BOOLEAN DEFAULT NULL,
            PRIMARY KEY (id),
            UNIQUE (sku),
            CONSTRAINT fk_products_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_products_category", "CREATE INDEX IF NOT EXISTS idx_products_category ON products (category)").await?;
    create_index_if_missing(pool, "idx_products_is_active", "CREATE INDEX IF NOT EXISTS idx_products_is_active ON products (is_active)").await?;
    create_touch_trigger(pool, "products").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS product_images (
            id CHAR(36) NOT NULL,
            filename VARCHAR(255) NOT NULL,
            content_type VARCHAR(50) NOT NULL,
            size_bytes INT NOT NULL,
            data BYTEA NOT NULL,
            uploaded_by CHAR(36) DEFAULT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            CONSTRAINT fk_product_images_uploaded_by FOREIGN KEY (uploaded_by) REFERENCES users (id) ON DELETE SET NULL
        )",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS cart_items (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            product_id CHAR(36) NOT NULL,
            quantity INT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (user_id, product_id),
            CONSTRAINT fk_cart_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
            CONSTRAINT fk_cart_product FOREIGN KEY (product_id) REFERENCES products (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_cart_user", "CREATE INDEX IF NOT EXISTS idx_cart_user ON cart_items (user_id)").await?;
    create_touch_trigger(pool, "cart_items").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS orders (
            id CHAR(36) NOT NULL,
            user_id CHAR(36) NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'confirmed', 'processing', 'shipped', 'delivered', 'cancelled')),
            subtotal_amount NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            tax_amount NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            discount_amount NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            delivery_fee NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            total_amount NUMERIC(12, 2) NOT NULL,
            payment_method VARCHAR(20) NOT NULL DEFAULT 'COD',
            promo_code VARCHAR(50) DEFAULT NULL,
            delivery_address_id CHAR(36) DEFAULT NULL,
            shipping_address VARCHAR(500) NOT NULL,
            shipping_address_snapshot JSONB DEFAULT NULL,
            invoice_contact_snapshot JSONB DEFAULT NULL,
            notes TEXT DEFAULT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            CONSTRAINT fk_orders_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_orders_user", "CREATE INDEX IF NOT EXISTS idx_orders_user ON orders (user_id)").await?;
    create_index_if_missing(pool, "idx_orders_status", "CREATE INDEX IF NOT EXISTS idx_orders_status ON orders (status)").await?;
    create_touch_trigger(pool, "orders").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS order_items (
            id CHAR(36) NOT NULL,
            order_id CHAR(36) NOT NULL,
            product_id CHAR(36) DEFAULT NULL,
            product_name VARCHAR(150) NOT NULL,
            unit_price NUMERIC(12, 2) NOT NULL,
            quantity INT NOT NULL,
            tax_enabled BOOLEAN NOT NULL DEFAULT FALSE,
            tax_name VARCHAR(100) DEFAULT NULL,
            tax_rate NUMERIC(5, 2) NOT NULL DEFAULT 0.00,
            price_includes_tax BOOLEAN NOT NULL DEFAULT FALSE,
            subtotal NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            tax_amount NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            line_total NUMERIC(12, 2) NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            CONSTRAINT fk_order_items_order FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE,
            CONSTRAINT fk_order_items_product FOREIGN KEY (product_id) REFERENCES products (id) ON DELETE SET NULL
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_order_items_order", "CREATE INDEX IF NOT EXISTS idx_order_items_order ON order_items (order_id)").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS order_status_history (
            id CHAR(36) NOT NULL,
            order_id CHAR(36) NOT NULL,
            old_status VARCHAR(32) DEFAULT NULL,
            new_status VARCHAR(32) NOT NULL,
            changed_by CHAR(36) DEFAULT NULL,
            note VARCHAR(255) DEFAULT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            CONSTRAINT fk_order_history_order FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE,
            CONSTRAINT fk_order_history_user FOREIGN KEY (changed_by) REFERENCES users (id) ON DELETE SET NULL
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_order_history_order", "CREATE INDEX IF NOT EXISTS idx_order_history_order ON order_status_history (order_id)").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS tax_rates (
            id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            rate NUMERIC(5, 2) NOT NULL,
            is_default BOOLEAN NOT NULL DEFAULT FALSE,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (name)
        )",
    )
    .execute(pool)
    .await?;
    create_touch_trigger(pool, "tax_rates").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS tax_settings (
            id SMALLINT NOT NULL,
            tax_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            default_tax_rate_id CHAR(36) DEFAULT NULL,
            default_tax_rate NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
            price_includes_tax BOOLEAN NOT NULL DEFAULT FALSE,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            CONSTRAINT fk_tax_settings_default_rate FOREIGN KEY (default_tax_rate_id) REFERENCES tax_rates (id) ON DELETE SET NULL
        )",
    )
    .execute(pool)
    .await?;
    create_touch_trigger(pool, "tax_settings").await?;

    // Seed default Nepal standard VAT (13%) if tax_rates is empty
    let (rate_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tax_rates")
        .fetch_one(pool)
        .await?;
    let default_rate_id = if rate_count == 0 {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO tax_rates (id, name, rate, is_default, is_active) VALUES ($1, 'VAT', 13.00, TRUE, TRUE)",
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
        "INSERT INTO tax_settings (id, tax_enabled, default_tax_rate_id, default_tax_rate, price_includes_tax)
         VALUES (1, TRUE, $1, 13.00, FALSE)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(&default_rate_id)
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS regions (
            id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (name)
        )",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS cities (
            id CHAR(36) NOT NULL,
            region_id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (region_id, name),
            CONSTRAINT fk_cities_region FOREIGN KEY (region_id) REFERENCES regions (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_cities_region", "CREATE INDEX IF NOT EXISTS idx_cities_region ON cities (region_id)").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS areas (
            id CHAR(36) NOT NULL,
            city_id CHAR(36) NOT NULL,
            name VARCHAR(100) NOT NULL,
            delivery_fee NUMERIC(10, 2) NOT NULL DEFAULT 100.00,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (city_id, name),
            CONSTRAINT fk_areas_city FOREIGN KEY (city_id) REFERENCES cities (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_areas_city", "CREATE INDEX IF NOT EXISTS idx_areas_city ON areas (city_id)").await?;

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
            label TEXT NOT NULL DEFAULT 'HOME' CHECK (label IN ('OFFICE', 'HOME')),
            is_default BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            CONSTRAINT fk_addresses_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
            CONSTRAINT fk_addresses_region FOREIGN KEY (region_id) REFERENCES regions (id),
            CONSTRAINT fk_addresses_city FOREIGN KEY (city_id) REFERENCES cities (id),
            CONSTRAINT fk_addresses_area FOREIGN KEY (area_id) REFERENCES areas (id)
        )",
    )
    .execute(pool)
    .await?;
    create_index_if_missing(pool, "idx_addresses_user", "CREATE INDEX IF NOT EXISTS idx_addresses_user ON delivery_addresses (user_id)").await?;
    create_touch_trigger(pool, "delivery_addresses").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS promo_codes (
            id CHAR(36) NOT NULL,
            code VARCHAR(50) NOT NULL,
            discount_type TEXT NOT NULL CHECK (discount_type IN ('percentage', 'fixed')),
            discount_value NUMERIC(10, 2) NOT NULL,
            min_order_amount NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
            max_uses INT DEFAULT NULL,
            used_count INT NOT NULL DEFAULT 0,
            active BOOLEAN NOT NULL DEFAULT TRUE,
            expires_at TIMESTAMPTZ DEFAULT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (id),
            UNIQUE (code)
        )",
    )
    .execute(pool)
    .await?;
    create_touch_trigger(pool, "promo_codes").await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS invoice_contacts (
            user_id CHAR(36) NOT NULL,
            full_name VARCHAR(150) DEFAULT NULL,
            email VARCHAR(255) DEFAULT NULL,
            phone_number VARCHAR(30) DEFAULT NULL,
            pan_number VARCHAR(50) DEFAULT NULL,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (user_id),
            CONSTRAINT fk_invoice_contacts_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
        )",
    )
    .execute(pool)
    .await?;
    create_touch_trigger(pool, "invoice_contacts").await?;

    // Seed sample Nepal locations if regions table is empty
    let (region_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM regions")
        .fetch_one(pool)
        .await?;
    if region_count == 0 {
        let bagmati_id = uuid::Uuid::new_v4().to_string();
        let ktm_id = uuid::Uuid::new_v4().to_string();
        let lalitpur_id = uuid::Uuid::new_v4().to_string();

        sqlx::query("INSERT INTO regions (id, name) VALUES ($1, 'Bagmati Province')")
            .bind(&bagmati_id)
            .execute(pool)
            .await?;
        sqlx::query("INSERT INTO cities (id, region_id, name) VALUES ($1, $2, 'Kathmandu'), ($3, $4, 'Lalitpur')")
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
            sqlx::query("INSERT INTO areas (id, city_id, name, delivery_fee) VALUES ($1, $2, $3, 100.00)")
                .bind(uuid::Uuid::new_v4().to_string())
                .bind(city_id)
                .bind(area_name)
                .execute(pool)
                .await?;
        }
    }

    tracing::info!("PostgreSQL schema initialized");

    Ok(())
}

async fn create_touch_trigger(pool: &PgPool, table: &str) -> Result<(), sqlx::Error> {
    let trigger = format!("trg_touch_{table}");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP TRIGGER IF EXISTS {trigger} ON {table}"
    )))
    .execute(pool)
    .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE TRIGGER {trigger} BEFORE UPDATE ON {table} FOR EACH ROW EXECUTE FUNCTION touch_updated_at()"
    )))
    .execute(pool)
    .await
    .map(|_| ())
}

async fn create_index_if_missing(pool: &PgPool, _name: &str, sql: &str) -> Result<(), sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .map(|_| ())
}
