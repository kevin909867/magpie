use sqlx::SqlitePool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub role: String,
    pub password_hash: String,
    pub password_updated_at: i64,
    pub mfa_required: i64,
    pub failed_logins: i64,
    pub locked_until: Option<i64>,
    pub last_login_at: Option<i64>,
    pub last_login_ip: Option<String>,
    pub disabled_at: Option<i64>,
    pub created_at: i64,
}

pub async fn user_count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from users")
        .fetch_one(pool)
        .await
}

pub async fn find_user_by_username(
    pool: &SqlitePool,
    username: &str,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        "select id, username, display_name, role, password_hash, password_updated_at, \
         mfa_required, failed_logins, locked_until, last_login_at, last_login_ip, \
         disabled_at, created_at from users where username = ?1 collate nocase",
    )
    .bind(username)
    .fetch_optional(pool)
    .await
}

pub async fn find_user_by_id(pool: &SqlitePool, id: &str) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        "select id, username, display_name, role, password_hash, password_updated_at, \
         mfa_required, failed_logins, locked_until, last_login_at, last_login_ip, \
         disabled_at, created_at from users where id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn create_user(
    pool: &SqlitePool,
    id: &str,
    username: &str,
    password_hash: &str,
    role: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into users (id, username, role, password_hash, password_updated_at, created_at) \
         values (?1, ?2, ?3, ?4, ?5, ?5)",
    )
    .bind(id)
    .bind(username)
    .bind(role)
    .bind(password_hash)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn record_login_success(
    pool: &SqlitePool,
    id: &str,
    now: i64,
    ip: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update users set failed_logins = 0, locked_until = null, last_login_at = ?2, \
         last_login_ip = ?3 where id = ?1",
    )
    .bind(id)
    .bind(now)
    .bind(ip)
    .execute(pool)
    .await?;
    Ok(())
}

/// Increment the durable failure counter and return the new value.
pub async fn record_login_failure(pool: &SqlitePool, id: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "update users set failed_logins = failed_logins + 1 where id = ?1 \
         returning failed_logins",
    )
    .bind(id)
    .fetch_one(pool)
    .await
}

pub async fn lock_until(pool: &SqlitePool, id: &str, until: i64) -> Result<(), sqlx::Error> {
    sqlx::query("update users set locked_until = ?2 where id = ?1")
        .bind(id)
        .bind(until)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn clear_lock(pool: &SqlitePool, id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("update users set locked_until = null, failed_logins = 0 where id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
