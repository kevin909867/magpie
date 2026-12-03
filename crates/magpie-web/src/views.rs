use chrono::{DateTime, Utc};
use magpie_core::intake::{self, RecordKind};
use magpie_db::repo::identities::{IdentifierRow, IdentityRow, PhotoRow};
use magpie_db::repo::searches::{SearchDetailRow, SearchRow};
use magpie_search::{Finding, Outcome};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub fn short_id(id: &str) -> String {
    if id.len() >= 8 {
        id[..8].to_string()
    } else {
        id.to_string()
    }
}

pub fn when(ms: i64) -> String {
    match DateTime::<Utc>::from_timestamp_millis(ms) {
        Some(dt) => dt.format("%Y-%m-%d %H:%M").to_string(),
        None => "Unknown".into(),
    }
}

#[derive(Debug, Clone)]
pub struct SearchView {
    pub id: String,
    pub short: String,
    pub selector: String,
    pub kind: String,
    pub type_label: String,
    pub status: String,
    pub status_class: &'static str,
    pub identity_id: Option<String>,
    pub identity: String,
    pub when: String,
    pub results: String,
}

pub fn search_view(row: &SearchRow) -> SearchView {
    let type_label = RecordKind::from_slug(&row.selector_type)
        .map(|kind| kind.label().to_string())
        .unwrap_or_else(|| row.selector_type.clone());
    SearchView {
        id: row.id.clone(),
        short: short_id(&row.id),
        selector: if row.raw_query.trim().is_empty() {
            row.normalized.clone()
        } else {
            row.raw_query.clone()
        },
        kind: row.selector_type.clone(),
        type_label,
        status: row.status.clone(),
        status_class: status_class(&row.status),
        identity_id: row.identity_id.clone(),
        identity: row
            .identity_id
            .as_deref()
            .map(short_id)
            .unwrap_or_else(|| "None".into()),
        when: when(row.created_at),
        results: row
            .result_count
            .map(|count| count.to_string())
            .unwrap_or_else(|| "None".into()),
    }
}

#[derive(Debug, Clone)]
pub struct IdentityView {
    pub id: String,
    pub short: String,
    pub name: String,
    pub kind: String,
    pub record_type: String,
    pub type_label: String,
    pub when: String,
}

