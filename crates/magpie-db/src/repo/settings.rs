use sqlx::SqlitePool;

pub async fn get_setting(pool: &SqlitePool, key: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("select value from settings where key = ?1")
        .bind(key)
        .fetch_optional(pool)
        .await
}

pub async fn set_setting(
    pool: &SqlitePool,
    key: &str,
    value: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into settings (key, value, updated_at) values (?1, ?2, ?3) \
         on conflict(key) do update set value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn all_settings(pool: &SqlitePool) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as("select key, value from settings order by key")
        .fetch_all(pool)
        .await
}
