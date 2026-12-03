//! SQLite access layer: connection pool, embedded migrations and repositories.

pub mod pool;
pub mod repo;

pub use pool::{connect, MIGRATOR};
pub use repo::*;

/// Convenience alias for repository results.
pub type DbResult<T> = Result<T, sqlx::Error>;