pub fn identity_view(row: &IdentityRow) -> IdentityView {
    let record = RecordKind::from_slug(&row.record_type);
    IdentityView {
        id: row.id.clone(),
        short: short_id(&row.id),
        name: row
            .display_name
            .clone()
            .unwrap_or_else(|| "Unnamed record".into()),
        kind: row.kind.clone(),
        record_type: row.record_type.clone(),
        type_label: record
            .map(|kind| kind.label().to_string())
            .unwrap_or_else(|| row.record_type.clone()),
        when: when(row.updated_at),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadField {
    pub label: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PhotoView {
    pub id: String,
    pub caption: String,
    pub when: String,
}

pub fn photo_view(row: &PhotoRow) -> PhotoView {
    PhotoView {
        id: row.id.clone(),
        caption: row.caption.clone(),
        when: when(row.created_at),
    }
}

#[derive(Debug, Clone)]
pub struct IdentifierView {
    pub kind: String,
    pub value: String,
    pub status: String,
    pub origin: String,
}

pub fn identifier_view(row: &IdentifierRow) -> IdentifierView {
    IdentifierView {
        kind: row.kind.clone(),
        value: row.value.clone(),
        status: row.status.clone(),
        origin: row.origin.clone(),
    }
}

#[derive(Debug, Clone)]
pub struct LinkedView {
    pub id: String,
    pub name: String,
    pub type_label: String,
    pub relation: String,
    pub summary: String,
    pub direction: String,
}

#[derive(Debug, Clone)]
pub struct IdentityDetailView {
    pub id: String,
    pub short: String,
    pub name: String,
    pub kind: String,
    pub record_type: String,
    pub type_label: String,
    pub status: String,
    pub created: String,
    pub updated: String,
    pub profile: Vec<PayloadField>,
    pub identifiers: Vec<IdentifierView>,
    pub photos: Vec<PhotoView>,
    pub photo_url: String,
    pub map_url: String,
    pub links: Vec<LinkedView>,
    pub searches: Vec<SearchView>,
}

pub fn identity_detail(
    row: &IdentityRow,
    identifiers: Vec<IdentifierRow>,
    photos: Vec<PhotoRow>,
    links: Vec<magpie_db::repo::relations::LinkedRow>,
    searches: Vec<SearchRow>,
) -> IdentityDetailView {
    let record = RecordKind::from_slug(&row.record_type);
    let stored: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&row.profile).unwrap_or_default();
    let photo_url = safe_image_url(stored.get("photo").map(String::as_str));
    let map_url = match (stored.get("latitude"), stored.get("longitude")) {
        (Some(latitude), Some(longitude)) if !latitude.is_empty() && !longitude.is_empty() => {
            format!(
                "https://www.openstreetmap.org/?mlat={latitude}&mlon={longitude}#map=17/{latitude}/{longitude}"
            )
        }
        _ => String::new(),
    };
    let profile = stored
        .into_iter()
        .filter(|(key, value)| {
            key != "photo"
                && !value.trim().is_empty()
                && record
                    .and_then(|kind| kind.field(key))
                    .map(|field| field.identifier.is_none())
                    .unwrap_or(true)
        })
        .map(|(key, value)| payload_field(record, &key, value))
        .collect();
    IdentityDetailView {
        id: row.id.clone(),
        short: short_id(&row.id),
        name: row
            .display_name
            .clone()
            .unwrap_or_else(|| "Unnamed record".into()),
        kind: row.kind.clone(),
        record_type: row.record_type.clone(),
        type_label: record
            .map(|kind| kind.label().to_string())
            .unwrap_or_else(|| row.record_type.clone()),
        status: row.status.clone(),
        created: when(row.created_at),
        updated: when(row.updated_at),
        profile,
        identifiers: identifiers.iter().map(identifier_view).collect(),
        photos: photos.iter().map(photo_view).collect(),
        photo_url,
        map_url,
        links: links.iter().map(linked_view).collect(),
        searches: searches.iter().map(search_view).collect(),
    }
}

fn linked_view(row: &magpie_db::repo::relations::LinkedRow) -> LinkedView {
    let record = RecordKind::from_slug(&row.record_type);
    let profile: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&row.profile).unwrap_or_default();
    let address = profile
        .get("address")
        .cloned()
        .or_else(|| profile.get("city").cloned())
        .or_else(|| profile.get("latitude").cloned())
        .unwrap_or_default();
    LinkedView {
        id: row.id.clone(),
        name: row.display_name.clone().unwrap_or_else(|| {
            format!(
                "{} record",
                record.map(|kind| kind.label()).unwrap_or("Linked")
            )
        }),
        type_label: record
            .map(|kind| kind.label().to_string())
            .unwrap_or_else(|| row.record_type.clone()),
        relation: match row.relation.as_str() {
            "address" => "Address".into(),
            other => {
                let mut label = other.replace('_', " ");
                if let Some(first) = label.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                label
            }
        },
        summary: if row.label.is_empty() {
            address
        } else {
            format!("{} / {address}", row.label)
        },
        direction: row.direction.clone(),
    }
}

/// Parse a stored JSON payload into labelled, non-empty fields. Fields that
/// accept several values are split so the UI can show one entry per address,
/// number or handle instead of a comma-separated run.
pub fn parse_payload(record: Option<RecordKind>, raw: &str) -> Vec<PayloadField> {
    let values: std::collections::BTreeMap<String, String> =
        serde_json::from_str(raw).unwrap_or_default();
    values
        .into_iter()
        .filter(|(key, value)| key != "photo" && !value.trim().is_empty())
        .map(|(key, value)| payload_field(record, &key, value))
        .collect()
}

fn payload_field(record: Option<RecordKind>, key: &str, value: String) -> PayloadField {
    let label = record
        .map(|kind| intake::field_label(kind, key))
        .unwrap_or_else(|| key.replace('_', " "));
    let values = if matches!(
        key,
        "email" | "phone" | "username" | "alias" | "social_profiles"
    ) {
        intake::split_values(&value)
    } else {
        vec![value]
    };
    PayloadField { label, values }
}

pub struct CaseView {
    pub id: String,
    pub short: String,
    pub title: String,
    pub status: String,
    pub when: String,
}

pub struct Tile {
    pub name: String,
    pub group: &'static str,
    pub url: String,
    pub input: &'static str,
}

pub struct FindingView {
    pub title: String,
    pub value: String,
    pub detail: String,
    pub url: String,
    /// A safe HTTPS image URL when the finding is a picture, otherwise empty.
    pub image: String,
    pub provider: String,
    pub kind: String,
    pub confidence: f32,
    pub confidence_label: &'static str,
    pub category: &'static str,
    pub category_label: &'static str,
    pub score: i32,
}

pub struct FindingGroup {
    pub provider: String,
    pub findings: Vec<FindingView>,
    pub priority: i32,
}

/// One ranked fact for the top of the results page. Highlights are deduplicated
/// across providers and then chosen one provider at a time so a single noisy
/// source cannot fill the whole summary.
#[derive(Debug, Clone)]
pub struct HighlightView {
    pub title: String,
    pub value: String,
    pub detail: String,
    pub url: String,
    pub image: String,
    pub provider: String,
    pub category: &'static str,
    pub category_label: &'static str,
    pub confidence: &'static str,
    pub sources: usize,
    pub also_from: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CoverageView {
    pub label: &'static str,
    pub class: &'static str,
    pub count: usize,
}

pub struct AttemptView {
    pub provider: String,
    pub status: String,
    pub status_class: &'static str,
    pub latency: String,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct PayloadChange {
    pub label: String,
    pub previous: String,
    pub current: String,
}

pub struct SearchDetailView {
    pub id: String,
    pub short: String,
    pub raw: String,
    pub normalized: String,
    pub kind: String,
    pub status: String,
    pub status_class: &'static str,
    pub when: String,
    pub result_count: i64,
    pub running: bool,
    pub identity_id: Option<String>,
    pub identity_name: String,
    pub identity_type: String,
    pub record_type: String,
    pub payload: Vec<PayloadField>,
    pub photo_id: Option<String>,
    pub photo_url: String,
    pub duplicate: bool,
    pub previous_id: Option<String>,
    pub previous_label: String,
    pub changes: Vec<PayloadChange>,
    pub providers: Vec<FindingGroup>,
    pub manual_sources: Vec<FindingGroup>,
    pub attempts: Vec<AttemptView>,
    pub highlights: Vec<HighlightView>,
    pub coverage: Vec<CoverageView>,
    pub source_count: usize,
    pub manual_count: usize,
    pub fact_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
}

pub fn search_detail(row: &SearchDetailRow, outcome: &Outcome) -> SearchDetailView {
    let mut providers: Vec<FindingGroup> = Vec::new();
    for finding in &outcome.findings {
        let source = safe_external_url(finding.url.as_deref());
        let image = if finding.kind == "photo" || finding.kind == "image" {
            let from_source = safe_image_url(finding.url.as_deref());
            if from_source.is_empty() {
                safe_image_url(Some(&finding.value))
            } else {
                from_source
            }
        } else {
            String::new()
        };
        let category = evidence_category(&finding.kind, &finding.title);
        let score = evidence_score(finding, category, !image.is_empty());
        let view = FindingView {
            title: finding.title.clone(),
            value: finding.value.clone(),
            detail: finding.detail.clone().unwrap_or_default(),
            url: source,
            image,
            provider: finding.provider.clone(),
            kind: finding.kind.clone(),
            confidence: finding.confidence,
            confidence_label: confidence_label(finding.confidence),
            category: category.class(),
            category_label: category.label(),
            score,
        };
        match providers
            .iter_mut()
            .find(|group| group.provider == finding.provider)
        {
            Some(group) => group.findings.push(view),
            None => providers.push(FindingGroup {
                provider: finding.provider.clone(),
                findings: vec![view],
                priority: 0,
            }),
        }
    }

    for group in &mut providers {
        group.findings.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| left.title.cmp(&right.title))
        });
        group.priority = group.findings.first().map(|fact| fact.score).unwrap_or(0);
    }
    providers.sort_by(|left, right| {
        right
            .priority
            .cmp(&left.priority)
            .then_with(|| left.provider.cmp(&right.provider))
    });
    let (providers, mut manual_sources): (Vec<_>, Vec<_>) = providers
        .into_iter()
        .partition(|group| !group_is_manual(group));
    manual_sources.sort_by(|left, right| left.provider.cmp(&right.provider));

    let skipped_count = outcome
        .attempts
        .iter()
        .filter(|attempt| attempt.status == "skipped")
        .count();
    let failed_count = outcome
        .attempts
        .iter()
        .filter(|attempt| {
            matches!(
                attempt.status.as_str(),
                "failed" | "timeout" | "network" | "parse" | "blocked" | "auth" | "rate" | "quota"
            )
        })
        .count();

    let attempts = outcome
        .attempts
        .iter()
        .map(|attempt| AttemptView {
            provider: attempt.provider.clone(),
            status: attempt.status.clone(),
            status_class: status_class(&attempt.status),
            latency: latency(attempt.latency_ms),
            error: attempt.error.clone().unwrap_or_default(),
        })
        .collect();

    let record = RecordKind::from_slug(&row.selector_type);
    let payload = parse_payload(record, &row.payload);
    let stored: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&row.payload).unwrap_or_default();
    let photo_url = safe_image_url(stored.get("photo").map(String::as_str));
    let source_count = providers.len();
    let manual_count = manual_sources.len();
    let (highlights, coverage, fact_count) = build_evidence(&outcome.findings);

    SearchDetailView {
        id: row.id.clone(),
        short: short_id(&row.id),
        raw: row.raw_query.clone(),
        normalized: row.normalized.clone(),
        kind: record
            .map(|kind| kind.label().to_string())
            .unwrap_or_else(|| row.selector_type.clone()),
        status: row.status.clone(),
        status_class: status_class(&row.status),
        when: when(row.created_at),
        result_count: row.result_count.unwrap_or_else(|| outcome.result_count()),
        running: matches!(row.status.as_str(), "queued" | "running"),
        identity_id: row.identity_id.clone(),
        identity_name: String::new(),
        identity_type: String::new(),
        record_type: row.selector_type.clone(),
        payload,
        photo_id: row.photo_id.clone(),
        photo_url,
        duplicate: false,
        previous_id: None,
        previous_label: String::new(),
        changes: Vec::new(),
        providers,
        manual_sources,
        attempts,
        highlights,
        coverage,
        source_count,
        manual_count,
        fact_count,
        skipped_count,
        failed_count,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EvidenceCategory {
    Identity,
    Contact,
    Organisation,
    Network,
    Security,
    Finance,
    Place,
    Web,
    Media,
    Other,
}

impl EvidenceCategory {
    const ALL: [Self; 10] = [
        Self::Security,
        Self::Identity,
        Self::Contact,
        Self::Organisation,
        Self::Network,
        Self::Finance,
        Self::Place,
        Self::Media,
        Self::Web,
        Self::Other,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Identity => "Identity",
            Self::Contact => "Contact",
            Self::Organisation => "Organisation",
            Self::Network => "Network",
            Self::Security => "Security",
            Self::Finance => "Finance",
            Self::Place => "Place",
            Self::Web => "Web",
            Self::Media => "Media",
            Self::Other => "Other",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Self::Identity => "identity",
            Self::Contact => "contact",
            Self::Organisation => "organisation",
            Self::Network => "network",
            Self::Security => "security",
            Self::Finance => "finance",
            Self::Place => "place",
            Self::Web => "web",
            Self::Media => "media",
            Self::Other => "other",
        }
    }

    fn weight(self) -> i32 {
        match self {
            Self::Security => 100,
            Self::Identity => 95,
            Self::Contact => 92,
            Self::Organisation => 90,
            Self::Network => 82,
            Self::Finance => 78,
            Self::Place => 72,
            Self::Media => 68,
            Self::Web => 52,
            Self::Other => 35,
        }
    }
}

