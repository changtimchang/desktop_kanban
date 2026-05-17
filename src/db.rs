use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::fs;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub status: String,
    pub position: i32,
}

pub async fn init_db() -> Result<SqlitePool, sqlx::Error> {
    fs::create_dir_all("./data").unwrap_or_default();

    let db_url = "sqlite://data/kanban.db?mode=rwc";

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(db_url)
        .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            status TEXT NOT NULL,
            position INTEGER DEFAULT 0 -- 🔢 순서 저장을 위한 컬럼 추가!
        );",
    )
    .execute(&pool)
    .await?;

    Ok(pool)
}
