//! The numbered OSINT source atlas.
//!
//! Every source in the atlas is a Rust definition with:
//!
//! * a stable `sNNN` provider id used by settings and logs;
//! * the selector kinds it accepts;
//! * an access mode (open fetch, API key, authenticated session, Tor, local
//!   transform, or a manual public search page);
//! * the exact endpoint or search URL.
//!
//! Generic response handling keeps the catalogue maintainable: JSON is flattened
//! into facts, HTML result links are extracted, feeds become entries, and XML is
//! read tag by tag. Sources that need a session or paid API still appear in the
//! catalogue, but they return `skipped` until the documented environment
//! variables are set. No credentials are stored in the database or rendered in
//! logs.

mod ecosystem;
mod group_a;
mod group_b;
mod group_c;
mod group_d;
mod group_e;
mod group_f;
mod group_g;
mod group_h;
mod group_i;
mod group_j;

use std::collections::HashSet;
use std::env;
use std::time::Instant;

use base64::Engine as _;
use serde_json::Value;

use crate::{
    elapsed_ms, extract, finding, read_body, Attempt, Engine, FetchError, Finding, Outcome,
};

pub const ALL_KINDS: &[&str] = &[
    "name",
    "organization",
    "keyword",
    "event",
    "document",
    "vehicle",
    "username",
    "email",
    "phone",
    "domain",
    "ip",
    "url",
    "image",
    "hash",
    "crypto_address",
    "asn",
    "mac",
];

pub const WEB_KINDS: &[&str] = &[
    "name",
    "organization",
    "keyword",
    "event",
    "document",
    "vehicle",
];
pub const PEOPLE_KINDS: &[&str] = &["name", "username", "email", "phone", "organization"];
pub const SOCIAL_KINDS: &[&str] = &["username", "name", "keyword"];
pub const DOMAIN_KINDS: &[&str] = &["domain", "organization", "url"];
pub const NETWORK_KINDS: &[&str] = &["domain", "ip", "asn", "url"];
pub const EMAIL_KINDS: &[&str] = &["email", "name", "organization"];
pub const PHONE_KINDS: &[&str] = &["phone"];
pub const ORG_KINDS: &[&str] = &["organization", "name", "keyword"];
pub const USER_KINDS: &[&str] = &["username", "name"];
pub const CRYPTO_KINDS: &[&str] = &["crypto_address"];
pub const DATA_KINDS: &[&str] = &["keyword", "name", "organization"];
pub const GEO_KINDS: &[&str] = &["keyword", "name", "organization", "place"];
pub const DOMAIN_IP_KINDS: &[&str] = &["domain", "ip"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Html,
    Text,
    Feed,
    Xml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    PostJson,
}

/// How a source proves access. Environment variable names are explicit so the
/// settings page can point at the right key without storing it.
#[derive(Debug, Clone, Copy)]
pub enum Auth {
    None,
    Header {
        env: &'static str,
        header: &'static str,
    },
    HeaderPrefix {
        env: &'static str,
        header: &'static str,
        prefix: &'static str,
    },
    Bearer {
        env: &'static str,
    },
    Query {
        env: &'static str,
    },
    Basic {
        user_env: &'static str,
        pass_env: &'static str,
    },
    /// `MAGPIE_GOOGLE_COOKIE` plus `MAGPIE_GOOGLE_KEY` (the key used as the
    /// `key` query parameter). Optionally `MAGPIE_GOOGLE_AUTHORIZATION` for the
    /// SAPISIDHASH header.
    GoogleSession,
    /// `MAGPIE_TEAMS_TOKEN`, an operator supplied Microsoft Graph or Teams token.
    TeamsSession,
}

impl Auth {
    pub const fn none() -> Self {
        Self::None
    }

    pub const fn header(env: &'static str, header: &'static str) -> Self {
        Self::Header { env, header }
    }

    pub const fn header_prefix(
        env: &'static str,
        header: &'static str,
        prefix: &'static str,
    ) -> Self {
        Self::HeaderPrefix {
            env,
            header,
            prefix,
        }
    }

    pub const fn bearer(env: &'static str) -> Self {
        Self::Bearer { env }
    }

    pub const fn query(env: &'static str) -> Self {
        Self::Query { env }
    }

    pub const fn basic(user_env: &'static str, pass_env: &'static str) -> Self {
        Self::Basic { user_env, pass_env }
    }

    pub const fn google_session() -> Self {
        Self::GoogleSession
    }

    pub const fn teams_session() -> Self {
        Self::TeamsSession
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LocalCheck {
    DorkGenerator,
    UsernameVariants,
    Typosquat,
    EmailPatterns,
    Decode,
    UrlParts,
    IocExtract,
    GaiaId,
    PhonePlan,
    WorkspaceCheck,
    EntraDiscovery,
    AzureBlob,
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Fetch {
        url: &'static str,
        format: Format,
        method: Method,
        body: &'static str,
        headers: &'static [(&'static str, &'static str)],
    },
    Link {
        url: &'static str,
    },
    Local {
        check: LocalCheck,
        url: &'static str,
    },
    Tor {
        url: &'static str,
        format: Format,
    },
}

pub const fn get(url: &'static str, format: Format) -> Action {
    Action::Fetch {
        url,
        format,
        method: Method::Get,
        body: "",
        headers: &[],
    }
}

pub const fn post(url: &'static str, body: &'static str) -> Action {
    Action::Fetch {
        url,
        format: Format::Json,
        method: Method::PostJson,
        body,
        headers: &[],
    }
}

pub const fn post_with_headers(
    url: &'static str,
    body: &'static str,
    headers: &'static [(&'static str, &'static str)],
) -> Action {
    Action::Fetch {
        url,
        format: Format::Json,
        method: Method::PostJson,
        body,
        headers,
    }
}

pub const fn link(url: &'static str) -> Action {
    Action::Link { url }
}

pub const fn local(check: LocalCheck, url: &'static str) -> Action {
    Action::Local { check, url }
}

pub const fn tor(url: &'static str, format: Format) -> Action {
    Action::Tor { url, format }
}

#[derive(Debug)]
pub struct SourceDef {
    pub number: u16,
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub kinds: &'static [&'static str],
    pub action: Action,
    pub auth: Auth,
}

impl SourceDef {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        number: u16,
        id: &'static str,
        label: &'static str,
        group: &'static str,
        description: &'static str,
        kinds: &'static [&'static str],
        action: Action,
        auth: Auth,
    ) -> Self {
        Self {
            number,
            id,
            label,
            group,
            description,
            kinds,
            action,
            auth,
        }
    }

    pub fn url(&self) -> &'static str {
        match self.action {
            Action::Fetch { url, .. }
            | Action::Link { url }
            | Action::Local { url, .. }
            | Action::Tor { url, .. } => url,
        }
    }
}