fn group_is_manual(group: &FindingGroup) -> bool {
    !group.findings.is_empty()
        && group
            .findings
            .iter()
            .all(|finding| finding.kind == "source" && finding.title == "Public search page")
}

fn evidence_category(kind: &str, title: &str) -> EvidenceCategory {
    let title = title.to_ascii_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|term| title.contains(term));

    // Generated dorks, permutations and patterns are leads, not evidence.
    if title.starts_with("dork:") {
        return EvidenceCategory::Other;
    }
    if title == "username variant" {
        return EvidenceCategory::Identity;
    }
    if title == "permuted domain" {
        return EvidenceCategory::Network;
    }
    if title == "email pattern" {
        return EvidenceCategory::Contact;
    }

    if has(&[
        "breach",
        "leak",
        "password",
        "pwned",
        "credential",
        "vulnerab",
        "malware",
        "malicious",
        "exploit",
        "threat",
        "risk",
        "sanction",
        "watchlist",
    ]) {
        return EvidenceCategory::Security;
    }
    if has(&[
        "domain",
        "subdomain",
        "ip address",
        "asn",
        "dns",
        "nameserver",
    ]) {
        return EvidenceCategory::Network;
    }
    if has(&[
        "abn",
        "acn",
        "company",
        "organisation",
        "organization",
        "tenant",
        "registry",
        "filing",
        "incorporat",
        "business",
        "director",
    ]) {
        return EvidenceCategory::Organisation;
    }
    if has(&["email", "phone", "mobile", "telephone", "contact"]) {
        return EvidenceCategory::Contact;
    }
    if has(&[
        "full name",
        "person",
        "username",
        "handle",
        "alias",
        "profile",
    ]) || title == "name"
    {
        return EvidenceCategory::Identity;
    }
    if has(&[
        "crypto",
        "bitcoin",
        "ethereum",
        "wallet",
        "balance",
        "transaction",
        "blockchain",
    ]) {
        return EvidenceCategory::Finance;
    }
    if has(&[
        "address",
        "location",
        "latitude",
        "longitude",
        "coordinates",
        "suburb",
        "city",
        "postcode",
        "place",
        "map",
    ]) {
        return EvidenceCategory::Place;
    }
    if has(&["photo", "image", "avatar", "face"]) {
        return EvidenceCategory::Media;
    }
    if has(&["port", "host", "certificate", "bucket", "server", "url"]) {
        return EvidenceCategory::Network;
    }

    match kind {
        "email" | "phone" => EvidenceCategory::Contact,
        "name" | "person" | "username" => EvidenceCategory::Identity,
        "organization" | "organisation" | "filing" | "tenant" => EvidenceCategory::Organisation,
        "ip" | "domain" | "dns" | "asn" | "mac" | "network" | "host" | "bucket" => {
            EvidenceCategory::Network
        }
        "crypto" | "balance" => EvidenceCategory::Finance,
        "place" | "address" => EvidenceCategory::Place,
        "photo" | "image" => EvidenceCategory::Media,
        "breach" | "leak" | "password" | "vulnerability" => EvidenceCategory::Security,
        "link" | "page" | "article" | "publication" | "json" | "html" | "text" | "xml"
        | "result" => EvidenceCategory::Web,
        _ => EvidenceCategory::Other,
    }
}

