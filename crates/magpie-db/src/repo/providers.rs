use sqlx::SqlitePool;

/// Provider ids the operator has switched off.
pub async fn disabled_ids(pool: &SqlitePool) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("select provider_id from provider_state where enabled = 0")
        .fetch_all(pool)
        .await
}

pub async fn enabled_map(pool: &SqlitePool) -> Result<Vec<(String, bool)>, sqlx::Error> {
    sqlx::query_as("select provider_id, enabled from provider_state")
        .fetch_all(pool)
        .await
}

pub async fn set_enabled(
    pool: &SqlitePool,
    provider_id: &str,
    enabled: bool,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into provider_state (provider_id, enabled, updated_at) values (?1, ?2, ?3) \
         on conflict(provider_id) do update set enabled = excluded.enabled, \
         updated_at = excluded.updated_at",
    )
    .bind(provider_id)
    .bind(i64::from(enabled))
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}