/// Compact constructor used by the group modules.
macro_rules! src {
    ($n:expr, $id:literal, $label:literal, $group:literal, $desc:literal, $kinds:expr, $action:expr, $auth:expr) => {
        SourceDef::new($n, $id, $label, $group, $desc, $kinds, $action, $auth)
    };
}
pub(crate) use src;

pub fn all() -> impl Iterator<Item = &'static SourceDef> {
    group_a::SOURCES
        .iter()
        .chain(group_b::SOURCES.iter())
        .chain(group_c::SOURCES.iter())
        .chain(group_d::SOURCES.iter())
        .chain(group_e::SOURCES.iter())
        .chain(group_f::SOURCES.iter())
        .chain(group_g::SOURCES.iter())
        .chain(group_h::SOURCES.iter())
        .chain(group_i::SOURCES.iter())
        .chain(group_j::SOURCES.iter())
        .chain(ecosystem::SOURCES.iter())
}

pub fn for_selector(kind: magpie_core::selector::SelectorType) -> Vec<&'static SourceDef> {
    let kind = kind.as_str();
    all()
        .filter(|source| source.kinds.contains(&kind))
        .collect()
}

pub fn provider_infos() -> Vec<crate::ProviderInfo> {
    all()
        .map(|source| crate::ProviderInfo {
            id: source.id,
            label: source.label,
            group: source.group,
            description: source.description,
            kinds: source.kinds,
        })
        .collect()
}

impl Engine {
    pub(crate) async fn run_atlas_source(
        &self,
        source: &'static SourceDef,
        query: &str,
    ) -> Outcome {
        // Ecosystem pivots accept only the identifiers they can actually use.
        if source.id == "s351" && !query.contains('@') && !is_gaia(query) {
            return skipped(source.id, "supply an email address or 21 digit GAIA ID");
        }
        if source.id == "s353" && !is_gaia(query) && !query.contains("maps/contrib") {
            return skipped(
                source.id,
                "supply a 21 digit GAIA ID or Maps contributor URL",
            );
        }
        if source.id == "s352" && drive_file_id(query).is_none() {
            return skipped(source.id, "supply a public Google Drive file URL or ID");
        }
        if source.id == "s121" && !is_vin(query) {
            return skipped(source.id, "supply a 17 character VIN");
        }
        if source.id == "s145" && query.contains(char::is_whitespace) {
            return skipped(source.id, "supply a Bitbucket workspace or username");
        }
        if source.id == "s213" && !is_bitcoin_address(query) {
            return skipped(source.id, "supply a Bitcoin address");
        }
        if source.id == "s214" && !is_ethereum_address(query) {
            return skipped(source.id, "supply an Ethereum address");
        }
        if source.id == "s217" && !query.trim().ends_with(".eth") && !is_ethereum_address(query) {
            return skipped(source.id, "supply an ENS name or Ethereum address");
        }
        if source.id == "s254"
            && !query.contains('@')
            && !is_domainish(query)
            && (query.contains(char::is_whitespace) || query.len() > 64)
        {
            return skipped(source.id, "supply an email, username or domain");
        }
        if source.id == "s270" && (query.contains(char::is_whitespace) || query.len() > 214) {
            return skipped(source.id, "supply an npm package name");
        }
        if source.id == "s335"
            && (query.split('/').count() != 2
                || query.contains(char::is_whitespace)
                || query.split('/').any(str::is_empty))
        {
            return skipped(source.id, "supply owner/repository");
        }
        match source.action {
            Action::Link { url } => manual(source, &expand(url, query, None), false),
            Action::Local { check, .. } => self.local_check(source, check, query).await,
            Action::Tor { url, .. } => {
                let Some(proxy_url) = env::var("MAGPIE_TOR_PROXY")
                    .ok()
                    .filter(|value| !value.is_empty())
                else {
                    return skipped(
                        source.id,
                        "set MAGPIE_TOR_PROXY to a SOCKS5 proxy before querying Tor sources",
                    );
                };
                let proxy = match reqwest::Proxy::all(&proxy_url) {
                    Ok(proxy) => proxy,
                    Err(error) => return skipped(source.id, error.to_string()),
                };
                let client = match reqwest::Client::builder()
                    .user_agent(crate::USER_AGENT)
                    .proxy(proxy)
                    .timeout(crate::REQUEST_TIMEOUT)
                    .build()
                {
                    Ok(client) => client,
                    Err(error) => return skipped(source.id, error.to_string()),
                };
                fetched(
                    source,
                    &expand(url, query, None),
                    Format::Html,
                    Method::Get,
                    "",
                    &[],
                    None,
                    None,
                    None,
                    &client,
                )
                .await
            }
            Action::Fetch {
                url,
                format,
                method,
                body,
                headers,
            } => {
                let (auth_headers, key, basic) = match resolve_auth(source.auth) {
                    Ok(values) => values,
                    Err(message) => return skipped(source.id, message),
                };
                // GAIA ids use the person endpoint; email lookups use the email
                // lookup endpoint. Both are part of the same GHunt connector.
                let url: String = if source.id == "s351" && is_gaia(query) {
                    "https://people-pa.clients6.google.com/v2/people?key={key}&person_id={q}&requestMask.includeField.paths=person.metadata&requestMask.includeField.paths=person.name&requestMask.includeField.paths=person.photo&requestMask.includeField.paths=person.email&requestMask.includeContainer=PROFILE".to_string()
                } else if source.id == "s254" {
                    let endpoint = if query.contains('@') {
                        "search-by-email?email="
                    } else if is_domainish(query) {
                        "search-by-domain?domain="
                    } else {
                        "search-by-username?username="
                    };
                    format!(
                        "https://cavalier.hudsonrock.com/api/json/v2/osint-tools/{endpoint}{}",
                        crate::urlencode(query)
                    )
                } else {
                    url.to_string()
                };
                let url = expand(&url, query, key.as_deref());
                let body = expand(body, query, key.as_deref());
                fetched(
                    source,
                    &url,
                    format,
                    method,
                    &body,
                    headers,
                    auth_headers,
                    key,
                    basic,
                    &self.http,
                )
                .await
            }
        }
    }

