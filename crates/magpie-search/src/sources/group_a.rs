//! Sources 001 to 015: general, specialty, meta and code search.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        1,
        "s001",
        "001 Google Search / Dorks",
        "Atlas A: Search",
        "Open Google web results and dork queries. Google may block unattended requests.",
        ALL_KINDS,
        get("https://www.google.com/search?q={q}&num=20", Format::Html),
        Auth::none()
    ),
    src!(
        2,
        "s002",
        "002 DuckDuckGo",
        "Atlas A: Search",
        "DuckDuckGo HTML results without JavaScript or an API key.",
        ALL_KINDS,
        get("https://html.duckduckgo.com/html/?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        3,
        "s003",
        "003 Brave Search",
        "Atlas A: Search",
        "Brave Search public result page. The API requires a separate subscription key.",
        ALL_KINDS,
        get("https://search.brave.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        4,
        "s004",
        "004 Bing Search",
        "Atlas A: Search",
        "Bing web result page, including regional results when a market is supplied in the query.",
        ALL_KINDS,
        get("https://www.bing.com/search?q={q}&count=20", Format::Html),
        Auth::none()
    ),
    src!(
        5,
        "s005",
        "005 Yandex Search",
        "Atlas A: Search",
        "Yandex web search results, useful for Russian and Central Asian sources.",
        ALL_KINDS,
        get("https://yandex.com/search/?text={q}", Format::Html),
        Auth::none()
    ),
    src!(
        6,
        "s006",
        "006 Baidu Search",
        "Atlas A: Search",
        "Baidu web search results for Chinese language and regional sources.",
        ALL_KINDS,
        get("https://www.baidu.com/s?wd={q}", Format::Html),
        Auth::none()
    ),
    src!(
        7,
        "s007",
        "007 Startpage / Meta-Search",
        "Atlas A: Search",
        "Startpage metasearch result page.",
        ALL_KINDS,
        get("https://www.startpage.com/sp/search?query={q}", Format::Html),
        Auth::none()
    ),
    src!(
        8,
        "s008",
        "008 SearXNG",
        "Atlas A: Search",
        "A public SearXNG instance. Point MAGPIE_SEARXNG at a self-hosted instance for reliable use.",
        ALL_KINDS,
        get("https://searx.be/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        9,
        "s009",
        "009 Shodan",
        "Atlas A: Search",
        "Shodan host and service search. Set MAGPIE_SHODAN_KEY.",
        &["domain", "ip", "asn", "organization", "keyword"],
        get(
            "https://api.shodan.io/shodan/host/search?key={key}&query={q}",
            Format::Json
        ),
        Auth::query("MAGPIE_SHODAN_KEY")
    ),
    src!(
        10,
        "s010",
        "010 Censys",
        "Atlas A: Search",
        "Censys host search. Set MAGPIE_CENSYS_ID and MAGPIE_CENSYS_SECRET.",
        &["domain", "ip", "asn", "organization", "keyword"],
        get("https://search.censys.io/api/v2/hosts/search?q={q}", Format::Json),
        Auth::basic("MAGPIE_CENSYS_ID", "MAGPIE_CENSYS_SECRET")
    ),
    src!(
        11,
        "s011",
        "011 ZoomEye",
        "Atlas A: Search",
        "ZoomEye web and host search. Set MAGPIE_ZOOMEYE_KEY.",
        &["domain", "ip", "asn", "organization", "keyword"],
        get("https://api.zoomeye.org/web/search?query={q}", Format::Json),
        Auth::header("MAGPIE_ZOOMEYE_KEY", "API-KEY")
    ),
    src!(
        12,
        "s012",
        "012 FOFA",
        "Atlas A: Search",
        "FOFA cyberspace search. Set MAGPIE_FOFA_KEY. Queries are base64 encoded.",
        &["domain", "ip", "asn", "organization", "keyword"],
        get(
            "https://fofa.info/api/v1/search/all?qbase64={q_b64}&key={key}&size=20",
            Format::Json
        ),
        Auth::query("MAGPIE_FOFA_KEY")
    ),
    src!(
        13,
        "s013",
        "013 GitHub Repositories & Code",
        "Atlas A: Search",
        "GitHub repository search. Code search results vary with unauthenticated rate limits.",
        &["username", "organization", "keyword", "name"],
        get(
            "https://api.github.com/search/repositories?q={q}&per_page=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        14,
        "s014",
        "014 GitHub Gists & Commit Search",
        "Atlas A: Search",
        "GitHub gist and commit text search for leaked identifiers and author addresses.",
        &["username", "organization", "keyword", "name"],
        get("https://gist.github.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        15,
        "s015",
        "015 PublicWWW Source Search",
        "Atlas A: Search",
        "PublicWWW search for HTML, JavaScript and analytics identifiers in public pages.",
        &["domain", "organization", "keyword", "name"],
        get("https://publicwww.com/websites/{q}/", Format::Html),
        Auth::none()
    ),
];
