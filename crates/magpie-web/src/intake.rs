//! Typed intake, per-type history, identity detail and photo serving.

use std::collections::{BTreeMap, HashSet};

use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderValue},
    response::{Html, IntoResponse, Redirect, Response},
};
use magpie_core::intake::{self, RecordKind, Values};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    error::WebError,
    routes::AuthSession,
    state::AppState,
    ui::{self, browse::BrowseData, identity::IdentityData, intake::IntakeData},
    views,
};

const MAX_PHOTO_BYTES: usize = 10 * 1024 * 1024;

#[derive(Deserialize, Default)]
pub struct IntakeQuery {
    #[serde(rename = "type")]
    record_type: Option<String>,
    identity: Option<String>,
}

pub async fn intake_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Query(query): Query<IntakeQuery>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    if state.needs_unlock().await {
        return Ok(Redirect::to("/unlock").into_response());
    }
    let kind = query
        .record_type
        .as_deref()
        .and_then(RecordKind::from_slug)
        .unwrap_or(RecordKind::Person);
    let mut values = Values::new();
    let mut selected = None;
    if let Some(identity_id) = query.identity.as_deref() {
        if let Some(row) =
            magpie_db::repo::identities::get_identity(&state.pool, identity_id).await?
        {
            if row.record_type == kind.slug() {
                values = serde_json::from_str(&row.profile).unwrap_or_default();
                selected = Some(row.id);
            }
        }
    }
    render_intake(&state, &user.username, kind, values, selected, "").await
}

async fn render_intake(
    state: &AppState,
    user: &str,
    kind: RecordKind,
    values: Values,
    selected: Option<String>,
    error: impl Into<String>,
) -> Result<Response, WebError> {
    let identities =
        magpie_db::repo::identities::list_identities_by_type(&state.pool, kind.slug(), 200)
            .await?
            .into_iter()
            .map(|row| {
                (
                    row.id,
                    row.display_name
                        .unwrap_or_else(|| format!("Unnamed {}", kind.label().to_lowercase())),
                )
            })
            .collect();
    Ok(Html(ui::intake::page(IntakeData {
        user: user.to_string(),
        kind,
        values,
        identities,
        selected_identity: selected,
        error: error.into(),
        max_upload_mb: state.config.max_upload_mb.min(10),
    }))
    .into_response())
}

