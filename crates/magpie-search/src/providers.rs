//! Provider implementations. Each method is one unit of work that never fails the
//! whole search; failures become attempts with a machine-readable status.

use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};

use futures::future::join_all;
use md5::{Digest, Md5};
use reqwest::{
    header::{ACCEPT, LOCATION},
    multipart::Form as MultipartForm,
};
use serde_json::Value;
use url::Url;

use crate::{
    elapsed_ms, extract, finding, urlencode, Attempt, Engine, FetchError, Finding, Outcome,
};

impl Engine {
    // -----------------------------------------------------------------------
    // DNS, RDAP and certificates
    // -----------------------------------------------------------------------

    pub(crate) async fn doh_lookup(&self, name: &str, record: &str) -> (Vec<String>, Vec<Attempt>) {
        let encoded = urlencode(name);
        let chain = [
            (
                format!("cloudflare-dns/{record}"),
                format!("https://cloudflare-dns.com/dns-query?name={encoded}&type={record}"),
            ),
            (
                format!("google-dns/{record}"),
                format!("https://dns.google/resolve?name={encoded}&type={record}"),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self.get_json_accept(&url, "application/dns-json").await {
                Ok((value, status)) => {
                    let values = extract::doh_values(&value);
                    let count = values.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    return (values, attempts);
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(&provider, &error, started.elapsed()))
                }
            }
        }
        (Vec::new(), attempts)
    }

    pub(crate) async fn dns_records(&self, domain: &str) -> Outcome {
        const TYPES: [&str; 7] = ["A", "AAAA", "MX", "NS", "TXT", "CAA", "SOA"];
        let results = join_all(TYPES.iter().map(|record| self.doh_lookup(domain, record))).await;
        let mut outcome = Outcome::default();
        for (record, (values, attempts)) in TYPES.iter().zip(results) {
            outcome.attempts.extend(attempts);
            for value in values.into_iter().take(12) {
                outcome
                    .findings
                    .push(finding("DNS", "dns", &format!("DNS {record}"), value));
            }
        }
        outcome
    }

    pub(crate) async fn email_dns(&self, domain: &str) -> Outcome {
        let (mx, mut attempts) = self.doh_lookup(domain, "MX").await;
        let (txt, txt_attempts) = self.doh_lookup(domain, "TXT").await;
        let (dmarc, dmarc_attempts) = self.doh_lookup(&format!("_dmarc.{domain}"), "TXT").await;
        attempts.extend(txt_attempts);
        attempts.extend(dmarc_attempts);

        let mut findings = Vec::new();
        for value in mx.into_iter().take(8) {
            findings.push(finding("Email DNS", "email", "Mail exchanger", value));
        }
        for value in txt.iter().filter(|value| value.starts_with("v=spf1")) {
            findings.push(finding("Email DNS", "email", "SPF", value.clone()));
        }
        for value in dmarc.iter().filter(|value| value.starts_with("v=DMARC1")) {
            findings.push(finding("Email DNS", "email", "DMARC", value.clone()));
        }
        Outcome { findings, attempts }
    }

