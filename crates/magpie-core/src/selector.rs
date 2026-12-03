use serde::{Deserialize, Serialize};
use std::net::IpAddr;

/// Typed input identifiers. Kept close to the module manifests in the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectorType {
    Username,
    Email,
    Phone,
    Domain,
    Ip,
    Url,
    Name,
    Organization,
    Image,
    Hash,
    CryptoAddress,
    Asn,
    Mac,
    Keyword,
}

impl SelectorType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Username => "username",
            Self::Email => "email",
            Self::Phone => "phone",
            Self::Domain => "domain",
            Self::Ip => "ip",
            Self::Url => "url",
            Self::Name => "name",
            Self::Organization => "organization",
            Self::Image => "image",
            Self::Hash => "hash",
            Self::CryptoAddress => "crypto_address",
            Self::Asn => "asn",
            Self::Mac => "mac",
            Self::Keyword => "keyword",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Username => "Username",
            Self::Email => "Email",
            Self::Phone => "Phone",
            Self::Domain => "Domain",
            Self::Ip => "IP address",
            Self::Url => "URL",
            Self::Name => "Name",
            Self::Organization => "Organization",
            Self::Image => "Image",
            Self::Hash => "Hash",
            Self::CryptoAddress => "Crypto address",
            Self::Asn => "ASN",
            Self::Mac => "MAC address",
            Self::Keyword => "Keyword",
        }
    }
}

/// Selectors that resolve to a person and therefore require an identity record.
pub fn identity_capable(kind: SelectorType) -> bool {
    matches!(
        kind,
        SelectorType::Name
            | SelectorType::Organization
            | SelectorType::Email
            | SelectorType::Phone
            | SelectorType::Username
            | SelectorType::CryptoAddress
    )
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn looks_like_domain(s: &str) -> bool {
    if s.len() > 253 || !s.contains('.') || s.starts_with('.') || s.ends_with('.') {
        return false;
    }
    s.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

fn is_base58(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | 'I' | 'l'))
}

/// Normalize a selector for storage and lookup. Returns the canonical string used
/// for uniqueness comparisons; the raw input is always stored alongside it.
pub fn normalize(kind: SelectorType, input: &str) -> String {
    let trimmed = input.trim();
    match kind {
        SelectorType::Email => trimmed.trim_start_matches("mailto:").to_ascii_lowercase(),
        SelectorType::Domain => trimmed
            .trim_end_matches('.')
            .trim_start_matches("www.")
            .to_ascii_lowercase(),
        SelectorType::Url => match url::Url::parse(trimmed) {
            Ok(mut u) => {
                u.set_fragment(None);
                let mut out = u.to_string();
                if out.ends_with('/') && u.path() == "/" && u.query().is_none() {
                    out.pop();
                }
                out
            }
            Err(_) => trimmed.to_string(),
        },
        SelectorType::Phone => {
            let mut out = String::new();
            for (i, c) in trimmed.chars().enumerate() {
                if c == '+' && i == 0 {
                    out.push('+');
                } else if c.is_ascii_digit() {
                    out.push(c);
                }
            }
            out
        }
        SelectorType::Username => trimmed.trim_start_matches('@').to_ascii_lowercase(),
        SelectorType::Mac => trimmed
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect::<String>()
            .to_ascii_lowercase(),
        SelectorType::Hash => trimmed.to_ascii_lowercase(),
        // Base58 Bitcoin addresses are case sensitive. Lowercasing them turns a
        // valid address into a different, usually non-existent one.
        SelectorType::CryptoAddress => trimmed.to_string(),
        SelectorType::Asn => trimmed.to_ascii_uppercase(),
        SelectorType::Name | SelectorType::Organization => trimmed
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase(),
        SelectorType::Image | SelectorType::Keyword => trimmed.to_string(),
        SelectorType::Ip => match trimmed.parse::<IpAddr>() {
            Ok(ip) => ip.to_string(),
            Err(_) => trimmed.to_string(),
        },
    }
}