pub async fn intake_submit(
    auth_session: AuthSession,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    if state.needs_unlock().await {
        return Ok(Redirect::to("/unlock").into_response());
    }

    let mut raw: BTreeMap<String, String> = BTreeMap::new();
    let mut record_type = String::new();
    let mut selected_id = String::new();
    let mut photo: Option<(Vec<u8>, &'static str)> = None;
    let mut photo_url = String::new();
    let mut photo_error: Option<String> = None;

    loop {
        let field = multipart
            .next_field()
            .await
            .map_err(|error| WebError::BadRequest(format!("Could not read the upload: {error}")))?;
        let Some(field) = field else { break };
        let name = field.name().unwrap_or_default().to_string();
        if name == "photo" {
            let bytes = field.bytes().await.map_err(|error| {
                WebError::BadRequest(format!("Could not read the photo: {error}"))
            })?;
            if bytes.is_empty() {
                continue;
            }
            if bytes.len() > MAX_PHOTO_BYTES {
                photo_error = Some("Photo is too large (10 MB maximum).".into());
                continue;
            }
            match image_mime(&bytes) {
                Some(mime) => photo = Some((bytes.to_vec(), mime)),
                None => {
                    photo_error = Some("Photo must be a JPEG, PNG, WebP or GIF image.".into());
                }
            }
        } else {
            let text = field.text().await.map_err(|error| {
                WebError::BadRequest(format!("Could not read a field: {error}"))
            })?;
            match name.as_str() {
                "record_type" => record_type = text,
                "identity_id" => selected_id = text,
                "photo_url" => photo_url = text.trim().to_string(),
                _ => {
                    if let Some(key) = name.strip_prefix("field_") {
                        raw.insert(key.to_string(), text);
                    }
                }
            }
        }
    }

    let Some(kind) = RecordKind::from_slug(&record_type) else {
        return Err(WebError::BadRequest("Unknown record type.".into()));
    };
    let mut values = intake::clean(kind, raw);
    let selected =
        (!selected_id.trim().is_empty() && selected_id.trim() != "new").then_some(selected_id);

    if let Some(message) = photo_error {
        return render_intake(&state, &user.username, kind, values, selected, message).await;
    }
    if !photo_url.is_empty() {
        if !is_http_url(&photo_url) {
            return render_intake(
                &state,
                &user.username,
                kind,
                values,
                selected,
                "The image URL must be a full http or https address.",
            )
            .await;
        }
        // `photo` is a known field for every record kind, and it is excluded
        // from profile and payload rendering. Storing the URL there keeps it
        // with the search so a rescan can use it again.
        values.insert("photo".into(), photo_url.clone());
    }

    for field in kind.fields() {
        if field.required
            && field.kind != intake::FieldKind::Image
            && !values.contains_key(field.key)
        {
            let message = format!("\"{}\" is required.", field.label);
            return render_intake(&state, &user.username, kind, values, selected, message).await;
        }
    }
    if kind == RecordKind::Image && photo.is_none() && photo_url.is_empty() {
        return render_intake(
            &state,
            &user.username,
            kind,
            values,
            selected,
            "The Image record type needs a photo upload or an image URL.",
        )
        .await;
    }

    let now = magpie_core::time::now_ms();
    let photo_hash = photo.as_ref().map(|(bytes, _)| hex_digest(bytes));
    let url_hash = (!photo_url.is_empty()).then(|| hex_digest(photo_url.as_bytes()));
    let display = if kind == RecordKind::Image {
        values
            .get("caption")
            .map(|caption| caption.trim().to_string())
            .filter(|caption| !caption.is_empty())
            .unwrap_or_else(|| match photo_hash.as_ref().or(url_hash.as_ref()) {
                Some(hash) => format!("Image {}", &hash[..8]),
                None => "Image record".into(),
            })
    } else {
        intake::display_name(kind, &values)
            .filter(|display| !display.trim().is_empty())
            .unwrap_or_else(|| format!("{} record", kind.label()))
    };
    // A photo is the subject for image records, so dedup on its hash rather
    // than on an empty primary field.
    let mut normalized = intake::identity_key(kind, &values);
    if kind == RecordKind::Image {
        if let Some(hash) = photo_hash.as_ref().or(url_hash.as_ref()) {
            normalized = hash.clone();
        }
    }
    let fingerprint = match photo_hash.as_ref().or(url_hash.as_ref()) {
        Some(hash) => format!("{hash}:{}", intake::fingerprint(kind, &values)),
        None => intake::fingerprint(kind, &values),
    };

    // Exact repeat: open the existing search and offer a rescan rather than
    // creating a silent duplicate.
    if let Some(existing) =
        magpie_db::repo::searches::find_duplicate(&state.pool, kind.slug(), &fingerprint).await?
    {
        if let Some((bytes, mime)) = photo.as_ref() {
            if let Some(row) = magpie_db::repo::searches::get_search(&state.pool, &existing).await?
            {
                if let Some(identity_id) = row.identity_id.as_deref() {
                    let _ = store_photo(&state, identity_id, Some(&user.id), bytes, mime, "").await;
                }
            }
        }
        return Ok(Redirect::to(&format!("/searches/{existing}?duplicate=1")).into_response());
    }

    let identity = match selected {
        Some(identity_id) => {
            let Some(row) =
                magpie_db::repo::identities::get_identity(&state.pool, &identity_id).await?
            else {
                return render_intake(
                    &state,
                    &user.username,
                    kind,
                    values,
                    None,
                    "That identity no longer exists.",
                )
                .await;
            };
            if row.record_type != kind.slug() {
                return render_intake(
                    &state,
                    &user.username,
                    kind,
                    values,
                    None,
                    "The selected identity belongs to a different record type.",
                )
                .await;
            }
            row
        }
        None => {
            let mut found = None;
            'search: for (field_key, identifier) in intake::identifier_fields(kind) {
                let Some(value) = values.get(field_key) else {
                    continue;
                };
                for part in intake::split_values(value) {
                    let normalized = intake::normalize_field(kind, field_key, &part);
                    if normalized.is_empty() {
                        continue;
                    }
                    if let Some(candidate) = magpie_db::repo::identities::find_by_identifier(
                        &state.pool,
                        identifier,
                        &normalized,
                    )
                    .await?
                    {
                        if candidate.record_type == kind.slug() {
                            found = Some(candidate);
                            break 'search;
                        }
                    }
                }
            }
            match found {
                Some(row) => row,
                None => {
                    let id = magpie_core::ids::new_id();
                    let profile = serde_json::to_string(&values).unwrap_or_else(|_| "{}".into());
                    magpie_db::repo::identities::create_identity(
                        &state.pool,
                        &id,
                        Some(&display),
                        kind.identity_kind(),
                        kind.slug(),
                        &profile,
                        now,
                    )
                    .await?;
                    magpie_db::repo::identities::get_identity(&state.pool, &id)
                        .await?
                        .ok_or(WebError::NotFound)?
                }
            }
        }
    };

    persist_identifiers(&state, &identity.id, kind, &values, now).await?;
    // A street address becomes a real Place record with coordinates, address
    // components and a map link, then both records are linked together.
    link_address_place(&state, &identity.id, kind, &values, now).await?;

    let photo_id = match photo.as_ref() {
        Some((bytes, mime)) => {
            Some(store_photo(&state, &identity.id, Some(&user.id), bytes, mime, "").await?)
        }
        None => None,
    };

    // The previous scan for this subject, before the new one is recorded.
    let previous =
        magpie_db::repo::searches::find_subject(&state.pool, kind.slug(), &normalized).await?;

    let search_id = magpie_core::ids::new_id();
    magpie_db::repo::searches::record_intake(
        &state.pool,
        &search_id,
        &identity.id,
        kind.slug(),
        &display,
        &normalized,
        &serde_json::to_string(&values).unwrap_or_else(|_| "{}".into()),
        &fingerprint,
        photo_id.as_deref(),
        "queued",
        Some(&user.id),
        now,
    )
    .await?;

    if let Some(previous) = &previous {
        let _ = magpie_db::repo::searches::link_search(
            &state.pool,
            &magpie_core::ids::new_id(),
            &search_id,
            &previous.id,
            "rescan_of",
            now,
        )
        .await;
    }
    magpie_db::repo::identities::touch(&state.pool, &identity.id, now).await?;

    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "intake_search_queued",
        Some(&search_id),
        None,
        serde_json::json!({
            "record_type": kind.slug(),
            "identity": identity.id,
            "rescan_of": previous.as_ref().map(|row| row.id.clone()),
        }),
        now,
    )
    .await;

    let image_url = values
        .get("photo")
        .filter(|value| value.starts_with("http"))
        .cloned()
        .or_else(|| values.get("source_url").cloned());
    let image = if photo.is_some() || image_url.is_some() {
        Some((image_url, photo.as_ref().map(|(bytes, _)| bytes.clone())))
    } else {
        None
    };
    spawn_run(state.clone(), search_id.clone(), kind, values, image);

    Ok(Redirect::to(&format!("/searches/{search_id}")).into_response())
}

