//! Pure parsing helpers, kept apart from networking so they can be tested offline.

use serde_json::Value;

use crate::{finding, Finding};

/// Extract the `data` values of a DNS-over-HTTPS JSON answer.
pub(crate) fn doh_values(value: &Value) -> Vec<String> {
    let mut values: Vec<String> = value
        .get("Answer")
        .and_then(Value::as_array)
        .map(|answers| {
            answers
                .iter()
                .filter_map(|answer| answer.get("data").and_then(Value::as_str))
                .map(|data| {
                    data.trim()
                        .trim_matches('"')
                        .trim_end_matches('.')
                        .to_string()
                })
                .filter(|data| !data.is_empty())
                .collect()
        })
        .unwrap_or_default();
    values.sort();
    values.dedup();
    values
}

pub(crate) fn rdap_findings(provider: &str, value: &Value, domain: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let source = format!("https://rdap.org/domain/{}", crate::urlencode(domain));
    let name = value
        .get("ldhName")
        .and_then(Value::as_str)
        .unwrap_or(domain)
        .to_ascii_lowercase();

    let mut domain_finding = finding(provider, "domain", "Domain", name);
    domain_finding.url = Some(source.clone());
    out.push(domain_finding);

    if let Some(handle) = value.get("handle").and_then(Value::as_str) {
        out.push(finding(provider, "domain", "Registry handle", handle));
    }

    if let Some(events) = value.get("events").and_then(Value::as_array) {
        for event in events {
            let action = event
                .get("eventAction")
                .and_then(Value::as_str)
                .unwrap_or("");
            let label = match action {
                "registration" => "Registered",
                "expiration" => "Expires",
                "last changed" => "Updated",
                "transfer" => "Transferred",
                "last update of RDAP database" => "RDAP updated",
                _ => continue,
            };
            if let Some(date) = event.get("eventDate").and_then(Value::as_str) {
                out.push(finding(provider, "domain", label, date));
            }
        }
    }

    if let Some(status) = value.get("status").and_then(Value::as_array) {
        let joined = status
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" / ");
        if !joined.is_empty() {
            out.push(finding(provider, "domain", "Status", joined));
        }
    }

    if let Some(nameservers) = value.get("nameservers").and_then(Value::as_array) {
        for (index, nameserver) in nameservers.iter().take(8).enumerate() {
            let host = nameserver
                .get("ldhName")
                .or_else(|| nameserver.get("unicodeName"))
                .and_then(Value::as_str);
            if let Some(host) = host {
                out.push(finding(
                    provider,
                    "domain",
                    &format!("Nameserver {}", index + 1),
                    host.trim_end_matches('.').to_ascii_lowercase(),
                ));
            }
        }
    }

    if let Some(entities) = value.get("entities").and_then(Value::as_array) {
        for entity in entities {
            let roles = entity
                .get("roles")
                .and_then(Value::as_array)
                .map(|roles| roles.iter().filter_map(Value::as_str).collect::<Vec<_>>())
                .unwrap_or_default();
            if roles.contains(&"registrar") {
                if let Some(name) = vcard_fn(entity) {
                    out.push(finding(provider, "domain", "Registrar", name));
                }
            }
        }
    }

    out
}

pub(crate) fn rdap_ip_findings(provider: &str, value: &Value, ip: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let source = format!("https://rdap.org/ip/{}", crate::urlencode(ip));
    let label = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("IP network");
    let mut network = finding(provider, "ip", "Network", label);
    network.url = Some(source);
    out.push(network);

    for (field, title) in [
        ("handle", "Registry handle"),
        ("startAddress", "First address"),
        ("endAddress", "Last address"),
        ("ipVersion", "IP version"),
        ("country", "Country"),
        ("type", "Allocation type"),
    ] {
        if let Some(text) = value.get(field).and_then(Value::as_str) {
            out.push(finding(provider, "ip", title, text));
        }
    }

    if let Some(entities) = value.get("entities").and_then(Value::as_array) {
        for entity in entities {
            if let Some(name) = vcard_fn(entity) {
                out.push(finding(provider, "ip", "Organisation", name));
                break;
            }
        }
    }
    out
}

fn vcard_fn(entity: &Value) -> Option<String> {
    let cards = entity.get("vcardArray")?.as_array()?.get(1)?.as_array()?;
    cards.iter().find_map(|entry| {
        let entry = entry.as_array()?;
        if entry.first()?.as_str()? != "fn" {
            return None;
        }
        entry.get(3)?.as_str().map(str::to_string)
    })
}

