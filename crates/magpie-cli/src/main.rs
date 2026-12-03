use std::path::Path;

use anyhow::Context;
use clap::{Parser, Subcommand};
use magpie_core::Config;
use magpie_web::AppState;

#[derive(Parser)]
#[command(
    name = "magpie",
    version,
    about = "All-in-one, self-hosted OSINT workbench"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the web application (default)
    Serve,
    /// Apply migrations and exit
    Migrate,
    /// Print configuration and database diagnostics
    Doctor,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,magpie_web=debug".into()),
        )
        .init();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => serve().await,
        Command::Migrate => migrate().await,
        Command::Doctor => doctor().await,
    }
}

async fn serve() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    config.ensure_dirs()?;
    let pool = magpie_db::connect(&config.db_path())
        .await
        .context("opening the database")?;

    let interrupted = magpie_db::repo::searches::fail_interrupted(&pool).await?;
    if interrupted > 0 {
        tracing::warn!(count = interrupted, "marked interrupted searches as failed");
    }

    let users = magpie_db::user_count(&pool).await?;
    let setup_token = if users == 0 {
        Some(ensure_setup_token(&config)?)
    } else {
        None
    };

    if let Some(token) = setup_token.as_deref() {
        println!();
        println!("  Magpie first-time setup token: {token}");
        println!("  Open http://{}/setup and paste it.", config.bind);
        println!();
    }

    let keyring_present = config.keyring_path().exists();
    let state = AppState::new(config.clone(), pool.clone(), setup_token, keyring_present)
        .context("building application state")?;
    let app = magpie_web::build_router(state)
        .await
        .context("building the router")?;

    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("binding {}", config.bind))?;

    tracing::info!(
        version = config.version,
        bind = %config.bind,
        data = %config.data_dir.display(),
        keyring = keyring_present,
        "magpie listening"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("serving requests")?;
    pool.close().await;
    Ok(())
}

async fn migrate() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    config.ensure_dirs()?;
    let pool = magpie_db::connect(&config.db_path()).await?;
    let applied: i64 = sqlx::query_scalar("select count(*) from schema_migrations")
        .fetch_one(&pool)
        .await?;
    println!("migrations applied: {applied}");
    println!("database: {}", config.db_path().display());
    pool.close().await;
    Ok(())
}

async fn doctor() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    println!("magpie {}", config.version);
    println!("bind:      {}", config.bind);
    println!("data:      {}", config.data_dir.display());
    println!("database:  {}", config.db_path().display());
    println!("catalog:   {}", config.catalog_dir.display());
    println!("proxy:     {}", config.trust_proxy.as_str());

    if !config.db_path().exists() {
        println!("database:  missing (run `magpie migrate`)");
        return Ok(());
    }

    let pool = magpie_db::connect(&config.db_path()).await?;
    let tables: i64 = sqlx::query_scalar(
        "select count(*) from sqlite_master where type='table' and name not like 'sqlite_%'",
    )
    .fetch_one(&pool)
    .await?;
    let users = magpie_db::user_count(&pool).await?;
    println!("tables:    {tables}");
    println!("users:     {users}");
    println!("keyring:   {}", config.keyring_path().exists());
    println!("setup tok: {}", config.setup_token_path().exists());
    pool.close().await;
    Ok(())
}

/// Reuse the token printed on a previous boot, or create one with 0600 permissions.
fn ensure_setup_token(config: &Config) -> anyhow::Result<String> {
    let path = config.setup_token_path();
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let trimmed = existing.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    let token = magpie_web::routes::generate_setup_token();
    write_private(Path::new(&path), &token)?;
    Ok(token)
}

fn write_private(path: &Path, contents: &str) -> anyhow::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents.as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}