fn is_http_url(value: &str) -> bool {
    url::Url::parse(value)
        .map(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
        .unwrap_or(false)
}

/// Turn a postal address on a person, organization or event into a linked Place
/// record. The place stores the full geocoded address, coordinates, category and
/// a map link, so the address is a real record instead of dead text.
async fn link_address_place(
    state: &AppState,
    owner_id: &str,
    kind: RecordKind,
    values: &Values,
    now: i64,
) -> Result<(), WebError> {
    let address = match kind {
        RecordKind::Person | RecordKind::Organization => {
            values.get("address").cloned().unwrap_or_default()
        }
        RecordKind::Event => values
            .get("location")
            .cloned()
            .or_else(|| values.get("address").cloned())
            .unwrap_or_default(),
        _ => return Ok(()),
    };
    let address = address.trim();
    if address.is_empty() {
        return Ok(());
    }

    let mut parts: Vec<String> = vec![address.to_string()];
    for key in ["city", "region", "postal_code", "country"] {
        if let Some(value) = values.get(key).filter(|value| !value.trim().is_empty()) {
            if !parts.iter().any(|part| part.eq_ignore_ascii_case(value)) {
                parts.push(value.clone());
            }
        }
    }
    let query = parts.join(", ");
    let normalized = intake::normalize_field(RecordKind::Place, "address", &query);
    if normalized.is_empty() {
        return Ok(());
    }

    if let Some(existing) =
        magpie_db::repo::relations::find_place_by_address(&state.pool, &normalized).await?
    {
        magpie_db::repo::relations::link(
            &state.pool,
            &magpie_core::ids::new_id(),
            owner_id,
            &existing,
            "address",
            "Address",
            now,
        )
        .await?;
        return Ok(());
    }

    let geo = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        state.search.geocode(&query),
    )
    .await
    .ok()
    .flatten();

    let mut profile: BTreeMap<String, String> = BTreeMap::new();
    let display = geo
        .as_ref()
        .map(|geo| {
            if geo.name.trim().is_empty() {
                geo.display_name.trim().to_string()
            } else {
                geo.name.trim().to_string()
            }
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| address.chars().take(80).collect());
    profile.insert("name".into(), display.clone());
    profile.insert(
        "category".into(),
        geo.as_ref()
            .map(|geo| geo.category.clone())
            .filter(|category| !category.is_empty())
            .unwrap_or_else(|| "Other".into()),
    );
    profile.insert(
        "address".into(),
        geo.as_ref()
            .map(|geo| geo.display_name.clone())
            .filter(|address| !address.is_empty())
            .unwrap_or_else(|| address.to_string()),
    );
    if let Some(geo) = &geo {
        for (key, value) in [
            ("city", &geo.city),
            ("region", &geo.region),
            ("country", &geo.country),
            ("postal_code", &geo.postcode),
            ("latitude", &geo.latitude),
            ("longitude", &geo.longitude),
        ] {
            if !value.trim().is_empty() {
                profile.insert(key.into(), value.trim().to_string());
            }
        }
        if let Some(url) = &geo.osm_url {
            profile.insert("website".into(), url.clone());
        }
    }
    if !profile.contains_key("country") {
        if let Some(country) = values.get("country") {
            profile.insert("country".into(), country.clone());
        }
    }
    profile.insert(
        "notes".into(),
        if geo.is_some() {
            "Created from a street address and geocoded with OpenStreetMap Nominatim.".into()
        } else {
            "Created from a street address. No coordinates were returned, so the address is stored as entered.".into()
        },
    );

    let place_id = magpie_core::ids::new_id();
    let profile_json = serde_json::to_string(&profile).unwrap_or_else(|_| "{}".into());
    magpie_db::repo::identities::create_identity(
        &state.pool,
        &place_id,
        Some(&display),
        "unknown",
        "place",
        &profile_json,
        now,
    )
    .await?;
    let _ = magpie_db::repo::identities::add_identifier(
        &state.pool,
        &magpie_core::ids::new_id(),
        &place_id,
        "address",
        &query,
        &normalized,
        "derived",
        now,
    )
    .await?;
    magpie_db::repo::relations::link(
        &state.pool,
        &magpie_core::ids::new_id(),
        owner_id,
        &place_id,
        "address",
        "Address",
        now,
    )
    .await?;
    Ok(())
}

async fn persist_identifiers(
    state: &AppState,
    identity_id: &str,
    kind: RecordKind,
    values: &Values,
    now: i64,
) -> Result<(), WebError> {
    for (field_key, identifier) in intake::identifier_fields(kind) {
        let Some(value) = values.get(field_key) else {
            continue;
        };
        for part in intake::split_values(value) {
            let normalized = intake::normalize_field(kind, field_key, &part);
            if normalized.is_empty() {
                continue;
            }
            // Conflicts mean another identity owns a strong identifier; the
            // search itself is still saved, so ignore the conflict here.
            let _ = magpie_db::repo::identities::add_identifier(
                &state.pool,
                &magpie_core::ids::new_id(),
                identity_id,
                identifier,
                &part,
                &normalized,
                "user",
                now,
            )
            .await?;
        }
    }
    Ok(())
}

pub async fn rescan(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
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
    if row.kind != "intake" {
        return Err(WebError::BadRequest(
            "Only typed intake searches can be rescanned.".into(),
        ));
    }
    let Some(kind) = RecordKind::from_slug(&row.selector_type) else {
        return Err(WebError::BadRequest("Unknown record type.".into()));
    };
    let Some(identity_id) = row.identity_id.clone() else {
        return Err(WebError::BadRequest(
            "This search has no identity to rescan.".into(),
        ));
    };
    let values: Values = serde_json::from_str(&row.payload).unwrap_or_default();
    let now = magpie_core::time::now_ms();
    let search_id = magpie_core::ids::new_id();

    let latest_photo = magpie_db::repo::identities::latest_photo(&state.pool, &identity_id).await?;
    let photo_id = latest_photo.as_ref().map(|photo| photo.id.clone());
    let image_url = values
        .get("photo")
        .filter(|value| value.starts_with("http"))
        .cloned()
        .or_else(|| values.get("source_url").cloned());
    let photo_bytes = latest_photo
        .as_ref()
        .and_then(|photo| std::fs::read(state.config.photos_dir().join(&photo.storage_key)).ok());

    magpie_db::repo::searches::record_intake(
        &state.pool,
        &search_id,
        &identity_id,
        kind.slug(),
        &row.raw_query,
        &row.normalized,
        &row.payload,
        row.fingerprint.as_deref().unwrap_or(""),
        photo_id.as_deref(),
        "queued",
        Some(&user.id),
        now,
    )
    .await?;
    let _ = magpie_db::repo::searches::link_search(
        &state.pool,
        &magpie_core::ids::new_id(),
        &search_id,
        &row.id,
        "rescan_of",
        now,
    )
    .await;
    let _ = magpie_db::record_audit(
        &state.pool,
        Some(&user.id),
        "search_rescan",
        Some(&search_id),
        None,
        serde_json::json!({ "previous": row.id }),
        now,
    )
    .await;

    let image = if image_url.is_some() || photo_bytes.is_some() {
        Some((image_url, photo_bytes))
    } else {
        None
    };
    spawn_run(state.clone(), search_id.clone(), kind, values, image);

    Ok(Redirect::to(&format!("/searches/{search_id}")).into_response())
}

pub async fn browse_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Path(record_type): Path<String>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let Some(kind) = RecordKind::from_slug(&record_type) else {
        return Err(WebError::NotFound);
    };
    let searches = magpie_db::repo::searches::list_by_type(&state.pool, kind.slug(), 200)
        .await?
        .iter()
        .map(views::search_view)
        .collect();
    let identities =
        magpie_db::repo::identities::list_identities_by_type(&state.pool, kind.slug(), 100)
            .await?
            .iter()
            .map(views::identity_view)
            .collect();
    let searches_count = magpie_db::repo::searches::count_by_type(&state.pool, kind.slug()).await?;
    Ok(Html(ui::browse::page(BrowseData {
        user: user.username,
        kind,
        searches,
        identities,
        searches_count,
    }))
    .into_response())
}