fn evidence_score(finding: &Finding, category: EvidenceCategory, has_image: bool) -> i32 {
    let title = finding.title.to_ascii_lowercase();
    let value = finding.value.trim();
    let mut score =
        category.weight() * 10 + (finding.confidence.clamp(0.0, 1.0) * 40.0).round() as i32;

    for (term, bonus) in [
        ("breach", 42),
        ("leak", 36),
        ("password", 32),
        ("pwned", 34),
        ("vulnerab", 28),
        ("malicious", 30),
        ("sanction", 30),
        ("watchlist", 26),
        ("abn", 24),
        ("acn", 24),
        ("company", 20),
        ("tenant", 20),
        ("email", 18),
        ("phone", 18),
        ("username", 16),
        ("ip address", 16),
        ("asn", 14),
        ("address", 10),
        ("latitude", 10),
    ] {
        if title.contains(term) {
            score += bonus;
            break;
        }
    }

    if title.starts_with("dork:") {
        score -= 55;
    }
    if title == "username variant" || title == "permuted domain" || title == "email pattern" {
        score -= 24;
    }
    if title == "result" {
        score -= 26;
    }
    if title == "page title" {
        score -= 10;
    }
    if title.contains("description") || title == "source" {
        score -= 18;
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        score -= 24;
    }
    if value.len() > 180 {
        score -= 8;
    }
    if has_image {
        score += 14;
    }
    score
}

