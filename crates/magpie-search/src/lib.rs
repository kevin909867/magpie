//! Live, keyless OSINT providers with explicit fallback chains.
//!
//! Every provider is best-effort and isolated: a timeout or block is recorded as
//! an attempt and the remaining providers still run. The engine itself stores
//! nothing; the web layer persists [`Outcome`] next to the search record.

mod extract;
mod providers;
mod providers_extra;
pub mod registry;
pub mod sources;

use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

pub use registry::{ProviderInfo, PROVIDERS};

use futures::future::BoxFuture;
use magpie_core::selector::SelectorType;
use reqwest::{header::ACCEPT, redirect::Policy, Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Semaphore;
use url::Url;

// Public sites commonly reject obvious library or tool identifiers before the
// request reaches the same page a browser would receive. Use a conventional
// desktop browser agent for ordinary source traffic.
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const JOB_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 12 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("could not create the HTTP client: {0}")]
    Client(#[from] reqwest::Error),
}

/// One human-readable fact returned by a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub provider: String,
    pub kind: String,
    pub title: String,
    pub value: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default = "default_confidence")]
    pub confidence: f32,
}

fn default_confidence() -> f32 {
    1.0
}

/// A geocoded place, shared by the lookup provider and the intake flow that
/// creates a linked Place record from an address.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeoPlace {
    pub name: String,
    pub display_name: String,
    pub category: String,
    pub latitude: String,
    pub longitude: String,
    pub street: String,
    pub suburb: String,
    pub city: String,
    pub region: String,
    pub country: String,
    pub postcode: String,
    pub osm_url: Option<String>,
}

/// One network attempt, including failed links in a fallback chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attempt {
    pub provider: String,
    pub status: String,
    pub latency_ms: i64,
    pub result_count: i64,
    #[serde(default)]
    pub http_status: Option<u16>,
    #[serde(default)]
    pub error: Option<String>,
}

impl Attempt {
    pub fn new(
        provider: impl Into<String>,
        status: &str,
        latency_ms: i64,
        result_count: i64,
        http_status: Option<u16>,
        error: Option<String>,
    ) -> Self {
        Self {
            provider: provider.into(),
            status: status.into(),
            latency_ms,
            result_count,
            http_status,
            error: error.map(|message| redact_secrets(&message)),
        }
    }

    pub(crate) fn from_error(provider: &str, error: &FetchError, elapsed: Duration) -> Self {
        Self::new(
            provider,
            error.status(),
            elapsed.as_millis() as i64,
            0,
            error.http_status(),
            Some(error.to_string()),
        )
    }
}

/// Everything one query produced.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outcome {
    pub findings: Vec<Finding>,
    pub attempts: Vec<Attempt>,
}

impl Outcome {
    pub fn result_count(&self) -> i64 {
        self.findings.len() as i64
    }

    pub fn merge(&mut self, other: Outcome) {
        for finding in other.findings {
            let duplicate = self.findings.iter().any(|existing| {
                existing.provider == finding.provider
                    && existing.kind == finding.kind
                    && existing.value == finding.value
            });
            if !duplicate {
                self.findings.push(finding);
            }
        }
        self.attempts.extend(other.attempts);
    }

    /// `succeeded`, `partial` or `failed`, matching the `searches.status` check.
    pub fn verdict(&self) -> &'static str {
        let failed = self
            .attempts
            .iter()
            .filter(|a| {
                matches!(
                    a.status.as_str(),
                    "auth" | "quota" | "rate" | "timeout" | "network" | "parse" | "blocked"
                )
            })
            .count();
        if self.findings.is_empty() {
            if failed > 0 && failed == self.attempts.len() {
                "failed"
            } else {
                "succeeded"
            }
        } else if failed > 0 {
            "partial"
        } else {
            "succeeded"
        }
    }
}

#[derive(Debug)]
pub(crate) enum FetchError {
    Status(u16),
    Network(String),
    Timeout,
    Parse(String),
    TooLarge,
}

