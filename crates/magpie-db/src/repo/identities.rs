use sqlx::SqlitePool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IdentityRow {
    pub id: String,
    pub display_name: Option<String>,
    pub kind: String,
    pub record_type: String,
    pub profile: String,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_scan_at: Option<i64>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IdentifierRow {
    pub kind: String,
    pub value: String,
    pub normalized: String,
    pub status: String,
    pub origin: String,
    pub first_seen: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PhotoRow {
    pub id: String,
    pub identity_id: String,
    pub media_type: String,
    pub storage_key: String,
    pub caption: String,
    pub size_bytes: i64,
    pub created_at: i64,
}

#[allow(clippy::too_many_arguments)]
pub async fn create_identity(
    pool: &SqlitePool,
    id: &str,
    display_name: Option<&str>,
    kind: &str,
    record_type: &str,
    profile: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into identities \
         (id, display_name, kind, record_type, profile, created_at, updated_at) \
         values (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
    )
    .bind(id)
    .bind(display_name)
    .bind(kind)
    .bind(record_type)
    .bind(profile)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_identity(pool: &SqlitePool, id: &str) -> Result<Option<IdentityRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, display_name, kind, record_type, profile, status, created_at, updated_at, \
         last_scan_at from identities where id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list_identities(
    pool: &SqlitePool,
    limit: i64,
) -> Result<Vec<IdentityRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, display_name, kind, record_type, profile, status, created_at, updated_at, \
         last_scan_at from identities where status = 'active' \
         order by updated_at desc limit ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn list_identities_by_type(
    pool: &SqlitePool,
    record_type: &str,
    limit: i64,
) -> Result<Vec<IdentityRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, display_name, kind, record_type, profile, status, created_at, updated_at, \
         last_scan_at from identities where status = 'active' and record_type = ?1 \
         order by updated_at desc limit ?2",
    )
    .bind(record_type)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn count_identities(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from identities where status = 'active'")
        .fetch_one(pool)
        .await
}

pub async fn count_by_type(pool: &SqlitePool, record_type: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "select count(*) from identities where status = 'active' and record_type = ?1",
    )
    .bind(record_type)
    .fetch_one(pool)
    .await
}

/// Find the identity that owns a strong or weak identifier.
pub async fn find_by_identifier(
    pool: &SqlitePool,
    kind: &str,
    normalized: &str,
) -> Result<Option<IdentityRow>, sqlx::Error> {
    sqlx::query_as(
        "select i.id, i.display_name, i.kind, i.record_type, i.profile, i.status, \
         i.created_at, i.updated_at, i.last_scan_at \
         from identities i join identity_identifiers ii on ii.identity_id = i.id \
         where ii.kind = ?1 and ii.normalized = ?2 and ii.status != 'rejected' \
         order by (ii.status = 'confirmed') desc, ii.first_seen asc limit 1",
    )
    .bind(kind)
    .bind(normalized)
    .fetch_optional(pool)
    .await
}

pub async fn identifiers(
    pool: &SqlitePool,
    identity_id: &str,
) -> Result<Vec<IdentifierRow>, sqlx::Error> {
    sqlx::query_as(
        "select kind, value, normalized, status, origin, first_seen \
         from identity_identifiers where identity_id = ?1 \
         order by (status = 'confirmed') desc, kind, first_seen",
    )
    .bind(identity_id)
    .fetch_all(pool)
    .await
}

/// Add an identifier. On a strong-identifier uniqueness conflict the owning
/// identity id is returned instead, so the caller can merge evidence.
#[allow(clippy::too_many_arguments)]
pub async fn add_identifier(
    pool: &SqlitePool,
    id: &str,
    identity_id: &str,
    kind: &str,
    value: &str,
    normalized: &str,
    origin: &str,
    now: i64,
) -> Result<Result<(), String>, sqlx::Error> {
    let result = sqlx::query(
        "insert into identity_identifiers \
         (id, identity_id, kind, value, normalized, origin, first_seen, last_seen) \
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
    )
    .bind(id)
    .bind(identity_id)
    .bind(kind)
    .bind(value)
    .bind(normalized)
    .bind(origin)
    .bind(now)
    .execute(pool)
    .await;

    match result {
        Ok(_) => Ok(Ok(())),
        // Strong-identifier uniqueness violation: report the owning identity id.
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            let owner: Option<String> = sqlx::query_scalar(
                "select identity_id from identity_identifiers where kind = ?1 and normalized = ?2 \
                 and status != 'rejected' limit 1",
            )
            .bind(kind)
            .bind(normalized)
            .fetch_optional(pool)
            .await?;
            Ok(Err(owner.unwrap_or_default()))
        }
        Err(e) => Err(e),
    }
}

pub async fn touch(pool: &SqlitePool, id: &str, now: i64) -> Result<(), sqlx::Error> {
    sqlx::query("update identities set updated_at = ?2, last_scan_at = ?2 where id = ?1")
        .bind(id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn add_photo(
    pool: &SqlitePool,
    id: &str,
    identity_id: &str,
    sha256: &str,
    storage_key: &str,
    media_type: &str,
    size_bytes: i64,
    caption: &str,
    created_by: Option<&str>,
    now: i64,
) -> Result<String, sqlx::Error> {
    sqlx::query(
        "insert into identity_photos \
         (id, identity_id, sha256, storage_key, media_type, size_bytes, caption, source, created_at, created_by) \
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'upload', ?8, ?9) \
         on conflict(identity_id, sha256) do update set caption = excluded.caption",
    )
    .bind(id)
    .bind(identity_id)
    .bind(sha256)
    .bind(storage_key)
    .bind(media_type)
    .bind(size_bytes)
    .bind(caption)
    .bind(now)
    .bind(created_by)
    .execute(pool)
    .await?;
    sqlx::query_scalar(
        "select id from identity_photos where identity_id = ?1 and sha256 = ?2 limit 1",
    )
    .bind(identity_id)
    .bind(sha256)
    .fetch_one(pool)
    .await
}

pub async fn photos(pool: &SqlitePool, identity_id: &str) -> Result<Vec<PhotoRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, media_type, storage_key, caption, size_bytes, created_at \
         from identity_photos where identity_id = ?1 and status = 'active' \
         order by created_at desc limit 12",
    )
    .bind(identity_id)
    .fetch_all(pool)
    .await
}

pub async fn latest_photo(
    pool: &SqlitePool,
    identity_id: &str,
) -> Result<Option<PhotoRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, media_type, storage_key, caption, size_bytes, created_at \
         from identity_photos where identity_id = ?1 and status = 'active' \
         order by created_at desc limit 1",
    )
    .bind(identity_id)
    .fetch_optional(pool)
    .await
}

pub async fn get_photo(pool: &SqlitePool, id: &str) -> Result<Option<PhotoRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, identity_id, media_type, storage_key, caption, size_bytes, created_at \
         from identity_photos where id = ?1 and status = 'active'",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}
