use sqlx::SqlitePool;

/// Append an audit row. Audit writes must never break the user action that caused
/// them, so callers may log and ignore the error.
pub async fn record_audit(
    pool: &SqlitePool,
    user_id: Option<&str>,
    action: &str,
    target: Option<&str>,
    ip: Option<&str>,
    meta: serde_json::Value,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into audit_log (ts, user_id, action, target, ip, meta) values (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(now)
    .bind(user_id)
    .bind(action)
    .bind(target)
    .bind(ip)
    .bind(meta.to_string())
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub ts: i64,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub action: String,
    pub target: Option<String>,
    pub ip: Option<String>,
    pub meta: String,
}

/// Recent audit rows, newest first, optionally limited to one action.
pub async fn recent(
    pool: &SqlitePool,
    action: Option<&str>,
    limit: i64,
) -> Result<Vec<AuditRow>, sqlx::Error> {
    match action {
        Some(action) if !action.is_empty() => {
            sqlx::query_as(
                "select a.id, a.ts, a.user_id, u.username, a.action, a.target, a.ip, a.meta \
                 from audit_log a left join users u on u.id = a.user_id \
                 where a.action = ?1 order by a.ts desc, a.id desc limit ?2",
            )
            .bind(action)
            .bind(limit)
            .fetch_all(pool)
            .await
        }
        _ => {
            sqlx::query_as(
                "select a.id, a.ts, a.user_id, u.username, a.action, a.target, a.ip, a.meta \
                 from audit_log a left join users u on u.id = a.user_id \
                 order by a.ts desc, a.id desc limit ?1",
            )
            .bind(limit)
            .fetch_all(pool)
            .await
        }
    }
}

pub async fn count_audit(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from audit_log")
        .fetch_one(pool)
        .await
}

pub async fn count_attempts(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from search_attempts")
        .fetch_one(pool)
        .await
}

/// Action names with counts, for the filter menu.
pub async fn action_counts(pool: &SqlitePool) -> Result<Vec<(String, i64)>, sqlx::Error> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("select action, count(*) from audit_log group by action order by 2 desc")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Latest provider attempts across every search, for the activity log.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AttemptRow {
    pub search_id: String,
    pub provider_id: String,
    pub status: String,
    pub http_status: Option<i64>,
    pub latency_ms: i64,
    pub result_count: i64,
    pub error: Option<String>,
    pub ts: i64,
    pub raw_query: String,
}

pub async fn recent_attempts(
    pool: &SqlitePool,
    status: Option<&str>,
    limit: i64,
) -> Result<Vec<AttemptRow>, sqlx::Error> {
    match status {
        Some(status) if !status.is_empty() => {
            sqlx::query_as(
                "select a.search_id, a.provider_id, a.status, a.http_status, a.latency_ms, \
                 a.result_count, a.error, a.ts, s.raw_query \
                 from search_attempts a join searches s on s.id = a.search_id \
                 where a.status = ?1 order by a.ts desc, a.attempt desc limit ?2",
            )
            .bind(status)
            .bind(limit)
            .fetch_all(pool)
            .await
        }
        _ => {
            sqlx::query_as(
                "select a.search_id, a.provider_id, a.status, a.http_status, a.latency_ms, \
                 a.result_count, a.error, a.ts, s.raw_query \
                 from search_attempts a join searches s on s.id = a.search_id \
                 order by a.ts desc, a.attempt desc limit ?1",
            )
            .bind(limit)
            .fetch_all(pool)
            .await
        }
    }
}
