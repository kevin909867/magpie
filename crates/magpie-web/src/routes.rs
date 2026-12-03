use std::collections::{BTreeMap, HashSet};

use time::Duration;

use axum::{
    extract::{DefaultBodyLimit, Form, Path, Query, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use axum_login::{login_required, AuthManagerLayerBuilder};
use magpie_auth::{Credentials, Keyring};
use magpie_core::selector;
use serde::Deserialize;
use subtle::ConstantTimeEq;
use tower_http::{compression::CompressionLayer, services::ServeDir, trace::TraceLayer};
use tower_sessions::{cookie::SameSite, Expiry, SessionManagerLayer};
use tower_sessions_sqlx_store::SqliteStore;

use crate::{
    error::WebError,
    state::AppState,
    ui,
    views::{self, CaseView},
};

pub type AuthBackend = magpie_auth::Backend;
pub type AuthSession = axum_login::AuthSession<AuthBackend>;

const CSP: &str = "default-src 'self'; img-src 'self' data: https:; style-src 'self'; \
                   script-src 'self'; connect-src 'self'; object-src 'none'; frame-src 'none'; \
                   frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

pub async fn build_router(state: AppState) -> anyhow::Result<Router> {
    let store = SqliteStore::new(state.pool.clone());
    store.migrate().await?;

    let session_layer = SessionManagerLayer::new(store)
        .with_name("magpie_session")
        .with_same_site(SameSite::Lax)
        .with_secure(state.config.secure_cookies())
        .with_expiry(Expiry::OnInactivity(Duration::hours(8)));

    let backend = AuthBackend::new(state.pool.clone());
    let auth_layer = AuthManagerLayerBuilder::new(backend, session_layer).build();

    let protected = Router::new()
        .route("/", get(home))
        .route("/search", get(crate::intake::intake_page))
        .route("/intake", post(crate::intake::intake_submit))
        .route("/browse/{record_type}", get(crate::intake::browse_page))
        .route("/photos/{id}", get(crate::intake::photo))
        .route("/investigate", post(investigate))
        .route("/cases", get(cases_page).post(create_case))
        .route("/identities", get(identities_redirect))
        .route("/identities/{id}", get(crate::intake::identity_page))
        .route("/searches", get(searches_page))
        .route("/searches/{id}", get(search_page))
        .route("/api/searches/{id}/status", get(search_status))
        .route("/logs", get(logs_page))
        .route("/searches/{id}/rescan", post(crate::intake::rescan))
        .route("/settings", get(settings_page).post(update_settings))
        .route(
            "/settings/providers",
            get(providers_page).post(update_provider),
        )
        .route("/lock", post(lock_instance))
        .route("/logout", post(logout))
        .route_layer(login_required!(AuthBackend, login_url = "/login"));

    let public = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/api/version", get(version))
        .route("/setup", get(setup_page).post(setup_submit))
        .route("/login", get(login_page).post(login_submit))
        .route("/unlock", get(unlock_page).post(unlock_submit));

    // Uploads need room for a photo; everything else still goes through the
    // same cap, which is small enough to keep form parsing bounded.
    let upload_limit = (state.config.max_upload_mb.clamp(1, 50) as usize) * 1024 * 1024;

    let app = Router::new()
        .merge(protected)
        .merge(public)
        .layer(DefaultBodyLimit::max(upload_limit))
        .layer(middleware::from_fn(same_origin))
        .layer(middleware::from_fn(security_headers))
        .layer(auth_layer)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    // Static assets skip the session/auth stack: they are public, immutable for
    // a day and cached, so navigation never waits on them.
    let assets = Router::new()
        .nest_service("/static", ServeDir::new(static_dir()))
        .layer(middleware::from_fn(static_cache))
        .layer(CompressionLayer::new());

    Ok(app.merge(assets))
}

fn static_dir() -> String {
    std::env::var("MAGPIE_STATIC").unwrap_or_else(|_| "static".into())
}

async fn static_cache(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    if response.status().is_success() {
        // Assets are revalidated on each navigation. The bundle is small, and a
        // stale stylesheet would otherwise survive a deploy for a day.
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    response
}

// ---------------------------------------------------------------------------
// Middleware
// ---------------------------------------------------------------------------

async fn security_headers(req: Request, next: Next) -> Response {
    let is_static = req.uri().path().starts_with("/static/");
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=(), usb=()"),
    );
    headers.insert(
        "cross-origin-opener-policy",
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        "x-permitted-cross-domain-policies",
        HeaderValue::from_static("none"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    if !is_static {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

/// CSRF defence for browsers: reject cross-site mutations before any handler runs.
async fn same_origin(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    if matches!(method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }

    let headers = req.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() {
        return (StatusCode::FORBIDDEN, "missing host").into_response();
    }

    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let origin_host = origin
            .split("://")
            .nth(1)
            .unwrap_or("")
            .split('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if !host.is_empty() && origin_host != host {
            return (StatusCode::FORBIDDEN, "cross-origin request rejected").into_response();
        }
    } else if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        if !matches!(site, "same-origin" | "none") {
            return (StatusCode::FORBIDDEN, "cross-site request rejected").into_response();
        }
    }

    next.run(req).await
}

// ---------------------------------------------------------------------------
// Health
// ---------------------------------------------------------------------------

async fn healthz(State(state): State<AppState>) -> Response {
    let db_ok = sqlx::query_scalar::<_, i64>("select 1")
        .fetch_one(&state.pool)
        .await
        .is_ok();
    let body = serde_json::json!({
        "ok": db_ok,
        "version": state.config.version,
        "db": if db_ok { "ok" } else { "error" },
        "locked": state.needs_unlock().await,
        "uptime_s": state.uptime_seconds(),
    });
    let status = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, axum::Json(body)).into_response()
}

async fn readyz(State(state): State<AppState>) -> Response {
    let ready = sqlx::query_scalar::<_, i64>("select count(*) from schema_migrations")
        .fetch_one(&state.pool)
        .await
        .is_ok();
    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, axum::Json(serde_json::json!({ "ready": ready }))).into_response()
}

async fn version(State(state): State<AppState>) -> Response {
    axum::Json(serde_json::json!({
        "name": "magpie",
        "version": state.config.version,
        "license": "AGPL-3.0",
    }))
    .into_response()
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

async fn setup_page(State(state): State<AppState>) -> Result<Response, WebError> {
    if magpie_db::user_count(&state.pool).await? > 0 {
        return Ok(Redirect::to("/login").into_response());
    }
    Ok(html(ui::auth::setup(ui::auth::SetupData {
        error: String::new(),
    })))
}

#[derive(Deserialize)]
struct SetupForm {
    token: String,
    username: String,
    password: String,
    confirm: String,
}

async fn setup_submit(
    State(state): State<AppState>,
    Form(form): Form<SetupForm>,
) -> Result<Response, WebError> {
    if magpie_db::user_count(&state.pool).await? > 0 {
        return Ok(Redirect::to("/login").into_response());
    }

    let Some(expected) = state.setup_token.as_deref() else {
        return Ok(Redirect::to("/login").into_response());
    };
    if form.token.trim().len() > 128 || !constant_time_eq(form.token.trim(), expected) {
        return Ok(html(ui::auth::setup(ui::auth::SetupData {
            error: "Invalid setup token.".into(),
        })));
    }

    let username = form.username.trim();
    if username.len() < 2
        || username.len() > 64
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Ok(html(ui::auth::setup(ui::auth::SetupData {
            error: "Username: 2 to 64 letters, digits, dot, underscore or hyphen.".into(),
        })));
    }
    if form.password.len() < 12 {
        return Ok(html(ui::auth::setup(ui::auth::SetupData {
            error: "Password must be at least 12 characters.".into(),
        })));
    }
    if form.password.len() > 1024 {
        return Ok(html(ui::auth::setup(ui::auth::SetupData {
            error: "Password is too long (1024 characters maximum).".into(),
        })));
    }
    if form.password != form.confirm {
        return Ok(html(ui::auth::setup(ui::auth::SetupData {
            error: "Passwords do not match.".into(),
        })));
    }

    let now = magpie_core::time::now_ms();
    let id = magpie_core::ids::new_id();
    let hash = magpie_auth::password::hash_password(&form.password)?;
    magpie_db::create_user(&state.pool, &id, username, &hash, "admin", now).await?;

    let (keyring, dek, recovery) =
        Keyring::create(&form.password, magpie_auth::KdfParams::default(), now)?;
    keyring.save(&state.config.keyring_path())?;
    state.unlock_with(dek).await;

    let _ = std::fs::remove_file(state.config.setup_token_path());
    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&id),
        "setup_completed",
        Some(state.config.version),
        None,
        serde_json::json!({ "recovery_key_issued": true }),
        now,
    )
    .await;

    tracing::info!("instance set up for {username}; recovery key (store this now): {recovery}");

    Ok(Redirect::to("/login?setup=1").into_response())
}

