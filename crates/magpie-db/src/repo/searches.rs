use sqlx::SqlitePool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SearchRow {
    pub id: String,
    pub identity_id: Option<String>,
    pub case_id: Option<String>,
    pub kind: String,
    pub selector_type: String,
    pub raw_query: String,
    pub normalized: String,
    pub module_id: Option<String>,
    pub provider_id: Option<String>,
    pub status: String,
    pub result_count: Option<i64>,
    pub payload: String,
    pub fingerprint: Option<String>,
    pub created_at: i64,
    pub created_by: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn record_search(
    pool: &SqlitePool,
    id: &str,
    identity_id: Option<&str>,
    case_id: Option<&str>,
    kind: &str,
    selector_type: &str,
    raw_query: &str,
    normalized: &str,
    module_id: Option<&str>,
    provider_id: Option<&str>,
    source_page: &str,
    status: &str,
    created_by: Option<&str>,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into searches (id, identity_id, case_id, kind, selector_type, raw_query, normalized, \
         module_id, provider_id, source_page, status, created_at, created_by) \
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )
    .bind(id)
    .bind(identity_id)
    .bind(case_id)
    .bind(kind)
    .bind(selector_type)
    .bind(raw_query)
    .bind(normalized)
    .bind(module_id)
    .bind(provider_id)
    .bind(source_page)
    .bind(status)
    .bind(now)
    .bind(created_by)
    .execute(pool)
    .await?;
    Ok(())
}

/// Record a typed intake search with its submitted payload and dedup hash.
#[allow(clippy::too_many_arguments)]
pub async fn record_intake(
    pool: &SqlitePool,
    id: &str,
    identity_id: &str,
    record_type: &str,
    raw_query: &str,
    normalized: &str,
    payload: &str,
    fingerprint: &str,
    photo_id: Option<&str>,
    status: &str,
    created_by: Option<&str>,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into searches (id, identity_id, kind, selector_type, raw_query, normalized, \
         payload, fingerprint, photo_id, source_page, status, created_at, created_by) \
         values (?1, ?2, 'intake', ?3, ?4, ?5, ?6, ?7, ?8, 'intake', ?9, ?10, ?11)",
    )
    .bind(id)
    .bind(identity_id)
    .bind(record_type)
    .bind(raw_query)
    .bind(normalized)
    .bind(payload)
    .bind(fingerprint)
    .bind(photo_id)
    .bind(status)
    .bind(now)
    .bind(created_by)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SearchDetailRow {
    pub id: String,
    pub identity_id: Option<String>,
    pub case_id: Option<String>,
    pub kind: String,
    pub selector_type: String,
    pub raw_query: String,
    pub normalized: String,
    pub module_id: Option<String>,
    pub provider_id: Option<String>,
    pub status: String,
    pub result_count: Option<i64>,
    pub attributes: String,
    pub payload: String,
    pub fingerprint: Option<String>,
    pub photo_id: Option<String>,
    pub created_at: i64,
    pub created_by: Option<String>,
}

pub async fn get_search(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<SearchDetailRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, case_id, kind, selector_type, raw_query, normalized, module_id, \
         provider_id, status, result_count, attributes, payload, fingerprint, photo_id, \
         created_at, created_by from searches where id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

/// An identical search (same type and same normalized payload) in this instance.
pub async fn find_duplicate(
    pool: &SqlitePool,
    record_type: &str,
    fingerprint: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select id from searches where selector_type = ?1 and fingerprint = ?2 \
         order by created_at desc limit 1",
    )
    .bind(record_type)
    .bind(fingerprint)
    .fetch_optional(pool)
    .await
}

/// The most recent search for the same subject, used to diff new information.
pub async fn find_subject(
    pool: &SqlitePool,
    record_type: &str,
    normalized: &str,
) -> Result<Option<SearchDetailRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, case_id, kind, selector_type, raw_query, normalized, module_id, \
         provider_id, status, result_count, attributes, payload, fingerprint, photo_id, \
         created_at, created_by from searches \
         where selector_type = ?1 and normalized = ?2 and kind = 'intake' \
         order by created_at desc limit 1",
    )
    .bind(record_type)
    .bind(normalized)
    .fetch_optional(pool)
    .await
}

