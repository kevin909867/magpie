use sqlx::SqlitePool;

/// A record linked to another record, with the direction of the link.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LinkedRow {
    pub id: String,
    pub display_name: Option<String>,
    pub record_type: String,
    pub profile: String,
    pub relation: String,
    pub label: String,
    pub direction: String,
}

/// Link two records. Idempotent for the same pair and relation.
#[allow(clippy::too_many_arguments)]
pub async fn link(
    pool: &SqlitePool,
    id: &str,
    from_identity_id: &str,
    to_identity_id: &str,
    relation: &str,
    label: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert or ignore into identity_links \
         (id, from_identity_id, to_identity_id, relation, label, created_at) \
         values (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(id)
    .bind(from_identity_id)
    .bind(to_identity_id)
    .bind(relation)
    .bind(label)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Every link touching a record, in either direction.
pub async fn links(pool: &SqlitePool, identity_id: &str) -> Result<Vec<LinkedRow>, sqlx::Error> {
    sqlx::query_as(
        "select i.id, i.display_name, i.record_type, i.profile, l.relation, l.label, \
         'out' as direction \
         from identity_links l join identities i on i.id = l.to_identity_id \
         where l.from_identity_id = ?1 \
         union all \
         select i.id, i.display_name, i.record_type, i.profile, l.relation, l.label, \
         'in' as direction \
         from identity_links l join identities i on i.id = l.from_identity_id \
         where l.to_identity_id = ?1 \
         order by relation, display_name",
    )
    .bind(identity_id)
    .fetch_all(pool)
    .await
}

/// A saved place with this normalized address, if one exists already.
pub async fn find_place_by_address(
    pool: &SqlitePool,
    normalized: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select i.id from identities i \
         join identity_identifiers ii on ii.identity_id = i.id \
         where i.record_type = 'place' and i.status = 'active' \
         and ii.kind = 'address' and ii.normalized = ?1 \
         order by i.updated_at desc limit 1",
    )
    .bind(normalized)
    .fetch_optional(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn memory_pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "create table identities (id text primary key, display_name text, record_type text, \
             status text, updated_at integer, profile text default '{}')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "create table identity_identifiers (identity_id text, kind text, normalized text)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "create table identity_links (id text primary key, from_identity_id text, \
             to_identity_id text, relation text, label text, created_at integer, \
             unique (from_identity_id, to_identity_id, relation))",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn links_are_bidirectional_and_idempotent() {
        let pool = memory_pool().await;
        for (id, name) in [("p1", "Jane"), ("p2", "12 Example Street")] {
            sqlx::query("insert into identities (id, display_name, record_type, status, updated_at) values (?1, ?2, 'person', 'active', 0)")
                .bind(id)
                .bind(name)
                .execute(&pool)
                .await
                .unwrap();
        }
        link(&pool, "l1", "p1", "p2", "address", "Home", 1)
            .await
            .unwrap();
        link(&pool, "l2", "p1", "p2", "address", "Home", 1)
            .await
            .unwrap();

        let from_person = links(&pool, "p1").await.unwrap();
        assert_eq!(from_person.len(), 1);
        assert_eq!(from_person[0].direction, "out");
        assert_eq!(
            from_person[0].display_name.as_deref(),
            Some("12 Example Street")
        );

        let from_place = links(&pool, "p2").await.unwrap();
        assert_eq!(from_place.len(), 1);
        assert_eq!(from_place[0].direction, "in");
    }
}