// ---------------------------------------------------------------------------
// Login / unlock / logout
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct NextQuery {
    next: Option<String>,
    setup: Option<String>,
}

async fn login_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Query(q): Query<NextQuery>,
) -> Result<Response, WebError> {
    if auth_session.user().await.is_some() {
        return Ok(Redirect::to("/").into_response());
    }
    let setup_required = magpie_db::user_count(&state.pool).await? == 0;
    Ok(html(ui::auth::login(ui::auth::LoginData {
        error: String::new(),
        notice: if q.setup.as_deref() == Some("1") {
            "Account created.".into()
        } else {
            String::new()
        },
        next: safe_next(q.next),
        setup_required,
    })))
}

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
    #[serde(default)]
    next: String,
}

async fn login_submit(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Form(form): Form<LoginForm>,
) -> Result<Response, WebError> {
    let username = form.username.trim();
    if username.is_empty()
        || username.len() > 64
        || form.password.is_empty()
        || form.password.len() > 1024
    {
        let setup_required = magpie_db::user_count(&state.pool).await? == 0;
        return Ok(html(ui::auth::login(ui::auth::LoginData {
            error: "Incorrect username or password.".into(),
            notice: String::new(),
            next: safe_next(Some(form.next)),
            setup_required,
        })));
    }
    let creds = Credentials {
        username: username.to_string(),
        password: form.password.clone(),
    };

    let user = match auth_session.authenticate(creds).await {
        Ok(Some(user)) => user,
        Ok(None) | Err(_) => {
            let setup_required = magpie_db::user_count(&state.pool).await? == 0;
            return Ok(html(ui::auth::login(ui::auth::LoginData {
                error: "Incorrect username or password.".into(),
                notice: String::new(),
                next: safe_next(Some(form.next)),
                setup_required,
            })));
        }
    };

    auth_session
        .login(&user)
        .await
        .map_err(|e| WebError::Internal(anyhow::anyhow!("session login failed: {e}")))?;

    // A successful password verification also unwraps the data key.
    if let Some(keyring) = Keyring::load(&state.config.keyring_path())? {
        match keyring.unlock(&form.password) {
            Ok(dek) => state.unlock_with(dek).await,
            Err(e) => tracing::warn!(error = %e, "keyring did not unlock after login"),
        }
    }

    let now = magpie_core::time::now_ms();
    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "login",
        None,
        None,
        serde_json::json!({ "username": user.username }),
        now,
    )
    .await;

    Ok(Redirect::to(&safe_next(Some(form.next))).into_response())
}

