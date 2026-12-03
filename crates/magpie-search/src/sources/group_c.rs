//! Sources 046 to 065: people, username, email and phone investigations.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        46,
        "s046",
        "046 Sherlock Username Enumeration",
        "Atlas C: People",
        "Sherlock-style username variants. The core username providers are the multi-site check.",
        USER_KINDS,
        local(
            LocalCheck::UsernameVariants,
            "https://github.com/sherlock-project/sherlock"
        ),
        Auth::none()
    ),
    src!(
        47,
        "s047",
        "047 Maigret Deep Username Sweep",
        "Atlas C: People",
        "Maigret reference connector. The Rust atlas runs the built-in profile sweep; Maigret adds hundreds of niche sites.",
        USER_KINDS,
        link("https://github.com/soxoj/maigret"),
        Auth::none()
    ),
    src!(
        48,
        "s048",
        "048 WhatsMyName Dataset",
        "Atlas C: People",
        "WhatsMyName username dataset and manual checker.",
        USER_KINDS,
        link("https://whatsmyname.app/?q={q}"),
        Auth::none()
    ),
    src!(
        49,
        "s049",
        "049 Social Analyzer",
        "Atlas C: People",
        "Social Analyzer project page for multi-layer profile correlation.",
        USER_KINDS,
        link("https://github.com/qeeqbox/social-analyzer"),
        Auth::none()
    ),
    src!(
        50,
        "s050",
        "050 Blackbird Username and Email",
        "Atlas C: People",
        "Blackbird project page for username and email account discovery.",
        &["username", "email", "name"],
        link("https://github.com/p1ngul1n0/blackbird"),
        Auth::none()
    ),
    src!(
        51,
        "s051",
        "051 Holehe Email Accounts",
        "Atlas C: People",
        "Holehe checks which services are registered to an email. Requires the local Holehe tool.",
        &["email", "name"],
        link("https://github.com/megadose/holehe"),
        Auth::none()
    ),
    src!(
        52,
        "s052",
        "052 h8mail Breach OSINT",
        "Atlas C: People",
        "h8mail project page for email breach lookups using lawful API keys.",
        &["email", "name"],
        link("https://github.com/khast3x/h8mail"),
        Auth::none()
    ),
    src!(
        53,
        "s053",
        "053 GHunt Google Account",
        "Atlas C: People",
        "GHunt Google account pivot. Source 351 implements the People API part with operator supplied tokens.",
        &["email", "name"],
        link("https://github.com/mxrch/GHunt"),
        Auth::none()
    ),
    src!(
        54,
        "s054",
        "054 PhoneInfoga",
        "Atlas C: People",
        "PhoneInfoga project page for carrier and footprint modules.",
        PHONE_KINDS,
        link("https://github.com/sundowndev/phoneinfoga"),
        Auth::none()
    ),
    src!(
        55,
        "s055",
        "055 libphonenumber Parser",
        "Atlas C: People",
        "Offline phone parsing, country, region and line type through the Rust phone parser.",
        PHONE_KINDS,
        local(
            LocalCheck::PhonePlan,
            "https://github.com/google/libphonenumber"
        ),
        Auth::none()
    ),
    src!(
        56,
        "s056",
        "056 OpenPGP Keyservers",
        "Atlas C: People",
        "Looks up a published OpenPGP key for an email address at keys.openpgp.org.",
        &["email"],
        get(
            "https://keys.openpgp.org/vks/v1/by-email/{q}",
            Format::Text
        ),
        Auth::none()
    ),
    src!(
        57,
        "s057",
        "057 Gravatar Email Profile",
        "Atlas C: People",
        "Gravatar hash profile lookup. The core Gravatar provider performs the hash calculation and fetch.",
        &["email"],
        link("https://gravatar.com/site/check/"),
        Auth::none()
    ),
    src!(
        58,
        "s058",
        "058 SEC EDGAR Full Text",
        "Atlas C: People",
        "SEC EDGAR full text search across filings and exhibits.",
        &["organization", "name", "keyword"],
        get(
            "https://efts.sec.gov/LATEST/search-index?q={q}&forms=8-K,10-K,10-Q,4",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        59,
        "s059",
        "059 OpenCorporates Registries",
        "Atlas C: People",
        "OpenCorporates global company registry search. The API requires a key.",
        ORG_KINDS,
        link("https://opencorporates.com/companies?q={q}"),
        Auth::none()
    ),
    src!(
        60,
        "s060",
        "060 Court and Litigation Records",
        "Atlas C: People",
        "CourtListener public docket search for people and organizations.",
        &["name", "organization", "keyword"],
        link("https://www.courtlistener.com/?q={q}"),
        Auth::none()
    ),
    src!(
        61,
        "s061",
        "061 WHOIS and RDAP Registrant",
        "Atlas C: People",
        "RDAP registration data for a domain, including registrar, status and events.",
        DOMAIN_KINDS,
        get("https://rdap.org/domain/{domain}", Format::Json),
        Auth::none()
    ),
    src!(
        62,
        "s062",
        "062 Git Author Email Harvest",
        "Atlas C: People",
        "GitHub commit search by author email, useful for linking addresses to handles.",
        &["email", "username", "name"],
        get(
            "https://github.com/search?q=author-email%3A{q}&type=commits",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        63,
        "s063",
        "063 Social Mapper Correlation",
        "Atlas C: People",
        "Social Mapper project page for cross-network face and profile correlation.",
        &["name", "username"],
        link("https://github.com/qeeqbox/social-analyzer"),
        Auth::none()
    ),
    src!(
        64,
        "s064",
        "064 Domain Email Patterns",
        "Atlas C: People",
        "Generates common corporate email patterns for a domain or organization.",
        &["organization", "domain", "keyword"],
        local(
            LocalCheck::EmailPatterns,
            "https://github.com/laravii/theHarvester"
        ),
        Auth::none()
    ),
    src!(
        65,
        "s065",
        "065 BBOT Identity Enumeration",
        "Atlas C: People",
        "BBOT project page for recursive email and identity enumeration.",
        &["email", "name", "organization"],
        link("https://github.com/blacklanternsecurity/bbot"),
        Auth::none()
    ),
];