pub async fn previous_rescan(
    pool: &SqlitePool,
    search_id: &str,
) -> Result<Option<SearchDetailRow>, sqlx::Error> {
    sqlx::query_as(
        "select s.id, s.identity_id, s.case_id, s.kind, s.selector_type, s.raw_query, \
         s.normalized, s.module_id, s.provider_id, s.status, s.result_count, s.attributes, \
         s.payload, s.fingerprint, s.photo_id, s.created_at, s.created_by \
         from searches s join search_links l on l.to_search_id = s.id \
         where l.from_search_id = ?1 and l.relation = 'rescan_of' limit 1",
    )
    .bind(search_id)
    .fetch_optional(pool)
    .await
}

pub async fn list_by_type(
    pool: &SqlitePool,
    record_type: &str,
    limit: i64,
) -> Result<Vec<SearchRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, case_id, kind, selector_type, raw_query, normalized, module_id, \
         provider_id, status, result_count, payload, fingerprint, created_at, created_by \
         from searches where selector_type = ?1 and kind = 'intake' \
         order by created_at desc limit ?2",
    )
    .bind(record_type)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn list_for_identity(
    pool: &SqlitePool,
    identity_id: &str,
    limit: i64,
) -> Result<Vec<SearchRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, case_id, kind, selector_type, raw_query, normalized, module_id, \
         provider_id, status, result_count, payload, fingerprint, created_at, created_by \
         from searches where identity_id = ?1 order by created_at desc limit ?2",
    )
    .bind(identity_id)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn count_by_type(pool: &SqlitePool, record_type: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from searches where selector_type = ?1 and kind = 'intake'")
        .bind(record_type)
        .fetch_one(pool)
        .await
}

/// Mark a queued search as running as soon as a worker picks it up, so the
/// results page can poll one cheap endpoint instead of reloading itself.
pub async fn set_status(pool: &SqlitePool, id: &str, status: &str) -> Result<(), sqlx::Error> {
    sqlx::query("update searches set status = ?2 where id = ?1")
        .bind(id)
        .bind(status)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_outcome(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    result_count: i64,
    attributes: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update searches set status = ?2, result_count = ?3, attributes = ?4 where id = ?1",
    )
    .bind(id)
    .bind(status)
    .bind(result_count)
    .bind(attributes)
    .execute(pool)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn record_attempt(
    pool: &SqlitePool,
    search_id: &str,
    provider_id: &str,
    status: &str,
    http_status: Option<i64>,
    latency_ms: i64,
    result_count: i64,
    error: Option<&str>,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into search_attempts \
         (search_id, provider_id, attempt, status, http_status, latency_ms, result_count, error, ts) \
         values (?1, ?2, (select coalesce(max(attempt), 0) + 1 from search_attempts where search_id = ?1), \
         ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(search_id)
    .bind(provider_id)
    .bind(status)
    .bind(http_status)
    .bind(latency_ms)
    .bind(result_count)
    .bind(error)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Mark searches that a previous process left queued or running as failed, so the
/// results page does not refresh forever after a crash or restart.
pub async fn fail_interrupted(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let result =
        sqlx::query("update searches set status = 'failed' where status in ('queued', 'running')")
            .execute(pool)
            .await?;
    Ok(result.rows_affected())
}

pub async fn list_searches(pool: &SqlitePool, limit: i64) -> Result<Vec<SearchRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, case_id, kind, selector_type, raw_query, normalized, module_id, \
         provider_id, status, result_count, payload, fingerprint, created_at, created_by \
         from searches order by created_at desc limit ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn count_searches(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from searches")
        .fetch_one(pool)
        .await
}

/// Link a search to the search it came from. Idempotent.
pub async fn link_search(
    pool: &SqlitePool,
    id: &str,
    from_search_id: &str,
    to_search_id: &str,
    relation: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert or ignore into search_links (id, from_search_id, to_search_id, relation, created_at) \
         values (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(id)
    .bind(from_search_id)
    .bind(to_search_id)
    .bind(relation)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}