async fn unlock_page(State(state): State<AppState>) -> Result<Response, WebError> {
    if !state.needs_unlock().await {
        return Ok(Redirect::to("/").into_response());
    }
    Ok(html(ui::auth::unlock(ui::auth::UnlockData {
        error: String::new(),
    })))
}

#[derive(Deserialize)]
struct UnlockForm {
    secret: String,
    #[serde(default)]
    recovery: Option<String>,
}

async fn unlock_submit(
    State(state): State<AppState>,
    Form(form): Form<UnlockForm>,
) -> Result<Response, WebError> {
    let now = magpie_core::time::now_ms();
    if state.unlock_is_locked(now).await {
        return Err(WebError::RateLimited(
            "Too many attempts. Try again in 15 minutes.".into(),
        ));
    }
    let Some(keyring) = Keyring::load(&state.config.keyring_path())? else {
        return Ok(Redirect::to("/").into_response());
    };
    let secret = form.secret.trim();
    if secret.is_empty() || secret.len() > 256 {
        return Ok(html(ui::auth::unlock(ui::auth::UnlockData {
            error: "Incorrect secret.".into(),
        })));
    }
    let result = if form.recovery.is_some() {
        keyring.unlock_recovery(secret)
    } else {
        keyring.unlock(secret)
    };

    match result {
        Ok(dek) => {
            state.clear_unlock_failures().await;
            state.unlock_with(dek).await;
            Ok(Redirect::to("/").into_response())
        }
        Err(_) => {
            state.record_unlock_failure(now).await;
            Ok(html(ui::auth::unlock(ui::auth::UnlockData {
                error: "Incorrect secret.".into(),
            })))
        }
    }
}