impl FetchError {
    pub(crate) fn status(&self) -> &'static str {
        match self {
            Self::Status(401) => "auth",
            Self::Status(403) => "blocked",
            Self::Status(429) => "rate",
            Self::Status(_) => "network",
            Self::Network(_) => "network",
            Self::Timeout => "timeout",
            Self::Parse(_) => "parse",
            Self::TooLarge => "parse",
        }
    }

    pub(crate) fn http_status(&self) -> Option<u16> {
        match self {
            Self::Status(code) => Some(*code),
            _ => None,
        }
    }
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Status(code) => write!(f, "HTTP {code}"),
            Self::Network(message) => write!(f, "network error: {message}"),
            Self::Timeout => write!(f, "request timed out"),
            Self::Parse(message) => write!(f, "could not parse the response: {message}"),
            Self::TooLarge => write!(f, "response was too large"),
        }
    }
}

impl From<reqwest::Error> for FetchError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else {
            Self::Network(error.to_string())
        }
    }
}

/// HTTP client plus a small concurrency budget, shared by all requests.
pub struct Engine {
    http: Client,
    permits: Arc<Semaphore>,
}

impl Engine {
    pub fn new() -> Result<Self, SearchError> {
        let mut builder = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::limited(6));
        if let Ok(proxy_url) = std::env::var("MAGPIE_HTTP_PROXY") {
            if !proxy_url.trim().is_empty() {
                builder = builder.proxy(reqwest::Proxy::all(proxy_url.trim())?);
            }
        }
        let http = builder.build()?;
        Ok(Self {
            http,
            // A record can fan out into several field searches. Six active
            // selector searches keep that fan-out moving without opening every
            // provider at once; additional searches wait their turn.
            permits: Arc::new(Semaphore::new(6)),
        })
    }

    /// Run every provider for the selector type concurrently.
    pub async fn run(&self, kind: SelectorType, query: &str) -> Outcome {
        self.run_filtered(kind, query, &HashSet::new()).await
    }

    /// Run the providers that are not switched off in settings.
    pub async fn run_filtered(
        &self,
        kind: SelectorType,
        query: &str,
        disabled: &HashSet<String>,
    ) -> Outcome {
        let query = query.trim().to_string();
        if query.is_empty() {
            return Outcome::default();
        }

        // Backpressure is a queue, not a failure. A multi-field record or a
        // burst of searches waits for a slot instead of losing that field.
        let permit = match self.permits.clone().acquire_owned().await {
            Ok(permit) => permit,
            Err(_) => {
                return Outcome {
                    attempts: vec![Attempt::new(
                        "engine",
                        "rate",
                        0,
                        0,
                        None,
                        Some("the search engine is shutting down".into()),
                    )],
                    ..Outcome::default()
                };
            }
        };

        let domain_url = format!("https://{query}");
        let email_domain = query
            .rsplit_once('@')
            .map(|(_, domain)| domain.to_string())
            .filter(|domain| !domain.is_empty());
        let parsed_url = Url::parse(&query).ok();
        let url_host = parsed_url
            .as_ref()
            .and_then(Url::host_str)
            .map(str::to_string);
        let url_registrable = url_host.as_deref().and_then(extract::registrable_domain);

        let mut jobs: Vec<(&'static str, BoxFuture<'_, Outcome>)> = Vec::new();

        match kind {
            SelectorType::Domain => {
                jobs.push(("rdap", Box::pin(self.rdap_domain(&query))));
                jobs.push(("dns", Box::pin(self.dns_records(&query))));
                jobs.push(("ct", Box::pin(self.ct_logs(&query))));
                jobs.push(("http", Box::pin(self.site_page(&domain_url))));
                jobs.push(("domain-hosting", Box::pin(self.domain_hosting(&query))));
                jobs.push(("urlscan", Box::pin(self.urlscan(&query))));
                jobs.push(("otx", Box::pin(self.otx_domain(&query))));
                jobs.push(("wayback", Box::pin(self.wayback(&query))));
                jobs.push(("hostsearch", Box::pin(self.hostsearch(&query))));
            }
            SelectorType::Email => {
                jobs.push(("gravatar", Box::pin(self.gravatar(&query))));
                jobs.push(("pgp", Box::pin(self.pgp_key(&query))));
                jobs.push((
                    "email-reachability",
                    Box::pin(self.email_reachability(&query)),
                ));
                if let Some(domain) = email_domain.as_deref() {
                    jobs.push(("email-dns", Box::pin(self.email_dns(domain))));
                    jobs.push(("email-domain", Box::pin(self.email_provider(&query))));
                    jobs.push(("email-rdap", Box::pin(self.rdap_domain(domain))));
                }
            }
            SelectorType::Username => {
                jobs.push(("github", Box::pin(self.github(&query))));
                jobs.push(("gitlab", Box::pin(self.gitlab(&query))));
                jobs.push(("codeberg", Box::pin(self.codeberg(&query))));
                jobs.push(("hackernews", Box::pin(self.hackernews(&query))));
                jobs.push(("keybase", Box::pin(self.keybase(&query))));
                jobs.push(("bluesky", Box::pin(self.bluesky(&query))));
                jobs.push(("reddit", Box::pin(self.reddit(&query))));
                jobs.push(("devto", Box::pin(self.devto(&query))));
                jobs.push(("stackexchange", Box::pin(self.stackexchange(&query))));
                jobs.push(("npm", Box::pin(self.npm(&query))));
                jobs.push(("steam", Box::pin(self.steam(&query))));
                jobs.push(("telegram", Box::pin(self.telegram(&query))));
                jobs.push(("mastodon", Box::pin(self.mastodon(&query))));
                jobs.push(("wikipedia-user", Box::pin(self.wikipedia_user(&query))));
                jobs.push(("dockerhub", Box::pin(self.dockerhub(&query))));
                jobs.push(("crates", Box::pin(self.crates_io(&query))));
                jobs.push(("chess", Box::pin(self.chess(&query))));
                jobs.push(("lichess", Box::pin(self.lichess(&query))));
                jobs.push(("codewars", Box::pin(self.codewars(&query))));
                jobs.push(("duolingo", Box::pin(self.duolingo(&query))));
                jobs.push(("minecraft", Box::pin(self.minecraft(&query))));
                jobs.push(("pypi", Box::pin(self.pypi(&query))));
                jobs.push(("lemmy", Box::pin(self.lemmy(&query))));
                jobs.push(("roblox", Box::pin(self.roblox(&query))));
            }
            SelectorType::Phone => {
                jobs.push(("phone", Box::pin(self.phone(&query))));
                jobs.push(("au-phone", Box::pin(self.au_phone(&query))));
            }
            SelectorType::Ip => {
                jobs.push(("ip-rdap", Box::pin(self.rdap_ip(&query))));
                jobs.push(("ip-reverse", Box::pin(self.reverse_dns(&query))));
                jobs.push(("ip-geo", Box::pin(self.ip_geo(&query))));
                jobs.push(("internetdb", Box::pin(self.internetdb(&query))));
                jobs.push(("ipapi", Box::pin(self.ipapi(&query))));
            }
            SelectorType::Url => {
                jobs.push(("http", Box::pin(self.site_page(&query))));
                if let Some(host) = url_host.as_deref() {
                    jobs.push(("host-ct", Box::pin(self.ct_logs(host))));
                }
                if let Some(domain) = url_registrable.as_deref() {
                    jobs.push(("host-rdap", Box::pin(self.rdap_domain(domain))));
                }
            }
            SelectorType::Name | SelectorType::Organization | SelectorType::Keyword => {
                jobs.push(("wikipedia", Box::pin(self.wikipedia(&query))));
                jobs.push(("duckduckgo", Box::pin(self.duckduckgo(&query))));
                jobs.push(("wikidata", Box::pin(self.wikidata(&query))));
                if kind != SelectorType::Keyword
                    || query.chars().filter(|c| c.is_ascii_digit()).count() == 11
                {
                    jobs.push(("abn", Box::pin(self.abn_lookup(&query))));
                }
                let vin_shaped = query.len() == 17
                    && query
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() && !matches!(c, 'I' | 'O' | 'Q'));
                if vin_shaped {
                    jobs.push(("vin", Box::pin(self.vin(&query))));
                }
                if matches!(kind, SelectorType::Keyword | SelectorType::Organization) {
                    // Place and address keywords, plus organization locations.
                    jobs.push(("nominatim", Box::pin(self.nominatim(&query))));
                }
                if matches!(kind, SelectorType::Name | SelectorType::Organization) {
                    jobs.push(("openalex", Box::pin(self.openalex(&query))));
                    jobs.push(("orcid", Box::pin(self.orcid(&query))));
                    jobs.push(("crossref", Box::pin(self.crossref(&query))));
                    jobs.push(("openlibrary", Box::pin(self.openlibrary(&query))));
                    jobs.push(("sec-edgar", Box::pin(self.sec_edgar(&query))));
                }
                if kind == SelectorType::Organization {
                    jobs.push(("gleif", Box::pin(self.gleif(&query))));
                }
                if kind == SelectorType::Name {
                    jobs.push(("name-structure", Box::pin(self.name_structure(&query))));
                    jobs.push(("genderize", Box::pin(self.genderize(&query))));
                    jobs.push(("nationalize", Box::pin(self.nationalize(&query))));
                    jobs.push(("agify", Box::pin(self.agify(&query))));
                }
            }
            SelectorType::Asn => {
                jobs.push(("asn", Box::pin(self.asn(&query))));
            }
            SelectorType::Hash => {
                jobs.push(("hash", Box::pin(self.hash_lookup(&query))));
            }
            SelectorType::CryptoAddress => {
                jobs.push(("bitcoin", Box::pin(self.bitcoin(&query))));
                jobs.push(("ethplorer", Box::pin(self.ethplorer(&query))));
            }
            SelectorType::Mac => {
                jobs.push(("oui", Box::pin(self.mac_vendor(&query))));
            }
            SelectorType::Image => {
                jobs.push(("lens", Box::pin(self.image_search(None, None, disabled))));
            }
        }

        // Every numbered atlas source that accepts this selector is added next.
        // Sources whose credentials are absent return a `skipped` attempt rather
        // than silently disappearing.
        for source in crate::sources::for_selector(kind) {
            if disabled.contains(source.id) {
                continue;
            }
            jobs.push((source.id, Box::pin(self.run_atlas_source(source, &query))));
        }

        // Settings can switch any provider (and its whole fallback chain) off.
        jobs.retain(|(label, _)| !disabled.contains(*label));

        // The atlas can contribute hundreds of jobs. Run them in bounded batches
        // so an exhaustive search does not open every connection at once.
        let mut pending = jobs.into_iter();
        let mut outcome = Outcome::default();
        loop {
            let batch: Vec<_> = pending.by_ref().take(12).collect();
            if batch.is_empty() {
                break;
            }
            let results =
                futures::future::join_all(batch.into_iter().map(|(label, job)| async move {
                    match tokio::time::timeout(JOB_TIMEOUT, job).await {
                        Ok(outcome) => outcome,
                        Err(_) => Outcome {
                            attempts: vec![Attempt::new(
                                label,
                                "timeout",
                                JOB_TIMEOUT.as_millis() as i64,
                                0,
                                None,
                                Some("provider exceeded its time budget".into()),
                            )],
                            ..Outcome::default()
                        },
                    }
                }))
                .await;
            for result in results {
                outcome.merge(result);
            }
        }
        drop(permit);
        outcome
    }

    /// Reverse image search for an uploaded photo or a public image URL.
    pub async fn image(
        &self,
        image_url: Option<&str>,
        bytes: Option<Vec<u8>>,
        disabled: &HashSet<String>,
    ) -> Outcome {
        let mut outcome = self.image_search(image_url, bytes, disabled).await;
        if let Some(image_url) = image_url {
            for source in crate::sources::for_selector(SelectorType::Image) {
                if disabled.contains(source.id) || !source.kinds.contains(&"image") {
                    continue;
                }
                outcome.merge(self.run_atlas_source(source, image_url).await);
            }
        }
        outcome
    }

    pub(crate) async fn get_json_accept(
        &self,
        url: &str,
        accept: &str,
    ) -> Result<(Value, u16), FetchError> {
        let response = self
            .http
            .get(url)
            .header(ACCEPT, accept)
            .send()
            .await
            .map_err(FetchError::from)?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(FetchError::Status(status));
        }
        let bytes = read_body(response, MAX_BODY).await?;
        let value =
            serde_json::from_slice(&bytes).map_err(|error| FetchError::Parse(error.to_string()))?;
        Ok((value, status))
    }

    pub(crate) async fn get_text(&self, url: &str) -> Result<(String, u16), FetchError> {
        let response = self
            .http
            .get(url)
            .header(ACCEPT, "text/plain")
            .send()
            .await
            .map_err(FetchError::from)?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(FetchError::Status(status));
        }
        let bytes = read_body(response, 64 * 1024).await?;
        Ok((String::from_utf8_lossy(&bytes).to_string(), status))
    }

    pub(crate) async fn head_status(&self, url: &str) -> Result<u16, FetchError> {
        let response = self.http.head(url).send().await.map_err(FetchError::from)?;
        Ok(response.status().as_u16())
    }

    pub(crate) async fn post_json(
        &self,
        url: &str,
        body: Value,
    ) -> Result<(Value, u16), FetchError> {
        let response = self
            .http
            .post(url)
            .header(ACCEPT, "application/json")
            .json(&body)
            .send()
            .await
            .map_err(FetchError::from)?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(FetchError::Status(status));
        }
        let bytes = read_body(response, MAX_BODY).await?;
        let value =
            serde_json::from_slice(&bytes).map_err(|error| FetchError::Parse(error.to_string()))?;
        Ok((value, status))
    }
}