    async fn local_check(
        &self,
        source: &'static SourceDef,
        check: LocalCheck,
        query: &str,
    ) -> Outcome {
        match check {
            LocalCheck::DorkGenerator => local_findings(source, dorks(query)),
            LocalCheck::UsernameVariants => {
                let mut values = Vec::new();
                let base = query.trim_start_matches('@');
                for variant in [
                    base.to_string(),
                    base.replace(' ', ""),
                    base.replace(' ', "."),
                    base.replace(' ', "_"),
                    format!("{base}1"),
                    format!("real{base}"),
                    format!("{base}official"),
                    format!("{base}_"),
                ] {
                    if !variant.is_empty() {
                        values.push(variant);
                    }
                }
                local_findings(
                    source,
                    values.into_iter().map(|value| ("Username variant", value)),
                )
            }
            LocalCheck::Typosquat => {
                let domain = domain_of(query);
                let Some((name, tld)) = domain.rsplit_once('.') else {
                    return skipped(source.id, "supply a domain to generate permutations");
                };
                let mut values = Vec::new();
                for variant in [
                    format!("{name}s.{tld}"),
                    format!("{name}-{tld}.com"),
                    format!("{name}{tld}.com"),
                    format!("www{name}.{tld}"),
                    format!("{name}-online.{tld}"),
                    format!("{name}.net"),
                    format!("{name}.org"),
                ] {
                    values.push(variant);
                }
                local_findings(
                    source,
                    values.into_iter().map(|value| ("Permuted domain", value)),
                )
            }
            LocalCheck::EmailPatterns => {
                let domain = if query.contains('@') {
                    query.rsplit_once('@').map(|(_, d)| d).unwrap_or(query)
                } else {
                    query
                };
                let domain = domain_of(domain);
                let patterns = [
                    "first.last",
                    "f.last",
                    "firstl",
                    "first_last",
                    "first",
                    "last.first",
                ];
                local_findings(
                    source,
                    patterns
                        .into_iter()
                        .map(|pattern| ("Email pattern", format!("{pattern}@{domain}"))),
                )
            }
            LocalCheck::Decode => local_findings(source, decoders(query)),
            LocalCheck::UrlParts => local_findings(source, url_parts(query)),
            LocalCheck::IocExtract => local_findings(source, iocs(query)),
            LocalCheck::GaiaId => {
                if is_gaia(query) {
                    local_findings(source, [("GAIA ID", query.trim().to_string())])
                } else {
                    skipped(source.id, "supply a 21 digit GAIA ID")
                }
            }
            LocalCheck::PhonePlan => {
                let outcome = self.phone(query).await;
                retag(outcome, source)
            }
            LocalCheck::WorkspaceCheck => {
                if !is_domainish(query) {
                    return skipped(source.id, "supply a domain name");
                }
                self.workspace_check(source, query).await
            }
            LocalCheck::EntraDiscovery => {
                if !is_domainish(query) {
                    return skipped(source.id, "supply a domain name");
                }
                self.entra_discovery(source, query).await
            }
            LocalCheck::AzureBlob => self.azure_blob(source, query).await,
        }
    }

    async fn workspace_check(&self, source: &'static SourceDef, query: &str) -> Outcome {
        let domain = domain_of(query);
        let started = Instant::now();
        let url = format!(
            "https://dns.google/resolve?name={}&type=MX",
            crate::urlencode(&domain)
        );
        let mut findings = Vec::new();
        let mut attempts = Vec::new();
        match self.get_json_accept(&url, "application/dns-json").await {
            Ok((value, status)) => {
                let records = extract::doh_values(&value);
                let google = records.iter().any(|record| {
                    let lower = record.to_ascii_lowercase();
                    lower.contains("google.com") || lower.contains("googlemail.com")
                });
                findings.push(finding(
                    source.label,
                    "domain",
                    "Mail provider",
                    if google {
                        "Google Workspace MX records detected".to_string()
                    } else {
                        "No Google Workspace MX records".to_string()
                    },
                ));
                findings.push(finding(
                    source.label,
                    "domain",
                    "MX records",
                    records.join(", "),
                ));
                attempts.push(Attempt::new(
                    source.id,
                    "ok",
                    elapsed_ms(started),
                    findings.len() as i64,
                    Some(status),
                    None,
                ));
            }
            Err(error) => attempts.push(Attempt::from_error(source.id, &error, started.elapsed())),
        }
        Outcome { findings, attempts }
    }

    async fn entra_discovery(&self, source: &'static SourceDef, query: &str) -> Outcome {
        let domain = domain_of(query);
        let started = Instant::now();
        let mut attempts = Vec::new();
        let mut findings = Vec::new();
        let config = format!(
            "https://login.microsoftonline.com/{}/v2.0/.well-known/openid-configuration",
            crate::urlencode(&domain)
        );
        match self.get_json_accept(&config, "application/json").await {
            Ok((value, status)) => {
                for (name, key) in [
                    ("Issuer", "issuer"),
                    ("Authorization endpoint", "authorization_endpoint"),
                    ("Token endpoint", "token_endpoint"),
                ] {
                    if let Some(text) = value.get(key).and_then(Value::as_str) {
                        findings.push(finding(source.label, "domain", name, text));
                    }
                }
                let tenant = value
                    .get("issuer")
                    .and_then(Value::as_str)
                    .and_then(|issuer| issuer.split('/').nth(3))
                    .filter(|id| id.len() > 8)
                    .map(str::to_string);
                if let Some(tenant) = tenant {
                    findings.push(finding(source.label, "domain", "Tenant ID", tenant));
                }
                attempts.push(Attempt::new(
                    source.id,
                    "ok",
                    elapsed_ms(started),
                    findings.len() as i64,
                    Some(status),
                    None,
                ));
            }
            Err(error) => attempts.push(Attempt::from_error(source.id, &error, started.elapsed())),
        }
        let realm = format!(
            "https://login.microsoftonline.com/getuserrealm.srf?login={}&xml=1",
            crate::urlencode(&domain)
        );
        if let Ok((xml, status)) = self.get_text(&realm).await {
            for tag in [
                "NameSpaceType",
                "FederationBrandName",
                "AuthURL",
                "DomainName",
            ] {
                if let Some(text) = extract::xml_tag(&xml, tag) {
                    findings.push(finding(source.label, "domain", tag, text));
                }
            }
            attempts.push(Attempt::new(
                source.id,
                "ok",
                elapsed_ms(started),
                findings.len() as i64,
                Some(status),
                None,
            ));
        }
        Outcome { findings, attempts }
    }