async fn lock_instance(State(state): State<AppState>) -> Result<Redirect, WebError> {
    state.lock().await;
    Ok(Redirect::to("/unlock"))
}

async fn logout(auth_session: AuthSession) -> Result<Redirect, WebError> {
    auth_session
        .logout()
        .await
        .map_err(|e| WebError::Internal(anyhow::anyhow!("logout failed: {e}")))?;
    Ok(Redirect::to("/login"))
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

async fn home(
    auth_session: AuthSession,
    State(state): State<AppState>,
) -> Result<Redirect, WebError> {
    if auth_session.user().await.is_none() {
        return Ok(Redirect::to("/login"));
    }
    if state.needs_unlock().await {
        return Ok(Redirect::to("/unlock"));
    }
    Ok(Redirect::to("/search"))
}

// ---------------------------------------------------------------------------
// Quick investigation + ledger
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct InvestigateForm {
    q: String,
}

async fn investigate(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Form(form): Form<InvestigateForm>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let raw = form.q.trim();
    if raw.is_empty() {
        return Err(WebError::BadRequest("Enter a query.".into()));
    }
    if raw.len() > 512 {
        return Err(WebError::BadRequest(
            "Query is too long (512 characters maximum).".into(),
        ));
    }

    let kind = selector::detect(raw);
    let normalized = selector::normalize(kind, raw);
    let now = magpie_core::time::now_ms();

    let mut identity_id: Option<String> = None;
    if selector::identity_capable(kind) {
        let existing = magpie_db::repo::identities::find_by_identifier(
            &state.pool,
            kind.as_str(),
            &normalized,
        )
        .await?;

        let identity = match existing {
            Some(row) => row,
            None => {
                let id = magpie_core::ids::new_id();
                let display = if matches!(kind, selector::SelectorType::Name) {
                    Some(raw)
                } else {
                    None
                };
                let record = record_for_selector(kind);
                magpie_db::repo::identities::create_identity(
                    &state.pool,
                    &id,
                    display,
                    record.identity_kind(),
                    record.slug(),
                    "{}",
                    now,
                )
                .await?;
                magpie_db::repo::identities::get_identity(&state.pool, &id)
                    .await?
                    .ok_or(WebError::NotFound)?
            }
        };

        match magpie_db::repo::identities::add_identifier(
            &state.pool,
            &magpie_core::ids::new_id(),
            &identity.id,
            kind.as_str(),
            raw,
            &normalized,
            "user",
            now,
        )
        .await?
        {
            Ok(()) => identity_id = Some(identity.id),
            Err(owner) if !owner.is_empty() => identity_id = Some(owner),
            Err(_) => identity_id = Some(identity.id),
        }
    }

    let search_id = magpie_core::ids::new_id();
    magpie_db::repo::searches::record_search(
        &state.pool,
        &search_id,
        identity_id.as_deref(),
        None,
        "quick",
        kind.as_str(),
        raw,
        &normalized,
        None,
        None,
        "home",
        "queued",
        Some(&user.id),
        now,
    )
    .await?;

    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "search_queued",
        Some(&search_id),
        None,
        serde_json::json!({ "query": raw, "selector_type": kind.as_str() }),
        now,
    )
    .await;

    let engine = state.search.clone();
    let pool = state.pool.clone();
    let task_id = search_id.clone();
    let task_query = normalized.clone();
    tokio::spawn(async move {
        let _ = magpie_db::repo::searches::set_status(&pool, &task_id, "running").await;
        let disabled: HashSet<String> = magpie_db::repo::providers::disabled_ids(&pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();
        let outcome = engine.run_filtered(kind, &task_query, &disabled).await;
        let finished = magpie_core::time::now_ms();
        for attempt in &outcome.attempts {
            if let Err(error) = magpie_db::repo::searches::record_attempt(
                &pool,
                &task_id,
                &attempt.provider,
                &attempt.status,
                attempt.http_status.map(i64::from),
                attempt.latency_ms,
                attempt.result_count,
                attempt.error.as_deref(),
                finished,
            )
            .await
            {
                tracing::warn!(%error, search = %task_id, "could not record a search attempt");
            }
        }
        let attributes = serde_json::to_string(&outcome).unwrap_or_else(|error| {
            tracing::warn!(%error, search = %task_id, "could not serialise search results");
            "{}".into()
        });
        if let Err(error) = magpie_db::repo::searches::update_outcome(
            &pool,
            &task_id,
            outcome.verdict(),
            outcome.result_count(),
            &attributes,
        )
        .await
        {
            tracing::warn!(%error, search = %task_id, "could not finish the search");
        }
    });

    Ok(Redirect::to(&format!("/searches/{search_id}")).into_response())
}

// ---------------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------------

async fn cases_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let cases = magpie_db::repo::cases::list_cases(&state.pool, 100)
        .await?
        .into_iter()
        .map(|c| CaseView {
            short: views::short_id(&c.id),
            id: c.id,
            title: c.title,
            status: c.status,
            when: views::when(c.updated_at),
        })
        .collect();

    Ok(html(ui::data::cases(ui::data::CasesData {
        user: user.username,
        cases,
    })))
}

