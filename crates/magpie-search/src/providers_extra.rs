//! Additional keyless providers: public registers, academic identities, place
//! geocoding, gaming and developer platforms, network intelligence and vehicle
//! decoding. Kept separate from the original provider set so the field coverage
//! is easy to audit and extend.

use std::time::Instant;

use serde_json::{json, Value};

use crate::{
    elapsed_ms, extract, finding, urlencode, Attempt, Engine, FetchError, Finding, GeoPlace,
    Outcome,
};

const JSON: &str = "application/json";

fn failed(provider: &str, error: &FetchError, started: Instant) -> Outcome {
    Outcome {
        findings: Vec::new(),
        attempts: vec![Attempt::from_error(provider, error, started.elapsed())],
    }
}

fn skipped(provider: &str, message: &str) -> Outcome {
    Outcome {
        findings: Vec::new(),
        attempts: vec![Attempt::new(
            provider,
            "skipped",
            0,
            0,
            None,
            Some(message.into()),
        )],
    }
}

fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn number(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn nested<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for key in path {
        current = match current {
            Value::Array(items) => items.get(key.parse::<usize>().ok()?)?,
            _ => current.get(*key)?,
        };
    }
    Some(current)
}

fn cleaned_outcome(
    provider: &str,
    started: Instant,
    status: u16,
    findings: Vec<Finding>,
) -> Outcome {
    let count = findings.len() as i64;
    Outcome {
        findings,
        attempts: vec![Attempt::new(
            provider,
            if count > 0 { "ok" } else { "empty" },
            elapsed_ms(started),
            count,
            Some(status),
            None,
        )],
    }
}

impl Engine {
    // -----------------------------------------------------------------------
    // Knowledge, people and organizations
    // -----------------------------------------------------------------------