fn is_noise_finding(finding: &Finding) -> bool {
    let title = finding.title.to_ascii_lowercase();
    let value = finding.value.trim().to_ascii_lowercase();
    if value.is_empty() {
        return true;
    }
    if (title == "status" || title == "pref credential" || title.starts_with("mail exchanger"))
        && (value == "0" || title == "pref credential")
    {
        return true;
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        return true;
    }
    matches!(
        value.as_str(),
        "web mode"
            | "all features"
            | "feedback form"
            | "contact"
            | "home"
            | "login"
            | "sign in"
            | "register"
            | "privacy"
            | "terms"
            | "cookies"
            | "help"
            | "about"
            | "settings"
            | "search"
            | "images"
            | "videos"
            | "news"
            | "maps"
            | "more"
            | "next"
            | "previous"
            | "view"
            | "share"
            | "download"
            | "learn more"
            | "read more"
            | "see all"
            | "show more"
    ) || value.contains("image challenge")
        || value.contains("verify you are human")
        || value.contains("checking your browser")
        || value.contains("enable javascript")
        || value.contains("access denied")
        || value.contains("just a moment")
        || value.contains("安全验证")
        || value.contains("人机验证")
        || value.contains("滑动验证")
}

fn normalise_value(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches('.')
        .to_ascii_lowercase()
}

fn confidence_label(confidence: f32) -> &'static str {
    if confidence >= 0.8 {
        "High confidence"
    } else if confidence >= 0.55 {
        "Likely"
    } else {
        "Low confidence"
    }
}

#[derive(Debug, Clone)]
struct Candidate {
    key: String,
    title: String,
    value: String,
    detail: String,
    url: String,
    image: String,
    provider: String,
    category: EvidenceCategory,
    confidence: f32,
    score: i32,
    sources: BTreeSet<String>,
}

