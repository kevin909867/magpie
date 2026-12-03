use std::{path::Path, time::Duration};

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    SqlitePool,
};

/// Embedded, forward-only migrations. The path is relative to this crate.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// Open (creating if needed) the database, apply migrations and return a pool.
///
/// Pragmas that matter for correctness (`foreign_keys`, `busy_timeout`) are set
/// per connection by the options, not only in the migration file.
pub async fn connect(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(options)
        .await?;

    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrates_an_empty_database() {
        let dir = std::env::temp_dir().join(format!("magpie-db-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = connect(&dir.join("test.db")).await.unwrap();
        let tables: i64 = sqlx::query_scalar(
            "select count(*) from sqlite_master where type='table' and name not like 'sqlite_%'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            tables >= 40,
            "expected the full schema, got {tables} tables"
        );
        let fk: Vec<(String,)> = sqlx::query_as("pragma foreign_key_check")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(fk.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