#[derive(Deserialize)]
struct NewCaseForm {
    title: String,
}

async fn create_case(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Form(form): Form<NewCaseForm>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let title = form.title.trim();
    if title.is_empty() || title.len() > 200 {
        return Err(WebError::BadRequest(
            "Case title must be 1 to 200 characters.".into(),
        ));
    }
    let now = magpie_core::time::now_ms();
    let id = magpie_core::ids::new_id();
    magpie_db::repo::cases::create_case(&state.pool, &id, title, None, now).await?;
    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "case_created",
        Some(&id),
        None,
        serde_json::json!({ "title": title }),
        now,
    )
    .await;
    Ok(Redirect::to("/cases").into_response())
}

// ---------------------------------------------------------------------------
// Identities and ledger
// ---------------------------------------------------------------------------

/// The separate identities list was folded into the Identity record type, so
/// old links and bookmarks land on the same page as the sidebar entry.
async fn identities_redirect() -> Redirect {
    Redirect::permanent("/browse/person")
}

async fn searches_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let searches = magpie_db::repo::searches::list_searches(&state.pool, 200)
        .await?
        .iter()
        .map(views::search_view)
        .collect();
    Ok(html(ui::search::ledger(ui::search::LedgerData {
        user: user.username,
        searches,
    })))
}

#[derive(Deserialize, Default)]
struct DetailQuery {
    duplicate: Option<String>,
}

/// Cheap status endpoint for the results page. The browser polls this until the
/// search finishes, then swaps the page in place instead of reloading.
async fn search_status(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if auth_session.user().await.is_none() {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": "sign in required" })),
        )
            .into_response();
    }
    match magpie_db::repo::searches::get_search(&state.pool, &id).await {
        Ok(Some(row)) => {
            let running = matches!(row.status.as_str(), "queued" | "running");
            axum::Json(serde_json::json!({
                "id": row.id,
                "status": row.status,
                "running": running,
                "result_count": row.result_count.unwrap_or(0),
                "finished_at": if running { 0 } else { row.created_at },
            }))
            .into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({ "error": "search not found" })),
        )
            .into_response(),
        Err(error) => {
            tracing::warn!(%error, "could not read search status");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "error": "could not read status" })),
            )
                .into_response()
        }
    }
}

#[derive(Deserialize, Default)]
struct LogsQuery {
    action: Option<String>,
    attempt_status: Option<String>,
}

