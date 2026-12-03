//! Sources 116 to 150: geospatial, vehicle, files, academic, news and data.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        116,
        "s116",
        "116 OpenStreetMap Nominatim",
        "Atlas F: Geo and Data",
        "Geocodes a place name or address with OpenStreetMap Nominatim.",
        &["keyword", "name", "organization", "place"],
        get(
            "https://nominatim.openstreetmap.org/search?q={q}&format=jsonv2&addressdetails=1&limit=5",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        117,
        "s117",
        "117 Overpass Turbo",
        "Atlas F: Geo and Data",
        "Overpass Turbo query page for OpenStreetMap tags, amenities and geometry.",
        &["keyword", "place", "name"],
        link("https://overpass-turbo.eu/?Q={q}"),
        Auth::none()
    ),
    src!(
        118,
        "s118",
        "118 EXIF and Image Metadata",
        "Atlas F: Geo and Data",
        "EXIF, XMP and GPS metadata extraction reference. Uploaded photos are stored by the core image pipeline.",
        &["image", "url"],
        link("https://exiftool.org/"),
        Auth::none()
    ),
    src!(
        119,
        "s119",
        "119 Reverse Image Search",
        "Atlas F: Geo and Data",
        "Visual similarity and reverse image search connectors.",
        &["image", "url"],
        link("https://lens.google.com/"),
        Auth::none()
    ),
    src!(
        120,
        "s120",
        "120 OCR Text Extraction",
        "Atlas F: Geo and Data",
        "Tesseract OCR reference for extracting text from images.",
        &["image", "url"],
        link("https://github.com/tesseract-ocr/tesseract"),
        Auth::none()
    ),
    src!(
        121,
        "s121",
        "121 VIN Decoder and Recalls",
        "Atlas F: Geo and Data",
        "NHTSA VIN decode through the public vPIC API.",
        &["keyword"],
        get(
            "https://vpic.nhtsa.dot.gov/api/vehicles/DecodeVinValues/{q}?format=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        122,
        "s122",
        "122 Open Directory Dorks",
        "Atlas F: Geo and Data",
        "Generates intitle:index.of and file-type dorks for open directories.",
        &["keyword", "organization", "name"],
        local(
            LocalCheck::DorkGenerator,
            "https://www.exploit-db.com/google-hacking-database"
        ),
        Auth::none()
    ),
    src!(
        123,
        "s123",
        "123 Document Metadata",
        "Atlas F: Geo and Data",
        "PDF, DOCX and XLSX metadata extraction reference.",
        &["document", "keyword"],
        link("https://github.com/opsdisk/metagoofil"),
        Auth::none()
    ),
    src!(
        124,
        "s124",
        "124 arXiv Preprints",
        "Atlas F: Geo and Data",
        "arXiv API search for papers, authors and abstracts.",
        &["name", "keyword", "organization"],
        get(
            "https://export.arxiv.org/api/query?search_query=all:{q}&start=0&max_results=10",
            Format::Feed
        ),
        Auth::none()
    ),
    src!(
        125,
        "s125",
        "125 RSS and Atom Feeds",
        "Atlas F: Geo and Data",
        "Fetches and parses a supplied RSS or Atom feed URL.",
        &["url"],
        get("{url}", Format::Feed),
        Auth::none()
    ),
    src!(
        126,
        "s126",
        "126 Fact Check Claims",
        "Atlas F: Geo and Data",
        "Google Fact Check Tools claim search. Set MAGPIE_FACTCHECK_KEY.",
        &["keyword", "name", "organization"],
        get(
            "https://factchecktools.googleapis.com/v1alpha1/claims:search?query={q}&key={key}",
            Format::Json
        ),
        Auth::query("MAGPIE_FACTCHECK_KEY")
    ),
    src!(
        127,
        "s127",
        "127 World Bank Indicators",
        "Atlas F: Geo and Data",
        "World Bank country and indicator API.",
        &["keyword", "organization"],
        get(
            "https://api.worldbank.org/v2/country/{q}?format=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        128,
        "s128",
        "128 Web Change Monitoring",
        "Atlas F: Geo and Data",
        "changedetection.io self-hosted page monitoring.",
        &["url", "domain"],
        link("https://github.com/dgtlmoon/changedetection.io"),
        Auth::none()
    ),
    src!(
        129,
        "s129",
        "129 Language Detection",
        "Atlas F: Geo and Data",
        "Language detection and translation helper reference.",
        &["keyword", "name", "document"],
        link("https://libretranslate.com/"),
        Auth::none()
    ),
    src!(
        130,
        "s130",
        "130 CyberChef Decoders",
        "Atlas F: Geo and Data",
        "Rust decoding pipeline for Base64, hex, URL encoding and JWT segments.",
        &["keyword", "hash", "crypto_address"],
        local(
            LocalCheck::Decode,
            "https://gchq.github.io/CyberChef/"
        ),
        Auth::none()
    ),
    src!(
        131,
        "s131",
        "131 Awesome OSINT Index",
        "Atlas F: Geo and Data",
        "The awesome-osint catalogue used as the taxonomy for this atlas.",
        DATA_KINDS,
        link("https://github.com/jivoi/awesome-osint"),
        Auth::none()
    ),
    src!(
        132,
        "s132",
        "132 Bellingcat Toolkit",
        "Atlas F: Geo and Data",
        "Bellingcat online investigation toolkit.",
        DATA_KINDS,
        link("https://bellingcat.gitbook.io/toolkit/"),
        Auth::none()
    ),
    src!(
        133,
        "s133",
        "133 OSINT Framework",
        "Atlas F: Geo and Data",
        "OSINT Framework taxonomy and tool directory.",
        DATA_KINDS,
        link("https://osintframework.com/"),
        Auth::none()
    ),
    src!(
        134,
        "s134",
        "134 Wigle Wireless and BSSID",
        "Atlas F: Geo and Data",
        "Wigle wireless network and BSSID geolocation.",
        &["keyword", "mac"],
        link("https://wigle.net/search?ssid={q}"),
        Auth::none()
    ),
    src!(
        135,
        "s135",
        "135 Aviation and ADS-B",
        "Atlas F: Geo and Data",
        "Open ADS-B flight tracking and aircraft lookup.",
        &["keyword", "vehicle"],
        link("https://globe.adsbexchange.com/"),
        Auth::none()
    ),
    src!(
        136,
        "s136",
        "136 Maritime and AIS",
        "Atlas F: Geo and Data",
        "AIS vessel tracking and maritime movement feeds.",
        &["keyword", "vehicle"],
        link("https://www.marinetraffic.com/"),
        Auth::none()
    ),
    src!(
        137,
        "s137",
        "137 Satellite Imagery Catalogues",
        "Atlas F: Geo and Data",
        "Earth observation and STAC catalogue search.",
        &["keyword", "place"],
        link("https://stacindex.org/"),
        Auth::none()
    ),
    src!(
        138,
        "s138",
        "138 Weather and Seismic Hazards",
        "Atlas F: Geo and Data",
        "USGS, NOAA and METAR hazard feeds.",
        &["keyword", "place"],
        link("https://earthquake.usgs.gov/earthquakes/map/"),
        Auth::none()
    ),
    src!(
        139,
        "s139",
        "139 Submarine Cables",
        "Atlas F: Geo and Data",
        "Submarine cable maps and internet topology datasets.",
        &["keyword", "domain", "organization"],
        link("https://www.submarinecablemap.com/"),
        Auth::none()
    ),
    src!(
        140,
        "s140",
        "140 SSL and TLS Inspection",
        "Atlas F: Geo and Data",
        "TLS certificate, protocol and cipher inspection with SSL Labs.",
        DOMAIN_KINDS,
        link("https://www.ssllabs.com/ssltest/analyze.html?d={domain}"),
        Auth::none()
    ),
    src!(
        141,
        "s141",
        "141 Security Headers and WAF",
        "Atlas F: Geo and Data",
        "HTTP security header and WAF fingerprint report.",
        DOMAIN_KINDS,
        link("https://securityheaders.com/?q={domain}"),
        Auth::none()
    ),
    src!(
        142,
        "s142",
        "142 Robots and Sitemap",
        "Atlas F: Geo and Data",
        "Fetches robots.txt for path and sitemap discovery.",
        DOMAIN_KINDS,
        get("https://{domain}/robots.txt", Format::Text),
        Auth::none()
    ),
    src!(
        143,
        "s143",
        "143 Favicon Hash Correlation",
        "Atlas F: Geo and Data",
        "Favicon URL for mmh3 hash pivots in Shodan, FOFA and Censys.",
        DOMAIN_KINDS,
        link("https://{domain}/favicon.ico"),
        Auth::none()
    ),
    src!(
        144,
        "s144",
        "144 GitLab Public Projects",
        "Atlas F: Geo and Data",
        "GitLab public project search.",
        &["username", "organization", "keyword", "name"],
        get(
            "https://gitlab.com/api/v4/projects?search={q}&per_page=20",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        145,
        "s145",
        "145 Bitbucket and SourceForge",
        "Atlas F: Geo and Data",
        "Public Bitbucket repositories for a workspace or username.",
        &["username", "organization", "keyword", "name"],
        get(
            "https://api.bitbucket.org/2.0/repositories/{q}?pagelen=20",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        146,
        "s146",
        "146 Package Registries",
        "Atlas F: Geo and Data",
        "npm registry package metadata for a name or organization scope.",
        &["keyword", "organization", "username", "name"],
        get("https://registry.npmjs.org/{q}", Format::Json),
        Auth::none()
    ),
    src!(
        147,
        "s147",
        "147 Public Tenders and Contracts",
        "Atlas F: Geo and Data",
        "Public procurement and contract award portals.",
        &["organization", "keyword"],
        link("https://www.tenders.gov.au/"),
        Auth::none()
    ),
    src!(
        148,
        "s148",
        "148 Patents and Trademarks",
        "Atlas F: Geo and Data",
        "Patent and trademark search across public offices.",
        &["organization", "name", "keyword"],
        link("https://patents.google.com/?q={q}"),
        Auth::none()
    ),
    src!(
        149,
        "s149",
        "149 Internet Archive Items",
        "Atlas F: Geo and Data",
        "Internet Archive advanced search for books, audio, video and datasets.",
        &["keyword", "name", "organization"],
        get(
            "https://archive.org/advancedsearch.php?q={q}&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=creator&fl%5B%5D=date&rows=15&output=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        150,
        "s150",
        "150 Custom Dork Generator",
        "Atlas F: Geo and Data",
        "Builds boolean search and dork expansions from any keyword.",
        &["keyword", "name", "organization", "domain", "email"],
        local(
            LocalCheck::DorkGenerator,
            "https://www.exploit-db.com/google-hacking-database"
        ),
        Auth::none()
    ),
];
