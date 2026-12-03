//! Sources 066 to 085: breach, paste, dark web and threat intelligence.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        66,
        "s066",
        "066 Have I Been Pwned",
        "Atlas D: Breach",
        "HIBP breach lookup for an email address. Set MAGPIE_HIBP_KEY.",
        &["email"],
        get(
            "https://haveibeenpwned.com/api/v3/breachedaccount/{q}?truncateResponse=false",
            Format::Json
        ),
        Auth::header("MAGPIE_HIBP_KEY", "hibp-api-key")
    ),
    src!(
        67,
        "s067",
        "067 Pastebin Search",
        "Atlas D: Breach",
        "Pastebin public paste search. The site may require a session for full results.",
        &["keyword", "email", "username", "name"],
        get("https://pastebin.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        68,
        "s068",
        "068 Ahmia Tor Index",
        "Atlas D: Breach",
        "Ahmia clear-net search of indexed onion services.",
        &["keyword", "name", "organization", "email"],
        get("https://ahmia.fi/search/?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        69,
        "s069",
        "069 OnionScan",
        "Atlas D: Breach",
        "OnionScan project page for hidden service inspection.",
        &["domain", "keyword"],
        link("https://github.com/s-rah/onionscan"),
        Auth::none()
    ),
    src!(
        70,
        "s070",
        "070 Tor2web Metadata",
        "Atlas D: Breach",
        "Tor2web gateway reference for onion metadata. Direct fetching requires a Tor proxy.",
        &["domain", "url"],
        tor("http://{q}", Format::Html),
        Auth::none()
    ),
    src!(
        71,
        "s071",
        "071 TruffleHog Secrets",
        "Atlas D: Breach",
        "TruffleHog project page for verified secret scanning in public repositories.",
        &["domain", "organization", "keyword"],
        link("https://github.com/trufflesecurity/trufflehog"),
        Auth::none()
    ),
    src!(
        72,
        "s072",
        "072 Gitleaks Repository Scan",
        "Atlas D: Breach",
        "Gitleaks project page for repository secret history scanning.",
        &["domain", "organization", "keyword"],
        link("https://github.com/gitleaks/gitleaks"),
        Auth::none()
    ),
    src!(
        73,
        "s073",
        "073 DumpsterDiver",
        "Atlas D: Breach",
        "DumpsterDiver project page for searching public files and secrets.",
        &["domain", "organization", "keyword"],
        link("https://github.com/securing/DumpsterDiver"),
        Auth::none()
    ),
    src!(
        74,
        "s074",
        "074 Cloud Bucket Finder",
        "Atlas D: Breach",
        "Cloud enumeration patterns from bbot and SpiderFoot. Azure public listing is checked by source 358.",
        &["organization", "domain", "keyword"],
        link("https://github.com/blacklanternsecurity/bbot"),
        Auth::none()
    ),
    src!(
        75,
        "s075",
        "075 Ransomware Leak Feeds",
        "Atlas D: Breach",
        "Threat actor and ransomware leak tracker indexes.",
        &["organization", "name", "keyword"],
        link("https://ransomwatch.telemetry.ltd/"),
        Auth::none()
    ),
    src!(
        76,
        "s076",
        "076 MISP Threat Intelligence",
        "Atlas D: Breach",
        "MISP threat-intelligence feeds. Connect a MISP instance with its own API credentials.",
        &["organization", "domain", "ip", "keyword"],
        link("https://www.misp-project.org/"),
        Auth::none()
    ),
    src!(
        77,
        "s077",
        "077 AlienVault OTX Pulses",
        "Atlas D: Breach",
        "OTX pulse search by indicator, actor or keyword.",
        &["domain", "ip", "organization", "keyword"],
        get(
            "https://otx.alienvault.com/browse/global/pulses?q={q}",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        78,
        "s078",
        "078 AbuseIPDB",
        "Atlas D: Breach",
        "AbuseIPDB IP reputation lookup. Set MAGPIE_ABUSEIPDB_KEY.",
        &["ip"],
        get(
            "https://api.abuseipdb.com/api/v2/check?ipAddress={q}&maxAgeInDays=365",
            Format::Json
        ),
        Auth::header("MAGPIE_ABUSEIPDB_KEY", "Key")
    ),
    src!(
        79,
        "s079",
        "079 VirusTotal",
        "Atlas D: Breach",
        "VirusTotal search for domains, IPs, URLs and files. Set MAGPIE_VIRUSTOTAL_KEY.",
        &["domain", "ip", "url", "hash", "keyword"],
        get(
            "https://www.virustotal.com/api/v3/search?query={q}&limit=10",
            Format::Json
        ),
        Auth::header("MAGPIE_VIRUSTOTAL_KEY", "x-apikey")
    ),
    src!(
        80,
        "s080",
        "080 URLScan.io",
        "Atlas D: Breach",
        "URLScan public scan search by domain, IP, URL or hash.",
        &["domain", "ip", "url", "hash"],
        get("https://urlscan.io/api/v1/search/?q={q}&size=20", Format::Json),
        Auth::none()
    ),
    src!(
        81,
        "s081",
        "081 GreyNoise",
        "Atlas D: Breach",
        "GreyNoise community IP context. Set MAGPIE_GREYNOISE_KEY.",
        &["ip"],
        get("https://api.greynoise.io/v3/community/{q}", Format::Json),
        Auth::header("MAGPIE_GREYNOISE_KEY", "key")
    ),
    src!(
        82,
        "s082",
        "082 NVD and CVE Advisories",
        "Atlas D: Breach",
        "NIST NVD keyword search across CVE records and advisories.",
        &["keyword"],
        get(
            "https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch={q}&resultsPerPage=20",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        83,
        "s083",
        "083 Exploit-DB Search",
        "Atlas D: Breach",
        "Exploit-DB public exploit and proof-of-concept search.",
        &["keyword"],
        link("https://www.exploit-db.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        84,
        "s084",
        "084 security.txt",
        "Atlas D: Breach",
        "Fetches the public security.txt policy for a domain.",
        &["domain", "url"],
        get("https://{domain}/.well-known/security.txt", Format::Text),
        Auth::none()
    ),
    src!(
        85,
        "s085",
        "085 Exposed Git and Config Paths",
        "Atlas D: Breach",
        "Manual review page for common exposed paths. Magpie does not download .env or credential files.",
        &["domain", "url"],
        link("https://{domain}/.env"),
        Auth::none()
    ),
];
