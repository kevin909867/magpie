//! Sources 086 to 115: domains, subdomains, DNS, certificates and archives.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        86,
        "s086",
        "086 Subfinder Passive Enumeration",
        "Atlas E: Infrastructure",
        "Subfinder project page for passive subdomain enumeration. Magpie's certificate and host sources run automatically.",
        DOMAIN_KINDS,
        link("https://github.com/projectdiscovery/subfinder"),
        Auth::none()
    ),
    src!(
        87,
        "s087",
        "087 OWASP Amass",
        "Atlas E: Infrastructure",
        "OWASP Amass attack-surface and DNS enumeration reference.",
        DOMAIN_KINDS,
        link("https://github.com/owasp-amass/amass"),
        Auth::none()
    ),
    src!(
        88,
        "s088",
        "088 Assetfinder",
        "Atlas E: Infrastructure",
        "Assetfinder project page for domain and subdomain discovery.",
        DOMAIN_KINDS,
        link("https://github.com/tomnomnom/assetfinder"),
        Auth::none()
    ),
    src!(
        89,
        "s089",
        "089 crt.sh Certificate Transparency",
        "Atlas E: Infrastructure",
        "Certificate transparency names from crt.sh.",
        DOMAIN_KINDS,
        get("https://crt.sh/?q=%25.{domain}&output=json", Format::Json),
        Auth::none()
    ),
    src!(
        90,
        "s090",
        "090 CertSpotter CT Log",
        "Atlas E: Infrastructure",
        "CertSpotter certificate issuance history for a domain.",
        DOMAIN_KINDS,
        get(
            "https://api.certspotter.com/v1/issuances?domain={domain}&include_subdomains=true&expand=dns_names",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        91,
        "s091",
        "091 HackerTarget Host Search",
        "Atlas E: Infrastructure",
        "Passive hostname and IP pairs from HackerTarget.",
        DOMAIN_KINDS,
        get(
            "https://api.hackertarget.com/hostsearch/?q={domain}",
            Format::Text
        ),
        Auth::none()
    ),
    src!(
        92,
        "s092",
        "092 ThreatCrowd Domain Report",
        "Atlas E: Infrastructure",
        "ThreatCrowd passive DNS and domain intelligence.",
        DOMAIN_KINDS,
        get(
            "https://www.threatcrowd.org/searchApi/v2/domain/report/?domain={domain}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        93,
        "s093",
        "093 DNSRecon",
        "Atlas E: Infrastructure",
        "DNSRecon project page for zone and record enumeration.",
        DOMAIN_KINDS,
        link("https://github.com/darkoperator/dnsrecon"),
        Auth::none()
    ),
    src!(
        94,
        "s094",
        "094 MassDNS",
        "Atlas E: Infrastructure",
        "MassDNS project page for high-volume resolver checks.",
        DOMAIN_KINDS,
        link("https://github.com/blechschmidt/massdns"),
        Auth::none()
    ),
    src!(
        95,
        "s095",
        "095 httpx HTTP Probe",
        "Atlas E: Infrastructure",
        "ProjectDiscovery httpx reference for HTTP probing and technology fingerprinting.",
        DOMAIN_KINDS,
        link("https://github.com/projectdiscovery/httpx"),
        Auth::none()
    ),
    src!(
        96,
        "s096",
        "096 naabu Port Scan",
        "Atlas E: Infrastructure",
        "naabu project page. Active port scanning is deliberately not launched by a search.",
        DOMAIN_KINDS,
        link("https://github.com/projectdiscovery/naabu"),
        Auth::none()
    ),
    src!(
        97,
        "s097",
        "097 katana Crawler",
        "Atlas E: Infrastructure",
        "katana project page for endpoint crawling.",
        DOMAIN_KINDS,
        link("https://github.com/projectdiscovery/katana"),
        Auth::none()
    ),
    src!(
        98,
        "s098",
        "098 gau Historical URLs",
        "Atlas E: Infrastructure",
        "gau project page for URL discovery from public archives.",
        DOMAIN_KINDS,
        link("https://github.com/lc/gau"),
        Auth::none()
    ),
    src!(
        99,
        "s099",
        "099 waybackurls",
        "Atlas E: Infrastructure",
        "waybackurls project page. The core Wayback CDX connector runs automatically.",
        DOMAIN_KINDS,
        link("https://github.com/tomnomnom/waybackurls"),
        Auth::none()
    ),
    src!(
        100,
        "s100",
        "100 subjs JavaScript Files",
        "Atlas E: Infrastructure",
        "subjs project page for extracting JavaScript file URLs.",
        DOMAIN_KINDS,
        link("https://github.com/lc/subjs"),
        Auth::none()
    ),
    src!(
        101,
        "s101",
        "101 unfurl URL Parser",
        "Atlas E: Infrastructure",
        "Parses a URL into scheme, host, port, path and query parameters.",
        &["url"],
        local(LocalCheck::UrlParts, "https://github.com/tomnomnom/unfurl"),
        Auth::none()
    ),
    src!(
        102,
        "s102",
        "102 anew Deduplicating Filter",
        "Atlas E: Infrastructure",
        "anew project page for de-duplicating reconnaissance streams.",
        &["keyword", "domain"],
        link("https://github.com/tomnomnom/anew"),
        Auth::none()
    ),
    src!(
        103,
        "s103",
        "103 Web-Check Website Analyzer",
        "Atlas E: Infrastructure",
        "Web-Check project page for combined DNS, headers, TLS and technology checks.",
        DOMAIN_KINDS,
        link("https://web-check.xyz/"),
        Auth::none()
    ),
    src!(
        104,
        "s104",
        "104 Recon-ng",
        "Atlas E: Infrastructure",
        "Recon-ng modular reconnaissance framework.",
        DOMAIN_KINDS,
        link("https://github.com/lanmaster53/recon-ng"),
        Auth::none()
    ),
    src!(
        105,
        "s105",
        "105 SpiderFoot",
        "Atlas E: Infrastructure",
        "SpiderFoot multi-source OSINT engine.",
        &["domain", "ip", "email", "name", "organization"],
        link("https://github.com/smicallef/spiderfoot"),
        Auth::none()
    ),
    src!(
        106,
        "s106",
        "106 BBOT Recursive Scanner",
        "Atlas E: Infrastructure",
        "BBOT recursive OSINT scanner.",
        DOMAIN_KINDS,
        link("https://github.com/blacklanternsecurity/bbot"),
        Auth::none()
    ),
    src!(
        107,
        "s107",
        "107 theHarvester",
        "Atlas E: Infrastructure",
        "theHarvester organization and infrastructure source.",
        ORG_KINDS,
        link("https://github.com/laravii/theHarvester"),
        Auth::none()
    ),
    src!(
        108,
        "s108",
        "108 RIPEstat ASN and Prefix",
        "Atlas E: Infrastructure",
        "RIPEstat search for ASN, prefix and routing data.",
        &["ip", "asn", "domain", "organization"],
        get(
            "https://stat.ripe.net/data/searchcomplete/data.json?resource={q}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        109,
        "s109",
        "109 DNSViz DNSSEC",
        "Atlas E: Infrastructure",
        "DNSViz DNSSEC and delegation chain visualisation.",
        DOMAIN_KINDS,
        link("https://dnsviz.net/d/{domain}/dnssec/"),
        Auth::none()
    ),
    src!(
        110,
        "s110",
        "110 Tranco Domain Ranking",
        "Atlas E: Infrastructure",
        "Tranco popularity rank and list metadata for a domain.",
        DOMAIN_KINDS,
        get(
            "https://tranco-list.eu/api/ranks/domain/{domain}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        111,
        "s111",
        "111 Common Crawl Index",
        "Atlas E: Infrastructure",
        "Common Crawl URL index records for a domain.",
        DOMAIN_KINDS,
        get(
            "https://index.commoncrawl.org/CC-MAIN-2024-38-index?url={domain}%2F*&output=json&limit=20",
            Format::Text
        ),
        Auth::none()
    ),
    src!(
        112,
        "s112",
        "112 Wayback CDX API",
        "Atlas E: Infrastructure",
        "Internet Archive CDX records with timestamps and status codes.",
        DOMAIN_KINDS,
        get(
            "https://web.archive.org/cdx/search/cdx?url={domain}&output=json&limit=30&collapse=urlkey",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        113,
        "s113",
        "113 ArchiveBox",
        "Atlas E: Infrastructure",
        "ArchiveBox self-hosted web archiver.",
        &["url", "domain"],
        link("https://github.com/ArchiveBox/ArchiveBox"),
        Auth::none()
    ),
    src!(
        114,
        "s114",
        "114 ArchiveWeb.page",
        "Atlas E: Infrastructure",
        "ArchiveWeb.page browser capture tool.",
        &["url", "domain"],
        link("https://webrecorder.net/archiveweb.page/"),
        Auth::none()
    ),
    src!(
        115,
        "s115",
        "115 Subdomain Takeover Probes",
        "Atlas E: Infrastructure",
        "Subdomain takeover signature and CNAME analysis reference.",
        DOMAIN_KINDS,
        link("https://github.com/blacklanternsecurity/bbot"),
        Auth::none()
    ),
];