async fn logs_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Query(query): Query<LogsQuery>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    if state.needs_unlock().await {
        return Ok(Redirect::to("/unlock").into_response());
    }
    let action_filter = query.action.unwrap_or_default();
    let attempt_filter = query.attempt_status.unwrap_or_default();
    let actions = magpie_db::repo::audit::action_counts(&state.pool).await?;
    let total_audit = magpie_db::repo::audit::count_audit(&state.pool).await?;
    let total_attempts = magpie_db::repo::audit::count_attempts(&state.pool).await?;
    let audit = magpie_db::repo::audit::recent(
        &state.pool,
        (!action_filter.is_empty()).then_some(action_filter.as_str()),
        300,
    )
    .await?
    .into_iter()
    .map(|row| ui::logs::AuditEntry {
        id: row.id,
        action_label: ui::logs::action_label(&row.action),
        icon: ui::logs::action_icon(&row.action),
        action: row.action,
        who: row.username.unwrap_or_else(|| "System".into()),
        target: row.target.unwrap_or_default(),
        when: views::when(row.ts),
        meta: ui::logs::visible_meta(&row.meta),
    })
    .collect();
    let attempts = magpie_db::repo::audit::recent_attempts(
        &state.pool,
        (!attempt_filter.is_empty()).then_some(attempt_filter.as_str()),
        300,
    )
    .await?
    .into_iter()
    .map(|row| ui::logs::AttemptEntry {
        search_id: row.search_id,
        query: row.raw_query,
        provider: row.provider_id,
        status: row.status,
        http_status: row
            .http_status
            .map(|code| code.to_string())
            .unwrap_or_default(),
        latency: if row.latency_ms >= 1000 {
            format!("{:.1} s", row.latency_ms as f64 / 1000.0)
        } else {
            format!("{} ms", row.latency_ms)
        },
        results: row.result_count.to_string(),
        error: row.error.unwrap_or_default(),
        when: views::when(row.ts),
    })
    .collect();

    Ok(html(ui::logs::page(ui::logs::LogsData {
        user: user.username,
        actions,
        action_filter,
        attempt_filter,
        audit,
        attempts,
        total_audit,
        total_attempts,
    })))
}

async fn search_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<DetailQuery>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    if state.needs_unlock().await {
        return Ok(Redirect::to("/unlock").into_response());
    }
    let Some(row) = magpie_db::repo::searches::get_search(&state.pool, &id).await? else {
        return Err(WebError::NotFound);
    };
    let outcome: magpie_search::Outcome = serde_json::from_str(&row.attributes).unwrap_or_default();
    let mut detail = views::search_detail(&row, &outcome);

    if let Some(identity_id) = row.identity_id.as_deref() {
        if let Some(identity) =
            magpie_db::repo::identities::get_identity(&state.pool, identity_id).await?
        {
            detail.identity_name = identity
                .display_name
                .unwrap_or_else(|| views::short_id(&identity.id));
            detail.identity_type =
                magpie_core::intake::RecordKind::from_slug(&identity.record_type)
                    .map(|kind| kind.label().to_string())
                    .unwrap_or_default();
        }
    }

    if row.kind == "intake" {
        if let Some(previous) =
            magpie_db::repo::searches::previous_rescan(&state.pool, &row.id).await?
        {
            detail.changes = changed_fields(&row.payload, &previous.payload, &row.selector_type);
            detail.previous_label = format!("Previous scan / {}", views::when(previous.created_at));
            detail.previous_id = Some(previous.id);
        }
    }
    detail.duplicate = query.duplicate.as_deref() == Some("1");

    Ok(html(ui::search::detail(ui::search::DetailData {
        user: user.username,
        search: detail,
    })))
}

fn changed_fields(current: &str, previous: &str, record: &str) -> Vec<views::PayloadChange> {
    let current: BTreeMap<String, String> = serde_json::from_str(current).unwrap_or_default();
    let previous: BTreeMap<String, String> = serde_json::from_str(previous).unwrap_or_default();
    let kind = magpie_core::intake::RecordKind::from_slug(record);
    current
        .iter()
        .filter(|(key, value)| key.as_str() != "photo" && previous.get(*key) != Some(*value))
        .map(|(key, value)| views::PayloadChange {
            label: match kind {
                Some(kind) => magpie_core::intake::field_label(kind, key),
                None => key.replace('_', " "),
            },
            previous: previous.get(key).cloned().unwrap_or_else(|| "None".into()),
            current: value.clone(),
        })
        .collect()
}

