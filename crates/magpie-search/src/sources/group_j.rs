//! Sources 286 to 350: imagery, academic, statistics, files and analysis.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        286,
        "s286",
        "286 Nominatim Geocoding",
        "Atlas J: Analysis",
        "Forward geocoding and address decomposition.",
        GEO_KINDS,
        get(
            "https://nominatim.openstreetmap.org/search?q={q}&format=jsonv2&addressdetails=1&limit=5",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        287,
        "s287",
        "287 Mapillary Street Imagery",
        "Atlas J: Analysis",
        "Street-level imagery and map feature search.",
        &["place", "keyword"],
        link("https://www.mapillary.com/app/?focus=map&lat=0&lng=0&z=2&q={q}"),
        Auth::none()
    ),
    src!(
        288,
        "s288",
        "288 KartaView Street Imagery",
        "Atlas J: Analysis",
        "Open street-level imagery search.",
        &["place", "keyword"],
        link("https://kartaview.org/map/"),
        Auth::none()
    ),
    src!(
        289,
        "s289",
        "289 Wikimapia Places",
        "Atlas J: Analysis",
        "Geo-tagged place and landmark lookup.",
        GEO_KINDS,
        link("http://wikimapia.org/search/?q={q}"),
        Auth::none()
    ),
    src!(
        290,
        "s290",
        "290 SunCalc Shadows",
        "Atlas J: Analysis",
        "Shadow and solar azimuth estimation for a place and time.",
        &["place", "keyword"],
        link("https://www.suncalc.org/"),
        Auth::none()
    ),
    src!(
        291,
        "s291",
        "291 Elevation and Terrain",
        "Atlas J: Analysis",
        "Elevation and topographic profile lookup.",
        &["place", "keyword"],
        link("https://www.openstreetmap.org/"),
        Auth::none()
    ),
    src!(
        292,
        "s292",
        "292 Public Transit and GTFS",
        "Atlas J: Analysis",
        "Public transit routes, stops and GTFS feeds.",
        &["place", "keyword"],
        link("https://transit.land/"),
        Auth::none()
    ),
    src!(
        293,
        "s293",
        "293 Airport and Runway Directory",
        "Atlas J: Analysis",
        "Airport, runway and navaid directory.",
        &["keyword", "place"],
        link("https://www.airnav.com/airports/"),
        Auth::none()
    ),
    src!(
        294,
        "s294",
        "294 Aircraft Registration",
        "Atlas J: Analysis",
        "Aircraft registration and tail number lookup.",
        &["keyword", "vehicle"],
        link("https://www.faa.gov/licenses_certificates/aircraft_certification/aircraft_registry/"),
        Auth::none()
    ),
    src!(
        295,
        "s295",
        "295 Vessel IMO and MMSI",
        "Atlas J: Analysis",
        "Maritime vessel registry by IMO or MMSI.",
        &["keyword", "vehicle"],
        link("https://www.marinetraffic.com/en/ais/details/ships/imo:{q}"),
        Auth::none()
    ),
    src!(
        296,
        "s296",
        "296 Port Calls and Cargo",
        "Atlas J: Analysis",
        "Port call, berth and cargo movement records.",
        &["keyword", "place", "organization"],
        link("https://www.marinetraffic.com/"),
        Auth::none()
    ),
    src!(
        297,
        "s297",
        "297 Rail and Freight Tracking",
        "Atlas J: Analysis",
        "Rail, freight and container tracking feeds.",
        &["keyword", "vehicle"],
        link("https://www.searates.com/container/tracking/"),
        Auth::none()
    ),
    src!(
        298,
        "s298",
        "298 Vehicle Recalls and Specs",
        "Atlas J: Analysis",
        "NHTSA vehicle recalls and specifications.",
        &["keyword", "vehicle"],
        link("https://www.nhtsa.gov/recalls"),
        Auth::none()
    ),
    src!(
        299,
        "s299",
        "299 License Plate Formats",
        "Atlas J: Analysis",
        "Regional licence plate format and rule lookup.",
        &["keyword", "vehicle"],
        link("https://www.licenseplatemania.com/"),
        Auth::none()
    ),
    src!(
        300,
        "s300",
        "300 NASA FIRMS Fire Hotspots",
        "Atlas J: Analysis",
        "Active fire and thermal hotspot feed.",
        &["place", "keyword"],
        link("https://firms.modaps.eosdis.nasa.gov/map/"),
        Auth::none()
    ),
    src!(
        301,
        "s301",
        "301 GDELT Global Events",
        "Atlas J: Analysis",
        "GDELT global event and news article search.",
        &["keyword", "name", "organization", "place"],
        get(
            "https://api.gdeltproject.org/api/v2/doc/doc?query={q}&mode=artlist&maxrecords=20&format=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        302,
        "s302",
        "302 MediaCloud News Corpus",
        "Atlas J: Analysis",
        "Open news corpus and media attention search.",
        &["keyword", "organization", "name"],
        link("https://search.mediacloud.org/"),
        Auth::none()
    ),
    src!(
        303,
        "s303",
        "303 ClaimReview Fact Checks",
        "Atlas J: Analysis",
        "ClaimReview and fact-check claim search.",
        &["keyword", "name", "organization"],
        link("https://toolbox.google.com/factcheck/explorer"),
        Auth::none()
    ),
    src!(
        304,
        "s304",
        "304 Snopes and Full Fact",
        "Atlas J: Analysis",
        "Fact-check aggregator search.",
        &["keyword", "name"],
        link("https://www.snopes.com/?s={q}"),
        Auth::none()
    ),
    src!(
        305,
        "s305",
        "305 Bellingcat Guides",
        "Atlas J: Analysis",
        "Bellingcat open-source investigation guides and tools.",
        DATA_KINDS,
        link("https://www.bellingcat.com/resources/"),
        Auth::none()
    ),
    src!(
        306,
        "s306",
        "306 OpenAlex Works and Authors",
        "Atlas J: Analysis",
        "OpenAlex scholarly works, authors and institutions.",
        &["name", "organization", "keyword"],
        get("https://api.openalex.org/works?search={q}&per-page=10", Format::Json),
        Auth::none()
    ),
    src!(
        307,
        "s307",
        "307 arXiv Research Papers",
        "Atlas J: Analysis",
        "arXiv preprints and author search.",
        &["name", "organization", "keyword"],
        get(
            "https://export.arxiv.org/api/query?search_query=all:{q}&start=0&max_results=10",
            Format::Feed
        ),
        Auth::none()
    ),
    src!(
        308,
        "s308",
        "308 PubMed and Europe PMC",
        "Atlas J: Analysis",
        "Biomedical literature search.",
        &["name", "organization", "keyword"],
        get(
            "https://www.ebi.ac.uk/europepmc/webservices/rest/search?query={q}&format=json&pageSize=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        309,
        "s309",
        "309 DOAJ and CORE",
        "Atlas J: Analysis",
        "Open access journal and repository search.",
        &["name", "organization", "keyword"],
        link("https://core.ac.uk/search?q={q}"),
        Auth::none()
    ),
    src!(
        310,
        "s310",
        "310 Google Patents",
        "Atlas J: Analysis",
        "Patent full text and inventor search.",
        &["organization", "name", "keyword"],
        link("https://patents.google.com/?q={q}"),
        Auth::none()
    ),
    src!(
        311,
        "s311",
        "311 WIPO and Madrid Trademarks",
        "Atlas J: Analysis",
        "International trademark search.",
        &["organization", "keyword"],
        link("https://www.wipo.int/branddb/en/"),
        Auth::none()
    ),
    src!(
        312,
        "s312",
        "312 World Bank Macro Data",
        "Atlas J: Analysis",
        "World Bank country and macro indicator data.",
        &["keyword", "organization", "place"],
        get(
            "https://api.worldbank.org/v2/country/{q}/indicator/NY.GDP.MKTP.CD?format=json&per_page=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        313,
        "s313",
        "313 IMF, OECD and Eurostat",
        "Atlas J: Analysis",
        "International statistical data portals.",
        &["keyword", "organization", "place"],
        link("https://data.imf.org/"),
        Auth::none()
    ),
    src!(
        314,
        "s314",
        "314 Census and Demographics",
        "Atlas J: Analysis",
        "Census and demographic open data portals.",
        &["place", "keyword"],
        link("https://www.census.gov/data.html"),
        Auth::none()
    ),
    src!(
        315,
        "s315",
        "315 CKAN and Socrata Datasets",
        "Atlas J: Analysis",
        "Open government dataset search through the data.gov.au CKAN API.",
        &["keyword", "organization"],
        get(
            "https://data.gov.au/data/api/3/action/package_search?q={q}&rows=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        316,
        "s316",
        "316 Public Procurement",
        "Atlas J: Analysis",
        "Public contract award and tender search.",
        &["organization", "keyword"],
        link("https://www.tenders.gov.au/"),
        Auth::none()
    ),
    src!(
        317,
        "s317",
        "317 Environmental Sensors",
        "Atlas J: Analysis",
        "Air quality and water sensor networks.",
        &["place", "keyword"],
        link("https://openaq.org/"),
        Auth::none()
    ),
    src!(
        318,
        "s318",
        "318 USGS Earthquakes",
        "Atlas J: Analysis",
        "USGS earthquake and tsunami alerts.",
        &["place", "keyword"],
        link("https://earthquake.usgs.gov/earthquakes/map/"),
        Auth::none()
    ),
    src!(
        319,
        "s319",
        "319 NOAA Weather and Radar",
        "Atlas J: Analysis",
        "NOAA weather, radar and storm advisories.",
        &["place", "keyword"],
        link("https://www.weather.gov/"),
        Auth::none()
    ),
    src!(
        320,
        "s320",
        "320 Space Weather",
        "Atlas J: Analysis",
        "NOAA planetary K index and solar activity.",
        &["keyword"],
        get(
            "https://services.swpc.noaa.gov/products/noaa-planetary-k-index.json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        321,
        "s321",
        "321 SatNOGS Satellite Passes",
        "Atlas J: Analysis",
        "Satellite, TLE and ground station pass lookup.",
        &["keyword", "organization"],
        get("https://db.satnogs.org/api/satellites/?search={q}", Format::Json),
        Auth::none()
    ),
    src!(
        322,
        "s322",
        "322 TinEye Reverse Image",
        "Atlas J: Analysis",
        "Reverse image match search.",
        &["image", "url"],
        link("https://tineye.com/search?url={q}"),
        Auth::none()
    ),
    src!(
        323,
        "s323",
        "323 Yandex Visual Search",
        "Atlas J: Analysis",
        "Yandex reverse image search.",
        &["image", "url"],
        link("https://yandex.com/images/search?rpt=imageview&url={q}"),
        Auth::none()
    ),
    src!(
        324,
        "s324",
        "324 Google Lens",
        "Atlas J: Analysis",
        "Google Lens visual search.",
        &["image", "url"],
        link("https://lens.google.com/uploadbyurl?url={q}"),
        Auth::none()
    ),
    src!(
        325,
        "s325",
        "325 Perceptual Image Hash",
        "Atlas J: Analysis",
        "pHash and dHash image deduplication reference.",
        &["image", "url"],
        link("https://github.com/JohannesBuchner/imagehash"),
        Auth::none()
    ),
    src!(
        326,
        "s326",
        "326 Video Keyframes",
        "Atlas J: Analysis",
        "Video keyframe and scene extraction reference.",
        &["url", "image"],
        link("https://ffmpeg.org/"),
        Auth::none()
    ),
    src!(
        327,
        "s327",
        "327 YouTube Transcript",
        "Atlas J: Analysis",
        "YouTube subtitle, transcript and metadata extraction.",
        &["url", "username", "keyword"],
        link("https://youtubetotranscript.com/"),
        Auth::none()
    ),
    src!(
        328,
        "s328",
        "328 Whisper Speech to Text",
        "Atlas J: Analysis",
        "Local speech-to-text transcription reference.",
        &["url", "document"],
        link("https://github.com/openai/whisper"),
        Auth::none()
    ),
    src!(
        329,
        "s329",
        "329 Document Metadata and Strings",
        "Atlas J: Analysis",
        "PDF, Office and archive metadata extraction reference.",
        &["document", "url"],
        link("https://exiftool.org/"),
        Auth::none()
    ),
    src!(
        330,
        "s330",
        "330 Open Directory Crawler",
        "Atlas J: Analysis",
        "Builds intitle:index.of queries for exposed file listings.",
        &["keyword", "organization", "domain"],
        local(
            LocalCheck::DorkGenerator,
            "https://www.exploit-db.com/google-hacking-database"
        ),
        Auth::none()
    ),
    src!(
        331,
        "s331",
        "331 Torrent and DHT Search",
        "Atlas J: Analysis",
        "Public torrent and DHT infohash search.",
        &["hash", "keyword"],
        link("https://iknowwhatyoudownload.com/en/peer/"),
        Auth::none()
    ),
    src!(
        332,
        "s332",
        "332 Internet Archive Media",
        "Atlas J: Analysis",
        "Archive.org books, audio and television captures.",
        &["keyword", "name", "organization"],
        get(
            "https://archive.org/advancedsearch.php?q={q}&fl%5B%5D=identifier&fl%5B%5D=title&rows=15&output=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        333,
        "s333",
        "333 Project Gutenberg and Open Library",
        "Atlas J: Analysis",
        "Public book metadata and full text search through Gutendex.",
        &["name", "keyword"],
        get("https://gutendex.com/books?search={q}", Format::Json),
        Auth::none()
    ),
    src!(
        334,
        "s334",
        "334 RFC and Standards Documents",
        "Atlas J: Analysis",
        "RFC Editor and standards document search.",
        &["keyword"],
        get(
            "https://www.rfc-editor.org/search/rfc_search_detail.php?title={q}",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        335,
        "s335",
        "335 Changelog and Release Notes",
        "Atlas J: Analysis",
        "GitHub release notes and changelog lookup. Use owner/repository as the query.",
        &["keyword", "organization", "document"],
        get(
            "https://api.github.com/repos/{q_path}/releases?per_page=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        336,
        "s336",
        "336 Docker Hub and OCI Tags",
        "Atlas J: Analysis",
        "Docker Hub repository metadata and tags.",
        &["keyword", "organization", "username"],
        get("https://hub.docker.com/v2/repositories/{q}/", Format::Json),
        Auth::none()
    ),
    src!(
        337,
        "s337",
        "337 npm, PyPI and crates.io Metadata",
        "Atlas J: Analysis",
        "Package registry metadata for a package or author.",
        &["keyword", "organization", "username"],
        get("https://registry.npmjs.org/{q}", Format::Json),
        Auth::none()
    ),
    src!(
        338,
        "s338",
        "338 Terraform and Helm Configs",
        "Atlas J: Analysis",
        "Public infrastructure-as-code configuration search.",
        &["organization", "domain", "keyword"],
        link("https://github.com/search?q={q}+path%3A*.tf&type=code"),
        Auth::none()
    ),
    src!(
        339,
        "s339",
        "339 Paste Keyword Watcher",
        "Atlas J: Analysis",
        "Public paste keyword monitoring.",
        &["keyword", "email", "organization"],
        link("https://pastebin.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        340,
        "s340",
        "340 Web Defacement Archive",
        "Atlas J: Analysis",
        "Defacement mirrors and archive logs.",
        DOMAIN_KINDS,
        link("https://zone-h.org/archive"),
        Auth::none()
    ),
    src!(
        341,
        "s341",
        "341 Sitemap and Feed Discovery",
        "Atlas J: Analysis",
        "Fetches sitemap.xml for URL and content discovery.",
        DOMAIN_KINDS,
        get("https://{domain}/sitemap.xml", Format::Text),
        Auth::none()
    ),
    src!(
        342,
        "s342",
        "342 Diffbot Article Extraction",
        "Atlas J: Analysis",
        "Article and entity extraction. Set MAGPIE_DIFFBOT_KEY.",
        &["url", "domain", "keyword"],
        get(
            "https://api.diffbot.com/v3/article?token={key}&url={q}",
            Format::Json
        ),
        Auth::query("MAGPIE_DIFFBOT_KEY")
    ),
    src!(
        343,
        "s343",
        "343 Named Entity and IOC Extraction",
        "Atlas J: Analysis",
        "Extracts emails, IPs, URLs and hashes from supplied text.",
        &["keyword", "document"],
        local(LocalCheck::IocExtract, "https://github.com/explosion/spaCy"),
        Auth::none()
    ),
    src!(
        344,
        "s344",
        "344 Secret and PII Redaction",
        "Atlas J: Analysis",
        "Pattern based secret and PII indicator extraction. No values are transmitted.",
        &["keyword", "document"],
        local(LocalCheck::IocExtract, "https://github.com/newren/git-filter-repo"),
        Auth::none()
    ),
    src!(
        345,
        "s345",
        "345 Decoder Pipeline",
        "Atlas J: Analysis",
        "Base64, hex, URL and JWT decoding pipeline.",
        &["keyword", "hash", "crypto_address"],
        local(LocalCheck::Decode, "https://gchq.github.io/CyberChef/"),
        Auth::none()
    ),
    src!(
        346,
        "s346",
        "346 Timezone and Coordinate Converter",
        "Atlas J: Analysis",
        "Timezone, DST and coordinate conversion helper.",
        &["place", "keyword"],
        link("https://www.timeanddate.com/worldclock/"),
        Auth::none()
    ),
    src!(
        347,
        "s347",
        "347 Relationship Graph Builder",
        "Atlas J: Analysis",
        "Maltego-style relationship graph and edge building.",
        &["name", "organization", "domain", "email"],
        link("https://www.maltego.com/"),
        Auth::none()
    ),
    src!(
        348,
        "s348",
        "348 Timeline Correlator",
        "Atlas J: Analysis",
        "Chronology and event correlation.",
        &["name", "event", "keyword"],
        link("https://timeline.knightlab.com/"),
        Auth::none()
    ),
    src!(
        349,
        "s349",
        "349 Source Credibility Scorer",
        "Atlas J: Analysis",
        "Source confidence and credibility scoring.",
        &["keyword", "organization", "domain"],
        link("https://www.mediafactcheck.org/"),
        Auth::none()
    ),
    src!(
        350,
        "s350",
        "350 Deduplicator and Evidence Export",
        "Atlas J: Analysis",
        "Multi-source deduplication and evidence export.",
        &["keyword", "name", "organization"],
        link("https://www.maltego.com/"),
        Auth::none()
    ),
];
