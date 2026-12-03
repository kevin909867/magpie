//! Sources 191 to 230: identity, corporate, legal, financial and crypto OSINT.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        191,
        "s191",
        "191 Email MX, SPF and DMARC",
        "Atlas H: Identity",
        "DNS MX records for the email domain. SPF, DMARC and DKIM checks run in the core email DNS provider.",
        &["email", "domain", "organization"],
        get(
            "https://dns.google/resolve?name={email_domain}&type=MX",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        192,
        "s192",
        "192 Email Deliverability Probe",
        "Atlas H: Identity",
        "SMTP mailbox existence probing is not launched automatically. Use a consent-based verification service.",
        &["email"],
        link("https://www.mail-tester.com/"),
        Auth::none()
    ),
    src!(
        193,
        "s193",
        "193 Disposable Email Detector",
        "Atlas H: Identity",
        "Checks a domain against public disposable and catch-all mail domain lists.",
        &["email", "domain"],
        link("https://www.disposable-email-domains.com/"),
        Auth::none()
    ),
    src!(
        194,
        "s194",
        "194 Username Permutations",
        "Atlas H: Identity",
        "Generates common alias, punctuation and suffix permutations.",
        USER_KINDS,
        local(
            LocalCheck::UsernameVariants,
            "https://github.com/soxoj/maigret"
        ),
        Auth::none()
    ),
    src!(
        195,
        "s195",
        "195 Avatar Perceptual Hash",
        "Atlas H: Identity",
        "Perceptual hash and avatar comparison reference.",
        &["image", "url", "username"],
        link("https://github.com/idealo/imagededup"),
        Auth::none()
    ),
    src!(
        196,
        "s196",
        "196 Facial Recognition Search",
        "Atlas H: Identity",
        "Face search requires a lawful provider account and explicit authority.",
        &["image", "name"],
        link("https://pimeyes.com/"),
        Auth::none()
    ),
    src!(
        197,
        "s197",
        "197 Phone Carrier and Line Type",
        "Atlas H: Identity",
        "Offline carrier, region and line type parsing with libphonenumber data.",
        PHONE_KINDS,
        local(LocalCheck::PhonePlan, "https://github.com/google/libphonenumber"),
        Auth::none()
    ),
    src!(
        198,
        "s198",
        "198 VoIP and Virtual Numbers",
        "Atlas H: Identity",
        "VoIP and virtual number prefix intelligence.",
        PHONE_KINDS,
        link("https://www.numberingplans.com/"),
        Auth::none()
    ),
    src!(
        199,
        "s199",
        "199 Voter and Electoral Records",
        "Atlas H: Identity",
        "Public voter and electoral directory search. Access rules vary by jurisdiction.",
        &["name", "place"],
        link("https://www.electoralcommission.org.uk/"),
        Auth::none()
    ),
    src!(
        200,
        "s200",
        "200 Genealogy and Family Trees",
        "Atlas H: Identity",
        "Genealogy and family tree record search.",
        &["name"],
        link("https://www.familysearch.org/search/"),
        Auth::none()
    ),
    src!(
        201,
        "s201",
        "201 Military Service Records",
        "Atlas H: Identity",
        "Military and veteran service record indexes.",
        &["name"],
        link("https://www.archives.gov/research/military"),
        Auth::none()
    ),
    src!(
        202,
        "s202",
        "202 Inmate and Custody Locators",
        "Atlas H: Identity",
        "Public prison and inmate locator indexes.",
        &["name"],
        link("https://www.bop.gov/inmateloc/"),
        Auth::none()
    ),
    src!(
        203,
        "s203",
        "203 Sanctions and PEP Watchlists",
        "Atlas H: Identity",
        "OpenSanctions search across sanctions, PEP and wanted lists. Set MAGPIE_OPENSANCTIONS_KEY.",
        &["name", "organization", "keyword"],
        get(
            "https://api.opensanctions.org/search/default?q={q}&limit=10",
            Format::Json
        ),
        Auth::header_prefix("MAGPIE_OPENSANCTIONS_KEY", "Authorization", "ApiKey ")
    ),
    src!(
        204,
        "s204",
        "204 ICIJ Offshore Leaks",
        "Atlas H: Identity",
        "ICIJ Offshore Leaks, Panama Papers and Pandora Papers search.",
        &["name", "organization", "keyword"],
        link("https://offshoreleaks.icij.org/search?q={q}"),
        Auth::none()
    ),
    src!(
        205,
        "s205",
        "205 UK Companies House",
        "Atlas H: Identity",
        "UK company and officer search. Set MAGPIE_COMPANIES_HOUSE_KEY.",
        ORG_KINDS,
        get(
            "https://api.company-information.service.gov.uk/search/companies?q={q}&items_per_page=20",
            Format::Json
        ),
        Auth::basic(
            "MAGPIE_COMPANIES_HOUSE_KEY",
            "MAGPIE_COMPANIES_HOUSE_SECRET"
        )
    ),
    src!(
        206,
        "s206",
        "206 Beneficial Ownership Registries",
        "Atlas H: Identity",
        "Global beneficial ownership and corporate registry index.",
        ORG_KINDS,
        link("https://www.openownership.org/en/map/"),
        Auth::none()
    ),
    src!(
        207,
        "s207",
        "207 Lobbying and Campaign Finance",
        "Atlas H: Identity",
        "Lobbying and political campaign disclosure search.",
        &["name", "organization", "keyword"],
        link("https://www.opensecrets.org/"),
        Auth::none()
    ),
    src!(
        208,
        "s208",
        "208 Nonprofit and Charity Filings",
        "Atlas H: Identity",
        "ProPublica nonprofit explorer and IRS 990 search.",
        ORG_KINDS,
        get(
            "https://projects.propublica.org/nonprofits/api/v2/search.json?q={q}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        209,
        "s209",
        "209 Property and Land Records",
        "Atlas H: Identity",
        "Property, land registry and parcel record portals.",
        &["name", "place", "keyword"],
        link("https://www.gov.uk/search-property-information-land-registry"),
        Auth::none()
    ),
    src!(
        210,
        "s210",
        "210 Zoning and Building Permits",
        "Atlas H: Identity",
        "Zoning, planning and building permit portals.",
        &["place", "keyword", "organization"],
        link("https://www.planningportal.co.uk/"),
        Auth::none()
    ),
    src!(
        211,
        "s211",
        "211 Business Licenses and DBA",
        "Atlas H: Identity",
        "Business licence and doing-business-as registry search.",
        ORG_KINDS,
        link("https://www.sba.gov/business-guide/launch-your-business/apply-for-licenses-and-permits"),
        Auth::none()
    ),
    src!(
        212,
        "s212",
        "212 Insider Trading and Form 4",
        "Atlas H: Identity",
        "SEC Form 4, 13F and insider filing search.",
        &["name", "organization"],
        get(
            "https://efts.sec.gov/LATEST/search-index?q={q}&forms=4,13F-HR",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        213,
        "s213",
        "213 Bitcoin Address Explorer",
        "Atlas H: Identity",
        "Bitcoin address balance, transaction count and total received.",
        CRYPTO_KINDS,
        get("https://blockchain.info/rawaddr/{q}?limit=10", Format::Json),
        Auth::none()
    ),
    src!(
        214,
        "s214",
        "214 Ethereum and ERC-20 Explorer",
        "Atlas H: Identity",
        "Ethereum address balance and token holdings with Ethplorer.",
        CRYPTO_KINDS,
        get(
            "https://api.ethplorer.io/getAddressInfo/{q}?apiKey=freekey",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        215,
        "s215",
        "215 Monero and Privacy Coins",
        "Atlas H: Identity",
        "Privacy coin and bridge indicator lookup. Monero has no transparent global ledger.",
        CRYPTO_KINDS,
        link("https://xmrchain.net/"),
        Auth::none()
    ),
    src!(
        216,
        "s216",
        "216 Solana, Tron and Multi-Chain",
        "Atlas H: Identity",
        "Solana and Tron address explorer lookup.",
        CRYPTO_KINDS,
        link("https://solscan.io/account/{q}"),
        Auth::none()
    ),
    src!(
        217,
        "s217",
        "217 ENS and Unstoppable Domains",
        "Atlas H: Identity",
        "Resolve an ENS name to an address and reverse record.",
        &["crypto_address", "domain"],
        get("https://api.ensideas.com/ens/resolve/{q}", Format::Json),
        Auth::none()
    ),
    src!(
        218,
        "s218",
        "218 Scam and Phishing Address Lists",
        "Atlas H: Identity",
        "Crypto scam and phishing address report indexes.",
        &["crypto_address", "domain"],
        link("https://www.chainabuse.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        219,
        "s219",
        "219 Job Postings and Tech Stack",
        "Atlas H: Identity",
        "Job posting search for technology and hiring signals.",
        ORG_KINDS,
        link("https://www.linkedin.com/jobs/search/?keywords={q}"),
        Auth::none()
    ),
    src!(
        220,
        "s220",
        "220 Employer Reviews and Salaries",
        "Atlas H: Identity",
        "Glassdoor employer review and salary search.",
        ORG_KINDS,
        link("https://www.glassdoor.com/Search/results.htm?keyword={q}"),
        Auth::none()
    ),
    src!(
        221,
        "s221",
        "221 App Store Developer Metadata",
        "Atlas H: Identity",
        "Apple App Store search by developer, app name or bundle terms.",
        &["name", "organization", "keyword"],
        get(
            "https://itunes.apple.com/search?term={q}&entity=software&limit=15",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        222,
        "s222",
        "222 Mobile APK and IPA Analysis",
        "Atlas H: Identity",
        "Mobile package strings, endpoints and key extraction reference.",
        &["document", "organization", "domain"],
        link("https://github.com/ReAbout/awesome-mobile-osint"),
        Auth::none()
    ),
    src!(
        223,
        "s223",
        "223 SSH, TLS and PGP Fingerprints",
        "Atlas H: Identity",
        "Cryptographic fingerprint correlation reference.",
        &["hash", "domain", "ip"],
        link("https://www.shodan.io/"),
        Auth::none()
    ),
    src!(
        224,
        "s224",
        "224 Tor Relay and Exit Consensus",
        "Atlas H: Identity",
        "Tor onionoo relay and exit node details.",
        &["ip", "domain"],
        get("https://onionoo.torproject.org/details?search={q}", Format::Json),
        Auth::none()
    ),
    src!(
        225,
        "s225",
        "225 VPN, Proxy and Hosting Classifier",
        "Atlas H: Identity",
        "IPinfo privacy, hosting and network classification.",
        &["ip"],
        get("https://ipinfo.io/{q}/json", Format::Json),
        Auth::none()
    ),
    src!(
        226,
        "s226",
        "226 ASN Registry Overview",
        "Atlas H: Identity",
        "ASN registry overview and announced prefixes.",
        &["asn"],
        get(
            "https://stat.ripe.net/data/as-overview/data.json?resource={q}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        227,
        "s227",
        "227 RIR Allocation Lookup",
        "Atlas H: Identity",
        "Regional internet registry allocation through RDAP.",
        &["ip"],
        get("https://rdap.org/ip/{q}", Format::Json),
        Auth::none()
    ),
    src!(
        228,
        "s228",
        "228 Reverse IP and Shared Hosting",
        "Atlas H: Identity",
        "Reverse IP lookup for hosts sharing an address.",
        &["ip"],
        get(
            "https://api.hackertarget.com/reverseiplookup/?q={q}",
            Format::Text
        ),
        Auth::none()
    ),
    src!(
        229,
        "s229",
        "229 Historical WHOIS Timeline",
        "Atlas H: Identity",
        "Historical WHOIS and registration timeline. Set MAGPIE_WHOISXML_KEY.",
        DOMAIN_KINDS,
        get(
            "https://api.whoisxmlapi.com/v1/whoissapipro?apiKey={key}&domainName={domain}&outputFormat=json",
            Format::Json
        ),
        Auth::query("MAGPIE_WHOISXML_KEY")
    ),
    src!(
        230,
        "s230",
        "230 Typosquatting Permutations",
        "Atlas H: Identity",
        "Generates lookalike and typosquatted domain permutations.",
        &["domain", "organization"],
        local(
            LocalCheck::Typosquat,
            "https://github.com/elceef/dnstwist"
        ),
        Auth::none()
    ),
];