    async fn azure_blob(&self, source: &'static SourceDef, query: &str) -> Outcome {
        let base = domain_of(query);
        let stem = base.split('.').next().unwrap_or(&base);
        let clean: String = stem
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let clean = clean.trim_matches('-').to_ascii_lowercase();
        if clean.len() < 3 {
            return skipped(
                source.id,
                "supply an organization or domain with a usable name",
            );
        }
        let mut candidates = vec![clean.clone()];
        if !clean.contains('-') {
            candidates.push(format!("{clean}-storage"));
            candidates.push(format!("{clean}storage"));
        }
        candidates.push(format!("{clean}-blob"));
        candidates.truncate(4);
        let mut findings = Vec::new();
        let mut attempts = Vec::new();
        for candidate in candidates {
            let started = Instant::now();
            let url = format!("https://{candidate}.blob.core.windows.net/?comp=list&maxresults=5");
            match tokio::time::timeout(std::time::Duration::from_secs(5), self.get_text(&url)).await
            {
                Ok(Ok((body, status))) => {
                    let containers = xml_values(&body, "Name");
                    let count = containers.len() as i64;
                    attempts.push(Attempt::new(
                        source.id,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    for container in containers.into_iter().take(5) {
                        findings.push(finding(
                            source.label,
                            "bucket",
                            "Public Azure container",
                            format!("{candidate}/{container}"),
                        ));
                    }
                }
                Ok(Err(FetchError::Status(code))) if matches!(code, 403 | 404 | 409) => {
                    // The account exists but does not expose a public listing,
                    // or the guessed account name does not exist.
                    attempts.push(Attempt::new(
                        source.id,
                        "empty",
                        elapsed_ms(started),
                        0,
                        Some(code),
                        None,
                    ));
                }
                Ok(Err(error)) => {
                    attempts.push(Attempt::from_error(source.id, &error, started.elapsed()))
                }
                Err(_) => attempts.push(Attempt::new(
                    source.id,
                    "timeout",
                    elapsed_ms(started),
                    0,
                    None,
                    Some("Azure blob probe timed out".into()),
                )),
            }
        }
        Outcome { findings, attempts }
    }
}

fn manual(source: &'static SourceDef, url: &str, keyed: bool) -> Outcome {
    let mut result = finding(source.label, "source", "Public search page", url);
    result.detail = Some(if keyed {
        "This source needs its API credentials before automated results can be returned.".into()
    } else {
        source.description.to_string()
    });
    result.url = Some(url.to_string());
    result.confidence = 0.35;
    Outcome {
        findings: vec![result],
        attempts: vec![Attempt::new(source.id, "ok", 0, 1, None, None)],
    }
}

fn skipped(provider: &str, message: impl Into<String>) -> Outcome {
    Outcome {
        findings: Vec::new(),
        attempts: vec![Attempt::new(
            provider,
            "skipped",
            0,
            0,
            None,
            Some(message.into()),
        )],
    }
}

fn local_findings(
    source: &'static SourceDef,
    values: impl IntoIterator<Item = (&'static str, String)>,
) -> Outcome {
    let mut findings = Vec::new();
    for (title, value) in values {
        if value.trim().is_empty() {
            continue;
        }
        findings.push(finding(source.label, "derived", title, value));
        if findings.len() >= 20 {
            break;
        }
    }
    let count = findings.len() as i64;
    Outcome {
        findings,
        attempts: vec![Attempt::new(
            source.id,
            if count > 0 { "ok" } else { "empty" },
            0,
            count,
            None,
            None,
        )],
    }
}

fn retag(mut outcome: Outcome, source: &'static SourceDef) -> Outcome {
    for finding in &mut outcome.findings {
        finding.provider = source.label.into();
    }
    for attempt in &mut outcome.attempts {
        attempt.provider = source.id.into();
    }
    outcome
}

#[allow(clippy::too_many_arguments)]
async fn fetched(
    source: &'static SourceDef,
    url: &str,
    format: Format,
    method: Method,
    body: &str,
    headers: &[(&str, &str)],
    auth_headers: Option<Vec<(String, String)>>,
    _key: Option<String>,
    basic: Option<(String, String)>,
    http: &reqwest::Client,
) -> Outcome {
    let started = Instant::now();
    let mut request = match method {
        Method::Get => http.get(url),
        Method::PostJson => http
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string()),
    };
    request = request.header(
        reqwest::header::ACCEPT,
        match format {
            Format::Json => "application/json",
            Format::Html => "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5",
            Format::Feed | Format::Xml => {
                "application/rss+xml,application/atom+xml,application/xml,text/xml;q=0.9,*/*;q=0.5"
            }
            Format::Text => "text/plain,text/html;q=0.5,*/*;q=0.2",
        },
    );
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    if let Some(values) = auth_headers {
        for (name, value) in values {
            request = request.header(name, value);
        }
    }
    if let Some((user, password)) = basic {
        request = request.basic_auth(user, Some(password));
    }
    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => return failure(source.id, &FetchError::from(error), started),
    };
    let status = response.status().as_u16();
    if status == 404 && matches!(source.id, "s056" | "s145") {
        // No published key or workspace is a normal empty result.
        return Outcome {
            findings: Vec::new(),
            attempts: vec![Attempt::new(
                source.id,
                "empty",
                elapsed_ms(started),
                0,
                Some(404),
                None,
            )],
        };
    }
    if !(200..300).contains(&status) {
        return failure(source.id, &FetchError::Status(status), started);
    }
    // Modern search pages routinely exceed half a megabyte. Keep the cap
    // bounded, but high enough for pages such as YouTube results to parse.
    let limit = match format {
        Format::Json => 6 * 1024 * 1024,
        Format::Html | Format::Feed | Format::Xml => 3 * 1024 * 1024,
        Format::Text => 1024 * 1024,
    };
    let bytes = match read_body(response, limit).await {
        Ok(bytes) => bytes,
        Err(error) => return failure(source.id, &error, started),
    };
    let text = String::from_utf8_lossy(&bytes);
    let findings = match format {
        Format::Json => match serde_json::from_str::<Value>(&text) {
            Ok(value) => json_findings(source.label, &value, 8),
            Err(error) => {
                return failure(source.id, &FetchError::Parse(error.to_string()), started)
            }
        },
        Format::Html => html_findings(source.label, &text, url, 8),
        Format::Feed => feed_findings(source.label, &text, 8),
        Format::Xml => xml_findings(source.label, &text, 12),
        Format::Text => text_findings(source.label, &text, 8),
    };
    let count = findings.len() as i64;
    Outcome {
        findings,
        attempts: vec![Attempt::new(
            source.id,
            if count > 0 { "ok" } else { "empty" },
            elapsed_ms(started),
            count,
            Some(status),
            None,
        )],
    }
}

type AuthParts = (
    Option<Vec<(String, String)>>,
    Option<String>,
    Option<(String, String)>,
);

fn resolve_auth(auth: Auth) -> Result<AuthParts, String> {
    let value = |name: &str| {
        env::var(name)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    match auth {
        Auth::None => Ok((None, None, None)),
        Auth::Header { env, header } => {
            let value = value(env).ok_or_else(|| format!("set {env} to enable this source"))?;
            Ok((Some(vec![(header.to_string(), value)]), None, None))
        }
        Auth::HeaderPrefix {
            env,
            header,
            prefix,
        } => {
            let value = value(env).ok_or_else(|| format!("set {env} to enable this source"))?;
            Ok((
                Some(vec![(header.to_string(), format!("{prefix}{value}"))]),
                None,
                None,
            ))
        }
        Auth::Bearer { env } => {
            let value = value(env).ok_or_else(|| format!("set {env} to enable this source"))?;
            Ok((
                Some(vec![("Authorization".into(), format!("Bearer {value}"))]),
                None,
                None,
            ))
        }
        Auth::Query { env } => {
            let value = value(env).ok_or_else(|| format!("set {env} to enable this source"))?;
            Ok((None, Some(value), None))
        }
        Auth::Basic { user_env, pass_env } => {
            let user =
                value(user_env).ok_or_else(|| format!("set {user_env} to enable this source"))?;
            let pass = value(pass_env).unwrap_or_default();
            Ok((None, None, Some((user, pass))))
        }
        Auth::GoogleSession => {
            let cookie = value("MAGPIE_GOOGLE_COOKIE").ok_or_else(|| {
                "set MAGPIE_GOOGLE_COOKIE and MAGPIE_GOOGLE_KEY from GHunt Companion".to_string()
            })?;
            let key = value("MAGPIE_GOOGLE_KEY")
                .ok_or_else(|| "set MAGPIE_GOOGLE_KEY from GHunt Companion".to_string())?;
            let mut headers = vec![("Cookie".to_string(), cookie)];
            if let Some(authorization) = value("MAGPIE_GOOGLE_AUTHORIZATION") {
                headers.push(("Authorization".to_string(), authorization));
            }
            Ok((Some(headers), Some(key), None))
        }
        Auth::TeamsSession => {
            let token = value("MAGPIE_TEAMS_TOKEN").ok_or_else(|| {
                "set MAGPIE_TEAMS_TOKEN from an authorized M365 session".to_string()
            })?;
            Ok((
                Some(vec![("Authorization".into(), format!("Bearer {token}"))]),
                None,
                None,
            ))
        }
    }
}

fn expand(template: &str, query: &str, key: Option<&str>) -> String {
    if template.is_empty() {
        return String::new();
    }
    let encoded = crate::urlencode(query);
    let domain = domain_of(query);
    let (email_local, email_domain) = query
        .split_once('@')
        .map(|(local, domain)| (local.to_string(), domain.to_ascii_lowercase()))
        .unwrap_or_else(|| (query.to_string(), domain.clone()));
    let phone: String = query.chars().filter(char::is_ascii_digit).collect();
    let username = query
        .trim_start_matches('@')
        .split('@')
        .next()
        .unwrap_or(query)
        .to_string();
    let gaia = if is_gaia(query) {
        query.trim().to_string()
    } else {
        String::new()
    };
    let drive_id = drive_file_id(query).unwrap_or_default();
    let contributor = query
        .split("/contrib/")
        .nth(1)
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .filter(|id| !id.is_empty())
        .unwrap_or(query);
    let b64 = base64::engine::general_purpose::STANDARD.encode(query);
    let raw_url = if query.trim().starts_with("https://") || query.trim().starts_with("http://") {
        query.trim()
    } else {
        ""
    };
    // Slash-separated identifiers such as GitHub's owner/repository keep their
    // path separators; each segment is still percent encoded.
    let path = query
        .split('/')
        .map(crate::urlencode)
        .collect::<Vec<_>>()
        .join("/");
    let mut out = template
        .replace("{q}", &encoded)
        .replace("{q_path}", &path)
        .replace("{url}", raw_url)
        .replace("{q_b64}", &crate::urlencode(&b64))
        .replace("{raw}", &query.replace('\\', "\\\\").replace('"', "\\\""))
        .replace("{domain}", &crate::urlencode(&domain))
        .replace("{email_local}", &crate::urlencode(&email_local))
        .replace("{email_domain}", &crate::urlencode(&email_domain))
        .replace("{username}", &crate::urlencode(&username))
        .replace("{phone}", &phone)
        .replace("{gaia}", &gaia)
        .replace("{drive_id}", &crate::urlencode(&drive_id))
        .replace("{contributor}", &crate::urlencode(contributor))
        .replace("{ip}", &crate::urlencode(query))
        .replace("{asn}", &crate::urlencode(query))
        .replace("{key}", key.unwrap_or(""));
    if out.contains("{") {
        // Unknown placeholders are intentionally left visible so tests catch
        // catalogue typos rather than sending a malformed URL.
        out = out.trim().to_string();
    }
    out
}

fn domain_of(query: &str) -> String {
    if let Ok(url) = url::Url::parse(query) {
        if let Some(host) = url.host_str() {
            return host.trim_start_matches("www.").to_ascii_lowercase();
        }
    }
    query
        .rsplit_once('@')
        .map(|(_, domain)| domain)
        .unwrap_or(query)
        .split(['/', ':'])
        .next()
        .unwrap_or(query)
        .trim()
        .trim_start_matches("www.")
        .to_ascii_lowercase()
}

fn drive_file_id(query: &str) -> Option<String> {
    if let Some(rest) = query.split("/d/").nth(1) {
        return rest.split('/').next().map(str::to_string);
    }
    if let Some(rest) = query.split("id=").nth(1) {
        return rest.split('&').next().map(str::to_string);
    }
    let trimmed = query.trim();
    if trimmed.len() > 20
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(trimmed.to_string());
    }
    None
}

fn is_gaia(value: &str) -> bool {
    let value = value.trim();
    value.len() == 21 && value.chars().all(|c| c.is_ascii_digit())
}

fn is_vin(value: &str) -> bool {
    let value = value.trim();
    value.len() == 17
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() && !matches!(c, 'I' | 'O' | 'Q'))
}

