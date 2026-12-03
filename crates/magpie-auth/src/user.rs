use axum_login::{AuthUser, AuthnBackend, UserId};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::password::{dummy_verify, verify_password};

pub const MAX_FAILURES: i64 = 10;
pub const LOCKOUT_MS: i64 = 30 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Member,
}

impl Role {
    pub fn from_db(value: &str) -> Self {
        match value {
            "member" => Self::Member,
            _ => Self::Admin,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub role: Role,
    pub password_hash: String,
    pub mfa_required: bool,
}

impl From<magpie_db::UserRow> for User {
    fn from(row: magpie_db::UserRow) -> Self {
        Self {
            id: row.id,
            username: row.username,
            display_name: row.display_name,
            role: Role::from_db(&row.role),
            password_hash: row.password_hash,
            mfa_required: row.mfa_required != 0,
        }
    }
}

impl AuthUser for User {
    type Id = String;

    fn id(&self) -> Self::Id {
        self.id.clone()
    }

    /// Changing the password changes this value, which invalidates existing sessions.
    fn session_auth_hash(&self) -> &[u8] {
        self.password_hash.as_bytes()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("account locked")]
    Locked,
    #[error("account disabled")]
    Disabled,
}

#[derive(Clone)]
pub struct Backend {
    pool: SqlitePool,
}

impl Backend {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
}

impl AuthnBackend for Backend {
    type User = User;
    type Credentials = Credentials;
    type Error = AuthError;

    async fn authenticate(
        &self,
        creds: Self::Credentials,
    ) -> Result<Option<Self::User>, Self::Error> {
        let row = magpie_db::find_user_by_username(&self.pool, &creds.username).await?;

        let Some(row) = row else {
            // Unknown user: spend the same time as a real verification (SEC-63).
            dummy_verify(&creds.password);
            return Ok(None);
        };

        if row.disabled_at.is_some() {
            return Err(AuthError::Disabled);
        }
        let now = magpie_core::time::now_ms();
        if let Some(until) = row.locked_until {
            if until > now {
                return Err(AuthError::Locked);
            }
            // The lockout has expired. Clear the old counter so one further
            // mistake does not immediately re-lock the account.
            magpie_db::repo::users::clear_lock(&self.pool, &row.id).await?;
        }

        if !verify_password(&creds.password, &row.password_hash) {
            let failures =
                magpie_db::repo::users::record_login_failure(&self.pool, &row.id).await?;
            if failures >= MAX_FAILURES {
                let until = now + LOCKOUT_MS;
                magpie_db::repo::users::lock_until(&self.pool, &row.id, until).await?;
                tracing::warn!(user = %row.username, "account locked after repeated failures");
            }
            return Ok(None);
        }

        magpie_db::repo::users::record_login_success(&self.pool, &row.id, now, None).await?;
        Ok(Some(row.into()))
    }

    async fn get_user(&self, user_id: &UserId<Self>) -> Result<Option<Self::User>, Self::Error> {
        let row = magpie_db::find_user_by_id(&self.pool, user_id).await?;
        Ok(row.filter(|r| r.disabled_at.is_none()).map(Into::into))
    }
}