/// Classify raw input. Order matters: the most specific shape wins.
pub fn detect(input: &str) -> SelectorType {
    let s = input.trim();
    if s.is_empty() {
        return SelectorType::Keyword;
    }

    let lower = s.to_ascii_lowercase();

    if lower.starts_with("http://") || lower.starts_with("https://") {
        return SelectorType::Url;
    }
    if lower.starts_with("mailto:") && s[7..].contains('@') {
        return SelectorType::Email;
    }
    if s.contains('@') && !s.contains(char::is_whitespace) {
        let (local, domain) = s.split_once('@').unwrap_or_default();
        if !local.is_empty() && looks_like_domain(domain) {
            return SelectorType::Email;
        }
    }
    if s.parse::<IpAddr>().is_ok() {
        return SelectorType::Ip;
    }
    if lower.starts_with("as") && lower[2..].chars().all(|c| c.is_ascii_digit()) && s.len() > 2 {
        return SelectorType::Asn;
    }

    let mac_digits: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mac_sep = s.contains(':') || s.contains('-');
    if mac_sep && mac_digits.len() == 12 {
        return SelectorType::Mac;
    }

    let hex = s.strip_prefix("0x").unwrap_or(s);
    if is_hex(hex) && matches!(hex.len(), 32 | 40 | 64 | 96 | 128) {
        if hex.len() == 40 && s.starts_with("0x") {
            return SelectorType::CryptoAddress;
        }
        return SelectorType::Hash;
    }
    if (lower.starts_with("bc1") && s.len() > 20)
        || ((s.starts_with('1') || s.starts_with('3'))
            && (26..=35).contains(&s.len())
            && is_base58(s))
    {
        return SelectorType::CryptoAddress;
    }

    if looks_like_domain(s) {
        return SelectorType::Domain;
    }

    let phone_digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    let phone_noise = s
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | ' ' | '(' | ')' | '.'));
    if phone_noise && (7..=15).contains(&phone_digits) {
        return SelectorType::Phone;
    }

    if s.len() <= 64
        && !s.contains(char::is_whitespace)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@'))
    {
        return SelectorType::Username;
    }

    let words: Vec<&str> = s.split_whitespace().collect();
    if (2..=6).contains(&words.len()) && s.chars().any(|c| c.is_alphabetic()) && !s.contains('\n') {
        return SelectorType::Name;
    }

    SelectorType::Keyword
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_shapes() {
        assert_eq!(detect("jane.doe@example.com"), SelectorType::Email);
        assert_eq!(detect("mailto:Jane@Example.com"), SelectorType::Email);
        assert_eq!(detect("example.com"), SelectorType::Domain);
        assert_eq!(detect("https://example.com/a?b=1"), SelectorType::Url);
        assert_eq!(detect("8.8.8.8"), SelectorType::Ip);
        assert_eq!(detect("2001:4860:4860::8888"), SelectorType::Ip);
        assert_eq!(detect("+44 7700 900123"), SelectorType::Phone);
        assert_eq!(detect("AS15169"), SelectorType::Asn);
        assert_eq!(detect("00:1A:2B:3C:4D:5E"), SelectorType::Mac);
        assert_eq!(detect("@jane_doe"), SelectorType::Username);
        assert_eq!(detect("Jane Doe"), SelectorType::Name);
    }

    #[test]
    fn hashes_and_wallets_are_distinct() {
        assert_eq!(
            detect("d41d8cd98f00b204e9800998ecf8427e"),
            SelectorType::Hash
        );
        assert_eq!(
            detect("0x0000000000000000000000000000000000000000"),
            SelectorType::CryptoAddress
        );
    }

    #[test]
    fn normalizes() {
        assert_eq!(
            normalize(SelectorType::Email, " Jane@Example.COM "),
            "jane@example.com"
        );
        assert_eq!(
            normalize(
                SelectorType::CryptoAddress,
                "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"
            ),
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"
        );
        assert_eq!(normalize(SelectorType::Username, "@Jane_Doe"), "jane_doe");
        assert_eq!(
            normalize(SelectorType::Domain, "www.Example.com."),
            "example.com"
        );
        assert_eq!(
            normalize(SelectorType::Phone, "+44 (7700) 900-123"),
            "+447700900123"
        );
        assert_eq!(normalize(SelectorType::Name, "  Jane   Doe "), "jane doe");
    }

    #[test]
    fn identity_capability_matches_plan() {
        assert!(identity_capable(SelectorType::Email));
        assert!(identity_capable(SelectorType::Name));
        assert!(!identity_capable(SelectorType::Domain));
        assert!(!identity_capable(SelectorType::Hash));
    }
}