fn is_domainish(value: &str) -> bool {
    let domain = domain_of(value);
    domain.contains('.') && !domain.contains(char::is_whitespace) && domain.len() > 3
}

fn is_bitcoin_address(value: &str) -> bool {
    let value = value.trim();
    (26..=62).contains(&value.len())
        && (value.starts_with('1') || value.starts_with('3') || value.starts_with("bc1"))
}

fn is_ethereum_address(value: &str) -> bool {
    let value = value.trim();
    value.len() == 42
        && value.starts_with("0x")
        && value[2..].chars().all(|c| c.is_ascii_hexdigit())
}

fn failure(provider: &str, error: &FetchError, started: Instant) -> Outcome {
    Outcome {
        findings: Vec::new(),
        attempts: vec![Attempt::from_error(provider, error, started.elapsed())],
    }
}

// ---------------------------------------------------------------------------
// Response readers
// ---------------------------------------------------------------------------

fn html_findings(provider: &str, html: &str, base: &str, max: usize) -> Vec<Finding> {
    let mut findings = Vec::new();
    let base_url = url::Url::parse(base).ok();
    for (href, text) in anchors(html) {
        if findings.len() >= max {
            break;
        }
        let href = href.trim();
        if href.is_empty()
            || href.starts_with('#')
            || href.starts_with("javascript:")
            || href.starts_with("mailto:")
            || href.starts_with("tel:")
        {
            continue;
        }
        let mut absolute = base_url
            .as_ref()
            .and_then(|base| base.join(href).ok())
            .map(|url| url.to_string())
            .unwrap_or_else(|| href.to_string());
        absolute = unwrap_redirect(&absolute);
        let lower = absolute.to_ascii_lowercase();
        if [
            "/login",
            "/signin",
            "/signup",
            "/register",
            "/privacy",
            "/terms",
            "/cookies",
            "/help",
            "/about",
            "/settings",
            "/preferences",
            "/search?",
            "/account",
        ]
        .iter()
        .any(|part| lower.contains(part))
        {
            continue;
        }
        let lower_text = text.to_ascii_lowercase();
        if text.len() < 4
            || matches!(
                lower_text.as_str(),
                "here"
                    | "feedback"
                    | "images"
                    | "news"
                    | "videos"
                    | "ask"
                    | "all"
                    | "maps"
                    | "shopping"
                    | "more"
                    | "sign in"
                    | "log in"
                    | "login"
                    | "privacy"
                    | "terms"
                    | "about"
                    | "help"
                    | "settings"
                    | "next"
                    | "previous"
                    | "view"
                    | "share"
                    | "home"
                    | "menu"
                    | "filters"
                    | "tools"
                    | "web"
                    | "flights"
                    | "read more"
                    | "more on reddit.com"
                    | "ai mode"
                    | "goggles"
                    | "contact"
                    | "web mode"
                    | "all features"
                    | "feedback form"
            )
            || lower_text.contains("image challenge")
            || lower_text.contains("verify you are human")
            || lower_text.contains("安全验证")
        {
            continue;
        }
        let mut result = finding(provider, "link", "Result", text);
        result.detail = Some(absolute.clone());
        result.url = Some(absolute);
        result.confidence = 0.55;
        findings.push(result);
    }
    if findings.is_empty() {
        if let Some(title) = extract::html_title(html) {
            let blocked_title = [
                "Google Search",
                "Just a moment...",
                "Access Denied",
                "Attention Required! | Cloudflare",
                "DuckDuckGo",
                "百度安全验证",
                "安全验证",
                "Web Mode",
            ];
            if blocked_title.iter().any(|blocked| title.contains(blocked)) {
                return Vec::new();
            }
            let mut result = finding(provider, "page", "Page title", title);
            result.detail = extract::meta_description(html);
            result.url = Some(base.to_string());
            findings.push(result);
        }
    }
    findings
}