fn build_evidence(findings: &[Finding]) -> (Vec<HighlightView>, Vec<CoverageView>, usize) {
    let mut candidates: BTreeMap<String, Candidate> = BTreeMap::new();

    for finding in findings {
        if finding.title == "Public search page" && finding.kind == "source" {
            continue;
        }
        let value = finding.value.trim();
        if value.is_empty() || is_noise_finding(finding) {
            continue;
        }
        // Keep generated leads in the detail view but out of the evidence
        // summary, so a dork cannot outrank a real breach or contact fact.
        if finding.title.starts_with("Dork:")
            || matches!(
                finding.title.as_str(),
                "Username variant" | "Permuted domain" | "Email pattern"
            )
        {
            continue;
        }
        let category = evidence_category(&finding.kind, &finding.title);
        let image = if finding.kind == "photo" || finding.kind == "image" {
            safe_image_url(finding.url.as_deref())
        } else {
            String::new()
        };
        let has_image = !image.is_empty();
        let score = evidence_score(finding, category, has_image);
        let key = format!("{}:{}", category.class(), normalise_value(value));
        let url = safe_external_url(finding.url.as_deref());
        let detail = finding.detail.clone().unwrap_or_default();

        match candidates.get_mut(&key) {
            Some(existing) => {
                existing.sources.insert(finding.provider.clone());
                if score > existing.score {
                    existing.title = finding.title.clone();
                    existing.value = value.to_string();
                    existing.detail = detail;
                    existing.url = url;
                    existing.image = image;
                    existing.provider = finding.provider.clone();
                    existing.category = category;
                    existing.confidence = finding.confidence;
                    existing.score = score;
                }
            }
            None => {
                let mut sources = BTreeSet::new();
                sources.insert(finding.provider.clone());
                candidates.insert(
                    key.clone(),
                    Candidate {
                        key,
                        title: finding.title.clone(),
                        value: value.to_string(),
                        detail,
                        url,
                        image,
                        provider: finding.provider.clone(),
                        category,
                        confidence: finding.confidence,
                        score,
                        sources,
                    },
                );
            }
        }
    }

    let mut coverage_counts: BTreeMap<EvidenceCategory, usize> = BTreeMap::new();
    for candidate in candidates.values() {
        *coverage_counts.entry(candidate.category).or_default() += 1;
    }
    let coverage = EvidenceCategory::ALL
        .into_iter()
        .filter_map(|category| {
            coverage_counts.get(&category).map(|count| CoverageView {
                label: category.label(),
                class: category.class(),
                count: *count,
            })
        })
        .collect();

    let fact_count = candidates.len();
    let mut ranked: Vec<Candidate> = candidates.into_values().collect();
    ranked.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.value.len().cmp(&right.value.len()))
            .then_with(|| left.title.cmp(&right.title))
    });

    const LIMIT: usize = 12;
    const QUALITY: i32 = 600;
    const WEB_LIMIT: usize = 3;
    let mut chosen: Vec<Candidate> = Vec::new();
    let mut chosen_keys: HashSet<String> = HashSet::new();
    let mut seen_providers: HashSet<String> = HashSet::new();
    let mut images = 0usize;
    let mut web = 0usize;

    // First pass: the strongest fact from each distinct provider. Generated
    // links only enter this pass once they clear the evidence threshold.
    for candidate in ranked.iter().filter(|candidate| candidate.score >= QUALITY) {
        if chosen.len() >= LIMIT {
            break;
        }
        if seen_providers.contains(&candidate.provider) {
            continue;
        }
        if candidate.category == EvidenceCategory::Web && web >= WEB_LIMIT {
            continue;
        }
        if !candidate.image.is_empty() && images >= 2 {
            continue;
        }
        seen_providers.insert(candidate.provider.clone());
        if candidate.category == EvidenceCategory::Web {
            web += 1;
        }
        if !candidate.image.is_empty() {
            images += 1;
        }
        chosen_keys.insert(candidate.key.clone());
        chosen.push(candidate.clone());
    }

    // Second pass: fill remaining slots with the best facts, still limiting
    // pure web links so one search engine cannot dominate the summary.
    if chosen.len() < LIMIT {
        for candidate in ranked {
            if chosen.len() >= LIMIT {
                break;
            }
            if chosen_keys.contains(&candidate.key) {
                continue;
            }
            if candidate.category == EvidenceCategory::Web {
                if web >= WEB_LIMIT {
                    continue;
                }
                web += 1;
            }
            if !candidate.image.is_empty() && images >= 2 {
                continue;
            }
            if !candidate.image.is_empty() {
                images += 1;
            }
            chosen_keys.insert(candidate.key.clone());
            chosen.push(candidate);
        }
    }

    let highlights = chosen
        .into_iter()
        .map(|candidate| {
            let also_from: Vec<String> = candidate
                .sources
                .iter()
                .filter(|source| **source != candidate.provider)
                .cloned()
                .collect();
            HighlightView {
                title: candidate.title,
                value: candidate.value,
                detail: candidate.detail,
                url: candidate.url,
                image: candidate.image,
                provider: candidate.provider,
                category: candidate.category.class(),
                category_label: candidate.category.label(),
                confidence: confidence_label(candidate.confidence),
                sources: candidate.sources.len(),
                also_from,
            }
        })
        .collect();

    (highlights, coverage, fact_count)
}