    pub(crate) async fn rdap_domain(&self, domain: &str) -> Outcome {
        let encoded = urlencode(domain);
        let chain = [
            ("rdap.org", format!("https://rdap.org/domain/{encoded}")),
            (
                "rdap.verisign.com",
                format!("https://rdap.verisign.com/com/v1/domain/{encoded}"),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self
                .get_json_accept(&url, "application/rdap+json, application/json")
                .await
            {
                Ok((value, status)) => {
                    let findings = extract::rdap_findings("RDAP", &value, domain);
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    return Outcome { findings, attempts };
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    pub(crate) async fn rdap_ip(&self, ip: &str) -> Outcome {
        let encoded = urlencode(ip);
        let chain = [
            ("rdap.org", format!("https://rdap.org/ip/{encoded}")),
            (
                "rdap.arin.net",
                format!("https://rdap.arin.net/registry/ip/{encoded}"),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self
                .get_json_accept(&url, "application/rdap+json, application/json")
                .await
            {
                Ok((value, status)) => {
                    let findings = extract::rdap_ip_findings("RDAP", &value, ip);
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    return Outcome { findings, attempts };
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    pub(crate) async fn reverse_dns(&self, ip: &str) -> Outcome {
        let Ok(address) = ip.parse::<IpAddr>() else {
            return skipped("ptr", "not an IP address");
        };
        let name = match address {
            IpAddr::V4(address) => {
                let octets = address.octets();
                format!(
                    "{}.{}.{}.{}.in-addr.arpa",
                    octets[3], octets[2], octets[1], octets[0]
                )
            }
            IpAddr::V6(address) => {
                let mut name = String::new();
                for byte in address.octets().iter().rev() {
                    name.push_str(&format!("{:x}.{:x}.", byte & 0x0f, byte >> 4));
                }
                name.push_str("ip6.arpa");
                name
            }
        };
        let (values, attempts) = self.doh_lookup(&name, "PTR").await;
        Outcome {
            findings: values
                .into_iter()
                .take(8)
                .map(|value| finding("Reverse DNS", "ip", "PTR", value))
                .collect(),
            attempts,
        }
    }

    pub(crate) async fn ct_logs(&self, domain: &str) -> Outcome {
        let encoded = urlencode(domain);
        let chain = [
            (
                "crt.sh",
                format!("https://crt.sh/?q=%25.{encoded}&output=json"),
            ),
            (
                "alienvault-otx",
                format!(
                    "https://otx.alienvault.com/api/v1/indicators/domain/{encoded}/passive_dns"
                ),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self.get_json_accept(&url, "application/json").await {
                Ok((value, status)) => {
                    let names = if provider == "crt.sh" {
                        extract::crt_names(&value)
                    } else {
                        extract::otx_names(&value)
                    };
                    let findings: Vec<Finding> = names
                        .into_iter()
                        .take(40)
                        .map(|(name, detail)| {
                            let mut finding = finding(
                                "Certificate transparency",
                                "certificate",
                                "Certificate name",
                                name.clone(),
                            );
                            finding.detail = detail;
                            finding.url = Some(format!("https://crt.sh/?q={}", urlencode(&name)));
                            finding
                        })
                        .collect();
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    if count > 0 {
                        return Outcome { findings, attempts };
                    }
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    // -----------------------------------------------------------------------
    // Web pages
    // -----------------------------------------------------------------------

    pub(crate) async fn site_page(&self, raw_url: &str) -> Outcome {
        let started = Instant::now();
        let mut current = match Url::parse(raw_url) {
            Ok(url) if matches!(url.scheme(), "http" | "https") => url,
            _ => return blocked("http", "only public http and https URLs are fetched"),
        };
        let mut redirects = 0;
        loop {
            let Some(host) = current.host_str().map(str::to_string) else {
                return blocked("http", "the URL has no host");
            };
            let Some(port) = current.port_or_known_default() else {
                return blocked("http", "the URL has no port");
            };
            if !matches!(port, 80 | 443) {
                return blocked("http", "only ports 80 and 443 are fetched");
            }
            let Some(addresses) = public_addresses(&host, port).await else {
                return blocked("http", "the host resolves to a private address");
            };
            // Pin the validated addresses in the client so a second DNS answer
            // cannot redirect the connection into a private network.
            let client = match reqwest::Client::builder()
                .user_agent(crate::USER_AGENT)
                .connect_timeout(crate::CONNECT_TIMEOUT)
                .timeout(crate::REQUEST_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .resolve_to_addrs(&host, &addresses)
                .build()
            {
                Ok(client) => client,
                Err(error) => return failure("http", &FetchError::from(error), started),
            };
            let response = match client
                .get(current.clone())
                .header(
                    ACCEPT,
                    "text/html,application/xhtml+xml,text/plain;q=0.8,*/*;q=0.1",
                )
                .send()
                .await
            {
                Ok(response) => response,
                Err(error) => {
                    return failure("http", &FetchError::from(error), started);
                }
            };
            let status = response.status();

            if status.is_redirection() {
                if redirects >= 4 {
                    return blocked("http", "too many redirects");
                }
                if let Some(location) = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|value| value.to_str().ok())
                {
                    match current.join(location) {
                        Ok(next) if matches!(next.scheme(), "http" | "https") => {
                            current = next;
                            redirects += 1;
                            continue;
                        }
                        _ => {}
                    }
                }
            }

            let final_url = response.url().to_string();
            let server = response
                .headers()
                .get("server")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let is_text = content_type
                .as_deref()
                .map(|value| {
                    value.contains("text/html")
                        || value.contains("text/plain")
                        || value.contains("application/xhtml")
                })
                .unwrap_or(false);

            let body = if is_text {
                match crate::read_body(response, 512 * 1024).await {
                    Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    Err(error) => return failure("http", &error, started),
                }
            } else {
                drop(response);
                String::new()
            };

            let title = extract::html_title(&body);
            let description = extract::meta_description(&body);
            let mut findings = Vec::new();
            if let Some(title) = title {
                let mut finding = finding("HTTP", "page", "Page title", title);
                finding.detail = description;
                finding.url = Some(final_url.clone());
                findings.push(finding);
            }
            findings.push(finding(
                "HTTP",
                "page",
                "HTTP status",
                format!(
                    "{} {}",
                    status.as_u16(),
                    status.canonical_reason().unwrap_or("")
                )
                .trim()
                .to_string(),
            ));
            if let Some(server) = server {
                findings.push(finding("HTTP", "page", "Server", server));
            }
            if let Some(content_type) = content_type.filter(|_| !is_text) {
                findings.push(finding("HTTP", "page", "Content type", content_type));
            }
            if final_url != raw_url {
                findings.push(finding("HTTP", "page", "Final URL", final_url));
            }

            let count = findings.len() as i64;
            return Outcome {
                findings,
                attempts: vec![Attempt::new(
                    "http",
                    if count > 0 { "ok" } else { "empty" },
                    elapsed_ms(started),
                    count,
                    Some(status.as_u16()),
                    None,
                )],
            };
        }
    }

    // -----------------------------------------------------------------------
    // Identity providers
    // -----------------------------------------------------------------------

    /// Gravatar's public profile gives a display name, bio, location, avatar and
    /// linked accounts; fall back to the avatar endpoint when there is no profile.
    pub(crate) async fn gravatar(&self, email: &str) -> Outcome {
        let digest = format!(
            "{:x}",
            Md5::digest(email.trim().to_ascii_lowercase().as_bytes())
        );
        let started = Instant::now();
        let profile_url = format!("https://www.gravatar.com/{digest}.json");
        let mut attempts = Vec::new();

        match self.get_json_accept(&profile_url, "application/json").await {
            Ok((value, status)) => {
                let entry = value
                    .get("entry")
                    .and_then(Value::as_array)
                    .and_then(|entries| entries.first())
                    .unwrap_or(&value);
                let mut findings = Vec::new();
                let display = entry
                    .get("displayName")
                    .and_then(Value::as_str)
                    .filter(|name| !name.trim().is_empty())
                    .or_else(|| {
                        entry
                            .get("name")
                            .and_then(|name| name.get("formatted"))
                            .and_then(Value::as_str)
                    });
                if let Some(name) = display {
                    let mut profile =
                        finding("Gravatar", "email", "Profile name", name.to_string());
                    if let Some(about) = entry
                        .get("aboutMe")
                        .and_then(Value::as_str)
                        .filter(|about| !about.trim().is_empty())
                    {
                        profile.detail = Some(extract::strip_html(about));
                    }
                    profile.url = Some(format!("https://gravatar.com/{digest}"));
                    findings.push(profile);
                }
                if let Some(location) = entry
                    .get("currentLocation")
                    .and_then(Value::as_str)
                    .filter(|location| !location.trim().is_empty())
                {
                    findings.push(finding("Gravatar", "email", "Location", location));
                }
                if let Some(avatar) = entry
                    .get("thumbnailUrl")
                    .and_then(Value::as_str)
                    .filter(|url| !url.trim().is_empty())
                {
                    let mut image =
                        finding("Gravatar", "photo", "Profile picture", avatar.to_string());
                    image.url = Some(avatar.to_string());
                    findings.push(image);
                }
                if let Some(accounts) = entry.get("accounts").and_then(Value::as_array) {
                    for account in accounts.iter().take(8) {
                        let domain = account.get("domain").and_then(Value::as_str);
                        let username = account.get("username").and_then(Value::as_str);
                        let (Some(domain), Some(username)) = (domain, username) else {
                            continue;
                        };
                        let mut linked = finding(
                            "Gravatar",
                            "account",
                            "Linked account",
                            format!("{domain} / @{username}"),
                        );
                        if account.get("verified").and_then(Value::as_bool) == Some(true) {
                            linked.detail = Some("Verified link".into());
                        }
                        linked.url = account
                            .get("url")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        findings.push(linked);
                    }
                }
                let count = findings.len() as i64;
                attempts.push(Attempt::new(
                    "gravatar",
                    if count > 0 { "ok" } else { "empty" },
                    elapsed_ms(started),
                    count,
                    Some(status),
                    None,
                ));
                if count > 0 {
                    return Outcome { findings, attempts };
                }
            }
            Err(FetchError::Status(404)) => attempts.push(Attempt::new(
                "gravatar",
                "empty",
                elapsed_ms(started),
                0,
                Some(404),
                None,
            )),
            Err(error) => attempts.push(Attempt::from_error("gravatar", &error, started.elapsed())),
        }

        // No profile: the avatar endpoint still tells us whether a picture exists.
        let started = Instant::now();
        let avatar_url = format!("https://www.gravatar.com/avatar/{digest}?d=404");
        match self.head_status(&avatar_url).await {
            Ok(200) => {
                let mut profile =
                    finding("Gravatar", "photo", "Profile picture", avatar_url.clone());
                profile.detail = Some("The address has a Gravatar profile image.".into());
                profile.url = Some(avatar_url);
                attempts.push(Attempt::new(
                    "gravatar-avatar",
                    "ok",
                    elapsed_ms(started),
                    1,
                    Some(200),
                    None,
                ));
                Outcome {
                    findings: vec![profile],
                    attempts,
                }
            }
            Ok(404) => {
                attempts.push(Attempt::new(
                    "gravatar-avatar",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                ));
                Outcome {
                    findings: Vec::new(),
                    attempts,
                }
            }
            Ok(status) => {
                attempts.push(Attempt::new(
                    "gravatar-avatar",
                    "network",
                    elapsed_ms(started),
                    0,
                    Some(status),
                    Some(format!("unexpected HTTP {status}")),
                ));
                Outcome {
                    findings: Vec::new(),
                    attempts,
                }
            }
            Err(error) => {
                attempts.push(Attempt::from_error(
                    "gravatar-avatar",
                    &error,
                    started.elapsed(),
                ));
                Outcome {
                    findings: Vec::new(),
                    attempts,
                }
            }
        }
    }

    pub(crate) async fn phone(&self, query: &str) -> Outcome {
        match phonenumber::parse(None, query) {
            Ok(number) => {
                let valid = number.is_valid();
                let formatted = number.to_string();
                let e164: String = formatted
                    .chars()
                    .filter(|character| character.is_ascii_digit() || *character == '+')
                    .collect();
                let mut finding = finding(
                    "libphonenumber",
                    "phone",
                    "Phone number",
                    formatted.to_string(),
                );
                finding.detail = Some(format!(
                    "{} / {}",
                    e164,
                    if valid { "valid" } else { "possible" }
                ));
                finding.url = Some(format!(
                    "https://www.truecaller.com/search/{}",
                    e164.trim_start_matches('+')
                ));
                Outcome {
                    findings: vec![finding],
                    attempts: vec![Attempt::new(
                        "libphonenumber",
                        if valid { "ok" } else { "empty" },
                        0,
                        1,
                        None,
                        if valid {
                            None
                        } else {
                            Some("the number is not valid for its region".into())
                        },
                    )],
                }
            }
            Err(error) => Outcome {
                attempts: vec![Attempt::new(
                    "libphonenumber",
                    "empty",
                    0,
                    0,
                    None,
                    Some(format!("not a recognised number: {error}")),
                )],
                ..Outcome::default()
            },
        }
    }

    pub(crate) async fn github(&self, username: &str) -> Outcome {
        let url = format!("https://api.github.com/users/{}", urlencode(username));
        self.json_profile("GitHub", url, "application/vnd.github+json", |value| {
            let Some(login) = value.get("login").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            let mut profile = finding("GitHub", "profile", "GitHub", format!("@{login}"));
            profile.url = value
                .get("html_url")
                .and_then(Value::as_str)
                .map(str::to_string);
            let detail = [
                value.get("name").and_then(Value::as_str),
                value.get("bio").and_then(Value::as_str),
                value.get("company").and_then(Value::as_str),
                value.get("location").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                profile.detail = Some(detail);
            }
            out.push(profile);
            if let Some(avatar) = value.get("avatar_url").and_then(Value::as_str) {
                let mut image = finding("GitHub", "photo", "Avatar", avatar);
                image.url = Some(avatar.to_string());
                out.push(image);
            }
            if let Some(repos) = value.get("public_repos").and_then(Value::as_i64) {
                out.push(finding(
                    "GitHub",
                    "stats",
                    "Public repositories",
                    repos.to_string(),
                ));
            }
            if let Some(followers) = value.get("followers").and_then(Value::as_i64) {
                out.push(finding(
                    "GitHub",
                    "stats",
                    "Followers",
                    followers.to_string(),
                ));
            }
            if let Some(created) = value.get("created_at").and_then(Value::as_str) {
                out.push(finding("GitHub", "stats", "Joined", created));
            }
            if let Some(blog) = value
                .get("blog")
                .and_then(Value::as_str)
                .filter(|blog| !blog.trim().is_empty())
            {
                let mut site = finding("GitHub", "profile", "Website", blog);
                site.url = Some(blog.to_string());
                out.push(site);
            }
            out
        })
        .await
    }

    pub(crate) async fn gitlab(&self, username: &str) -> Outcome {
        let url = format!(
            "https://gitlab.com/api/v4/users?username={}",
            urlencode(username)
        );
        self.json_profile("GitLab", url, "application/json", |value| {
            let Some(user) = value.as_array().and_then(|users| users.first()) else {
                return Vec::new();
            };
            let Some(username) = user.get("username").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            let mut profile = finding("GitLab", "profile", "GitLab", format!("@{username}"));
            profile.url = user
                .get("web_url")
                .and_then(Value::as_str)
                .map(str::to_string);
            let detail = [
                user.get("name").and_then(Value::as_str),
                user.get("bio").and_then(Value::as_str),
                user.get("location").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                profile.detail = Some(detail);
            }
            out.push(profile);
            if let Some(avatar) = user.get("avatar_url").and_then(Value::as_str) {
                let mut image = finding("GitLab", "photo", "Avatar", avatar);
                image.url = Some(avatar.to_string());
                out.push(image);
            }
            out
        })
        .await
    }

    pub(crate) async fn codeberg(&self, username: &str) -> Outcome {
        let url = format!("https://codeberg.org/api/v1/users/{}", urlencode(username));
        self.json_profile("Codeberg", url, "application/json", |value| {
            let Some(login) = value.get("login").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            let mut profile = finding("Codeberg", "profile", "Codeberg", format!("@{login}"));
            profile.url = value
                .get("html_url")
                .and_then(Value::as_str)
                .map(str::to_string);
            let detail = [
                value.get("full_name").and_then(Value::as_str),
                value.get("bio").and_then(Value::as_str),
                value.get("location").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                profile.detail = Some(detail);
            }
            out.push(profile);
            if let Some(avatar) = value.get("avatar_url").and_then(Value::as_str) {
                let mut image = finding("Codeberg", "photo", "Avatar", avatar);
                image.url = Some(avatar.to_string());
                out.push(image);
            }
            if let Some(followers) = value.get("followers_count").and_then(Value::as_i64) {
                out.push(finding(
                    "Codeberg",
                    "stats",
                    "Followers",
                    followers.to_string(),
                ));
            }
            out
        })
        .await
    }

    pub(crate) async fn hackernews(&self, username: &str) -> Outcome {
        let url = format!(
            "https://hacker-news.firebaseio.com/v0/user/{}.json",
            urlencode(username)
        );
        self.json_profile("Hacker News", url, "application/json", |value| {
            let Some(id) = value.get("id").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            let mut profile = finding("Hacker News", "profile", "Hacker News", format!("@{id}"));
            profile.url = Some(format!(
                "https://news.ycombinator.com/user?id={}",
                urlencode(id)
            ));
            let about = value.get("about").and_then(Value::as_str);
            if let Some(karma) = value.get("karma").and_then(Value::as_i64) {
                profile.detail = Some(match about {
                    Some(about) => format!("{} karma / {}", karma, extract::strip_html(about)),
                    None => format!("{karma} karma"),
                });
            }
            out.push(profile);
            out
        })
        .await
    }

    pub(crate) async fn keybase(&self, username: &str) -> Outcome {
        let url = format!(
            "https://keybase.io/_/api/1.0/user/lookup.json?username={}",
            urlencode(username)
        );
        self.json_profile("Keybase", url, "application/json", |value| {
            let Some(user) = value
                .get("them")
                .and_then(Value::as_array)
                .and_then(|users| users.first())
            else {
                return Vec::new();
            };
            let profile = match user.get("profile") {
                Some(profile) => profile,
                None => return Vec::new(),
            };
            let Some(username) = profile.get("username").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut finding = finding("Keybase", "profile", "Keybase", format!("@{username}"));
            finding.url = Some(format!("https://keybase.io/{}", urlencode(username)));
            let detail = [
                profile.get("full_name").and_then(Value::as_str),
                profile.get("bio").and_then(Value::as_str),
                profile.get("location").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                finding.detail = Some(detail);
            }
            vec![finding]
        })
        .await
    }

    pub(crate) async fn bluesky(&self, username: &str) -> Outcome {
        let actor = if username.contains('.') {
            username.to_string()
        } else {
            format!("{username}.bsky.social")
        };
        let url = format!(
            "https://public.api.bsky.app/xrpc/app.bsky.actor.getProfile?actor={}",
            urlencode(&actor)
        );
        self.json_profile("Bluesky", url, "application/json", |value| {
            let Some(handle) = value.get("handle").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("Bluesky", "profile", "Bluesky", format!("@{handle}"));
            profile.url = Some(format!("https://bsky.app/profile/{}", urlencode(handle)));
            let detail = [
                value.get("displayName").and_then(Value::as_str),
                value.get("description").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                profile.detail = Some(detail);
            }
            let mut out = vec![profile];
            if let Some(avatar) = value.get("avatar").and_then(Value::as_str) {
                let mut image = finding("Bluesky", "photo", "Avatar", avatar);
                image.url = Some(avatar.to_string());
                out.push(image);
            }
            if let Some(followers) = value.get("followersCount").and_then(Value::as_i64) {
                out.push(finding(
                    "Bluesky",
                    "stats",
                    "Followers",
                    followers.to_string(),
                ));
            }
            out
        })
        .await
    }

    // -----------------------------------------------------------------------
    // Names, organisations and keywords
    // -----------------------------------------------------------------------

    /// Wikipedia's opensearch returns near matches for everything; only keep a
    /// title that is the query itself or a qualified page of it ("Jane Doe
    /// (actress)"). Loose full-text hits are what made this provider noisy.
    pub(crate) async fn wikipedia(&self, query: &str) -> Outcome {
        let url = format!(
            "https://en.wikipedia.org/w/api.php?action=opensearch&search={}&limit=8&namespace=0&format=json",
            urlencode(query)
        );
        let query_lower = query.trim().to_lowercase();
        self.json_profile("Wikipedia", url, "application/json", move |value| {
            let titles = value
                .get(1)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let descriptions = value
                .get(2)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let urls = value
                .get(3)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut out = Vec::new();
            for (index, title) in titles.iter().enumerate() {
                let Some(title) = title.as_str() else {
                    continue;
                };
                let lower = title.to_ascii_lowercase();
                let exact = lower == query_lower;
                let qualified = lower.starts_with(&format!("{query_lower} ("));
                if !exact && !qualified {
                    continue;
                }
                let mut article = finding("Wikipedia", "article", "Wikipedia article", title);
                if let Some(description) = descriptions
                    .get(index)
                    .and_then(Value::as_str)
                    .filter(|description| !description.trim().is_empty())
                {
                    article.detail = Some(description.to_string());
                }
                article.url = urls
                    .get(index)
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| {
                        Some(format!(
                            "https://en.wikipedia.org/wiki/{}",
                            urlencode(&title.replace(' ', "_"))
                        ))
                    });
                out.push(article);
                if out.len() >= 5 {
                    break;
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn duckduckgo(&self, query: &str) -> Outcome {
        let url = format!(
            "https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1",
            urlencode(query)
        );
        self.json_profile("DuckDuckGo", url, "application/json", |value| {
            let mut out = Vec::new();
            if let Some(text) = value
                .get("AbstractText")
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
            {
                let heading = value
                    .get("Heading")
                    .and_then(Value::as_str)
                    .unwrap_or("Instant answer");
                let mut finding = finding("DuckDuckGo", "keyword", heading, text);
                finding.url = value
                    .get("AbstractURL")
                    .and_then(Value::as_str)
                    .filter(|url| !url.is_empty())
                    .map(str::to_string);
                out.push(finding);
            }
            if let Some(topics) = value.get("RelatedTopics").and_then(Value::as_array) {
                for topic in topics.iter().take(8) {
                    if let Some(text) = topic.get("Text").and_then(Value::as_str) {
                        let mut finding = finding("DuckDuckGo", "keyword", "Related", text);
                        finding.url = topic
                            .get("FirstURL")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        out.push(finding);
                    }
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn genderize(&self, query: &str) -> Outcome {
        let Some(first) = query.split_whitespace().next() else {
            return skipped("genderize", "no name to check");
        };
        let url = format!("https://api.genderize.io?name={}", urlencode(first));
        self.json_profile("Genderize", url, "application/json", |value| {
            let count = value.get("count").and_then(Value::as_i64).unwrap_or(0);
            if count == 0 {
                return Vec::new();
            }
            let Some(gender) = value.get("gender").and_then(Value::as_str) else {
                return Vec::new();
            };
            let probability = value
                .get("probability")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mut finding = finding(
                "Genderize",
                "name",
                "Likely gender",
                format!("{gender} ({:.0}%)", probability * 100.0),
            );
            finding.detail = Some(format!("Based on {count} records for \"{first}\"."));
            vec![finding]
        })
        .await
    }

    pub(crate) async fn nationalize(&self, query: &str) -> Outcome {
        let tokens: Vec<&str> = query.split_whitespace().collect();
        let given = tokens.first().copied();
        let family = if tokens.len() > 1 {
            tokens.last().copied()
        } else {
            None
        };
        let mut outcome = Outcome::default();
        for (role, name) in [("given name", given), ("family name", family)] {
            let Some(name) = name else {
                continue;
            };
            let url = format!("https://api.nationalize.io?name={}", urlencode(name));
            let part = self
                .json_profile("Nationalize", url, "application/json", move |value| {
                    let Some(countries) = value.get("country").and_then(Value::as_array) else {
                        return Vec::new();
                    };
                    let mut ranked: Vec<(String, f64)> = countries
                        .iter()
                        .filter_map(|country| {
                            Some((
                                country
                                    .get("country_id")
                                    .and_then(Value::as_str)?
                                    .to_string(),
                                country.get("probability").and_then(Value::as_f64)?,
                            ))
                        })
                        .collect();
                    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
                    ranked
                        .into_iter()
                        .take(3)
                        .map(|(code, probability)| {
                            let mut finding = finding(
                                "Nationalize",
                                "name",
                                &format!("Likely nationality ({role})"),
                                format!("{code} ({:.0}%)", probability * 100.0),
                            );
                            finding.detail = Some(format!("Statistical estimate for \"{name}\"."));
                            finding
                        })
                        .collect()
                })
                .await;
            outcome.merge(part);
        }
        if outcome.attempts.is_empty() {
            return skipped("nationalize", "no name to check");
        }
        outcome
    }

    // -----------------------------------------------------------------------
    // Infrastructure
    // -----------------------------------------------------------------------

    pub(crate) async fn ip_geo(&self, ip: &str) -> Outcome {
        let chain = [
            ("ipwho.is", format!("https://ipwho.is/{}", urlencode(ip))),
            (
                "ipapi.co",
                format!("https://ipapi.co/{}/json/", urlencode(ip)),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self.get_json_accept(&url, "application/json").await {
                Ok((value, status)) => {
                    let mut findings = Vec::new();
                    let is_ipwho = provider == "ipwho.is";
                    let success = if is_ipwho {
                        value
                            .get("success")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                    } else {
                        !value.get("error").and_then(Value::as_bool).unwrap_or(false)
                    };
                    if success {
                        let city = value.get("city").and_then(Value::as_str);
                        let region = value.get("region").and_then(Value::as_str);
                        let country = value
                            .get("country")
                            .or_else(|| value.get("country_name"))
                            .and_then(Value::as_str);
                        let connection = value.get("connection");
                        let org = connection
                            .and_then(|connection| connection.get("org"))
                            .or_else(|| connection.and_then(|connection| connection.get("isp")))
                            .or_else(|| value.get("org"))
                            .and_then(Value::as_str);
                        let asn = connection
                            .and_then(|connection| connection.get("asn"))
                            .or_else(|| value.get("asn"))
                            .and_then(scalar);

                        if [city, region, country].iter().any(|part| part.is_some()) {
                            let location = [city, region, country]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(", ");
                            findings.push(finding("IP geolocation", "ip", "Location", location));
                        }
                        if let Some(org) = org {
                            findings.push(finding("IP geolocation", "ip", "Network", org));
                        }
                        if let Some(asn) = asn {
                            findings.push(finding("IP geolocation", "ip", "ASN", asn));
                        }
                        if let Some(timezone) = value
                            .get("timezone")
                            .and_then(|timezone| timezone.get("id").or(Some(timezone)))
                            .and_then(Value::as_str)
                        {
                            findings.push(finding("IP geolocation", "ip", "Timezone", timezone));
                        }
                    }
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    if count > 0 {
                        return Outcome { findings, attempts };
                    }
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    pub(crate) async fn asn(&self, query: &str) -> Outcome {
        let digits = query
            .trim()
            .trim_start_matches("AS")
            .trim_start_matches("as");
        let Ok(number) = digits.parse::<u32>() else {
            return skipped("asn", "not an AS number");
        };
        let chain = [
            (
                "RIPE Stat",
                format!("https://stat.ripe.net/data/as-overview/data.json?resource=AS{number}"),
            ),
            ("BGPView", format!("https://api.bgpview.io/asn/{number}")),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self.get_json_accept(&url, "application/json").await {
                Ok((value, status)) => {
                    let mut findings = Vec::new();
                    if provider == "RIPE Stat" {
                        if let Some(data) = value.get("data") {
                            let mut network =
                                finding("ASN", "asn", "Autonomous system", format!("AS{number}"));
                            network.url = Some(format!("https://bgp.he.net/AS{number}"));
                            findings.push(network);
                            if let Some(holder) = data.get("holder").and_then(Value::as_str) {
                                findings.push(finding("ASN", "asn", "Holder", holder));
                            }
                            if let Some(announced) = data.get("announced").and_then(Value::as_bool)
                            {
                                findings.push(finding(
                                    "ASN",
                                    "asn",
                                    "Announced",
                                    if announced { "yes" } else { "no" },
                                ));
                            }
                        }
                    } else if let Some(data) = value.get("data") {
                        let mut network =
                            finding("ASN", "asn", "Autonomous system", format!("AS{number}"));
                        network.url = Some(format!("https://bgp.he.net/AS{number}"));
                        findings.push(network);
                        for (field, title) in [
                            ("name", "Name"),
                            ("description_short", "Description"),
                            ("country_code", "Country"),
                        ] {
                            if let Some(text) = data.get(field).and_then(Value::as_str) {
                                findings.push(finding("ASN", "asn", title, text));
                            }
                        }
                    }
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    if count > 0 {
                        return Outcome { findings, attempts };
                    }
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    pub(crate) async fn hash_lookup(&self, query: &str) -> Outcome {
        let hash = query
            .strip_prefix("0x")
            .unwrap_or(query)
            .to_ascii_lowercase();
        let algorithm = match hash.len() {
            32 => "md5",
            40 => "sha1",
            64 => "sha256",
            _ => {
                return skipped(
                    "hashlookup",
                    "CIRCL hashlookup supports MD5, SHA-1 and SHA-256",
                )
            }
        };
        let url = format!("https://hashlookup.circl.lu/lookup/{algorithm}/{hash}");
        let started = Instant::now();
        match self.get_json_accept(&url, "application/json").await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                for (field, title) in [
                    ("FileName", "File name"),
                    ("FileSize", "File size"),
                    ("MIMEType", "Media type"),
                    ("ProductCode", "Product"),
                    ("OpSystemCode", "Operating system"),
                    ("LastSeen", "Last seen"),
                    ("KnownMalicious", "Known malicious"),
                ] {
                    if let Some(text) = value.get(field).and_then(scalar) {
                        findings.push(finding("CIRCL hashlookup", "hash", title, text));
                    }
                }
                if !findings.is_empty() {
                    let mut first = findings.remove(0);
                    first.url = Some(format!(
                        "https://hashlookup.circl.lu/lookup/{algorithm}/{hash}"
                    ));
                    findings.insert(0, first);
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        "hashlookup",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "hashlookup",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failure("hashlookup", &error, started),
        }
    }

    pub(crate) async fn bitcoin(&self, address: &str) -> Outcome {
        if !(address.starts_with('1') || address.starts_with('3') || address.starts_with("bc1")) {
            return skipped("blockchain", "only Bitcoin addresses are supported");
        }
        let encoded = urlencode(address);
        let chain = [
            (
                "mempool.space",
                format!("https://mempool.space/api/address/{encoded}"),
            ),
            (
                "blockchain.info",
                format!("https://blockchain.info/rawaddr/{encoded}?limit=1"),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self.get_json_accept(&url, "application/json").await {
                Ok((value, status)) => {
                    let mut findings = Vec::new();
                    let mut network = finding("Bitcoin", "crypto", "Bitcoin address", address);
                    network.url = Some(format!("https://mempool.space/address/{encoded}"));
                    findings.push(network);

                    if provider == "mempool.space" {
                        if let Some(stats) = value.get("chain_stats") {
                            let funded = stats
                                .get("funded_txo_sum")
                                .and_then(Value::as_i64)
                                .unwrap_or(0);
                            let spent = stats
                                .get("spent_txo_sum")
                                .and_then(Value::as_i64)
                                .unwrap_or(0);
                            let count = stats.get("tx_count").and_then(Value::as_i64).unwrap_or(0);
                            findings.push(finding(
                                "Bitcoin",
                                "crypto",
                                "Balance",
                                format!("{} BTC", extract::btc_amount(funded - spent)),
                            ));
                            findings.push(finding(
                                "Bitcoin",
                                "crypto",
                                "Total received",
                                format!("{} BTC", extract::btc_amount(funded)),
                            ));
                            findings.push(finding(
                                "Bitcoin",
                                "crypto",
                                "Transactions",
                                count.to_string(),
                            ));
                        }
                    } else {
                        let balance = value
                            .get("final_balance")
                            .and_then(Value::as_i64)
                            .unwrap_or(0);
                        let received = value
                            .get("total_received")
                            .and_then(Value::as_i64)
                            .unwrap_or(0);
                        let count = value.get("n_tx").and_then(Value::as_i64).unwrap_or(0);
                        findings.push(finding(
                            "Bitcoin",
                            "crypto",
                            "Balance",
                            format!("{} BTC", extract::btc_amount(balance)),
                        ));
                        findings.push(finding(
                            "Bitcoin",
                            "crypto",
                            "Total received",
                            format!("{} BTC", extract::btc_amount(received)),
                        ));
                        findings.push(finding(
                            "Bitcoin",
                            "crypto",
                            "Transactions",
                            count.to_string(),
                        ));
                    }
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 1 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    if count > 1 {
                        return Outcome { findings, attempts };
                    }
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    pub(crate) async fn mac_vendor(&self, query: &str) -> Outcome {
        let hex: String = query
            .chars()
            .filter(|character| character.is_ascii_hexdigit())
            .collect::<String>()
            .to_ascii_uppercase();
        if hex.len() != 12 {
            return skipped("oui", "a MAC address needs 12 hexadecimal digits");
        }
        let mac = hex
            .as_bytes()
            .chunks(2)
            .map(|pair| String::from_utf8_lossy(pair).to_string())
            .collect::<Vec<_>>()
            .join(":");
        let encoded = urlencode(&mac);
        let chain = [
            (
                "maclookup.app",
                format!("https://api.maclookup.app/v2/macs/{encoded}"),
            ),
            (
                "macvendors.com",
                format!("https://api.macvendors.com/{encoded}"),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            if provider == "maclookup.app" {
                match self.get_json_accept(&url, "application/json").await {
                    Ok((value, status)) => {
                        let mut findings = vec![finding("MAC OUI", "mac", "MAC address", &mac)];
                        if let Some(company) = value.get("company").and_then(Value::as_str) {
                            findings.push(finding("MAC OUI", "mac", "Vendor", company));
                        }
                        if let Some(country) = value.get("country").and_then(Value::as_str) {
                            findings.push(finding("MAC OUI", "mac", "Country", country));
                        }
                        if let Some(start) = value.get("blockStart").and_then(Value::as_str) {
                            findings.push(finding("MAC OUI", "mac", "Block start", start));
                        }
                        let count = findings.len() as i64;
                        attempts.push(Attempt::new(
                            provider,
                            if count > 1 { "ok" } else { "empty" },
                            elapsed_ms(started),
                            count,
                            Some(status),
                            None,
                        ));
                        if count > 1 {
                            return Outcome { findings, attempts };
                        }
                    }
                    Err(error) => {
                        attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                    }
                }
            } else {
                match self.get_text(&url).await {
                    Ok((vendor, status)) => {
                        let findings = vec![
                            finding("MAC OUI", "mac", "MAC address", &mac),
                            finding("MAC OUI", "mac", "Vendor", vendor.trim()),
                        ];
                        attempts.push(Attempt::new(
                            provider,
                            "ok",
                            elapsed_ms(started),
                            2,
                            Some(status),
                            None,
                        ));
                        return Outcome { findings, attempts };
                    }
                    Err(error) => {
                        attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                    }
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    // -----------------------------------------------------------------------
    // Email depth
    // -----------------------------------------------------------------------

    /// Identify the mail host and explain which stable account id (if any) is
    /// publicly resolvable. Gaia IDs and Entra OIDs are deliberately private.
    pub(crate) async fn email_provider(&self, value: &str) -> Outcome {
        let domain = value
            .rsplit_once('@')
            .map(|(_, domain)| domain)
            .unwrap_or(value)
            .to_string();
        let (mx, mut attempts) = self.doh_lookup(&domain, "MX").await;
        let joined = mx.join(" ").to_ascii_lowercase();
        let email = value.contains('@').then_some(value);
        let known = if joined.contains("google.com") || joined.contains("googlemail.com") {
            Some((
                "Google Workspace",
                "Google accounts carry a numeric Gaia ID, but no public endpoint resolves an email address to one; only the signed-in account holder can read it.",
                email.map(|email| {
                    format!(
                        "https://accounts.google.com/signin/v2/identifier?login_hint={}",
                        urlencode(email)
                    )
                }),
            ))
        } else if joined.contains("outlook.com") || joined.contains("protection.outlook.com") {
            Some((
                "Microsoft 365",
                "Microsoft accounts expose an Entra object ID only to authenticated applications; it cannot be derived from the address alone.",
                email.map(|email| {
                    format!(
                        "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?login_hint={}",
                        urlencode(email)
                    )
                }),
            ))
        } else if joined.contains("protonmail") || joined.contains("proton.me") {
            Some(("Proton Mail", "Privacy-focused hosted mail.", None))
        } else if joined.contains("yahoodns") {
            Some(("Yahoo Mail", "Hosted Yahoo mailbox.", None))
        } else if joined.contains("zoho") {
            Some(("Zoho Mail", "Hosted Zoho mailbox.", None))
        } else if joined.contains("icloud.com") || joined.contains("me.com") {
            Some(("Apple iCloud", "Hosted Apple mailbox.", None))
        } else if joined.contains("mimecast") {
            Some((
                "Mimecast",
                "Mail security gateway in front of the real mailbox.",
                None,
            ))
        } else {
            None
        };

        let mut findings = Vec::new();
        if let Some((name, detail, link)) = known {
            let mut provider = finding("Mail provider", "email", "Mail provider", name);
            provider.detail = Some(detail.into());
            provider.url = link;
            findings.push(provider);
        }
        if !mx.is_empty() {
            let mut exchange = finding("Mail provider", "email", "Mail exchangers", mx.join(" / "));
            exchange.detail = Some(format!("Domain: {domain}"));
            findings.push(exchange);
        } else {
            findings.push(finding(
                "Mail provider",
                "email",
                "Mail exchangers",
                "No MX records: this domain cannot receive email",
            ));
        }
        attempts.push(Attempt::new(
            "email-provider",
            if findings.is_empty() { "empty" } else { "ok" },
            0,
            findings.len() as i64,
            None,
            None,
        ));
        Outcome { findings, attempts }
    }

    /// Reachability signals from public mailbox-reputation APIs.
    pub(crate) async fn email_reachability(&self, email: &str) -> Outcome {
        let encoded = urlencode(email);
        let chain = [
            (
                "mailcheck.ai",
                format!("https://api.mailcheck.ai/email/{encoded}"),
            ),
            (
                "kickbox",
                format!("https://open.kickbox.io/v1/disposable/{encoded}"),
            ),
        ];
        let mut attempts = Vec::new();
        for (provider, url) in chain {
            let started = Instant::now();
            match self.get_json_accept(&url, "application/json").await {
                Ok((value, status)) => {
                    let mut findings = Vec::new();
                    let boolean = |field: &str| value.get(field).and_then(Value::as_bool);
                    if let Some(mx) = boolean("mx") {
                        findings.push(finding(
                            "Email reachability",
                            "email",
                            "Domain accepts mail",
                            if mx { "Yes" } else { "No" },
                        ));
                    }
                    if let Some(disposable) = boolean("disposable") {
                        findings.push(finding(
                            "Email reachability",
                            "email",
                            "Disposable domain",
                            if disposable { "Yes" } else { "No" },
                        ));
                    }
                    if let Some(role) = boolean("role") {
                        findings.push(finding(
                            "Email reachability",
                            "email",
                            "Role account",
                            if role { "Yes (shared mailbox)" } else { "No" },
                        ));
                    }
                    if let Some(free) = boolean("free") {
                        findings.push(finding(
                            "Email reachability",
                            "email",
                            "Free provider",
                            if free { "Yes" } else { "No" },
                        ));
                    }
                    if let Some(suggestion) = value
                        .get("did_you_mean")
                        .and_then(Value::as_str)
                        .filter(|value| !value.trim().is_empty())
                    {
                        findings.push(finding(
                            "Email reachability",
                            "email",
                            "Did you mean",
                            suggestion,
                        ));
                    }
                    if let Some(domain) = value.get("domain").and_then(Value::as_str) {
                        findings.push(finding(
                            "Email reachability",
                            "email",
                            "Mailbox domain",
                            domain,
                        ));
                    }
                    let count = findings.len() as i64;
                    attempts.push(Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                    if count > 0 {
                        return Outcome { findings, attempts };
                    }
                }
                Err(error) => {
                    attempts.push(Attempt::from_error(provider, &error, started.elapsed()))
                }
            }
        }
        Outcome {
            findings: Vec::new(),
            attempts,
        }
    }

    // -----------------------------------------------------------------------
    // Further username providers
    // -----------------------------------------------------------------------

    pub(crate) async fn reddit(&self, username: &str) -> Outcome {
        let url = format!(
            "https://www.reddit.com/user/{}/about.json",
            urlencode(username)
        );
        self.json_profile("Reddit", url, "application/json", |value| {
            let Some(data) = value.get("data") else {
                return Vec::new();
            };
            if data.get("is_suspended").and_then(Value::as_bool) == Some(true) {
                return vec![finding("Reddit", "profile", "Reddit", "Account suspended")];
            }
            let Some(name) = data.get("name").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("Reddit", "profile", "Reddit", format!("u/{name}"));
            profile.url = Some(format!("https://www.reddit.com/user/{name}"));
            let mut out = vec![profile];
            if let Some(karma) = data.get("link_karma").and_then(Value::as_i64) {
                out.push(finding("Reddit", "stats", "Post karma", karma.to_string()));
            }
            if let Some(karma) = data.get("comment_karma").and_then(Value::as_i64) {
                out.push(finding(
                    "Reddit",
                    "stats",
                    "Comment karma",
                    karma.to_string(),
                ));
            }
            if let Some(created) = data.get("created_utc").and_then(Value::as_i64) {
                out.push(finding("Reddit", "stats", "Joined", unix_date(created)));
            }
            if let Some(icon) = data
                .get("icon_img")
                .and_then(Value::as_str)
                .filter(|icon| !icon.is_empty())
            {
                let mut avatar = finding("Reddit", "photo", "Avatar", icon);
                avatar.url = Some(icon.to_string());
                out.push(avatar);
            }
            out
        })
        .await
    }

    pub(crate) async fn devto(&self, username: &str) -> Outcome {
        let url = format!(
            "https://dev.to/api/users/by_username?url={}",
            urlencode(username)
        );
        self.json_profile("DEV Community", url, "application/json", |value| {
            let Some(handle) = value.get("username").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("DEV Community", "profile", "DEV", format!("@{handle}"));
            profile.url = Some(format!("https://dev.to/{handle}"));
            let detail = [
                value.get("name").and_then(Value::as_str),
                value.get("summary").and_then(Value::as_str),
                value.get("location").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                profile.detail = Some(detail);
            }
            let mut out = vec![profile];
            if let Some(joined) = value.get("joined_at").and_then(Value::as_str) {
                out.push(finding("DEV Community", "stats", "Joined", joined));
            }
            out
        })
        .await
    }

    pub(crate) async fn stackexchange(&self, username: &str) -> Outcome {
        let url = format!(
            "https://api.stackexchange.com/2.3/users?inname={}&site=stackoverflow&pagesize=5",
            urlencode(username)
        );
        self.json_profile("Stack Exchange", url, "application/json", |value| {
            let Some(items) = value.get("items").and_then(Value::as_array) else {
                return Vec::new();
            };
            let Some(user) = items.iter().find(|user| {
                user.get("display_name")
                    .and_then(Value::as_str)
                    .is_some_and(|name| name.eq_ignore_ascii_case(username))
            }) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            if let Some(name) = user.get("display_name").and_then(Value::as_str) {
                let mut profile = finding("Stack Exchange", "profile", "Stack Overflow", name);
                profile.url = user.get("link").and_then(Value::as_str).map(str::to_string);
                if let Some(location) = user.get("location").and_then(Value::as_str) {
                    profile.detail = Some(location.to_string());
                }
                out.push(profile);
            }
            if let Some(reputation) = user.get("reputation").and_then(Value::as_i64) {
                out.push(finding(
                    "Stack Exchange",
                    "stats",
                    "Reputation",
                    reputation.to_string(),
                ));
            }
            let badges = ["gold", "silver", "bronze"]
                .iter()
                .filter_map(|badge| {
                    let count = user
                        .get(format!("{badge}_badges"))
                        .and_then(Value::as_i64)?;
                    Some(format!("{count} {badge}"))
                })
                .collect::<Vec<_>>()
                .join(" / ");
            if !badges.is_empty() {
                out.push(finding("Stack Exchange", "stats", "Badges", badges));
            }
            if let Some(created) = user.get("creation_date").and_then(Value::as_i64) {
                out.push(finding(
                    "Stack Exchange",
                    "stats",
                    "Joined",
                    unix_date(created),
                ));
            }
            out
        })
        .await
    }

    pub(crate) async fn npm(&self, username: &str) -> Outcome {
        let url = format!(
            "https://registry.npmjs.org/-/user/org.couchdb.user:{}",
            urlencode(username)
        );
        self.json_profile("npm", url, "application/json", |value| {
            let Some(name) = value.get("name").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("npm", "profile", "npm", name);
            profile.url = Some(format!("https://www.npmjs.com/~{name}"));
            let mut out = vec![profile];
            if let Some(fullname) = value.get("fullname").and_then(Value::as_str) {
                out.push(finding("npm", "profile", "Full name", fullname));
            }
            if let Some(email) = value.get("email").and_then(Value::as_str) {
                out.push(finding("npm", "email", "Email", email));
            }
            out
        })
        .await
    }

    pub(crate) async fn steam(&self, username: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://steamcommunity.com/id/{}?xml=1",
            urlencode(username)
        );
        match self.get_text(&url).await {
            Ok((xml, status)) => {
                let mut findings = Vec::new();
                if let Some(id) = extract::xml_tag(&xml, "steamID") {
                    let mut profile = finding("Steam", "profile", "Steam", id);
                    profile.url = Some(format!("https://steamcommunity.com/id/{username}"));
                    findings.push(profile);
                    for (tag, title) in [
                        ("steamID64", "SteamID64"),
                        ("realname", "Real name"),
                        ("location", "Location"),
                    ] {
                        if let Some(value) = extract::xml_tag(&xml, tag) {
                            findings.push(finding("Steam", "profile", title, value));
                        }
                    }
                    if let Some(avatar) = extract::xml_tag(&xml, "avatarFull") {
                        let mut image = finding("Steam", "photo", "Avatar", avatar.clone());
                        image.url = Some(avatar);
                        findings.push(image);
                    }
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        "steam",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "steam",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failure("steam", &error, started),
        }
    }

    pub(crate) async fn telegram(&self, username: &str) -> Outcome {
        let started = Instant::now();
        let url = format!("https://t.me/{}", urlencode(username));
        match self.get_text(&url).await {
            Ok((html, status)) => {
                let title = extract::meta_property(&html, "og:title")
                    .or_else(|| extract::html_title(&html))
                    .unwrap_or_default();
                let mut findings = Vec::new();
                if title.to_ascii_lowercase().contains("telegram")
                    && !title.to_ascii_lowercase().contains("preview")
                {
                    let mut profile = finding("Telegram", "profile", "Telegram", title.clone());
                    profile.url = Some(url);
                    if let Some(description) = extract::meta_property(&html, "og:description") {
                        profile.detail = Some(description);
                    }
                    findings.push(profile);
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        "telegram",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "telegram",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failure("telegram", &error, started),
        }
    }

    pub(crate) async fn mastodon(&self, username: &str) -> Outcome {
        let url = format!(
            "https://mastodon.social/api/v1/accounts/lookup?acct={}",
            urlencode(username)
        );
        self.json_profile("Mastodon", url, "application/json", |value| {
            let Some(handle) = value.get("username").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding(
                "Mastodon",
                "profile",
                "Mastodon",
                format!("@{handle}@mastodon.social"),
            );
            profile.url = value.get("url").and_then(Value::as_str).map(str::to_string);
            if let Some(note) = value.get("note").and_then(Value::as_str) {
                profile.detail = Some(extract::strip_html(note));
            }
            let mut out = vec![profile];
            for (field, title) in [
                ("display_name", "Display name"),
                ("followers_count", "Followers"),
                ("statuses_count", "Posts"),
            ] {
                if let Some(value) = value.get(field).and_then(scalar) {
                    out.push(finding("Mastodon", "stats", title, value));
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn wikipedia_user(&self, username: &str) -> Outcome {
        let url = format!(
            "https://en.wikipedia.org/w/api.php?action=query&list=users&ususers={}&usprop=editcount%7Cregistration%7Cgroups&format=json",
            urlencode(username)
        );
        self.json_profile("Wikipedia user", url, "application/json", |value| {
            let Some(user) = value
                .get("query")
                .and_then(|query| query.get("users"))
                .and_then(Value::as_array)
                .and_then(|users| users.first())
            else {
                return Vec::new();
            };
            if user.get("missing").is_some() {
                return Vec::new();
            }
            let Some(name) = user.get("name").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("Wikipedia user", "profile", "Wikipedia", name);
            profile.url = Some(format!(
                "https://en.wikipedia.org/wiki/User:{}",
                urlencode(name)
            ));
            let mut out = vec![profile];
            if let Some(edits) = user.get("editcount").and_then(Value::as_i64) {
                out.push(finding(
                    "Wikipedia user",
                    "stats",
                    "Edits",
                    edits.to_string(),
                ));
            }
            if let Some(created) = user.get("registration").and_then(Value::as_str) {
                out.push(finding("Wikipedia user", "stats", "Registered", created));
            }
            if let Some(groups) = user.get("groups").and_then(Value::as_array) {
                let groups = groups
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" / ");
                if !groups.is_empty() {
                    out.push(finding("Wikipedia user", "stats", "Groups", groups));
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn dockerhub(&self, username: &str) -> Outcome {
        let url = format!("https://hub.docker.com/v2/users/{}/", urlencode(username));
        self.json_profile("Docker Hub", url, "application/json", |value| {
            let Some(name) = value.get("username").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("Docker Hub", "profile", "Docker Hub", name);
            profile.url = Some(format!("https://hub.docker.com/u/{name}"));
            let detail = [
                value.get("full_name").and_then(Value::as_str),
                value.get("company").and_then(Value::as_str),
                value.get("location").and_then(Value::as_str),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ");
            if !detail.is_empty() {
                profile.detail = Some(detail);
            }
            let mut out = vec![profile];
            if let Some(joined) = value.get("date_joined").and_then(Value::as_str) {
                out.push(finding("Docker Hub", "stats", "Joined", joined));
            }
            out
        })
        .await
    }

    pub(crate) async fn crates_io(&self, username: &str) -> Outcome {
        let url = format!("https://crates.io/api/v1/users/{}", urlencode(username));
        self.json_profile("crates.io", url, "application/json", |value| {
            let Some(user) = value.get("user") else {
                return Vec::new();
            };
            let Some(login) = user.get("login").and_then(Value::as_str) else {
                return Vec::new();
            };
            let mut profile = finding("crates.io", "profile", "crates.io", login);
            profile.url = Some(format!("https://crates.io/users/{login}"));
            let mut out = vec![profile];
            if let Some(name) = user.get("name").and_then(Value::as_str) {
                out.push(finding("crates.io", "profile", "Name", name));
            }
            out
        })
        .await
    }

    // -----------------------------------------------------------------------
    // Names
    // -----------------------------------------------------------------------

    pub(crate) async fn name_structure(&self, query: &str) -> Outcome {
        let tokens: Vec<&str> = query.split_whitespace().collect();
        if tokens.is_empty() {
            return skipped("name-structure", "no name to parse");
        }
        let titles = [
            "mr", "mrs", "ms", "miss", "dr", "prof", "sir", "dame", "rev",
        ];
        let suffixes = ["jr", "sr", "ii", "iii", "iv", "phd", "md", "esq"];
        let has_title = tokens.first().is_some_and(|token| {
            titles.contains(&token.trim_end_matches('.').to_ascii_lowercase().as_str())
        });
        let has_suffix = tokens.last().is_some_and(|token| {
            suffixes.contains(&token.trim_end_matches('.').to_ascii_lowercase().as_str())
        });
        let start = usize::from(has_title);
        let end = tokens.len().saturating_sub(usize::from(has_suffix));
        let core = if start < end {
            &tokens[start..end]
        } else {
            &tokens[..]
        };

        let mut findings = Vec::new();
        if has_title {
            findings.push(finding("Name structure", "name", "Title", tokens[0]));
        }
        if let Some(given) = core.first() {
            findings.push(finding("Name structure", "name", "Given name", *given));
        }
        if let Some(family) = core.last().filter(|_| core.len() > 1) {
            findings.push(finding("Name structure", "name", "Family name", *family));
        }
        if core.len() > 2 {
            findings.push(finding(
                "Name structure",
                "name",
                "Middle names",
                core[1..core.len() - 1].join(" "),
            ));
        }
        if has_suffix {
            findings.push(finding(
                "Name structure",
                "name",
                "Suffix",
                tokens[tokens.len() - 1],
            ));
        }
        let initials: String = core
            .iter()
            .filter_map(|token| token.chars().next())
            .map(|initial| initial.to_ascii_uppercase())
            .collect::<Vec<_>>()
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
            .join(".");
        if !initials.is_empty() {
            findings.push(finding("Name structure", "name", "Initials", initials));
        }
        let lowered = core.join(" ").to_ascii_lowercase();
        let handles = [
            lowered.replace(' ', "."),
            lowered.replace(' ', "_"),
            lowered.replace(' ', ""),
        ];
        findings.push(finding(
            "Name structure",
            "name",
            "Likely username patterns",
            handles.join(" / "),
        ));
        Outcome {
            findings,
            attempts: vec![Attempt::new("name-structure", "ok", 0, 6, None, None)],
        }
    }

    pub(crate) async fn agify(&self, query: &str) -> Outcome {
        let Some(first) = query.split_whitespace().next() else {
            return skipped("agify", "no name to check");
        };
        let url = format!("https://api.agify.io?name={}", urlencode(first));
        self.json_profile("Agify", url, "application/json", |value| {
            let count = value.get("count").and_then(Value::as_i64).unwrap_or(0);
            let Some(age) = value.get("age").and_then(Value::as_i64) else {
                return Vec::new();
            };
            if count == 0 {
                return Vec::new();
            }
            let mut finding = finding("Agify", "name", "Estimated age", age.to_string());
            finding.detail = Some(format!(
                "Statistical estimate from {count} records for \"{first}\"."
            ));
            vec![finding]
        })
        .await
    }

    // -----------------------------------------------------------------------
    // Domain depth
    // -----------------------------------------------------------------------

    pub(crate) async fn domain_hosting(&self, domain: &str) -> Outcome {
        let (addresses, mut attempts) = self.doh_lookup(domain, "A").await;
        let mut findings = Vec::new();
        for address in addresses.iter().take(2) {
            findings.push(finding(
                "Hosting",
                "domain",
                "Resolved address",
                address.clone(),
            ));
            let Ok(ip) = address.parse::<IpAddr>() else {
                continue;
            };
            if !extract::is_public_ip(ip) {
                continue;
            }
            let started = Instant::now();
            let url = format!("https://ipwho.is/{}", urlencode(address));
            match self.get_json_accept(&url, "application/json").await {
                Ok((value, status)) => {
                    let mut count = 0i64;
                    if value.get("success").and_then(Value::as_bool) == Some(true) {
                        let location = [
                            value.get("city").and_then(Value::as_str),
                            value.get("region").and_then(Value::as_str),
                            value.get("country").and_then(Value::as_str),
                        ]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(", ");
                        if !location.is_empty() {
                            findings.push(finding(
                                "Hosting",
                                "domain",
                                "Hosting location",
                                location,
                            ));
                            count += 1;
                        }
                        if let Some(connection) = value.get("connection") {
                            if let Some(org) = connection.get("org").and_then(Value::as_str) {
                                findings.push(finding("Hosting", "domain", "Hosting network", org));
                                count += 1;
                            }
                            if let Some(asn) = connection.get("asn").and_then(scalar) {
                                findings.push(finding("Hosting", "domain", "ASN", asn));
                                count += 1;
                            }
                        }
                    }
                    attempts.push(Attempt::new(
                        "ipwho.is",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    ));
                }
                Err(error) => {
                    attempts.push(Attempt::from_error("ipwho.is", &error, started.elapsed()))
                }
            }
        }
        if let Some(first) = addresses.first() {
            let reverse = self.reverse_dns(first).await;
            findings.extend(reverse.findings);
            attempts.extend(reverse.attempts);
        }
        let count = findings.len() as i64;
        attempts.push(Attempt::new(
            "domain-hosting",
            if count > 0 { "ok" } else { "empty" },
            0,
            count,
            None,
            None,
        ));
        Outcome { findings, attempts }
    }

    pub(crate) async fn urlscan(&self, domain: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://urlscan.io/api/v1/search/?q=domain%3A{}&size=5",
            urlencode(domain)
        );
        match self.get_json_accept(&url, "application/json").await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                if let Some(total) = value.get("total").and_then(Value::as_i64) {
                    findings.push(finding(
                        "urlscan.io",
                        "domain",
                        "Public scans",
                        total.to_string(),
                    ));
                }
                if let Some(results) = value.get("results").and_then(Value::as_array) {
                    for result in results.iter().take(4) {
                        let page = result.get("page");
                        let Some(target) = page
                            .and_then(|page| page.get("url"))
                            .and_then(Value::as_str)
                        else {
                            continue;
                        };
                        let mut scan = finding("urlscan.io", "domain", "Scanned URL", target);
                        scan.detail = page
                            .and_then(|page| page.get("title"))
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        scan.url = result
                            .get("result")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        findings.push(scan);
                    }
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        "urlscan.io",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(error) => failure("urlscan.io", &error, started),
        }
    }

    pub(crate) async fn otx_domain(&self, domain: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://otx.alienvault.com/api/v1/indicators/domain/{}/general",
            urlencode(domain)
        );
        match self.get_json_accept(&url, "application/json").await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                if let Some(pulses) = value
                    .get("pulse_info")
                    .and_then(|pulse| pulse.get("count"))
                    .and_then(Value::as_i64)
                {
                    findings.push(finding(
                        "AlienVault OTX",
                        "domain",
                        "Threat pulses",
                        pulses.to_string(),
                    ));
                }
                if let Some(reputation) = value.get("reputation").and_then(Value::as_i64) {
                    findings.push(finding(
                        "AlienVault OTX",
                        "domain",
                        "Reputation",
                        reputation.to_string(),
                    ));
                }
                if let Some(validation) = value.get("validation").and_then(Value::as_array) {
                    let checked = validation
                        .iter()
                        .filter_map(|item| item.get("name").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(" / ");
                    if !checked.is_empty() {
                        findings.push(finding("AlienVault OTX", "domain", "Validated on", checked));
                    }
                }
                if let Some(whois) = value.get("whois").and_then(Value::as_str) {
                    let trimmed = whois.lines().next().unwrap_or(whois).trim();
                    if !trimmed.is_empty() {
                        findings.push(finding(
                            "AlienVault OTX",
                            "domain",
                            "Whois summary",
                            trimmed,
                        ));
                    }
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        "otx",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(error) => failure("otx", &error, started),
        }
    }

    pub(crate) async fn wayback(&self, domain: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://archive.org/wayback/available?url={}",
            urlencode(domain)
        );
        match self.get_json_accept(&url, "application/json").await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                if let Some(closest) = value
                    .get("archived_snapshots")
                    .and_then(|snapshots| snapshots.get("closest"))
                {
                    if let Some(snapshot) = closest.get("url").and_then(Value::as_str) {
                        let mut archive = finding(
                            "Wayback Machine",
                            "domain",
                            "Archived snapshot",
                            closest
                                .get("timestamp")
                                .and_then(Value::as_str)
                                .unwrap_or("available"),
                        );
                        archive.url = Some(snapshot.to_string());
                        findings.push(archive);
                    }
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        "wayback",
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "wayback",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failure("wayback", &error, started),
        }
    }

    // -----------------------------------------------------------------------
    // Reverse image search
    // -----------------------------------------------------------------------

    pub(crate) async fn image_search(
        &self,
        image_url: Option<&str>,
        bytes: Option<Vec<u8>>,
        disabled: &HashSet<String>,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        if !disabled.contains("lens") {
            outcome.merge(self.lens(image_url, bytes).await);
        }
        if let Some(image_url) = image_url {
            let encoded = urlencode(image_url);
            if !disabled.contains("yandex") {
                outcome.merge(
                    self.reverse_link(
                        "Yandex Images",
                        "yandex",
                        format!("https://yandex.com/images/search?rpt=imageview&url={encoded}"),
                    )
                    .await,
                );
            }
            if !disabled.contains("bing") {
                outcome.merge(
                    self.reverse_link(
                        "Bing Visual Search",
                        "bing",
                        format!("https://www.bing.com/images/search?view=detailv2&iss=sbi&imgurl={encoded}"),
                    )
                    .await,
                );
            }
            if !disabled.contains("tineye") {
                outcome.merge(
                    self.reverse_link(
                        "TinEye",
                        "tineye",
                        format!("https://tineye.com/search?url={encoded}"),
                    )
                    .await,
                );
            }
        }
        outcome
    }

    async fn lens(&self, image_url: Option<&str>, bytes: Option<Vec<u8>>) -> Outcome {
        let started = Instant::now();
        if let Some(bytes) = bytes {
            let mime = image_mime(&bytes);
            let part = match reqwest::multipart::Part::bytes(bytes)
                .file_name("image")
                .mime_str(mime)
            {
                Ok(part) => part,
                Err(error) => {
                    return skipped("lens", &format!("could not prepare the upload: {error}"))
                }
            };
            let form = MultipartForm::new().part("encoded_image", part);
            let url = format!(
                "https://lens.google.com/v3/upload?stcs={}",
                magpie_core::time::now_ms()
            );
            return match self.http.post(&url).multipart(form).send().await {
                Ok(response) => {
                    let status = response.status().as_u16();
                    let final_url = response.url().to_string();
                    let count = if (200..400).contains(&status) { 1 } else { 0 };
                    let mut findings = Vec::new();
                    if count == 1 {
                        let mut finding = finding(
                            "Google Lens",
                            "image",
                            "Reverse image search",
                            final_url.clone(),
                        );
                        finding.detail =
                            Some("Google Lens results page for the uploaded photo.".into());
                        finding.url = Some(final_url);
                        findings.push(finding);
                    }
                    Outcome {
                        findings,
                        attempts: vec![Attempt::new(
                            "lens",
                            if count == 1 { "ok" } else { "empty" },
                            elapsed_ms(started),
                            count,
                            Some(status),
                            None,
                        )],
                    }
                }
                Err(error) => failure("lens", &FetchError::from(error), started),
            };
        }

        if let Some(image_url) = image_url {
            let url = format!(
                "https://lens.google.com/uploadbyurl?url={}",
                urlencode(image_url)
            );
            return match self.http.get(&url).send().await {
                Ok(response) => {
                    let status = response.status().as_u16();
                    let final_url = response.url().to_string();
                    let ok = (200..400).contains(&status);
                    let mut findings = Vec::new();
                    if ok {
                        let mut finding = finding(
                            "Google Lens",
                            "image",
                            "Reverse image search",
                            final_url.clone(),
                        );
                        finding.detail =
                            Some("Google Lens results page for this image URL.".into());
                        finding.url = Some(final_url);
                        findings.push(finding);
                    }
                    Outcome {
                        findings,
                        attempts: vec![Attempt::new(
                            "lens",
                            if ok { "ok" } else { "empty" },
                            elapsed_ms(started),
                            i64::from(ok),
                            Some(status),
                            None,
                        )],
                    }
                }
                Err(error) => failure("lens", &FetchError::from(error), started),
            };
        }

        skipped("lens", "upload a photo or provide a public image URL")
    }

    async fn reverse_link(
        &self,
        provider: &'static str,
        key: &'static str,
        url: String,
    ) -> Outcome {
        let started = Instant::now();
        let mut finding = finding(provider, "image", "Reverse image search", url.clone());
        finding.url = Some(url.clone());
        match self.get_text(&url).await {
            Ok((html, status)) => {
                if let Some(title) = extract::html_title(&html) {
                    finding.detail = Some(title);
                }
                Outcome {
                    findings: vec![finding],
                    attempts: vec![Attempt::new(
                        key,
                        "ok",
                        elapsed_ms(started),
                        1,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(error) => {
                finding.detail = Some("Open the search page manually.".into());
                let mut attempt = Attempt::from_error(key, &error, started.elapsed());
                attempt.result_count = 1;
                Outcome {
                    findings: vec![finding],
                    attempts: vec![attempt],
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Shared plumbing
    // -----------------------------------------------------------------------

    pub(crate) async fn json_profile<F>(
        &self,
        provider: &'static str,
        url: String,
        accept: &str,
        parse: F,
    ) -> Outcome
    where
        F: FnOnce(&Value) -> Vec<Finding>,
    {
        let started = Instant::now();
        match self.get_json_accept(&url, accept).await {
            Ok((value, status)) => {
                let mut findings = parse(&value);
                for finding in &mut findings {
                    finding.provider = provider.to_string();
                }
                let count = findings.len() as i64;
                Outcome {
                    findings,
                    attempts: vec![Attempt::new(
                        provider,
                        if count > 0 { "ok" } else { "empty" },
                        elapsed_ms(started),
                        count,
                        Some(status),
                        None,
                    )],
                }
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    provider,
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failure(provider, &error, started),
        }
    }
}

fn unix_date(seconds: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(seconds)
        .map(|date| date.date().to_string())
        .unwrap_or_else(|_| seconds.to_string())
}

fn image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

fn failure(provider: &str, error: &FetchError, started: Instant) -> Outcome {
    Outcome {
        findings: Vec::new(),
        attempts: vec![Attempt::from_error(provider, error, started.elapsed())],
    }
}

fn blocked(provider: &str, message: &str) -> Outcome {
    Outcome {
        findings: Vec::new(),
        attempts: vec![Attempt::new(
            provider,
            "blocked",
            0,
            0,
            None,
            Some(message.into()),
        )],
    }
}

fn skipped(provider: &str, message: &str) -> Outcome {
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

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

async fn public_addresses(host: &str, port: u16) -> Option<Vec<SocketAddr>> {
    if let Ok(address) = host.parse::<IpAddr>() {
        return extract::is_public_ip(address).then(|| vec![SocketAddr::new(address, port)]);
    }
    let lookup = tokio::time::timeout(
        Duration::from_secs(4),
        tokio::net::lookup_host((host, port)),
    )
    .await;
    match lookup {
        Ok(Ok(addresses)) => {
            let addresses: Vec<SocketAddr> = addresses.collect();
            if addresses.is_empty()
                || addresses
                    .iter()
                    .any(|address| !extract::is_public_ip(address.ip()))
            {
                return None;
            }
            Some(addresses)
        }
        _ => None,
    }
}
