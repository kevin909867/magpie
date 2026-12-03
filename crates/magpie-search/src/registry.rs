//! Catalogue of every provider the engine can call. The settings page renders
//! this list and stores per-provider on/off switches; the engine filters its
//! job list by those ids.
//!
//! `PROVIDERS` is built once from the hand-written core providers plus the 358
//! numbered atlas sources. The atlas keeps its own Rust definitions in
//! `sources/`, so adding a source does not require touching the settings UI.

use std::sync::LazyLock;

#[derive(Debug, Clone, Copy)]
pub struct ProviderInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    /// Record kinds this provider runs for, used to explain coverage in settings.
    pub kinds: &'static [&'static str],
}

const CORE_PROVIDERS: &[ProviderInfo] = &[
    // Contact ---------------------------------------------------------------
    ProviderInfo {
        id: "gravatar",
        label: "Gravatar",
        group: "Contact",
        description: "Profile name, photo, location and linked accounts for an email address.",
        kinds: &["email", "person"],
    },
    ProviderInfo {
        id: "email-dns",
        label: "Email DNS",
        group: "Contact",
        description: "MX, SPF and DMARC records for the address's domain.",
        kinds: &["email", "organization"],
    },
    ProviderInfo {
        id: "email-domain",
        label: "Mail provider",
        group: "Contact",
        description: "Detects Google Workspace, Microsoft 365 and other hosted mail providers.",
        kinds: &["email", "organization"],
    },
    ProviderInfo {
        id: "email-reachability",
        label: "Email reachability",
        group: "Contact",
        description:
            "Mailbox reachability, disposable domains, role accounts and typo suggestions.",
        kinds: &["email"],
    },
    ProviderInfo {
        id: "phone",
        label: "Phone parsing",
        group: "Contact",
        description: "Number validity, country and E.164 formatting.",
        kinds: &["phone", "person"],
    },
    // Usernames -------------------------------------------------------------
    ProviderInfo {
        id: "github",
        label: "GitHub",
        group: "Usernames",
        description: "Public profile, name, company, location, repos and join date.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "gitlab",
        label: "GitLab",
        group: "Usernames",
        description: "Public profile, name, bio and location.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "codeberg",
        label: "Codeberg",
        group: "Usernames",
        description: "Public profile, name, bio, location and followers.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "hackernews",
        label: "Hacker News",
        group: "Usernames",
        description: "Account age, karma and profile text.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "keybase",
        label: "Keybase",
        group: "Usernames",
        description: "Verified proofs, full name, bio and location.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "bluesky",
        label: "Bluesky",
        group: "Usernames",
        description: "Handle, display name, bio and follower count.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "reddit",
        label: "Reddit",
        group: "Usernames",
        description: "Account creation date, karma and public profile text.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "devto",
        label: "DEV Community",
        group: "Usernames",
        description: "Profile name, summary, location and join date.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "stackexchange",
        label: "Stack Exchange",
        group: "Usernames",
        description: "Stack Overflow reputation, badges and profile link.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "npm",
        label: "npm",
        group: "Usernames",
        description: "Registry account existence and public email.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "steam",
        label: "Steam",
        group: "Usernames",
        description: "SteamID, real name, location and avatar.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "telegram",
        label: "Telegram",
        group: "Usernames",
        description: "Public handle existence, display name and bio.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "mastodon",
        label: "Mastodon",
        group: "Usernames",
        description: "Account lookup on mastodon.social: display name, bio and counts.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "wikipedia-user",
        label: "Wikipedia user",
        group: "Usernames",
        description: "Edit count, registration date and groups for a Wikipedia account.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "dockerhub",
        label: "Docker Hub",
        group: "Usernames",
        description: "Public profile, full name, company, location and join date.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "crates",
        label: "crates.io",
        group: "Usernames",
        description: "Rust crate registry account and public profile.",
        kinds: &["username", "person"],
    },
    // Names -----------------------------------------------------------------
    ProviderInfo {
        id: "name-structure",
        label: "Name structure",
        group: "Names",
        description: "Splits titles, given/middle/family names and suffixes.",
        kinds: &["person"],
    },
    ProviderInfo {
        id: "genderize",
        label: "Genderize",
        group: "Names",
        description: "Statistical gender likelihood for a given name.",
        kinds: &["person"],
    },
    ProviderInfo {
        id: "nationalize",
        label: "Nationalize",
        group: "Names",
        description: "Likely nationalities for given and family names.",
        kinds: &["person"],
    },
    ProviderInfo {
        id: "agify",
        label: "Agify",
        group: "Names",
        description: "Statistical age estimate for a given name.",
        kinds: &["person"],
    },
    ProviderInfo {
        id: "wikipedia",
        label: "Wikipedia",
        group: "Knowledge",
        description: "Articles whose title matches the query exactly, never loose search hits.",
        kinds: &[
            "person",
            "organization",
            "place",
            "event",
            "document",
            "vehicle",
        ],
    },
    ProviderInfo {
        id: "duckduckgo",
        label: "DuckDuckGo",
        group: "Knowledge",
        description: "Instant answers and related topics for a query.",
        kinds: &[
            "person",
            "organization",
            "place",
            "event",
            "vehicle",
            "document",
        ],
    },
    // Domains ---------------------------------------------------------------
    ProviderInfo {
        id: "dns",
        label: "DNS",
        group: "Domains",
        description: "A, AAAA, MX, NS, TXT, CAA and SOA records over DNS-over-HTTPS.",
        kinds: &["domain", "organization"],
    },
    ProviderInfo {
        id: "rdap",
        label: "RDAP",
        group: "Domains",
        description: "Registration dates, registrar, status and nameservers.",
        kinds: &["domain"],
    },
    ProviderInfo {
        id: "ct",
        label: "Certificate transparency",
        group: "Domains",
        description: "Subdomains and hostnames from certificate logs and passive DNS.",
        kinds: &["domain", "organization"],
    },
    ProviderInfo {
        id: "http",
        label: "Website",
        group: "Domains",
        description: "Page title, description, server and redirect target.",
        kinds: &["domain", "organization"],
    },
    ProviderInfo {
        id: "domain-hosting",
        label: "Hosting",
        group: "Domains",
        description: "Resolved address, hosting network, ASN, location and reverse DNS.",
        kinds: &["domain"],
    },
    ProviderInfo {
        id: "urlscan",
        label: "urlscan.io",
        group: "Domains",
        description: "Recent public scans, final URLs and page titles.",
        kinds: &["domain"],
    },
    ProviderInfo {
        id: "otx",
        label: "AlienVault OTX",
        group: "Domains",
        description: "Threat-intelligence pulses, reputation and categories.",
        kinds: &["domain"],
    },
    ProviderInfo {
        id: "wayback",
        label: "Wayback Machine",
        group: "Domains",
        description: "Whether an archived snapshot exists and when.",
        kinds: &["domain"],
    },
    // Network ---------------------------------------------------------------
    ProviderInfo {
        id: "ip-rdap",
        label: "IP RDAP",
        group: "Network",
        description: "Network owner, allocation and country for an IP address.",
        kinds: &[],
    },
    ProviderInfo {
        id: "ip-reverse",
        label: "Reverse DNS",
        group: "Network",
        description: "PTR records for an IP address.",
        kinds: &[],
    },
    ProviderInfo {
        id: "ip-geo",
        label: "IP geolocation",
        group: "Network",
        description: "City, region, country, ASN and network for an IP address.",
        kinds: &[],
    },
    ProviderInfo {
        id: "asn",
        label: "ASN",
        group: "Network",
        description: "Autonomous system holder, country and announced status.",
        kinds: &[],
    },
    ProviderInfo {
        id: "hash",
        label: "CIRCL hashlookup",
        group: "Network",
        description: "Known file names, sizes and products for a hash.",
        kinds: &[],
    },
    ProviderInfo {
        id: "bitcoin",
        label: "Bitcoin",
        group: "Network",
        description: "Balance, total received and transaction count for a Bitcoin address.",
        kinds: &["crypto"],
    },
    ProviderInfo {
        id: "oui",
        label: "MAC OUI",
        group: "Network",
        description: "Hardware vendor and country for a MAC address prefix.",
        kinds: &[],
    },
    // Images ----------------------------------------------------------------
    ProviderInfo {
        id: "lens",
        label: "Google Lens",
        group: "Images",
        description: "Reverse image search, including direct upload of the stored photo.",
        kinds: &[
            "image",
            "person",
            "place",
            "organization",
            "vehicle",
            "document",
        ],
    },
    ProviderInfo {
        id: "yandex",
        label: "Yandex Images",
        group: "Images",
        description: "Reverse image search by public image URL.",
        kinds: &["image"],
    },
    ProviderInfo {
        id: "bing",
        label: "Bing Visual Search",
        group: "Images",
        description: "Reverse image search by public image URL.",
        kinds: &["image"],
    },
    ProviderInfo {
        id: "tineye",
        label: "TinEye",
        group: "Images",
        description: "Reverse image search by public image URL.",
        kinds: &["image"],
    },
    // Australian registers ---------------------------------------------------
    ProviderInfo {
        id: "abn",
        label: "ABN Lookup",
        group: "Australian",
        description:
            "Australian Business Register search by name or 11 digit ABN: entity name and status.",
        kinds: &["organization", "person", "place"],
    },
    ProviderInfo {
        id: "au-phone",
        label: "AU numbering plan",
        group: "Australian",
        description:
            "Offline Australian phone enrichment: mobile or landline, state or territory, E.164.",
        kinds: &["phone", "person"],
    },
    // Knowledge and academia ------------------------------------------------
    ProviderInfo {
        id: "wikidata",
        label: "Wikidata",
        group: "Knowledge",
        description: "Entities matching the name, with descriptions and canonical IDs.",
        kinds: &[
            "person",
            "organization",
            "place",
            "event",
            "vehicle",
            "document",
        ],
    },
    ProviderInfo {
        id: "openalex",
        label: "OpenAlex",
        group: "Research",
        description: "Researcher profiles, works, citations, institutions and ORCID.",
        kinds: &["person", "organization"],
    },
    ProviderInfo {
        id: "orcid",
        label: "ORCID",
        group: "Research",
        description: "Researcher registry: ORCID iD, names and institutions.",
        kinds: &["person", "organization"],
    },
    ProviderInfo {
        id: "crossref",
        label: "Crossref",
        group: "Research",
        description: "Published works by an author name, with DOI, journal and year.",
        kinds: &["person", "organization"],
    },
    ProviderInfo {
        id: "openlibrary",
        label: "Open Library",
        group: "Research",
        description: "Author records, birth and death dates and notable works.",
        kinds: &["person"],
    },
    ProviderInfo {
        id: "sec-edgar",
        label: "SEC EDGAR",
        group: "Registers",
        description: "US company filings and full text search by company or person name.",
        kinds: &["organization", "person"],
    },
    ProviderInfo {
        id: "gleif",
        label: "GLEIF",
        group: "Registers",
        description: "Global legal entity identifiers, registration status and registered address.",
        kinds: &["organization"],
    },
    // Places ----------------------------------------------------------------
    ProviderInfo {
        id: "nominatim",
        label: "OpenStreetMap",
        group: "Places",
        description:
            "Geocodes addresses and place names into coordinates, components and an OSM link.",
        kinds: &["place", "organization", "event", "person"],
    },
    // Vehicles and crypto ---------------------------------------------------
    ProviderInfo {
        id: "vin",
        label: "NHTSA VIN",
        group: "Vehicles",
        description: "Decodes a 17 character VIN into make, model, year, body, engine and plant.",
        kinds: &["vehicle"],
    },
    ProviderInfo {
        id: "ethplorer",
        label: "Ethplorer",
        group: "Crypto",
        description: "Ethereum balance, transaction count and tokens held.",
        kinds: &["crypto"],
    },
    // More usernames --------------------------------------------------------
    ProviderInfo {
        id: "chess",
        label: "Chess.com",
        group: "Usernames",
        description: "Chess.com profile, real name, title, followers and join date.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "lichess",
        label: "Lichess",
        group: "Usernames",
        description: "Lichess profile, real name, location, bio and FIDE rating.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "codewars",
        label: "Codewars",
        group: "Usernames",
        description: "Codewars profile, honor, clan, rank and skills.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "duolingo",
        label: "Duolingo",
        group: "Usernames",
        description: "Duolingo profile, display name, location, streak and avatar.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "minecraft",
        label: "Minecraft",
        group: "Usernames",
        description: "Mojang account name, UUID and skin avatar.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "pypi",
        label: "PyPI",
        group: "Usernames",
        description: "Python Package Index account profile page.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "lemmy",
        label: "Lemmy",
        group: "Usernames",
        description: "Lemmy profile on lemmy.world: display name, bio, posts and comments.",
        kinds: &["username", "person"],
    },
    ProviderInfo {
        id: "roblox",
        label: "Roblox",
        group: "Usernames",
        description: "Roblox account name and display name.",
        kinds: &["username", "person"],
    },
    // More network and contact ----------------------------------------------
    ProviderInfo {
        id: "pgp",
        label: "OpenPGP keys",
        group: "Contact",
        description: "Checks keys.openpgp.org for a published public key for the address.",
        kinds: &["email"],
    },
    ProviderInfo {
        id: "internetdb",
        label: "InternetDB",
        group: "Network",
        description: "Open ports, hostnames, software and known vulnerabilities for an IP.",
        kinds: &[],
    },
    ProviderInfo {
        id: "ipapi",
        label: "ipapi.co",
        group: "Network",
        description: "City, region, postcode, coordinates, ASN and timezone for an IP.",
        kinds: &[],
    },
    ProviderInfo {
        id: "hostsearch",
        label: "HackerTarget",
        group: "Domains",
        description: "Passive hostname and IP pairs for a domain.",
        kinds: &["domain"],
    },
];

