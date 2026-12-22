
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};

pub async fn connect_database(
    database_url: &str,
) -> Result<MySqlPool, sqlx::Error> {

    let pool = MySqlPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;

    println!("MySQL connected successfully!");

    Ok(pool)
}