fn unwrap_redirect(href: &str) -> String {
    let Ok(url) = url::Url::parse(href) else {
        return href.to_string();
    };
    for key in ["q", "url", "u", "uddg", "target"] {
        if let Some((_, value)) = url.query_pairs().find(|(name, _)| name == key) {
            if value.starts_with("http://") || value.starts_with("https://") {
                return value.into_owned();
            }
        }
    }
    href.to_string()
}

fn anchors(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<a ") {
        let after = &rest[start..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end];
        let href = attribute(tag, "href").unwrap_or_default();
        let body = &after[tag_end + 1..];
        let Some(close) = body.find("</a>") else {
            break;
        };
        let text = extract::strip_html(&body[..close]);
        if !href.is_empty() && !text.is_empty() {
            out.push((href, text));
        }
        rest = &body[close + 4..];
    }
    out
}

fn attribute(tag: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let start = tag.to_ascii_lowercase().find(&needle)? + needle.len();
    let rest = tag[start..].trim_start();
    if let Some(rest) = rest.strip_prefix('"') {
        return rest.find('"').map(|end| rest[..end].to_string());
    }
    if let Some(rest) = rest.strip_prefix('\'') {
        return rest.find('\'').map(|end| rest[..end].to_string());
    }
    Some(
        rest.split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches('>')
            .to_string(),
    )
}

fn feed_findings(provider: &str, text: &str, max: usize) -> Vec<Finding> {
    let mut findings = Vec::new();
    for part in text
        .split("<item")
        .skip(1)
        .chain(text.split("<entry").skip(1))
    {
        if findings.len() >= max {
            break;
        }
        let title = extract::xml_tag(part, "title").unwrap_or_default();
        let link = extract::xml_tag(part, "link")
            .or_else(|| attribute(part.split("<link").nth(1).unwrap_or(""), "href"))
            .unwrap_or_default();
        let summary = extract::xml_tag(part, "description")
            .or_else(|| extract::xml_tag(part, "summary"))
            .map(|value| extract::strip_html(&value));
        if title.is_empty() && link.is_empty() {
            continue;
        }
        let mut result = finding(
            provider,
            "feed",
            if title.is_empty() {
                "Feed entry"
            } else {
                &title
            },
            if link.is_empty() {
                title.clone()
            } else {
                link.clone()
            },
        );
        result.detail = summary;
        if link.starts_with("http") {
            result.url = Some(link);
        }
        findings.push(result);
    }
    findings
}