/// Read a response incrementally and stop at `max` bytes. `Content-Length` is
/// only a hint, so a server cannot bypass the cap by omitting or lying about it.
async fn read_body(mut response: Response, max: usize) -> Result<Vec<u8>, FetchError> {
    if response.content_length().unwrap_or(0) as usize > max {
        return Err(FetchError::TooLarge);
    }
    let mut body = Vec::with_capacity(max.min(64 * 1024));
    while let Some(chunk) = response.chunk().await.map_err(FetchError::from)? {
        if body.len() + chunk.len() > max {
            return Err(FetchError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Remove credentials that a network library may have echoed in a URL or proxy
/// error before an attempt is written to the audit log.
pub(crate) fn redact_secrets(message: &str) -> String {
    let mut out = message.to_string();
    for name in [
        "key=",
        "api_key=",
        "apikey=",
        "token=",
        "access_token=",
        "secret=",
        "password=",
        "authorization=",
    ] {
        let mut search_from = 0;
        while let Some(found) = out[search_from..].find(name) {
            let value_start = search_from + found + name.len();
            let value_end = out[value_start..]
                .find(['&', ' ', '#'])
                .map(|offset| value_start + offset)
                .unwrap_or(out.len());
            out.replace_range(value_start..value_end, "[redacted]");
            search_from = value_start + "[redacted]".len();
        }
    }
    if let Some(scheme) = out.find("://") {
        let authority_start = scheme + 3;
        if let Some(at) = out[authority_start..].find('@') {
            let authority = &out[authority_start..authority_start + at];
            if authority.contains(':') {
                out.replace_range(authority_start..authority_start + at, "[redacted]");
            }
        }
    }
    out
}

pub(crate) fn finding(
    provider: &str,
    kind: &str,
    title: &str,
    value: impl Into<String>,
) -> Finding {
    Finding {
        provider: provider.into(),
        kind: kind.into(),
        title: title.into(),
        value: value.into(),
        detail: None,
        url: None,
        confidence: 1.0,
    }
}

pub(crate) fn urlencode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

pub(crate) fn elapsed_ms(started: Instant) -> i64 {
    started.elapsed().as_millis().min(i64::MAX as u128) as i64
}

#[cfg(test)]
mod security_tests {
    use super::{redact_secrets, USER_AGENT};

    #[test]
    fn source_traffic_uses_a_browser_agent() {
        assert!(USER_AGENT.starts_with("Mozilla/5.0"));
        assert!(!USER_AGENT.to_ascii_lowercase().contains("magpie"));
    }

    #[test]
    fn removes_query_keys_and_proxy_credentials() {
        assert_eq!(
            redact_secrets("request failed: https://api.test/search?key=abc123&q=hello"),
            "request failed: https://api.test/search?key=[redacted]&q=hello"
        );
        assert_eq!(
            redact_secrets("proxy error for socks5://user:pass@127.0.0.1:9050"),
            "proxy error for socks5://[redacted]@127.0.0.1:9050"
        );
        assert_eq!(
            redact_secrets("https://api.test/?api_key=secret&token=two"),
            "https://api.test/?api_key=[redacted]&token=[redacted]"
        );
    }
}