fn record_for_selector(kind: selector::SelectorType) -> magpie_core::intake::RecordKind {
    use magpie_core::intake::RecordKind;
    match kind {
        selector::SelectorType::Email => RecordKind::Email,
        selector::SelectorType::Phone => RecordKind::Phone,
        selector::SelectorType::Username => RecordKind::Username,
        selector::SelectorType::Organization => RecordKind::Organization,
        selector::SelectorType::CryptoAddress => RecordKind::Crypto,
        _ => RecordKind::Person,
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct SavedQuery {
    saved: Option<String>,
}

async fn settings_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Query(q): Query<SavedQuery>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let timezone = magpie_db::repo::settings::get_setting(&state.pool, "timezone")
        .await?
        .unwrap_or_else(|| state.config.default_timezone.clone());
    let zone = magpie_core::greeting::resolve_zone(&timezone);
    let uptime = state.uptime_seconds();
    let disabled: HashSet<String> = magpie_db::repo::providers::disabled_ids(&state.pool)
        .await?
        .into_iter()
        .collect();
    let providers_total = magpie_search::PROVIDERS.len();
    let providers_enabled = magpie_search::PROVIDERS
        .iter()
        .filter(|provider| !disabled.contains(provider.id))
        .count();

    Ok(html(ui::settings::page(ui::settings::SettingsData {
        user: user.username,
        timezone,
        zone: zone.tz.name().to_string(),
        version: state.config.version.to_string(),
        unlocked: state.is_unlocked().await,
        uptime: format!("{}m", uptime / 60),
        saved: q.saved.is_some(),
        providers_enabled,
        providers_total,
    })))
}

async fn providers_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Query(q): Query<SavedQuery>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let disabled: HashSet<String> = magpie_db::repo::providers::disabled_ids(&state.pool)
        .await?
        .into_iter()
        .collect();
    let groups = magpie_search::registry::grouped()
        .into_iter()
        .map(|(group, providers)| {
            let rows = providers
                .into_iter()
                .map(|provider| ui::settings::ProviderRow {
                    id: provider.id,
                    label: provider.label,
                    description: provider.description,
                    enabled: !disabled.contains(provider.id),
                })
                .collect();
            (group, rows)
        })
        .collect();

    Ok(html(ui::settings::providers(ui::settings::ProvidersData {
        user: user.username,
        groups,
        saved: q.saved.is_some(),
    })))
}

#[derive(Deserialize)]
struct ProviderForm {
    provider: String,
    enabled: String,
}

async fn update_provider(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Form(form): Form<ProviderForm>,
) -> Result<Redirect, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login"));
    };
    let Some(provider) = magpie_search::registry::by_id(&form.provider) else {
        return Err(WebError::BadRequest("Unknown provider.".into()));
    };
    let enabled = match form.enabled.as_str() {
        "1" => true,
        "0" => false,
        _ => return Err(WebError::BadRequest("Invalid provider state.".into())),
    };
    let now = magpie_core::time::now_ms();
    magpie_db::repo::providers::set_enabled(&state.pool, provider.id, enabled, now).await?;
    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "settings_changed",
        Some(&format!("provider:{}", provider.id)),
        None,
        serde_json::json!({ "enabled": enabled }),
        now,
    )
    .await;
    Ok(Redirect::to("/settings/providers?saved=1"))
}

#[derive(Deserialize)]
struct SettingsForm {
    timezone: String,
}

async fn update_settings(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Form(form): Form<SettingsForm>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let tz = form.timezone.trim();
    if !tz.eq_ignore_ascii_case("inherit") && tz.parse::<chrono_tz::Tz>().is_err() {
        return Err(WebError::BadRequest(
            "Use an IANA timezone or inherit.".into(),
        ));
    }
    let now = magpie_core::time::now_ms();
    magpie_db::repo::settings::set_setting(&state.pool, "timezone", tz, now).await?;
    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "settings_changed",
        Some("timezone"),
        None,
        serde_json::json!({ "value": tz }),
        now,
    )
    .await;
    Ok(Redirect::to("/settings?saved=1").into_response())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn html(body: String) -> Response {
    Html(body).into_response()
}

fn safe_next(next: Option<String>) -> String {
    match next {
        Some(n)
            if n.starts_with('/')
                && !n.starts_with("//")
                && !n.contains('\\')
                && !n.chars().any(char::is_control) =>
        {
            n
        }
        _ => "/".into(),
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.as_bytes().ct_eq(b.as_bytes()).into()
}

/// Generate a setup token: 32 hex characters from the OS CSPRNG.
pub fn generate_setup_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_stay_local() {
        assert_eq!(safe_next(Some("/cases".into())), "/cases");
        assert_eq!(safe_next(Some("https://evil.example".into())), "/");
        assert_eq!(safe_next(Some("//evil.example".into())), "/");
        assert_eq!(safe_next(Some("/\\evil".into())), "/");
        assert_eq!(safe_next(None), "/");
    }

    #[test]
    fn token_comparison_is_exact() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "ab"));
    }

    #[test]
    fn setup_tokens_are_random_hex() {
        let a = generate_setup_token();
        let b = generate_setup_token();
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
