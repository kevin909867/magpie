//! Sources 231 to 285: attack surface, threat intelligence and web history.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        231,
        "s231",
        "231 Criminal IP",
        "Atlas I: Threat",
        "Criminal IP attack-surface and threat search. Set MAGPIE_CRIMINALIP_KEY.",
        &["ip", "domain"],
        get(
            "https://api.criminalip.io/v1/asset/ip/report?ip={q}",
            Format::Json
        ),
        Auth::header("MAGPIE_CRIMINALIP_KEY", "x-api-key")
    ),
    src!(
        232,
        "s232",
        "232 BinaryEdge",
        "Atlas I: Threat",
        "BinaryEdge internet-wide scan data. Set MAGPIE_BINARYEDGE_KEY.",
        &["ip", "domain"],
        get("https://api.binaryedge.io/v2/query/ip/{q}", Format::Json),
        Auth::header("MAGPIE_BINARYEDGE_KEY", "X-Key")
    ),
    src!(
        233,
        "s233",
        "233 Censys Certificate Index",
        "Atlas I: Threat",
        "Censys certificate search. Set MAGPIE_CENSYS_ID and MAGPIE_CENSYS_SECRET.",
        &["domain", "organization", "keyword"],
        get(
            "https://search.censys.io/api/v2/certificates/search?q={q}",
            Format::Json
        ),
        Auth::basic("MAGPIE_CENSYS_ID", "MAGPIE_CENSYS_SECRET")
    ),
    src!(
        234,
        "s234",
        "234 SecurityTrails",
        "Atlas I: Threat",
        "Historical DNS, WHOIS and technology data. Set MAGPIE_SECURITYTRAILS_KEY.",
        DOMAIN_KINDS,
        get(
            "https://api.securitytrails.com/v1/domain/{domain}",
            Format::Json
        ),
        Auth::header("MAGPIE_SECURITYTRAILS_KEY", "APIKEY")
    ),
    src!(
        235,
        "s235",
        "235 DNSDumpster",
        "Atlas I: Threat",
        "DNSDumpster host and subdomain graph.",
        DOMAIN_KINDS,
        link("https://dnsdumpster.com/static/map/{domain}.png"),
        Auth::none()
    ),
    src!(
        236,
        "s236",
        "236 RapidDNS Passive Subdomains",
        "Atlas I: Threat",
        "RapidDNS passive subdomain aggregator.",
        DOMAIN_KINDS,
        get(
            "https://rapiddns.io/subdomain/{domain}?full=1",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        237,
        "s237",
        "237 Subdomain Bruteforce",
        "Atlas I: Threat",
        "Wordlist and brute-force subdomain enumeration reference. Not launched automatically.",
        DOMAIN_KINDS,
        link("https://github.com/OWASP/Amass"),
        Auth::none()
    ),
    src!(
        238,
        "s238",
        "238 Zone Transfer and NS Test",
        "Atlas I: Threat",
        "Zone transfer and nameserver testing reference. AXFR is not launched automatically.",
        DOMAIN_KINDS,
        link("https://github.com/darkoperator/dnsrecon"),
        Auth::none()
    ),
    src!(
        239,
        "s239",
        "239 TXT, CAA and SRV Records",
        "Atlas I: Threat",
        "Public TXT records for a domain, including verification and policy records.",
        DOMAIN_KINDS,
        get(
            "https://dns.google/resolve?name={domain}&type=TXT",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        240,
        "s240",
        "240 JARM TLS Fingerprint",
        "Atlas I: Threat",
        "JARM TLS server fingerprinting reference.",
        DOMAIN_KINDS,
        link("https://github.com/salesforce/jarm"),
        Auth::none()
    ),
    src!(
        241,
        "s241",
        "241 JA3 and JA4 Fingerprints",
        "Atlas I: Threat",
        "TLS client fingerprint correlation reference.",
        &["domain", "ip"],
        link("https://ja3er.com/"),
        Auth::none()
    ),
    src!(
        242,
        "s242",
        "242 Wappalyzer and BuiltWith",
        "Atlas I: Threat",
        "Website technology and framework fingerprints.",
        DOMAIN_KINDS,
        link("https://builtwith.com/{domain}"),
        Auth::none()
    ),
    src!(
        243,
        "s243",
        "243 Analytics and Ad Tag Pivot",
        "Atlas I: Threat",
        "Pivots on Google Analytics, AdSense and tag identifiers found in public pages.",
        DOMAIN_KINDS,
        get("https://publicwww.com/websites/{q}/", Format::Html),
        Auth::none()
    ),
    src!(
        244,
        "s244",
        "244 Cloudflare and Origin Exposure",
        "Atlas I: Threat",
        "CDN and origin exposure checks.",
        DOMAIN_KINDS,
        link("https://www.crimeflare.org/"),
        Auth::none()
    ),
    src!(
        245,
        "s245",
        "245 Open Port Banner Grab",
        "Atlas I: Threat",
        "Port banner and service probing reference. Active scanning is not launched automatically.",
        &["ip", "domain"],
        link("https://github.com/projectdiscovery/naabu"),
        Auth::none()
    ),
    src!(
        246,
        "s246",
        "246 ICS, SCADA and IoT Search",
        "Atlas I: Threat",
        "Internet-wide ICS, SCADA and IoT device search.",
        &["ip", "domain", "organization", "keyword"],
        link("https://www.shodan.io/search?query={q}"),
        Auth::none()
    ),
    src!(
        247,
        "s247",
        "247 Exposed Cameras and Webcams",
        "Atlas I: Threat",
        "Camera and webcam exposure indexes.",
        &["ip", "domain", "keyword"],
        link("https://www.shodan.io/search?query=webcam"),
        Auth::none()
    ),
    src!(
        248,
        "s248",
        "248 Exposed Databases",
        "Atlas I: Threat",
        "Exposed Elasticsearch, MongoDB and Redis index reference.",
        &["ip", "domain", "organization"],
        link("https://www.shodan.io/search?query=product%3Aelastic"),
        Auth::none()
    ),
    src!(
        249,
        "s249",
        "249 Exposed Admin Panels",
        "Atlas I: Threat",
        "Exposed Jenkins, Kibana, Grafana and admin panel reference.",
        &["ip", "domain", "organization"],
        link("https://www.shodan.io/search?query=http.title%3A%22dashboard%22"),
        Auth::none()
    ),
    src!(
        250,
        "s250",
        "250 Swagger, OpenAPI and GraphQL",
        "Atlas I: Threat",
        "Public API schema discovery reference. Magpie does not probe for hidden schemas.",
        DOMAIN_KINDS,
        link("https://{domain}/swagger.json"),
        Auth::none()
    ),
    src!(
        251,
        "s251",
        "251 JavaScript Source Maps",
        "Atlas I: Threat",
        "Source map leak inspection reference.",
        DOMAIN_KINDS,
        link("https://github.com/rarecoil/unwebpack-sourcemap"),
        Auth::none()
    ),
    src!(
        252,
        "s252",
        "252 S3 Bucket Permissions",
        "Atlas I: Threat",
        "S3 bucket permission and listing checker reference. Not launched automatically.",
        &["organization", "domain", "keyword"],
        link("https://github.com/sa7mon/S3Scanner"),
        Auth::none()
    ),
    src!(
        253,
        "s253",
        "253 Azure Blob and GCP Storage",
        "Atlas I: Threat",
        "Azure and GCP public storage checks. Source 358 runs the Azure listing check.",
        &["organization", "domain", "keyword"],
        link("https://github.com/initstring/cloud_enum"),
        Auth::none()
    ),
    src!(
        254,
        "s254",
        "254 HudsonRock Infostealer Lookup",
        "Atlas I: Threat",
        "HudsonRock infostealer compromise lookup by email, username or domain.",
        &["email", "username", "domain"],
        get(
            "https://cavalier.hudsonrock.com/api/json/v2/osint-tools/search-by-email?email={q}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        255,
        "s255",
        "255 LeakCheck Breach Index",
        "Atlas I: Threat",
        "LeakCheck breach query. Set MAGPIE_LEAKCHECK_KEY.",
        &["email", "username", "domain"],
        get(
            "https://leakcheck.io/api/v2/query/{q}?key={key}",
            Format::Json
        ),
        Auth::query("MAGPIE_LEAKCHECK_KEY")
    ),
    src!(
        256,
        "s256",
        "256 DeHashed Credential Search",
        "Atlas I: Threat",
        "DeHashed breach search. Set MAGPIE_DEHASHED_EMAIL and MAGPIE_DEHASHED_KEY.",
        &["email", "username", "domain"],
        get("https://api.dehashed.com/search?query={q}", Format::Json),
        Auth::basic("MAGPIE_DEHASHED_EMAIL", "MAGPIE_DEHASHED_KEY")
    ),
    src!(
        257,
        "s257",
        "257 Intelligence X Search",
        "Atlas I: Threat",
        "Intelligence X search across leaks, pastes and public sources. Set MAGPIE_INTELX_KEY.",
        &["email", "domain", "username", "keyword"],
        get(
            "https://2.intelx.io/phonebook/search?k={key}&term={q}",
            Format::Json
        ),
        Auth::query("MAGPIE_INTELX_KEY")
    ),
    src!(
        258,
        "s258",
        "258 OnionSearch",
        "Atlas I: Threat",
        "OnionSearch multi-engine dark web scraper reference.",
        &["keyword", "name", "organization"],
        link("https://github.com/megadose/OnionSearch"),
        Auth::none()
    ),
    src!(
        259,
        "s259",
        "259 Ahmia Indexer",
        "Atlas I: Threat",
        "Ahmia dark web index search.",
        &["keyword", "name", "organization"],
        get("https://ahmia.fi/search/?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        260,
        "s260",
        "260 Ransomware Victim Tracker",
        "Atlas I: Threat",
        "Ransomware victim and leak site tracker.",
        ORG_KINDS,
        link("https://ransomwatch.telemetry.ltd/"),
        Auth::none()
    ),
    src!(
        261,
        "s261",
        "261 MITRE ATT&CK Groups",
        "Atlas I: Threat",
        "APT group, technique and software mapping.",
        &["name", "organization", "keyword"],
        link("https://attack.mitre.org/groups/"),
        Auth::none()
    ),
    src!(
        262,
        "s262",
        "262 YARA and Sigma Rules",
        "Atlas I: Threat",
        "Detection rule search across public YARA and Sigma repositories.",
        &["keyword", "hash"],
        link("https://github.com/SigmaHQ/sigma"),
        Auth::none()
    ),
    src!(
        263,
        "s263",
        "263 MalwareBazaar",
        "Atlas I: Threat",
        "Malware sample and hash lookup.",
        &["hash", "keyword"],
        link("https://bazaar.abuse.ch/browse.php?search={q}"),
        Auth::none()
    ),
    src!(
        264,
        "s264",
        "264 ThreatFox and Feodo Tracker",
        "Atlas I: Threat",
        "ThreatFox and Feodo IOC feeds.",
        &["domain", "ip", "hash"],
        link("https://threatfox.abuse.ch/browse.php?search=ioc%3A{q}"),
        Auth::none()
    ),
    src!(
        265,
        "s265",
        "265 URLHaus Malicious URLs",
        "Atlas I: Threat",
        "URLHaus malicious URL and payload feed.",
        &["domain", "url", "hash"],
        link("https://urlhaus.abuse.ch/browse.php?search={q}"),
        Auth::none()
    ),
    src!(
        266,
        "s266",
        "266 PhishTank and OpenPhish",
        "Atlas I: Threat",
        "Phishing URL feeds and verification.",
        &["domain", "url", "keyword"],
        link("https://phishtank.org/search.php?search={q}"),
        Auth::none()
    ),
    src!(
        267,
        "s267",
        "267 Spamhaus DNSBL",
        "Atlas I: Threat",
        "Spamhaus Zen blocklist check over DNS.",
        &["ip"],
        get(
            "https://dns.google/resolve?name={q}.zen.spamhaus.org&type=A",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        268,
        "s268",
        "268 CISA Known Exploited Vulnerabilities",
        "Atlas I: Threat",
        "CISA KEV catalogue of exploited vulnerabilities.",
        &["keyword", "organization"],
        link("https://www.cisa.gov/known-exploited-vulnerabilities-catalog"),
        Auth::none()
    ),
    src!(
        269,
        "s269",
        "269 GitHub Security Advisories",
        "Atlas I: Threat",
        "GitHub Advisory Database search.",
        &["keyword", "organization"],
        get(
            "https://api.github.com/advisories?per_page=20&affects={q}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        270,
        "s270",
        "270 OSV Open Source Vulnerabilities",
        "Atlas I: Threat",
        "OSV npm package vulnerability query.",
        &["keyword"],
        post(
            "https://api.osv.dev/v1/query",
            "{\"package\":{\"name\":\"{raw}\",\"ecosystem\":\"npm\"}}"
        ),
        Auth::none()
    ),
    src!(
        271,
        "s271",
        "271 Shodan InternetDB",
        "Atlas I: Threat",
        "Fast open port, hostname and vulnerability context for an IP.",
        &["ip"],
        get("https://internetdb.shodan.io/{q}", Format::Json),
        Auth::none()
    ),
    src!(
        272,
        "s272",
        "272 IPinfo ASN and Geo",
        "Atlas I: Threat",
        "IP geolocation, ASN, organization and privacy classification.",
        &["ip"],
        get("https://ipinfo.io/{q}/json", Format::Json),
        Auth::none()
    ),
    src!(
        273,
        "s273",
        "273 Reverse DNS and PTR",
        "Atlas I: Threat",
        "Reverse DNS and PTR record lookup.",
        &["ip"],
        link("https://www.dnsqueries.com/en/reverse_dns_lookup.php?query={q}"),
        Auth::none()
    ),
    src!(
        274,
        "s274",
        "274 HTTP Redirect Chain",
        "Atlas I: Threat",
        "Redirect chain and response header trace.",
        &["url", "domain"],
        link("https://wheregoes.com/trace/{q}/"),
        Auth::none()
    ),
    src!(
        275,
        "s275",
        "275 Full Page Screenshot",
        "Atlas I: Threat",
        "Full page screenshot and DOM capture reference.",
        &["url", "domain"],
        link("https://urlscan.io/liveshot/?url={q}"),
        Auth::none()
    ),
    src!(
        276,
        "s276",
        "276 Wayback Timestamp Diff",
        "Atlas I: Threat",
        "Compare archived snapshots over time.",
        DOMAIN_KINDS,
        link("https://web.archive.org/web/20240101000000*/{domain}"),
        Auth::none()
    ),
    src!(
        277,
        "s277",
        "277 Memento TimeMap",
        "Atlas I: Threat",
        "Memento TimeMap aggregator for a URL.",
        &["url", "domain"],
        get(
            "https://timetravel.mementoweb.org/timemap/link/{q}",
            Format::Text
        ),
        Auth::none()
    ),
    src!(
        278,
        "s278",
        "278 Domain Expiration and Registrar",
        "Atlas I: Threat",
        "Registration, expiration and registrar events.",
        DOMAIN_KINDS,
        get("https://rdap.org/domain/{domain}", Format::Json),
        Auth::none()
    ),
    src!(
        279,
        "s279",
        "279 Certificate Issuance Stream",
        "Atlas I: Threat",
        "CertStream new certificate issuance feed reference.",
        DOMAIN_KINDS,
        link("https://certstream.calidog.io/"),
        Auth::none()
    ),
    src!(
        280,
        "s280",
        "280 Subdomain Takeover Signatures",
        "Atlas I: Threat",
        "Subdomain takeover signature matcher.",
        DOMAIN_KINDS,
        link("https://github.com/EdOverflow/can-i-take-over-xyz"),
        Auth::none()
    ),
    src!(
        281,
        "s281",
        "281 CORS, CSP and Cookie Security",
        "Atlas I: Threat",
        "Browser security policy and cookie analysis reference.",
        DOMAIN_KINDS,
        link("https://web-check.xyz/"),
        Auth::none()
    ),
    src!(
        282,
        "s282",
        "282 BIMI, MTA-STS and TLS-RPT",
        "Atlas I: Threat",
        "Mail security policy records for a domain.",
        DOMAIN_KINDS,
        get(
            "https://dns.google/resolve?name=_mta-sts.{domain}&type=TXT",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        283,
        "s283",
        "283 Dark Web Leak Monitor",
        "Atlas I: Threat",
        "Dark web paste and leak monitoring reference.",
        &["email", "domain", "organization"],
        link("https://github.com/khast3x/h8mail"),
        Auth::none()
    ),
    src!(
        284,
        "s284",
        "284 Telegram Forwarding Graph",
        "Atlas I: Threat",
        "Telegram channel forwarding and graph analysis reference.",
        &["username", "organization", "keyword"],
        link("https://tgstat.com/"),
        Auth::none()
    ),
    src!(
        285,
        "s285",
        "285 Breach Compilation Index",
        "Atlas I: Threat",
        "Public breach compilation index search. Use only lawful, licensed sources.",
        &["email", "username", "domain"],
        link("https://haveibeenpwned.com/"),
        Auth::none()
    ),
];