/// Only absolute HTTP(S) URLs may reach an `href`. This blocks stored
/// `javascript:`, `data:` and `file:` links from provider output.
pub fn safe_external_url(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return String::new();
    };
    match url::Url::parse(raw.trim()) {
        Ok(parsed) if matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some() => {
            parsed.to_string()
        }
        _ => String::new(),
    }
}

/// Pictures are only loaded over HTTPS: the CSP allows HTTPS images and blocks
/// anything else, and a plain-HTTP image would be mixed content on a public
/// instance. A URL that fails validation renders as text instead.
pub fn safe_image_url(raw: Option<&str>) -> String {
    let url = safe_external_url(raw);
    if url.starts_with("https://") {
        url
    } else {
        String::new()
    }
}

pub fn status_class(status: &str) -> &'static str {
    match status {
        "succeeded" | "ok" | "confirmed" | "active" | "open" | "ready" => "ok",
        "partial" | "empty" | "queued" | "running" | "skipped" | "unverified" => "warn",
        "failed" | "timeout" | "network" | "parse" | "blocked" | "auth" | "rate" | "quota"
        | "broken" => "bad",
        _ => "",
    }
}

fn latency(milliseconds: i64) -> String {
    if milliseconds >= 1000 {
        format!("{:.1} s", milliseconds as f64 / 1000.0)
    } else {
        format!("{milliseconds} ms")
    }
}