fn xml_findings(provider: &str, text: &str, max: usize) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        if tag.starts_with('/')
            || tag.starts_with('?')
            || tag.starts_with('!')
            || tag.contains(' ')
            || tag.ends_with('/')
        {
            rest = &after[end + 1..];
            continue;
        }
        let Some(close) = after.find(&format!("</{tag}>")) else {
            rest = &after[end + 1..];
            continue;
        };
        let value = extract::decode_entities(&after[end + 1..close]);
        let value = value.trim();
        if !value.is_empty() && value.len() < 500 {
            let title = pretty_key(tag);
            findings.push(finding(provider, "xml", &title, value.to_string()));
            if findings.len() >= max {
                break;
            }
        }
        rest = &after[close + tag.len() + 3..];
    }
    findings
}

fn text_findings(provider: &str, text: &str, max: usize) -> Vec<Finding> {
    let mut findings = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.len() < 3 {
            continue;
        }
        let (title, value) = match line.split_once(':') {
            Some((key, value)) if !value.trim().is_empty() => {
                (key.trim().to_string(), value.trim().to_string())
            }
            _ => ("Line".to_string(), line.to_string()),
        };
        findings.push(finding(provider, "text", &title, value));
        if findings.len() >= max {
            break;
        }
    }
    findings
}

fn json_findings(provider: &str, value: &Value, max: usize) -> Vec<Finding> {
    let mut objects = Vec::new();
    collect_objects(value, &mut objects);
    let mut findings = Vec::new();
    let mut seen = HashSet::new();
    for object in objects {
        if findings.len() >= max {
            break;
        }
        let name = pick(
            object,
            &[
                "name",
                "title",
                "display_name",
                "displayName",
                "login",
                "username",
                "domain",
                "ip",
                "email",
                "company",
                "organization",
                "description",
                "summary",
            ],
        );
        let url = pick(
            object,
            &[
                "url",
                "link",
                "permalink",
                "profile_url",
                "html_url",
                "website",
            ],
        );
        let detail = pick(
            object,
            &[
                "description",
                "summary",
                "bio",
                "snippet",
                "location",
                "country",
                "city",
                "company",
                "organization",
            ],
        );
        let value = name.or_else(|| first_scalar(object)).unwrap_or_default();
        if value.trim().is_empty() || !seen.insert(value.clone()) {
            continue;
        }
        let mut result = finding(provider, "json", "Result", value);
        result.detail = detail.filter(|detail| detail != &result.value);
        if let Some(url) = url.filter(|url| url.starts_with("http")) {
            result.url = Some(url);
        }
        findings.push(result);
    }
    // API responses often combine one profile object with top-level status
    // fields. Add those scalars as well so values such as IfExistsResult and
    // ThrottleStatus are not lost.
    if let Value::Object(map) = value {
        for (key, value) in map {
            if findings.len() >= max {
                break;
            }
            if let Some(text) = scalar(value) {
                if seen.insert(text.clone()) {
                    findings.push(finding(provider, "json", &pretty_key(key), text));
                }
            }
        }
    }
    // Fill the remaining slots with labelled scalar paths. This keeps ids and
    // status fields that are siblings of the profile object.
    flatten(value, "", &mut findings, max, &mut seen, provider);
    findings
}

fn collect_objects<'a>(value: &'a Value, out: &mut Vec<&'a serde_json::Map<String, Value>>) {
    match value {
        Value::Object(map) => {
            let is_result = map.values().any(|value| {
                matches!(
                    value,
                    Value::String(text) if text.starts_with("http") || text.contains('@')
                )
            }) || [
                "name", "title", "domain", "email", "ip", "login", "username",
            ]
            .iter()
            .any(|key| map.contains_key(*key));
            if is_result {
                out.push(map);
            }
            for value in map.values() {
                collect_objects(value, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_objects(item, out);
            }
        }
        _ => {}
    }
}

fn flatten(
    value: &Value,
    path: &str,
    findings: &mut Vec<Finding>,
    max: usize,
    seen: &mut HashSet<String>,
    provider: &str,
) {
    if findings.len() >= max {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                flatten(value, &path, findings, max, seen, provider);
            }
        }
        Value::Array(items) => {
            for item in items {
                flatten(item, path, findings, max, seen, provider);
            }
        }
        Value::String(text) if !text.trim().is_empty() => {
            let label = path.rsplit('.').next().unwrap_or(path);
            let title = pretty_key(label);
            let result = finding(provider, "json", &title, text.clone());
            if seen.insert(text.clone()) {
                findings.push(result);
            }
        }
        Value::Number(number) => {
            let label = path.rsplit('.').next().unwrap_or(path);
            let result = finding(provider, "json", &pretty_key(label), number.to_string());
            if seen.insert(result.value.clone()) {
                findings.push(result);
            }
        }
        Value::Bool(flag) => {
            let label = path.rsplit('.').next().unwrap_or(path);
            findings.push(finding(
                provider,
                "json",
                &pretty_key(label),
                flag.to_string(),
            ));
        }
        _ => {}
    }
}

fn pick(map: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(value) = map.get(*key).and_then(scalar) {
            return Some(value);
        }
    }
    None
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn first_scalar(map: &serde_json::Map<String, Value>) -> Option<String> {
    map.values().find_map(scalar)
}

