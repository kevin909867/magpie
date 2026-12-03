use sqlx::SqlitePool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CaseRow {
    pub id: String,
    pub title: String,
    pub summary: Option<String>,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub async fn create_case(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    summary: Option<&str>,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into cases (id, title, summary, created_at, updated_at) values (?1, ?2, ?3, ?4, ?4)",
    )
    .bind(id)
    .bind(title)
    .bind(summary)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_cases(pool: &SqlitePool, limit: i64) -> Result<Vec<CaseRow>, sqlx::Error> {
    sqlx::query_as(
        "select id, title, summary, status, created_at, updated_at from cases \
         order by updated_at desc limit ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn count_cases(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("select count(*) from cases")
        .fetch_one(pool)
        .await
}