pub async fn identity_page(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, WebError> {
    let Some(user) = auth_session.user().await else {
        return Ok(Redirect::to("/login").into_response());
    };
    let Some(row) = magpie_db::repo::identities::get_identity(&state.pool, &id).await? else {
        return Err(WebError::NotFound);
    };
    let identifiers = magpie_db::repo::identities::identifiers(&state.pool, &id).await?;
    let photos = magpie_db::repo::identities::photos(&state.pool, &id).await?;
    let links = magpie_db::repo::relations::links(&state.pool, &id).await?;
    let searches = magpie_db::repo::searches::list_for_identity(&state.pool, &id, 100).await?;
    Ok(Html(ui::identity::page(IdentityData {
        user: user.username,
        identity: views::identity_detail(&row, identifiers, photos, links, searches),
    }))
    .into_response())
}

pub async fn photo(
    auth_session: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, WebError> {
    if auth_session.user().await.is_none() {
        return Ok(Redirect::to("/login").into_response());
    }
    let Some(row) = magpie_db::repo::identities::get_photo(&state.pool, &id).await? else {
        return Err(WebError::NotFound);
    };
    let bytes = std::fs::read(state.config.photos_dir().join(&row.storage_key))
        .map_err(|error| WebError::Internal(error.into()))?;
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&row.media_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    Ok(response)
}

pub(crate) fn spawn_run(
    state: AppState,
    search_id: String,
    kind: RecordKind,
    values: Values,
    image: Option<(Option<String>, Option<Vec<u8>>)>,
) {
    tokio::spawn(async move {
        let _ = magpie_db::repo::searches::set_status(&state.pool, &search_id, "running").await;
        let disabled: HashSet<String> = magpie_db::repo::providers::disabled_ids(&state.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();

        // Every field group runs at the same time. A record with a name, email,
        // phone and address should take one provider round, not four in a row.
        let runs = intake::selectors(kind, &values)
            .into_iter()
            .map(|(selector, query)| {
                let engine = state.search.clone();
                let disabled = disabled.clone();
                async move { engine.run_filtered(selector, &query, &disabled).await }
            });
        let outcomes = futures::future::join_all(runs).await;
        let mut outcome = magpie_search::Outcome::default();
        for result in outcomes {
            outcome.merge(result);
        }
        if let Some((url, bytes)) = image {
            outcome.merge(state.search.image(url.as_deref(), bytes, &disabled).await);
        }

        let finished = magpie_core::time::now_ms();
        for attempt in &outcome.attempts {
            if let Err(error) = magpie_db::repo::searches::record_attempt(
                &state.pool,
                &search_id,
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
                tracing::warn!(%error, search = %search_id, "could not record a search attempt");
            }
        }
        let attributes = serde_json::to_string(&outcome).unwrap_or_else(|error| {
            tracing::warn!(%error, search = %search_id, "could not serialise search results");
            "{}".into()
        });
        if let Err(error) = magpie_db::repo::searches::update_outcome(
            &state.pool,
            &search_id,
            outcome.verdict(),
            outcome.result_count(),
            &attributes,
        )
        .await
        {
            tracing::warn!(%error, search = %search_id, "could not finish the search");
        }
    });
}

async fn store_photo(
    state: &AppState,
    identity_id: &str,
    user_id: Option<&str>,
    bytes: &[u8],
    media_type: &str,
    caption: &str,
) -> Result<String, WebError> {
    let sha = hex_digest(bytes);
    let sub = &sha[..2];
    let dir = state.config.photos_dir().join(sub);
    std::fs::create_dir_all(&dir).map_err(|error| WebError::Internal(error.into()))?;
    let path = dir.join(&sha);
    if !path.exists() {
        std::fs::write(&path, bytes).map_err(|error| WebError::Internal(error.into()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
    let key = format!("{sub}/{sha}");
    let id = magpie_db::repo::identities::add_photo(
        &state.pool,
        &magpie_core::ids::new_id(),
        identity_id,
        &sha,
        &key,
        media_type,
        bytes.len() as i64,
        caption,
        user_id,
        magpie_core::time::now_ms(),
    )
    .await?;
    Ok(id)
}

fn hex_digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\xFF\xD8\xFF") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}