fn pretty_key(key: &str) -> String {
    let mut out = String::new();
    for (index, ch) in key.replace(['_', '-'], " ").chars().enumerate() {
        if index == 0 {
            out.extend(ch.to_uppercase());
        } else if ch.is_uppercase() && !out.ends_with(' ') {
            out.push(' ');
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Local transforms
// ---------------------------------------------------------------------------

fn dorks(query: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "Dork: documents",
            format!("\"{query}\" filetype:pdf OR filetype:doc OR filetype:docx"),
        ),
        (
            "Dork: spreadsheets",
            format!("\"{query}\" filetype:xls OR filetype:xlsx OR filetype:csv"),
        ),
        (
            "Dork: contact details",
            format!("\"{query}\" (email OR phone OR contact)"),
        ),
        (
            "Dork: social profiles",
            format!("\"{query}\" site:linkedin.com OR site:x.com OR site:facebook.com"),
        ),
        (
            "Dork: code",
            format!("\"{query}\" site:github.com OR site:gitlab.com"),
        ),
        ("Dork: directories", format!("\"{query}\" intitle:index.of")),
        (
            "Dork: credentials",
            format!("\"{query}\" (password OR secret OR api_key) -site:github.com"),
        ),
        (
            "Dork: Australian records",
            format!(
                "\"{query}\" (site:abr.business.gov.au OR site:asic.gov.au OR site:ato.gov.au)"
            ),
        ),
    ]
}

fn decoders(query: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if query.len() > 8 {
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(query) {
            if let Ok(text) = String::from_utf8(bytes) {
                if text.chars().filter(|c| !c.is_control()).count() * 2 > text.len() {
                    out.push(("Base64 decode", text));
                }
            }
        }
        if query.starts_with('%') {
            out.push((
                "URL decode",
                url::form_urlencoded::parse(query.as_bytes())
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join("&"),
            ));
        }
        let hex = query.trim_start_matches("0x");
        if hex.len().is_multiple_of(2) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .filter_map(|index| u8::from_str_radix(&hex[index..index + 2], 16).ok())
                .collect();
            if let Ok(text) = String::from_utf8(bytes) {
                if !text.is_empty() {
                    out.push(("Hex decode", text));
                }
            }
        }
        if query.matches('.').count() == 2 {
            for part in query.split('.') {
                if let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(part) {
                    if let Ok(text) = String::from_utf8(bytes) {
                        out.push(("JWT segment", text));
                    }
                }
            }
        }
    }
    out
}

fn url_parts(query: &str) -> Vec<(&'static str, String)> {
    let Ok(url) = url::Url::parse(query) else {
        return Vec::new();
    };
    let mut out = vec![
        ("Scheme", url.scheme().to_string()),
        ("Host", url.host_str().unwrap_or("").to_string()),
        ("Path", url.path().to_string()),
    ];
    if url.query().is_some() {
        for (key, value) in url.query_pairs() {
            out.push((
                "Query parameter",
                if value.is_empty() {
                    key.to_string()
                } else {
                    format!("{key} = {value}")
                },
            ));
        }
    }
    if let Some(port) = url.port() {
        out.push(("Port", port.to_string()));
    }
    out
}

fn iocs(query: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for token in query.split_whitespace() {
        let token = token.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | '"' | '\''));
        if token.contains('@') && token.contains('.') {
            out.push(("Email indicator", token.to_string()));
        } else if token.parse::<std::net::IpAddr>().is_ok() {
            out.push(("IP indicator", token.to_string()));
        } else if token.starts_with("http://") || token.starts_with("https://") {
            out.push(("URL indicator", token.to_string()));
        } else if matches!(token.len(), 32 | 40 | 64)
            && token.chars().all(|c| c.is_ascii_hexdigit())
        {
            out.push(("Hash indicator", token.to_string()));
        }
    }
    out.truncate(20);
    out
}

fn xml_values(text: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        let Some(end) = after.find(&close) else {
            break;
        };
        out.push(extract::decode_entities(&after[..end]));
        rest = &after[end + close.len()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_source_number_is_unique_and_contiguous() {
        let mut numbers = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        for source in all() {
            assert!(
                numbers.insert(source.number),
                "duplicate source number {}",
                source.number
            );
            assert!(ids.insert(source.id), "duplicate source id {}", source.id);
            assert_eq!(source.id, format!("s{:03}", source.number));
            assert!(
                source.label.starts_with(&format!("{:03} ", source.number)),
                "{} label does not start with its number: {}",
                source.id,
                source.label
            );
            assert!(!source.description.is_empty());
            assert!(!source.kinds.is_empty());
        }
        assert_eq!(numbers.len(), 358);
        for number in 1..=358 {
            assert!(numbers.contains(&number), "source {number} is missing");
        }
    }

    #[test]
    fn every_source_matches_a_real_selector() {
        const REAL: &[&str] = &[
            "username",
            "email",
            "phone",
            "domain",
            "ip",
            "url",
            "name",
            "organization",
            "image",
            "hash",
            "crypto_address",
            "asn",
            "mac",
            "keyword",
        ];
        for source in all() {
            assert!(
                source.kinds.iter().any(|kind| REAL.contains(kind)),
                "{} has no real selector kind: {:?}",
                source.id,
                source.kinds
            );
        }
    }

    #[test]
    fn every_selector_has_sources() {
        for kind in [
            magpie_core::selector::SelectorType::Username,
            magpie_core::selector::SelectorType::Email,
            magpie_core::selector::SelectorType::Phone,
            magpie_core::selector::SelectorType::Domain,
            magpie_core::selector::SelectorType::Ip,
            magpie_core::selector::SelectorType::Url,
            magpie_core::selector::SelectorType::Name,
            magpie_core::selector::SelectorType::Organization,
            magpie_core::selector::SelectorType::Image,
            magpie_core::selector::SelectorType::Hash,
            magpie_core::selector::SelectorType::CryptoAddress,
            magpie_core::selector::SelectorType::Asn,
            magpie_core::selector::SelectorType::Mac,
            magpie_core::selector::SelectorType::Keyword,
        ] {
            let count = for_selector(kind).len();
            assert!(count >= 5, "{} has only {count} sources", kind.as_str());
        }
    }

    #[test]
    fn source_urls_expand_without_unknown_placeholders() {
        for source in all() {
            let query = if source.kinds == ["url"] {
                "https://example.com/feed.xml"
            } else {
                "ACME Pty Ltd"
            };
            let url = expand(source.url(), query, Some("key"));
            assert!(
                !url.contains('{') && !url.contains('}'),
                "{} has an unknown placeholder: {url}",
                source.id
            );
            let parsed = url::Url::parse(&url)
                .unwrap_or_else(|error| panic!("{} has an invalid URL {url}: {error}", source.id));
            assert!(
                matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some(),
                "{} is not an absolute web URL: {url}",
                source.id
            );
        }
    }

    #[test]
    fn reads_result_links_and_feeds() {
        let html = r#"<a href="https://example.com/a">Alpha result</a>
            <a href="/login">Login</a>
            <a href="https://example.com/b">Beta result</a>"#;
        let findings = html_findings("Test", html, "https://example.com", 10);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].value, "Alpha result");
        let feed = "<item><title>One</title><link>https://example.com/one</link></item>";
        assert_eq!(feed_findings("Test", feed, 5)[0].title, "One");
    }

    #[test]
    fn gaia_is_21_digits() {
        assert!(is_gaia("123456789012345678901"));
        assert!(!is_gaia("123"));
    }
}