/// Featured tools shown on a fresh instance. In the full build these come from the
/// catalog (`featured = true`); this is the release-blocking starting set.
pub fn featured_tiles() -> Vec<Tile> {
    vec![
        Tile {
            name: "Google Lens".into(),
            group: "Reverse image",
            url: "https://lens.google.com/".into(),
            input: "image",
        },
        Tile {
            name: "Yandex Images".into(),
            group: "Reverse image",
            url: "https://yandex.com/images/".into(),
            input: "image",
        },
        Tile {
            name: "TinEye".into(),
            group: "Reverse image",
            url: "https://tineye.com/".into(),
            input: "image",
        },
        Tile {
            name: "PimEyes".into(),
            group: "Reverse image",
            url: "https://pimeyes.com/".into(),
            input: "face",
        },
        Tile {
            name: "WhatsMyName".into(),
            group: "Identity",
            url: "https://whatsmyname.app/".into(),
            input: "username",
        },
        Tile {
            name: "Have I Been Pwned".into(),
            group: "Contact",
            url: "https://haveibeenpwned.com/".into(),
            input: "email",
        },
        Tile {
            name: "Shodan".into(),
            group: "Infrastructure",
            url: "https://www.shodan.io/".into(),
            input: "ip",
        },
        Tile {
            name: "crt.sh".into(),
            group: "Infrastructure",
            url: "https://crt.sh/".into(),
            input: "domain",
        },
        Tile {
            name: "Wayback Machine".into(),
            group: "Archive",
            url: "https://web.archive.org/".into(),
            input: "url",
        },
        Tile {
            name: "Ahmia".into(),
            group: "Deep web",
            url: "https://ahmia.fi/".into(),
            input: "keyword",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_links_are_limited_to_http_and_https() {
        assert_eq!(
            safe_external_url(Some("https://example.com/path")),
            "https://example.com/path"
        );
        assert_eq!(
            safe_external_url(Some("http://example.com")),
            "http://example.com/"
        );
        assert!(safe_external_url(Some("javascript:alert(1)")).is_empty());
        assert!(safe_external_url(Some("data:text/html,hello")).is_empty());
        assert!(safe_external_url(Some("file:///etc/passwd")).is_empty());
        assert!(safe_external_url(Some("/relative")).is_empty());
        assert!(safe_external_url(None).is_empty());
    }

    #[test]
    fn payloads_are_labelled_and_skip_photos() {
        let raw = r#"{"email":"jane@example.com","notes":"","photo":"x"}"#;
        let fields = parse_payload(Some(RecordKind::Email), raw);
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].label, "Email address");
        assert_eq!(fields[0].values, vec!["jane@example.com"]);
    }

    #[test]
    fn multi_value_fields_are_split_for_display() {
        let raw = r#"{"full_name":"Jane Doe","email":"jane@example.com, other@example.com","phone":"+44 7700 900123\n+44 7700 900456"}"#;
        let fields = parse_payload(Some(RecordKind::Person), raw);
        let email = fields
            .iter()
            .find(|field| field.label == "Email addresses")
            .unwrap();
        assert_eq!(email.values, vec!["jane@example.com", "other@example.com"]);
        let phone = fields
            .iter()
            .find(|field| field.label == "Phone numbers")
            .unwrap();
        assert_eq!(phone.values.len(), 2);
    }

    #[test]
    fn highlights_merge_duplicate_facts_from_several_providers() {
        let findings = vec![
            fact(
                "Have I Been Pwned",
                "email",
                "Email address",
                "Jane@Example.com",
                0.9,
            ),
            fact(
                "Gravatar",
                "email",
                "Email address",
                "jane@example.com",
                0.8,
            ),
            fact(
                "Atlas 001",
                "source",
                "Public search page",
                "https://example.com/search?q=jane",
                0.35,
            ),
        ];
        let (highlights, coverage, count) = build_evidence(&findings);
        assert_eq!(count, 1);
        assert_eq!(highlights.len(), 1);
        assert_eq!(highlights[0].sources, 2);
        assert_eq!(highlights[0].category, "contact");
        assert!(highlights[0]
            .also_from
            .iter()
            .any(|source| source == "Gravatar"));
        assert_eq!(coverage[0].label, "Contact");
    }

    #[test]
    fn highlights_keep_one_source_from_flooding_the_summary() {
        let findings = vec![
            fact("Loud", "breach", "Data breach", "Password exposed", 1.0),
            fact("Loud", "email", "Email address", "jane@example.com", 1.0),
            fact("Quiet", "link", "Result", "A useful public page", 0.55),
        ];
        let (highlights, _, _) = build_evidence(&findings);
        assert!(highlights.iter().any(|fact| fact.provider == "Quiet"));
        assert_eq!(highlights[0].provider, "Loud");
        assert!(highlights.len() >= 2);
    }

    #[test]
    fn highlights_skip_dorks_and_challenge_pages() {
        let findings = vec![
            fact(
                "Dork engine",
                "derived",
                "Dork: credentials",
                "\"jane\" (password OR secret)",
                0.8,
            ),
            fact("Baidu", "page", "Page title", "百度安全验证", 0.8),
            fact("Search", "link", "Result", "Web Mode", 0.6),
            fact(
                "Have I Been Pwned",
                "breach",
                "Breach disclosure",
                "Password found in an old leak",
                0.9,
            ),
        ];
        let (highlights, coverage, count) = build_evidence(&findings);
        assert_eq!(count, 1);
        assert_eq!(highlights.len(), 1);
        assert_eq!(highlights[0].category, "security");
        assert_eq!(coverage.len(), 1);
    }

    #[test]
    fn highlights_limit_generic_web_results() {
        let mut findings = vec![fact(
            "Contact source",
            "email",
            "Email address",
            "jane@example.com",
            0.9,
        )];
        for index in 0..6 {
            findings.push(fact(
                &format!("Search {index}"),
                "link",
                "Result",
                &format!("Public result {index}"),
                0.6,
            ));
        }
        let (highlights, _, _) = build_evidence(&findings);
        assert_eq!(
            highlights
                .iter()
                .filter(|fact| fact.category == "web")
                .count(),
            3
        );
        assert_eq!(highlights[0].category, "contact");
    }

    #[test]
    fn security_evidence_outranks_generic_links() {
        let high = fact(
            "Breach service",
            "breach",
            "Breach disclosure",
            "Password found in an old leak",
            0.9,
        );
        let low = fact("Web search", "link", "Result", "An unrelated page", 0.6);
        assert!(
            evidence_score(&high, EvidenceCategory::Security, false)
                > evidence_score(&low, EvidenceCategory::Web, false)
        );
    }

    fn fact(provider: &str, kind: &str, title: &str, value: &str, confidence: f32) -> Finding {
        Finding {
            provider: provider.into(),
            kind: kind.into(),
            title: title.into(),
            value: value.into(),
            detail: None,
            url: None,
            confidence,
        }
    }

    #[test]
    fn images_require_https() {
        assert_eq!(
            safe_image_url(Some("https://example.com/avatar.png")),
            "https://example.com/avatar.png"
        );
        assert!(safe_image_url(Some("http://example.com/avatar.png")).is_empty());
        assert!(safe_image_url(Some("javascript:alert(1)")).is_empty());
    }
}