/// Every core and atlas provider, built once on first use.
pub static PROVIDERS: LazyLock<Vec<ProviderInfo>> = LazyLock::new(|| {
    let mut providers = CORE_PROVIDERS.to_vec();
    providers.extend(crate::sources::provider_infos());
    providers
});

pub fn by_id(id: &str) -> Option<&'static ProviderInfo> {
    PROVIDERS.iter().find(|provider| provider.id == id)
}

/// Providers grouped for the settings page, in catalogue order.
pub fn grouped() -> Vec<(&'static str, Vec<&'static ProviderInfo>)> {
    let mut groups: Vec<(&'static str, Vec<&'static ProviderInfo>)> = Vec::new();
    for provider in PROVIDERS.iter() {
        match groups
            .iter_mut()
            .find(|(group, _)| *group == provider.group)
        {
            Some((_, items)) => items.push(provider),
            None => groups.push((provider.group, vec![provider])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn provider_ids_are_unique() {
        let mut seen = HashSet::new();
        for provider in PROVIDERS.iter() {
            assert!(
                seen.insert(provider.id),
                "duplicate provider {}",
                provider.id
            );
            assert!(!provider.label.is_empty());
            assert!(!provider.description.is_empty());
        }
    }

    #[test]
    fn every_group_has_providers() {
        assert!(grouped().iter().all(|(_, items)| !items.is_empty()));
    }
}