    pub(crate) async fn wikidata(&self, query: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={}&language=en&uselang=en&format=json&limit=6&origin=*",
            urlencode(query)
        );
        match self.get_json_accept(&url, JSON).await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                for item in value
                    .get("search")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(6)
                {
                    let Some(label) = text(item.get("label")) else {
                        continue;
                    };
                    let mut profile = finding("Wikidata", "knowledge", &label, label.clone());
                    let id = text(item.get("id")).unwrap_or_default();
                    if !id.is_empty() {
                        profile.detail = Some(format!("Wikidata {id}"));
                    }
                    if let Some(description) = text(item.get("description")) {
                        profile.detail = Some(match profile.detail {
                            Some(existing) => format!("{existing} / {description}"),
                            None => description,
                        });
                    }
                    profile.url = Some(
                        text(item.get("concepturi"))
                            .unwrap_or_else(|| format!("https://www.wikidata.org/wiki/{id}")),
                    );
                    findings.push(profile);
                }
                cleaned_outcome("wikidata", started, status, findings)
            }
            Err(error) => failed("wikidata", &error, started),
        }
    }

    pub(crate) async fn openalex(&self, query: &str) -> Outcome {
        let url = format!(
            "https://api.openalex.org/authors?search={}&per-page=5",
            urlencode(query)
        );
        self.json_profile("OpenAlex", url, JSON, |value| {
            let mut out = Vec::new();
            for author in value
                .get("results")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(5)
            {
                let Some(name) = text(author.get("display_name")) else {
                    continue;
                };
                let mut profile = finding("OpenAlex", "person", &name, name.clone());
                profile.url = text(author.get("id"));
                let works = number(author.get("works_count"));
                let citations = number(author.get("cited_by_count"));
                if works.is_some() || citations.is_some() {
                    profile.detail = Some(format!(
                        "{} works / {} citations",
                        works.unwrap_or_else(|| "?".into()),
                        citations.unwrap_or_else(|| "?".into())
                    ));
                }
                if let Some(institution) = nested(author, &["last_known_institutions", "0"])
                    .and_then(|institution| text(institution.get("display_name")))
                {
                    profile.detail = Some(match profile.detail {
                        Some(existing) => format!("{existing} / {institution}"),
                        None => institution,
                    });
                }
                if let Some(orcid) = text(author.get("orcid")) {
                    out.push(finding(
                        "OpenAlex",
                        "identifier",
                        "ORCID",
                        orcid.replace("https://orcid.org/", ""),
                    ));
                }
                out.push(profile);
            }
            out
        })
        .await
    }

    pub(crate) async fn orcid(&self, query: &str) -> Outcome {
        let url = format!(
            "https://pub.orcid.org/v3.0/expanded-search/?q={}&rows=5",
            urlencode(query)
        );
        self.json_profile("ORCID", url, JSON, |value| {
            let entries = value
                .get("expanded-result")
                .or_else(|| value.get("result"))
                .and_then(Value::as_array);
            let mut out = Vec::new();
            for entry in entries.into_iter().flatten().take(5) {
                let id = text(entry.get("orcid-id")).unwrap_or_default();
                let given = text(entry.get("given-names")).unwrap_or_default();
                let family = text(entry.get("family-names")).unwrap_or_default();
                let name = format!("{given} {family}").trim().to_string();
                if name.is_empty() && id.is_empty() {
                    continue;
                }
                let mut profile = finding(
                    "ORCID",
                    "person",
                    if name.is_empty() {
                        "ORCID record"
                    } else {
                        &name
                    },
                    if id.is_empty() {
                        name.clone()
                    } else {
                        id.clone()
                    },
                );
                if !id.is_empty() {
                    profile.url = Some(format!("https://orcid.org/{id}"));
                }
                if let Some(institution) = text(entry.get("institution-name")) {
                    profile.detail = Some(institution);
                }
                out.push(profile);
            }
            out
        })
        .await
    }

    pub(crate) async fn crossref(&self, query: &str) -> Outcome {
        let url = format!(
            "https://api.crossref.org/works?query.author={}&rows=5&select=title,DOI,author,issued,container-title",
            urlencode(query)
        );
        self.json_profile("Crossref", url, JSON, |value| {
            let mut out = Vec::new();
            for work in nested(value, &["message", "items"])
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(5)
            {
                let title = work
                    .get("title")
                    .and_then(Value::as_array)
                    .and_then(|titles| text(titles.first()))
                    .unwrap_or_else(|| "Untitled work".into());
                let doi = text(work.get("DOI")).unwrap_or_default();
                let year = nested(work, &["issued", "date-parts", "0", "0"])
                    .and_then(|value| number(Some(value)))
                    .unwrap_or_default();
                let journal = work
                    .get("container-title")
                    .and_then(Value::as_array)
                    .and_then(|titles| text(titles.first()))
                    .unwrap_or_default();
                let authors: Vec<String> = work
                    .get("author")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(4)
                    .map(|author| {
                        format!(
                            "{} {}",
                            text(author.get("given")).unwrap_or_default(),
                            text(author.get("family")).unwrap_or_default()
                        )
                        .trim()
                        .to_string()
                    })
                    .filter(|name| !name.is_empty())
                    .collect();
                let mut publication = finding("Crossref", "publication", &title, doi.clone());
                let mut detail = Vec::new();
                if !authors.is_empty() {
                    detail.push(authors.join(", "));
                }
                if !journal.is_empty() {
                    detail.push(journal);
                }
                if !year.is_empty() {
                    detail.push(year);
                }
                if !detail.is_empty() {
                    publication.detail = Some(detail.join(" / "));
                }
                if !doi.is_empty() {
                    publication.url = Some(format!("https://doi.org/{doi}"));
                }
                out.push(publication);
            }
            out
        })
        .await
    }

    pub(crate) async fn openlibrary(&self, query: &str) -> Outcome {
        let url = format!(
            "https://openlibrary.org/search/authors.json?q={}&limit=5",
            urlencode(query)
        );
        self.json_profile("Open Library", url, JSON, |value| {
            let mut out = Vec::new();
            for author in value
                .get("docs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(5)
            {
                let Some(name) = text(author.get("name")) else {
                    continue;
                };
                let mut profile = finding("Open Library", "person", &name, name.clone());
                let mut detail = Vec::new();
                if let Some(birth) = text(author.get("birth_date")) {
                    detail.push(format!("Born {birth}"));
                }
                if let Some(death) = text(author.get("death_date")) {
                    detail.push(format!("Died {death}"));
                }
                if let Some(works) = number(author.get("work_count")) {
                    detail.push(format!("{works} works"));
                }
                if let Some(work) = text(author.get("top_work")) {
                    detail.push(format!("Top work: {work}"));
                }
                if !detail.is_empty() {
                    profile.detail = Some(detail.join(" / "));
                }
                if let Some(key) = text(author.get("key")) {
                    profile.url = Some(format!("https://openlibrary.org{key}"));
                }
                out.push(profile);
            }
            out
        })
        .await
    }

    pub(crate) async fn gleif(&self, query: &str) -> Outcome {
        let url = format!(
            "https://api.gleif.org/api/v1/lei-records?filter%5Bentity.legalName%5D={}&page%5Bsize%5D=5",
            urlencode(query)
        );
        self.json_profile("GLEIF", url, "application/vnd.api+json", |value| {
            let mut out = Vec::new();
            for record in value
                .get("data")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(5)
            {
                let lei = text(record.get("id")).unwrap_or_default();
                let entity = record
                    .get("attributes")
                    .and_then(|value| value.get("entity"));
                let Some(name) =
                    text(entity.and_then(|entity| nested(entity, &["legalName", "name"])))
                else {
                    continue;
                };
                let mut profile = finding("GLEIF", "organization", &name, lei.clone());
                let mut detail = Vec::new();
                if let Some(status) = nested(record, &["attributes", "registration", "status"])
                    .and_then(|value| text(Some(value)))
                {
                    detail.push(status);
                }
                if let Some(country) = entity
                    .and_then(|entity| nested(entity, &["legalAddress", "country"]))
                    .and_then(|value| text(Some(value)))
                {
                    detail.push(country);
                }
                if let Some(status) = entity
                    .and_then(|entity| nested(entity, &["status"]))
                    .and_then(|value| text(Some(value)))
                {
                    detail.push(status);
                }
                if !detail.is_empty() {
                    profile.detail = Some(detail.join(" / "));
                }
                if !lei.is_empty() {
                    profile.url = Some(format!("https://search.gleif.org/#/record/{lei}"));
                }
                out.push(profile);
                if let Some(lines) = entity
                    .and_then(|entity| nested(entity, &["legalAddress", "addressLines"]))
                    .and_then(Value::as_array)
                {
                    let address: Vec<String> = lines
                        .iter()
                        .filter_map(|line| line.as_str())
                        .filter(|line| !line.trim().is_empty())
                        .map(str::to_string)
                        .collect();
                    if !address.is_empty() {
                        out.push(finding(
                            "GLEIF",
                            "address",
                            "Registered address",
                            address.join(", "),
                        ));
                    }
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn sec_edgar(&self, query: &str) -> Outcome {
        let url = format!(
            "https://efts.sec.gov/LATEST/search-index?q=%22{}%22",
            urlencode(query)
        );
        self.json_profile("SEC EDGAR", url, JSON, |value| {
            let mut out = Vec::new();
            for hit in nested(value, &["hits", "hits"])
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(5)
            {
                let source = hit.get("_source").unwrap_or(hit);
                let names: Vec<String> = source
                    .get("display_names")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|name| name.as_str())
                    .map(str::to_string)
                    .collect();
                let title = names
                    .first()
                    .cloned()
                    .or_else(|| text(source.get("adsh")))
                    .unwrap_or_else(|| "SEC filing".into());
                let form = text(source.get("form_type")).unwrap_or_default();
                let filed = text(source.get("file_date")).unwrap_or_default();
                let mut filing = finding("SEC EDGAR", "filing", &title, form.clone());
                let mut detail = Vec::new();
                if !filed.is_empty() {
                    detail.push(format!("Filed {filed}"));
                }
                if let Some(ciks) = source.get("ciks").and_then(Value::as_array) {
                    let ciks: Vec<String> = ciks
                        .iter()
                        .filter_map(|cik| cik.as_str())
                        .map(str::to_string)
                        .collect();
                    if !ciks.is_empty() {
                        detail.push(format!("CIK {}", ciks.join(", ")));
                    }
                }
                if !detail.is_empty() {
                    filing.detail = Some(detail.join(" / "));
                }
                if let Some(adsh) = text(source.get("adsh")) {
                    filing.url = Some(format!(
                        "https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK={}",
                        urlencode(&adsh)
                    ));
                }
                out.push(filing);
            }
            out
        })
        .await
    }

    /// Australian Business Register search. Accepts an 11 digit ABN or a name.
    pub(crate) async fn abn_lookup(&self, query: &str) -> Outcome {
        let started = Instant::now();
        let digits: String = query.chars().filter(char::is_ascii_digit).collect();
        let url = if digits.len() == 11 {
            format!("https://abr.business.gov.au/ABN/View?abn={digits}")
        } else {
            format!(
                "https://abr.business.gov.au/Search/ResultsActive?SearchText={}",
                urlencode(query)
            )
        };
        match self.get_text(&url).await {
            Ok((html, status)) => {
                let plain = extract::strip_html(&html);
                let findings = if digits.len() == 11 {
                    parse_abn_detail(&plain, &digits, &url)
                } else {
                    parse_abn_results(&html, 8)
                };
                cleaned_outcome("abn", started, status, findings)
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "abn",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failed("abn", &error, started),
        }
    }

    // -----------------------------------------------------------------------
    // Places and addresses
    // -----------------------------------------------------------------------

    /// OpenStreetMap geocoding. Used both as a provider and when an address is
    /// saved, so the linked place record starts with coordinates and components.
    pub async fn geocode(&self, query: &str) -> Option<GeoPlace> {
        let url = format!(
            "https://nominatim.openstreetmap.org/search?q={}&format=jsonv2&addressdetails=1&extratags=1&namedetails=1&limit=1&accept-language=en-AU,en",
            urlencode(query)
        );
        let (value, _) = self.get_json_accept(&url, "application/json").await.ok()?;
        let place = value.as_array()?.first()?;
        Some(parse_geo_place(place))
    }

    pub(crate) async fn nominatim(&self, query: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://nominatim.openstreetmap.org/search?q={}&format=jsonv2&addressdetails=1&extratags=1&namedetails=1&limit=5&accept-language=en-AU,en",
            urlencode(query)
        );
        match self.get_json_accept(&url, JSON).await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                for place in value.as_array().into_iter().flatten().take(5) {
                    let geo = parse_geo_place(place);
                    let label = if geo.name.is_empty() {
                        geo.display_name.clone()
                    } else {
                        geo.name.clone()
                    };
                    let mut address = finding(
                        "OpenStreetMap",
                        "place",
                        "Address",
                        geo.display_name.clone(),
                    );
                    address.detail = Some(geo.category.clone());
                    address.url = geo.osm_url.clone();
                    findings.push(address);
                    let mut coordinates = finding(
                        "OpenStreetMap",
                        "geo",
                        "Coordinates",
                        format!("{}, {}", geo.latitude, geo.longitude),
                    );
                    coordinates.detail = Some(geo.category.clone());
                    coordinates.url = geo.osm_url.clone();
                    findings.push(coordinates);
                    let mut local = finding("OpenStreetMap", "place", "Place", label);
                    local.detail = Some(geo.describe());
                    local.url = geo.osm_url;
                    findings.push(local);
                }
                cleaned_outcome("nominatim", started, status, findings)
            }
            Err(error) => failed("nominatim", &error, started),
        }
    }

    // -----------------------------------------------------------------------
    // Vehicles and crypto
    // -----------------------------------------------------------------------

    pub(crate) async fn vin(&self, query: &str) -> Outcome {
        let vin = query.trim().to_ascii_uppercase();
        if vin.len() != 17 || !vin.chars().all(|c| c.is_ascii_alphanumeric()) {
            return skipped("vin", "not a 17 character VIN");
        }
        let url = format!(
            "https://vpic.nhtsa.dot.gov/api/vehicles/DecodeVinValues/{}?format=json",
            urlencode(&vin)
        );
        let started = Instant::now();
        match self.get_json_accept(&url, JSON).await {
            Ok((value, status)) => {
                let Some(vehicle) = value
                    .get("Results")
                    .and_then(Value::as_array)
                    .and_then(|results| results.first())
                else {
                    return cleaned_outcome("vin", started, status, Vec::new());
                };
                let mut findings = Vec::new();
                let title = format!(
                    "{} {}",
                    text(vehicle.get("Make")).unwrap_or_default(),
                    text(vehicle.get("Model")).unwrap_or_default()
                )
                .trim()
                .to_string();
                let mut profile = finding(
                    "NHTSA VIN",
                    "vehicle",
                    if title.is_empty() { "VIN" } else { &title },
                    vin.clone(),
                );
                let fields = [
                    ("ModelYear", "Model year"),
                    ("VehicleType", "Vehicle type"),
                    ("BodyClass", "Body class"),
                    ("EngineCylinders", "Engine cylinders"),
                    ("DisplacementCC", "Displacement (cc)"),
                    ("FuelTypePrimary", "Fuel"),
                    ("Manufacturer", "Manufacturer"),
                    ("PlantCountry", "Plant country"),
                    ("Series", "Series"),
                    ("Trim", "Trim"),
                ];
                let mut detail = Vec::new();
                for (key, label) in fields {
                    if let Some(value) = text(vehicle.get(key)) {
                        detail.push(format!("{label}: {value}"));
                    }
                }
                if !detail.is_empty() {
                    profile.detail = Some(detail.join(" / "));
                }
                profile.url = Some(format!(
                    "https://vpic.nhtsa.dot.gov/decoder/Decoder/ExportToExcel?VIN={vin}"
                ));
                findings.push(profile);
                if let Some(error) = text(vehicle.get("ErrorText")) {
                    if !error.eq_ignore_ascii_case(
                        "0 - VIN decoded clean. Check Digit (9th position) is correct",
                    ) {
                        findings.push(finding("NHTSA VIN", "note", "Decoder note", error));
                    }
                }
                cleaned_outcome("vin", started, status, findings)
            }
            Err(error) => failed("vin", &error, started),
        }
    }

    pub(crate) async fn ethplorer(&self, address: &str) -> Outcome {
        if !is_eth_address(address) {
            return skipped("ethplorer", "not an Ethereum address");
        }
        let url = format!(
            "https://api.ethplorer.io/getAddressInfo/{}?apiKey=freekey",
            urlencode(address)
        );
        let started = Instant::now();
        match self.get_json_accept(&url, JSON).await {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                let eth = nested(&value, &["ETH", "balance"])
                    .and_then(|value| value.as_f64())
                    .map(|balance| format!("{balance:.6} ETH"));
                let mut profile = finding(
                    "Ethplorer",
                    "crypto",
                    "Ethereum address",
                    address.to_ascii_lowercase(),
                );
                let mut detail = Vec::new();
                if let Some(eth) = eth {
                    detail.push(eth.clone());
                    findings.push(finding("Ethplorer", "balance", "ETH balance", eth));
                }
                if let Some(count) = number(value.get("countTxs")) {
                    detail.push(format!("{count} transactions"));
                }
                profile.detail = Some(detail.join(" / "));
                profile.url = Some(format!("https://ethplorer.io/address/{address}"));
                findings.push(profile);
                for token in value
                    .get("tokens")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(6)
                {
                    let info = token.get("tokenInfo");
                    let symbol = info
                        .and_then(|info| text(info.get("symbol")))
                        .unwrap_or_default();
                    let name = info
                        .and_then(|info| text(info.get("name")))
                        .unwrap_or_default();
                    if symbol.is_empty() && name.is_empty() {
                        continue;
                    }
                    findings.push(finding(
                        "Ethplorer",
                        "token",
                        if name.is_empty() { &symbol } else { &name },
                        format!(
                            "{} tokens held",
                            number(token.get("balance")).unwrap_or_default()
                        ),
                    ));
                }
                cleaned_outcome("ethplorer", started, status, findings)
            }
            Err(error) => failed("ethplorer", &error, started),
        }
    }

    // -----------------------------------------------------------------------
    // Usernames across platforms
    // -----------------------------------------------------------------------

    pub(crate) async fn chess(&self, username: &str) -> Outcome {
        let url = format!(
            "https://api.chess.com/pub/player/{}",
            urlencode(&username.to_ascii_lowercase())
        );
        self.json_profile("Chess.com", url, JSON, |value| {
            let Some(name) = text(value.get("username")) else {
                return Vec::new();
            };
            let mut profile = finding("Chess.com", "profile", "Chess.com", name.clone());
            profile.url = Some(format!("https://www.chess.com/member/{name}"));
            let mut out = vec![profile];
            for (key, label) in [
                ("name", "Real name"),
                ("title", "Title"),
                ("followers", "Followers"),
                ("country", "Country"),
                ("status", "Status"),
            ] {
                if let Some(value) = text(value.get(key)) {
                    out.push(finding("Chess.com", "stats", label, value));
                }
            }
            if let Some(joined) = value.get("joined").and_then(Value::as_i64) {
                out.push(finding("Chess.com", "stats", "Joined", unix_date(joined)));
            }
            out
        })
        .await
    }

    pub(crate) async fn lichess(&self, username: &str) -> Outcome {
        let url = format!("https://lichess.org/api/user/{}", urlencode(username));
        self.json_profile("Lichess", url, JSON, |value| {
            let Some(name) = text(value.get("username")) else {
                return Vec::new();
            };
            let mut profile = finding("Lichess", "profile", "Lichess", name.clone());
            profile.url = Some(format!("https://lichess.org/@/{name}"));
            let mut out = vec![profile];
            for (key, label) in [
                ("title", "Title"),
                ("online", "Online"),
                ("createdAt", "Joined"),
                ("seenAt", "Last seen"),
            ] {
                if let Some(value) = text(value.get(key)) {
                    out.push(finding("Lichess", "stats", label, value));
                }
            }
            for (key, label) in [
                ("realName", "Real name"),
                ("bio", "Bio"),
                ("location", "Location"),
                ("country", "Country"),
                ("fideRating", "FIDE rating"),
            ] {
                if let Some(value) =
                    nested(value, &["profile", key]).and_then(|value| text(Some(value)))
                {
                    out.push(finding("Lichess", "profile", label, value));
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn codewars(&self, username: &str) -> Outcome {
        let url = format!(
            "https://www.codewars.com/api/v1/users/{}",
            urlencode(username)
        );
        self.json_profile("Codewars", url, JSON, |value| {
            let Some(name) = text(value.get("username")) else {
                return Vec::new();
            };
            let mut profile = finding("Codewars", "profile", "Codewars", name.clone());
            profile.url = Some(format!("https://www.codewars.com/users/{name}"));
            let mut out = vec![profile];
            for (key, label) in [
                ("name", "Real name"),
                ("honor", "Honor"),
                ("clan", "Clan"),
                ("leaderboardPosition", "Leaderboard position"),
            ] {
                if let Some(value) = text(value.get(key)) {
                    out.push(finding("Codewars", "stats", label, value));
                }
            }
            if let Some(rank) =
                nested(value, &["ranks", "overall", "name"]).and_then(|value| text(Some(value)))
            {
                out.push(finding("Codewars", "stats", "Overall rank", rank));
            }
            if let Some(skills) = value.get("skills").and_then(Value::as_array) {
                let skills: Vec<String> = skills
                    .iter()
                    .filter_map(|skill| skill.as_str())
                    .map(str::to_string)
                    .collect();
                if !skills.is_empty() {
                    out.push(finding("Codewars", "profile", "Skills", skills.join(", ")));
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn duolingo(&self, username: &str) -> Outcome {
        let url = format!(
            "https://www.duolingo.com/2017-06-30/users?username={}",
            urlencode(username)
        );
        self.json_profile("Duolingo", url, JSON, |value| {
            let Some(user) = value
                .get("users")
                .and_then(Value::as_array)
                .and_then(|users| users.first())
            else {
                return Vec::new();
            };
            let Some(name) = text(user.get("username")) else {
                return Vec::new();
            };
            let mut profile = finding("Duolingo", "profile", "Duolingo", name.clone());
            profile.url = Some(format!("https://www.duolingo.com/profile/{name}"));
            let mut out = vec![profile];
            for (key, label) in [
                ("name", "Display name"),
                ("location", "Location"),
                ("bio", "Bio"),
                ("streak", "Streak"),
                ("totalXp", "Total XP"),
            ] {
                if let Some(value) = text(user.get(key)) {
                    out.push(finding("Duolingo", "stats", label, value));
                }
            }
            if let Some(picture) = text(user.get("picture")) {
                let mut image = finding("Duolingo", "photo", "Profile picture", picture.clone());
                image.url = Some(picture);
                out.push(image);
            }
            out
        })
        .await
    }

    pub(crate) async fn minecraft(&self, username: &str) -> Outcome {
        let url = format!(
            "https://api.mojang.com/users/profiles/minecraft/{}",
            urlencode(username)
        );
        self.json_profile("Minecraft", url, JSON, |value| {
            let Some(name) = text(value.get("name")) else {
                return Vec::new();
            };
            let id = text(value.get("id")).unwrap_or_default();
            let mut profile = finding("Minecraft", "profile", "Minecraft", name.clone());
            if !id.is_empty() {
                profile.url = Some(format!("https://namemc.com/profile/{id}"));
                profile.detail = Some(format!("UUID {id}"));
            }
            let mut out = vec![profile];
            if !id.is_empty() {
                let mut image = finding(
                    "Minecraft",
                    "photo",
                    "Skin avatar",
                    format!("https://crafatar.com/avatars/{id}?size=128&overlay"),
                );
                image.url = Some(format!(
                    "https://crafatar.com/avatars/{id}?size=128&overlay"
                ));
                out.push(image);
            }
            out
        })
        .await
    }

    pub(crate) async fn pypi(&self, username: &str) -> Outcome {
        let started = Instant::now();
        let url = format!("https://pypi.org/user/{}/", urlencode(username));
        match self.get_text(&url).await {
            Ok((html, status)) => {
                let title = extract::html_title(&html).unwrap_or_default();
                let mut findings = Vec::new();
                if !title.is_empty() && !title.to_ascii_lowercase().contains("page not found") {
                    let mut profile = finding("PyPI", "profile", "PyPI", title.clone());
                    profile.url = Some(url);
                    findings.push(profile);
                }
                cleaned_outcome("pypi", started, status, findings)
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "pypi",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failed("pypi", &error, started),
        }
    }

    pub(crate) async fn lemmy(&self, username: &str) -> Outcome {
        let url = format!(
            "https://lemmy.world/api/v3/user?username={}",
            urlencode(username)
        );
        self.json_profile("Lemmy", url, JSON, |value| {
            let Some(user) = nested(value, &["user_view", "user"]) else {
                return Vec::new();
            };
            let Some(name) = text(user.get("name")) else {
                return Vec::new();
            };
            let mut profile = finding("Lemmy", "profile", "Lemmy", format!("@{name}@lemmy.world"));
            profile.url = Some(format!("https://lemmy.world/u/{name}"));
            let mut out = vec![profile];
            for (key, label) in [
                ("display_name", "Display name"),
                ("bio", "Bio"),
                ("published", "Joined"),
            ] {
                if let Some(value) = text(user.get(key)) {
                    out.push(finding("Lemmy", "profile", label, value));
                }
            }
            for (key, label) in [("post_count", "Posts"), ("comment_count", "Comments")] {
                if let Some(value) =
                    nested(value, &["counts", key]).and_then(|value| number(Some(value)))
                {
                    out.push(finding("Lemmy", "stats", label, value));
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn roblox(&self, username: &str) -> Outcome {
        let started = Instant::now();
        let url = "https://users.roblox.com/v1/usernames/users";
        match self
            .post_json(
                url,
                json!({ "usernames": [username], "excludeBannedUsers": false }),
            )
            .await
        {
            Ok((value, status)) => {
                let mut findings = Vec::new();
                for user in value
                    .get("data")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(3)
                {
                    let Some(name) = text(user.get("name")) else {
                        continue;
                    };
                    let mut profile = finding("Roblox", "profile", "Roblox", name.clone());
                    profile.url = Some(format!(
                        "https://www.roblox.com/users/{}/profile",
                        text(user.get("id")).unwrap_or_default()
                    ));
                    if let Some(display) = text(user.get("displayName")) {
                        profile.detail = Some(display);
                    }
                    findings.push(profile);
                }
                cleaned_outcome("roblox", started, status, findings)
            }
            Err(error) => failed("roblox", &error, started),
        }
    }

    // -----------------------------------------------------------------------
    // Network and contact
    // -----------------------------------------------------------------------

    pub(crate) async fn internetdb(&self, ip: &str) -> Outcome {
        let url = format!("https://internetdb.shodan.io/{}", urlencode(ip));
        self.json_profile("InternetDB", url, JSON, |value| {
            let mut out = Vec::new();
            if let Some(ports) = value.get("ports").and_then(Value::as_array) {
                let ports: Vec<String> =
                    ports.iter().filter_map(|port| number(Some(port))).collect();
                if !ports.is_empty() {
                    out.push(finding(
                        "InternetDB",
                        "ports",
                        "Open ports",
                        ports.join(", "),
                    ));
                }
            }
            for (key, label) in [
                ("hostnames", "Hostnames"),
                ("cpes", "Software"),
                ("tags", "Tags"),
                ("vulns", "Vulnerabilities"),
            ] {
                if let Some(values) = value.get(key).and_then(Value::as_array) {
                    let values: Vec<String> = values
                        .iter()
                        .filter_map(|value| value.as_str())
                        .map(str::to_string)
                        .collect();
                    if !values.is_empty() {
                        out.push(finding("InternetDB", "network", label, values.join(", ")));
                    }
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn ipapi(&self, ip: &str) -> Outcome {
        let url = format!("https://ipapi.co/{}/json/", urlencode(ip));
        self.json_profile("ipapi.co", url, JSON, |value| {
            if value.get("error").and_then(Value::as_bool) == Some(true) {
                return Vec::new();
            }
            let mut out = Vec::new();
            for (key, label) in [
                ("city", "City"),
                ("region", "Region"),
                ("country_name", "Country"),
                ("postal", "Postcode"),
                ("latitude", "Latitude"),
                ("longitude", "Longitude"),
                ("org", "Organisation"),
                ("asn", "ASN"),
                ("timezone", "Timezone"),
                ("currency", "Currency"),
            ] {
                if let Some(value) = text(value.get(key)) {
                    out.push(finding("ipapi.co", "network", label, value));
                }
            }
            out
        })
        .await
    }

    pub(crate) async fn hostsearch(&self, domain: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://api.hackertarget.com/hostsearch/?q={}",
            urlencode(domain)
        );
        match self.get_text(&url).await {
            Ok((body, status)) => {
                let mut findings = Vec::new();
                for line in body.lines().take(40) {
                    let Some((host, address)) = line.split_once(',') else {
                        continue;
                    };
                    if host.trim().is_empty() || !host.contains('.') {
                        continue;
                    }
                    let mut finding =
                        finding("HackerTarget", "host", "Hostname", host.trim().to_string());
                    finding.detail = Some(address.trim().to_string());
                    findings.push(finding);
                }
                cleaned_outcome("hostsearch", started, status, findings)
            }
            Err(error) => failed("hostsearch", &error, started),
        }
    }

    pub(crate) async fn pgp_key(&self, email: &str) -> Outcome {
        let started = Instant::now();
        let url = format!(
            "https://keys.openpgp.org/vks/v1/by-email/{}",
            urlencode(email)
        );
        match self.get_text(&url).await {
            Ok((body, status)) => {
                let mut findings = Vec::new();
                if body.contains("BEGIN PGP PUBLIC KEY BLOCK") {
                    let mut key = finding("OpenPGP", "pgp_key", "PGP public key", email);
                    key.detail = Some("Published on keys.openpgp.org".into());
                    key.url = Some(format!(
                        "https://keys.openpgp.org/search?q={}",
                        urlencode(email)
                    ));
                    findings.push(key);
                }
                cleaned_outcome("pgp", started, status, findings)
            }
            Err(FetchError::Status(404)) => Outcome {
                attempts: vec![Attempt::new(
                    "pgp",
                    "empty",
                    elapsed_ms(started),
                    0,
                    Some(404),
                    None,
                )],
                ..Outcome::default()
            },
            Err(error) => failed("pgp", &error, started),
        }
    }

    /// Offline Australian phone enrichment: number type and state from the
    /// national numbering plan. Works without any third-party lookup.
    pub(crate) async fn au_phone(&self, query: &str) -> Outcome {
        let started = Instant::now();
        let Ok(number) = phonenumber::parse(None, query) else {
            return skipped("au-phone", "not a parsable phone number");
        };
        if number.code().value() != 61 {
            return skipped("au-phone", "not an Australian number");
        }
        let national = number.national().to_string().replace([' ', '(', ')'], "");
        let (kind, state) = australian_number_region(&national);
        let mut findings = vec![
            finding("AU numbering", "phone", "Number type", kind),
            finding("AU numbering", "phone", "State or territory", state),
            finding(
                "AU numbering",
                "phone",
                "E.164",
                number.format().mode(phonenumber::Mode::E164).to_string(),
            ),
        ];
        if !number.is_valid() {
            findings.push(finding(
                "AU numbering",
                "note",
                "Validation",
                "Not a valid Australian number",
            ));
        }
        cleaned_outcome("au-phone", started, 200, findings)
    }
}

fn parse_geo_place(place: &Value) -> GeoPlace {
    let address = place.get("address");
    let component = |key: &str| -> String {
        address
            .and_then(|address| address.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let name = text(place.get("name"))
        .or_else(|| nested(place, &["namedetails", "name"]).and_then(|value| text(Some(value))))
        .unwrap_or_default();
    let class = text(place.get("class")).unwrap_or_default();
    let kind = text(place.get("type")).unwrap_or_default();
    let latitude = text(place.get("lat")).unwrap_or_default();
    let longitude = text(place.get("lon")).unwrap_or_default();
    let osm_type = text(place.get("osm_type")).unwrap_or_default();
    let osm_id = number(place.get("osm_id")).unwrap_or_default();
    let osm_url = if osm_type.is_empty() || osm_id.is_empty() {
        None
    } else {
        Some(format!("https://www.openstreetmap.org/{osm_type}/{osm_id}"))
    };
    GeoPlace {
        name,
        display_name: text(place.get("display_name")).unwrap_or_default(),
        category: if class.is_empty() || kind.is_empty() {
            String::new()
        } else {
            format!("{class} / {kind}")
        },
        latitude,
        longitude,
        street: {
            let road = component("road");
            let house = component("house_number");
            format!("{house} {road}").trim().to_string()
        },
        suburb: component("suburb"),
        city: {
            let city = component("city");
            if city.is_empty() {
                let town = component("town");
                if town.is_empty() {
                    component("village")
                } else {
                    town
                }
            } else {
                city
            }
        },
        region: component("state"),
        country: component("country"),
        postcode: component("postcode"),
        osm_url,
    }
}

impl GeoPlace {
    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if !self.category.is_empty() {
            parts.push(self.category.clone());
        }
        if !self.city.is_empty() {
            parts.push(self.city.clone());
        }
        if !self.region.is_empty() {
            parts.push(self.region.clone());
        }
        if !self.country.is_empty() {
            parts.push(self.country.clone());
        }
        parts.join(" / ")
    }
}

fn is_eth_address(address: &str) -> bool {
    let address = address.trim();
    address.len() == 42
        && address.starts_with("0x")
        && address[2..].chars().all(|c| c.is_ascii_hexdigit())
}

fn unix_date(seconds: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(seconds)
        .map(|date| date.date().to_string())
        .unwrap_or_else(|_| seconds.to_string())
}

fn australian_number_region(national: &str) -> (&'static str, &'static str) {
    if national.starts_with('4') {
        return ("Mobile", "Australia (mobile)");
    }
    if national.starts_with('1') && national.len() >= 6 {
        return ("Special service", "Australia");
    }
    let area = national.get(..2).unwrap_or_default();
    match area {
        "02" => (
            "Landline",
            "New South Wales or Australian Capital Territory",
        ),
        "03" => ("Landline", "Victoria or Tasmania"),
        "07" => ("Landline", "Queensland"),
        "08" => (
            "Landline",
            "South Australia, Western Australia or Northern Territory",
        ),
        _ => ("Unknown", "Australia"),
    }
}

/// Pull ABN search result rows out of the public ABR HTML. Each result is a
/// table row with the ABN link, status, entity name, type and location.
fn parse_abn_results(html: &str, limit: usize) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in html.split("<tr").skip(1) {
        if findings.len() >= limit {
            break;
        }
        let Some(marker) = row.find("/ABN/View?abn=") else {
            continue;
        };
        let digits: String = row[marker + "/ABN/View?abn=".len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if digits.len() != 11 || !seen.insert(digits.clone()) {
            continue;
        }
        let cells = table_cells(row);
        let name = cells.get(1).cloned().unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let status = cells
            .first()
            .map(|cell| {
                cell.replace(&format_abn(&digits), "")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let kind = cells.get(2).cloned().unwrap_or_default();
        let location = cells.get(3).cloned().unwrap_or_default();
        let mut detail = Vec::new();
        if !kind.is_empty() {
            detail.push(kind);
        }
        if !location.is_empty() {
            detail.push(location);
        }
        if !status.is_empty() {
            detail.push(status);
        }
        let mut record = finding("ABN Lookup", "organization", &name, format_abn(&digits));
        if !detail.is_empty() {
            record.detail = Some(detail.join(" / "));
        }
        record.url = Some(format!("https://abr.business.gov.au/ABN/View?abn={digits}"));
        findings.push(record);
    }
    findings
}

fn format_abn(abn: &str) -> String {
    let digits: String = abn.chars().filter(char::is_ascii_digit).collect();
    if digits.len() == 11 {
        format!(
            "{} {} {} {}",
            &digits[0..2],
            &digits[2..5],
            &digits[5..8],
            &digits[8..11]
        )
    } else {
        digits
    }
}

/// Text of every table cell in a row, with tags removed and whitespace
/// collapsed. The ABR result table puts the ABN and status in the first cell,
/// the entity name in the second and the type and location after it.
fn table_cells(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut rest = row;
    while let Some(start) = rest.find("<td") {
        let Some(open) = rest[start..].find('>') else {
            break;
        };
        let body_start = start + open + 1;
        let body = &rest[body_start..];
        let Some(end) = body.find("</td>") else {
            break;
        };
        let text = extract::strip_html(&body[..end])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        cells.push(text);
        rest = &body[end + 5..];
    }
    cells
}

fn labelled(plain: &str, label: &str, stops: &[&str]) -> Option<String> {
    let start = plain.find(label)? + label.len();
    let rest = &plain[start..];
    let end = stops
        .iter()
        .filter_map(|stop| rest.find(stop))
        .min()
        .unwrap_or(rest.len().min(180));
    let value = rest[..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| c == ':' || c.is_whitespace())
        .to_string();
    (!value.is_empty()).then_some(value)
}

/// Parse the single-ABN details page. The public page prints labels such as
/// "Entity name:", "ABN status:" and "Entity type:" in running text.
fn parse_abn_detail(plain: &str, abn: &str, url: &str) -> Vec<Finding> {
    let stops = [
        "ABN status:",
        "Entity type:",
        "Goods & Services Tax",
        "Main business location:",
        "ABN:",
    ];
    let name = labelled(plain, "Entity name:", &stops).unwrap_or_default();
    let status = labelled(
        plain,
        "ABN status:",
        &[
            "Entity type:",
            "Goods & Services Tax",
            "Main business location:",
            "ABN:",
        ],
    );
    let entity_type = labelled(
        plain,
        "Entity type:",
        &["Goods & Services Tax", "Main business location:", "ABN:"],
    );
    let gst = labelled(
        plain,
        "Goods & Services Tax (GST):",
        &["Main business location:", "ABN:"],
    );
    let location = labelled(
        plain,
        "Main business location:",
        &[
            "ABN:",
            "Deductible gift recipients",
            "Charitable tax concessions",
        ],
    );

    if name.is_empty() && entity_type.is_none() && status.is_none() {
        return Vec::new();
    }
    let display = name.clone();
    let mut profile = finding(
        "ABN Lookup",
        "organization",
        if display.is_empty() {
            "ABN record"
        } else {
            &display
        },
        format_abn(abn),
    );
    let mut detail = Vec::new();
    if let Some(status) = &status {
        detail.push(status.clone());
    }
    if let Some(entity_type) = &entity_type {
        detail.push(entity_type.clone());
    }
    if let Some(gst) = &gst {
        detail.push(format!("GST {gst}"));
    }
    if !detail.is_empty() {
        profile.detail = Some(detail.join(" / "));
    }
    profile.url = Some(url.to_string());
    let mut findings = vec![profile];
    if let Some(location) = location {
        let mut place = finding("ABN Lookup", "address", "Main business location", location);
        place.url = Some(url.to_string());
        findings.push(place);
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_abn_search_rows_with_entity_names() {
        let html = r#"
        <table><tbody>
        <tr><td><a href="/ABN/View?abn=69170881763"> 69 170 881 763 </a><br/><span class="active">Active</span></td>
        <td>APPLE</td><td>Trading Name</td><td>NSW 2000</td></tr>
        <tr><td><a href="/ABN/View?abn=53102443916"> 53 102 443 916 </a><br/><span class="active">Active</span></td>
        <td>ATLASSIAN PTY LTD</td><td>Australian Private Company</td><td>NSW 2000</td></tr>
        </tbody></table>"#;
        let findings = parse_abn_results(html, 8);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].title, "APPLE");
        assert_eq!(findings[0].value, "69 170 881 763");
        assert!(findings[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("Trading Name"));
        assert_eq!(findings[1].title, "ATLASSIAN PTY LTD");
    }

    #[test]
    fn parses_abn_detail_labels() {
        let plain = "ABN Lookup Entity name: ATLASSIAN PTY LTD ABN status: Active from 08 Oct 2002 \
                     Entity type: Australian Private Company Goods & Services Tax (GST): Registered \
                     from 08 Oct 2002 Main business location: 341 GEORGE ST SYDNEY NSW 2000";
        let findings = parse_abn_detail(plain, "53102443916", "https://example.test");
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].title, "ATLASSIAN PTY LTD");
        assert_eq!(findings[0].value, "53 102 443 916");
        assert!(findings[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("Australian Private Company"));
        assert!(findings[1].value.contains("341 GEORGE ST"));
    }
}