/// Unique certificate names from a crt.sh JSON response, with the issuer as detail.
pub(crate) fn crt_names(value: &Value) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let Some(entries) = value.as_array() else {
        return out;
    };
    for entry in entries {
        let issuer = entry
            .get("issuer_name")
            .and_then(Value::as_str)
            .map(str::to_string);
        let Some(names) = entry.get("name_value").and_then(Value::as_str) else {
            continue;
        };
        for name in names.lines() {
            let name = name.trim().trim_start_matches("*.").to_ascii_lowercase();
            if name.is_empty() || name.contains('@') || !name.contains('.') {
                continue;
            }
            if !out.iter().any(|(existing, _)| existing == &name) {
                out.push((name, issuer.clone()));
            }
        }
    }
    out
}

pub(crate) fn otx_names(value: &Value) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let Some(entries) = value.get("passive_dns").and_then(Value::as_array) else {
        return out;
    };
    for entry in entries {
        let Some(host) = entry.get("hostname").and_then(Value::as_str) else {
            continue;
        };
        let host = host.trim().trim_start_matches("*.").to_ascii_lowercase();
        if host.is_empty() || out.iter().any(|(existing, _)| existing == &host) {
            continue;
        }
        let detail = entry
            .get("record_type")
            .and_then(Value::as_str)
            .map(|record| format!("passive DNS {record}"));
        out.push((host, detail));
    }
    out
}

pub(crate) fn html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let start = lower[open..].find('>')? + open + 1;
    let end = lower[start..].find("</title>")? + start;
    let title = decode_entities(html[start..end].trim());
    if title.is_empty() {
        None
    } else {
        Some(truncate(&title, 300))
    }
}

pub(crate) fn meta_description(html: &str) -> Option<String> {
    for tag in html.split('<') {
        let lower = tag.to_ascii_lowercase();
        if lower.starts_with("meta") && lower.contains("description") {
            if let Some(content) = attribute(tag, "content") {
                let content = decode_entities(content.trim());
                if !content.is_empty() {
                    return Some(truncate(&content, 400));
                }
            }
        }
    }
    None
}

fn attribute(tag: &str, key: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{key}=");
    let index = lower.find(&needle)?;
    let rest = tag[index + needle.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let end = rest[1..].find(quote)?;
        Some(rest[1..1 + end].to_string())
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

/// Read an XML-ish tag's text, unwrapping CDATA and decoding entities.
pub(crate) fn xml_tag(input: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = input.find(&open)? + open.len();
    let end = input[start..].find(&close)? + start;
    let raw = input[start..end].trim();
    let text = raw
        .strip_prefix("<![CDATA[")
        .and_then(|value| value.strip_suffix("]]>"))
        .unwrap_or(raw);
    let text = decode_entities(text.trim());
    if text.is_empty() {
        None
    } else {
        Some(truncate(&text, 500))
    }
}

/// Read `<meta property="..." content="...">` from a page.
pub(crate) fn meta_property(html: &str, property: &str) -> Option<String> {
    for tag in html.split('<') {
        let lower = tag.to_ascii_lowercase();
        if lower.starts_with("meta") && lower.contains(&property.to_ascii_lowercase()) {
            if let Some(content) = attribute(tag, "content") {
                let content = decode_entities(content.trim());
                if !content.is_empty() {
                    return Some(truncate(&content, 400));
                }
            }
        }
    }
    None
}

pub(crate) fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for character in input.chars() {
        match character {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(character),
            _ => {}
        }
    }
    decode_entities(&out.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(crate) fn decode_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max).collect();
    out.push_str("...");
    out
}

/// The registrable part of a hostname, with a small public-suffix exception list.
pub(crate) fn registrable_domain(host: &str) -> Option<String> {
    let host = host
        .trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() || host.parse::<std::net::IpAddr>().is_ok() {
        return None;
    }
    let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
    if labels.len() < 2 {
        return None;
    }
    let suffix = labels[labels.len() - 2..].join(".");
    let two_level = [
        "co.uk", "org.uk", "me.uk", "ac.uk", "gov.uk", "com.au", "net.au", "org.au", "co.nz",
        "co.jp", "co.in", "co.za", "com.br", "com.cn", "com.mx", "co.kr", "com.tr",
    ];
    let take = if two_level.contains(&suffix.as_str()) {
        3
    } else {
        2
    };
    if labels.len() < take {
        return None;
    }
    Some(labels[labels.len() - take..].join("."))
}

pub(crate) fn is_public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => is_public_v4(ip),
        std::net::IpAddr::V6(ip) => {
            // IPv4-mapped addresses must be judged by the embedded IPv4 address.
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_public_v4(mapped);
            }
            let segments = ip.segments();
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.is_multicast()
                || (segments[0] == 0x2001 && segments[1] == 0x0db8) // documentation
                || (segments[0] & 0xffc0) == 0xfec0 // deprecated site-local
                || segments[0] == 0x2002 // 6to4 can embed a private IPv4 address
                || segments[0] == 0x0100) // 100::/64 discard-only
        }
    }
}

fn is_public_v4(ip: std::net::Ipv4Addr) -> bool {
    let octets = ip.octets();
    let carrier_nat = octets[0] == 100 && (64..=127).contains(&octets[1]);
    let this_network = octets[0] == 0;
    let ietf_protocols = octets[0] == 192 && octets[1] == 0 && octets[2] == 0;
    let benchmarking = octets[0] == 198 && (octets[1] == 18 || octets[1] == 19);
    let reserved = octets[0] >= 240;
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || carrier_nat
        || this_network
        || ietf_protocols
        || benchmarking
        || reserved)
}

pub(crate) fn btc_amount(satoshis: i64) -> String {
    let value = satoshis as f64 / 100_000_000.0;
    let mut text = format!("{value:.8}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_doh_answers() {
        let value = serde_json::json!({
            "Status": 0,
            "Answer": [
                {"name": "example.com.", "type": 1, "data": "93.184.216.34"},
                {"name": "example.com.", "type": 1, "data": "93.184.216.34"},
                {"name": "example.com.", "type": 16, "data": "\"v=spf1 -all\""}
            ]
        });
        assert_eq!(
            doh_values(&value),
            vec!["93.184.216.34".to_string(), "v=spf1 -all".to_string()]
        );
    }

    #[test]
    fn finds_registrable_domains() {
        assert_eq!(
            registrable_domain("www.example.co.uk"),
            Some("example.co.uk".into())
        );
        assert_eq!(
            registrable_domain("mail.example.com"),
            Some("example.com".into())
        );
        assert_eq!(registrable_domain("192.0.2.1"), None);
        assert_eq!(registrable_domain("localhost"), None);
    }

    #[test]
    fn rejects_private_addresses() {
        assert!(!is_public_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("10.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("192.168.1.1".parse().unwrap()));
        assert!(!is_public_ip("169.254.169.254".parse().unwrap()));
        assert!(!is_public_ip("198.18.0.1".parse().unwrap()));
        assert!(!is_public_ip("240.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("::1".parse().unwrap()));
        assert!(!is_public_ip("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("2001:db8::1".parse().unwrap()));
        assert!(is_public_ip("1.1.1.1".parse().unwrap()));
        assert!(is_public_ip("2606:4700:4700::1111".parse().unwrap()));
    }

    #[test]
    fn extracts_titles_and_descriptions() {
        let html = r#"<html><head><title> Example &amp; Co </title>
            <meta name="description" content="A test &quot;page&quot;."></head></html>"#;
        assert_eq!(html_title(html).unwrap(), "Example & Co");
        assert_eq!(meta_description(html).unwrap(), "A test \"page\".");
    }

    #[test]
    fn reads_xml_tags_and_meta_properties() {
        let xml = "<profile><steamID>Jane</steamID><realname><![CDATA[Jane &amp; Co]]></realname></profile>";
        assert_eq!(xml_tag(xml, "steamID").unwrap(), "Jane");
        assert_eq!(xml_tag(xml, "realname").unwrap(), "Jane & Co");
        assert!(xml_tag(xml, "missing").is_none());

        let html = r#"<meta property="og:title" content="Telegram: Contact @jane">"#;
        assert_eq!(
            meta_property(html, "og:title").unwrap(),
            "Telegram: Contact @jane"
        );
    }

    #[test]
    fn strips_search_highlights() {
        assert_eq!(
            strip_html("<span class=\"searchmatch\">Jane</span> Doe &amp; Co"),
            "Jane Doe & Co"
        );
    }

    #[test]
    fn parses_rdap_domain() {
        let value = serde_json::json!({
            "ldhName": "EXAMPLE.COM",
            "handle": "2336799_DOMAIN_COM-VRSN",
            "status": ["client transfer prohibited"],
            "events": [
                {"eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z"},
                {"eventAction": "expiration", "eventDate": "2025-08-13T04:00:00Z"}
            ],
            "nameservers": [{"ldhName": "A.IANA-SERVERS.NET"}],
            "entities": [
                {"roles": ["registrar"], "vcardArray": ["vcard", [["fn", {}, "text", "RESERVED-Internet Assigned Numbers Authority"]]]}
            ]
        });
        let findings = rdap_findings("RDAP", &value, "example.com");
        let values: Vec<&str> = findings.iter().map(|f| f.value.as_str()).collect();
        assert!(values.contains(&"example.com"));
        assert!(findings.iter().any(|finding| finding.title == "Registered"));
        assert!(values.contains(&"RESERVED-Internet Assigned Numbers Authority"));
        assert!(values.contains(&"a.iana-servers.net"));
    }

    #[test]
    fn formats_bitcoin_amounts() {
        assert_eq!(btc_amount(150_000_000), "1.5");
        assert_eq!(btc_amount(1), "0.00000001");
    }
}
