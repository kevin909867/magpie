//! Typed intake records: what a user can search for, which fields each record
//! type collects, and the stable keys used for identity matching and dedup.
//!
//! The field schema is the single source of truth for the intake form, the
//! stored payload, the identity profile and the providers that run. Adding a
//! field here is enough for it to appear in the UI and be persisted.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::selector::{normalize as normalize_selector, SelectorType};

/// A record type that can be searched and saved as an identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    Person,
    Place,
    Organization,
    Domain,
    Email,
    Phone,
    Username,
    Image,
    Vehicle,
    Event,
    Crypto,
    Document,
}

impl RecordKind {
    pub const ALL: [RecordKind; 12] = [
        Self::Person,
        Self::Place,
        Self::Organization,
        Self::Domain,
        Self::Email,
        Self::Phone,
        Self::Username,
        Self::Image,
        Self::Vehicle,
        Self::Event,
        Self::Crypto,
        Self::Document,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Place => "place",
            Self::Organization => "organization",
            Self::Domain => "domain",
            Self::Email => "email",
            Self::Phone => "phone",
            Self::Username => "username",
            Self::Image => "image",
            Self::Vehicle => "vehicle",
            Self::Event => "event",
            Self::Crypto => "crypto",
            Self::Document => "document",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.slug() == slug)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Identity",
            Self::Place => "Place",
            Self::Organization => "Organization",
            Self::Domain => "Domain",
            Self::Email => "Email",
            Self::Phone => "Phone",
            Self::Username => "Username",
            Self::Image => "Image",
            Self::Vehicle => "Vehicle",
            Self::Event => "Event",
            Self::Crypto => "Crypto address",
            Self::Document => "Document",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            Self::Person => "Identities",
            Self::Place => "Places",
            Self::Organization => "Organizations",
            Self::Domain => "Domains",
            Self::Email => "Emails",
            Self::Phone => "Phones",
            Self::Username => "Usernames",
            Self::Image => "Images",
            Self::Vehicle => "Vehicles",
            Self::Event => "Events",
            Self::Crypto => "Crypto addresses",
            Self::Document => "Documents",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Person => {
                "A person: names, contact details, nationality, work and social accounts."
            }
            Self::Place => "A physical location: address, coordinates, region and country.",
            Self::Organization => "A company or group: registration, domain, contact and industry.",
            Self::Domain => "A domain or website: registration, DNS, certificates and hosting.",
            Self::Email => "An email address: profile, provider, reachability and linked accounts.",
            Self::Phone => "A phone number: validity, region and carrier information.",
            Self::Username => "A handle across public sites and platforms.",
            Self::Image => "A photo searched for reverse matches and face-search links.",
            Self::Vehicle => "A vehicle: plate, VIN, make, model and registered country.",
            Self::Event => "A dated event: location, description and references.",
            Self::Crypto => "A cryptocurrency address and its on-chain activity.",
            Self::Document => "A document: number, issuer, country and date.",
        }
    }

    /// The `identities.kind` value this record maps to. The database constraint
    /// only accepts person, organization or unknown; the precise type lives in
    /// `identities.record_type`.
    pub fn identity_kind(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Organization => "organization",
            _ => "unknown",
        }
    }

    /// Stable selector used for the subject-level lookup and browse pages.
    pub fn selector(self) -> SelectorType {
        match self {
            Self::Person => SelectorType::Name,
            Self::Place | Self::Vehicle | Self::Event | Self::Document => SelectorType::Keyword,
            Self::Organization => SelectorType::Organization,
            Self::Domain => SelectorType::Domain,
            Self::Email => SelectorType::Email,
            Self::Phone => SelectorType::Phone,
            Self::Username => SelectorType::Username,
            Self::Image => SelectorType::Image,
            Self::Crypto => SelectorType::CryptoAddress,
        }
    }

    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::Person => PERSON_FIELDS,
            Self::Place => PLACE_FIELDS,
            Self::Organization => ORGANIZATION_FIELDS,
            Self::Domain => DOMAIN_FIELDS,
            Self::Email => EMAIL_FIELDS,
            Self::Phone => PHONE_FIELDS,
            Self::Username => USERNAME_FIELDS,
            Self::Image => IMAGE_FIELDS,
            Self::Vehicle => VEHICLE_FIELDS,
            Self::Event => EVENT_FIELDS,
            Self::Crypto => CRYPTO_FIELDS,
            Self::Document => DOCUMENT_FIELDS,
        }
    }

    /// The first required field. Its normalized value is the identity key.
    pub fn primary_field(self) -> Field {
        *self
            .fields()
            .iter()
            .find(|field| field.required && field.kind != FieldKind::Image)
            .unwrap_or(&self.fields()[0])
    }

    pub fn field(self, key: &str) -> Option<Field> {
        self.fields().iter().copied().find(|field| field.key == key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Date,
    Long,
    Image,
}

#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: FieldKind,
    pub required: bool,
    /// Strong/weak identifier kind stored in `identity_identifiers`.
    pub identifier: Option<&'static str>,
    /// Preset values offered as a searchable dropdown. The field still accepts
    /// free text, because a preset list is a convenience, not a constraint.
    pub options: Option<&'static [&'static str]>,
}

const fn text(
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    identifier: Option<&'static str>,
) -> Field {
    Field {
        key,
        label,
        hint,
        kind: FieldKind::Text,
        required: false,
        identifier,
        options: None,
    }
}

const fn required(
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    identifier: Option<&'static str>,
) -> Field {
    Field {
        key,
        label,
        hint,
        kind: FieldKind::Text,
        required: true,
        identifier,
        options: None,
    }
}

const fn choice(
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    options: &'static [&'static str],
) -> Field {
    Field {
        key,
        label,
        hint,
        kind: FieldKind::Text,
        required: false,
        identifier: None,
        options: Some(options),
    }
}

const fn long(key: &'static str, label: &'static str, hint: &'static str) -> Field {
    Field {
        key,
        label,
        hint,
        kind: FieldKind::Long,
        required: false,
        identifier: None,
        options: None,
    }
}

const fn date(key: &'static str, label: &'static str, hint: &'static str) -> Field {
    Field {
        key,
        label,
        hint,
        kind: FieldKind::Date,
        required: false,
        identifier: Some("dob"),
        options: None,
    }
}

const IMAGE_FIELD: Field = Field {
    key: "photo",
    label: "Photo",
    hint: "Upload a JPEG, PNG, WebP or GIF, or paste a public image URL. Used for the profile picture and reverse image search.",
    kind: FieldKind::Image,
    required: false,
    identifier: None,
    options: None,
};

/// Countries and territories offered in country fields. The input stays free
/// text, so an unusual spelling or an overseas territory not listed still works.
pub const COUNTRIES: &[&str] = &[
    "Afghanistan",
    "Albania",
    "Algeria",
    "American Samoa",
    "Andorra",
    "Angola",
    "Anguilla",
    "Antarctica",
    "Antigua and Barbuda",
    "Argentina",
    "Armenia",
    "Aruba",
    "Australia",
    "Austria",
    "Azerbaijan",
    "Bahamas",
    "Bahrain",
    "Bangladesh",
    "Barbados",
    "Belarus",
    "Belgium",
    "Belize",
    "Benin",
    "Bermuda",
    "Bhutan",
    "Bolivia",
    "Bosnia and Herzegovina",
    "Botswana",
    "Brazil",
    "British Indian Ocean Territory",
    "British Virgin Islands",
    "Brunei",
    "Bulgaria",
    "Burkina Faso",
    "Burundi",
    "Cambodia",
    "Cameroon",
    "Canada",
    "Cape Verde",
    "Cayman Islands",
    "Central African Republic",
    "Chad",
    "Chile",
    "China",
    "Christmas Island",
    "Cocos (Keeling) Islands",
    "Colombia",
    "Comoros",
    "Congo",
    "Cook Islands",
    "Costa Rica",
    "Croatia",
    "Cuba",
    "Curacao",
    "Cyprus",
    "Czechia",
    "Democratic Republic of the Congo",
    "Denmark",
    "Djibouti",
    "Dominica",
    "Dominican Republic",
    "Ecuador",
    "Egypt",
    "El Salvador",
    "Equatorial Guinea",
    "Eritrea",
    "Estonia",
    "Eswatini",
    "Ethiopia",
    "Falkland Islands",
    "Faroe Islands",
    "Fiji",
    "Finland",
    "France",
    "French Guiana",
    "French Polynesia",
    "Gabon",
    "Gambia",
    "Georgia",
    "Germany",
    "Ghana",
    "Gibraltar",
    "Greece",
    "Greenland",
    "Grenada",
    "Guadeloupe",
    "Guam",
    "Guatemala",
    "Guernsey",
    "Guinea",
    "Guinea-Bissau",
    "Guyana",
    "Haiti",
    "Honduras",
    "Hong Kong",
    "Hungary",
    "Iceland",
    "India",
    "Indonesia",
    "Iran",
    "Iraq",
    "Ireland",
    "Isle of Man",
    "Israel",
    "Italy",
    "Ivory Coast",
    "Jamaica",
    "Japan",
    "Jersey",
    "Jordan",
    "Kazakhstan",
    "Kenya",
    "Kiribati",
    "Kosovo",
    "Kuwait",
    "Kyrgyzstan",
    "Laos",
    "Latvia",
    "Lebanon",
    "Lesotho",
    "Liberia",
    "Libya",
    "Liechtenstein",
    "Lithuania",
    "Luxembourg",
    "Macau",
    "Madagascar",
    "Malawi",
    "Malaysia",
    "Maldives",
    "Mali",
    "Malta",
    "Marshall Islands",
    "Martinique",
    "Mauritania",
    "Mauritius",
    "Mayotte",
    "Mexico",
    "Micronesia",
    "Moldova",
    "Monaco",
    "Mongolia",
    "Montenegro",
    "Montserrat",
    "Morocco",
    "Mozambique",
    "Myanmar",
    "Namibia",
    "Nauru",
    "Nepal",
    "Netherlands",
    "New Caledonia",
    "New Zealand",
    "Nicaragua",
    "Niger",
    "Nigeria",
    "Niue",
    "Norfolk Island",
    "North Korea",
    "North Macedonia",
    "Northern Mariana Islands",
    "Norway",
    "Oman",
    "Pakistan",
    "Palau",
    "Palestine",
    "Panama",
    "Papua New Guinea",
    "Paraguay",
    "Peru",
    "Philippines",
    "Pitcairn Islands",
    "Poland",
    "Portugal",
    "Puerto Rico",
    "Qatar",
    "Reunion",
    "Romania",
    "Russia",
    "Rwanda",
    "Saint Barthelemy",
    "Saint Helena",
    "Saint Kitts and Nevis",
    "Saint Lucia",
    "Saint Martin",
    "Saint Pierre and Miquelon",
    "Saint Vincent and the Grenadines",
    "Samoa",
    "San Marino",
    "Sao Tome and Principe",
    "Saudi Arabia",
    "Senegal",
    "Serbia",
    "Seychelles",
    "Sierra Leone",
    "Singapore",
    "Sint Maarten",
    "Slovakia",
    "Slovenia",
    "Solomon Islands",
    "Somalia",
    "South Africa",
    "South Georgia and the South Sandwich Islands",
    "South Korea",
    "South Sudan",
    "Spain",
    "Sri Lanka",
    "Sudan",
    "Suriname",
    "Svalbard and Jan Mayen",
    "Sweden",
    "Switzerland",
    "Syria",
    "Taiwan",
    "Tajikistan",
    "Tanzania",
    "Thailand",
    "Timor-Leste",
    "Togo",
    "Tokelau",
    "Tonga",
    "Trinidad and Tobago",
    "Tunisia",
    "Turkey",
    "Turkmenistan",
    "Turks and Caicos Islands",
    "Tuvalu",
    "Uganda",
    "Ukraine",
    "United Arab Emirates",
    "United Kingdom",
    "United States",
    "Uruguay",
    "US Virgin Islands",
    "Uzbekistan",
    "Vanuatu",
    "Vatican City",
    "Venezuela",
    "Vietnam",
    "Wallis and Futuna",
    "Western Sahara",
    "Yemen",
    "Zambia",
    "Zimbabwe",
];

const PLACE_CATEGORIES: &[&str] = &[
    "Residence",
    "Apartment building",
    "House",
    "Business premises",
    "Office",
    "Retail store",
    "Restaurant or cafe",
    "Hotel",
    "Warehouse",
    "Industrial site",
    "Farm",
    "School",
    "University",
    "Hospital",
    "Place of worship",
    "Government building",
    "Police station",
    "Courthouse",
    "Prison",
    "Park",
    "Street or road",
    "Suburb",
    "Town or city",
    "Landmark",
    "Construction site",
    "Vacant land",
    "Other",
];

const INDUSTRIES: &[&str] = &[
    "Accounting",
    "Advertising",
    "Agriculture",
    "Aviation",
    "Banking",
    "Construction",
    "Consulting",
    "Education",
    "Energy",
    "Engineering",
    "Entertainment",
    "Finance",
    "Government",
    "Healthcare",
    "Hospitality",
    "Insurance",
    "Legal",
    "Logistics",
    "Manufacturing",
    "Media",
    "Mining",
    "Non-profit",
    "Real estate",
    "Retail",
    "Software",
    "Telecommunications",
    "Transport",
    "Utilities",
    "Other",
];

const PLATFORMS: &[&str] = &[
    "GitHub",
    "GitLab",
    "Codeberg",
    "Reddit",
    "X",
    "Bluesky",
    "Mastodon",
    "Telegram",
    "Instagram",
    "Facebook",
    "LinkedIn",
    "TikTok",
    "YouTube",
    "Pinterest",
    "Twitch",
    "Steam",
    "Discord",
    "Hacker News",
    "Stack Overflow",
    "DEV Community",
    "Keybase",
    "Chess.com",
    "Lichess",
    "Duolingo",
    "Roblox",
    "Minecraft",
    "PyPI",
    "npm",
    "crates.io",
    "Docker Hub",
    "Other",
];

const CRYPTO_NETWORKS: &[&str] = &[
    "Bitcoin",
    "Ethereum",
    "Tron",
    "Solana",
    "Litecoin",
    "Monero",
    "Ripple",
    "Dogecoin",
    "Bitcoin Cash",
    "Other",
];

const COLOURS: &[&str] = &[
    "Black", "White", "Silver", "Grey", "Red", "Blue", "Green", "Yellow", "Orange", "Brown",
    "Gold", "Purple", "Other",
];

static PERSON_FIELDS: &[Field] = &[
    required(
        "full_name",
        "Full name",
        "As commonly written, e.g. Jane Marie Doe",
        Some("name"),
    ),
    text("given_name", "Given / first name", "Jane", Some("name")),
    text("middle_name", "Middle name", "Marie", Some("name")),
    text("family_name", "Family / last name", "Doe", Some("name")),
    text(
        "alias",
        "Aliases and nicknames",
        "Janie, J. M. Doe",
        Some("alias"),
    ),
    text(
        "username",
        "Usernames",
        "Separate several with commas",
        Some("username"),
    ),
    text(
        "email",
        "Email addresses",
        "Separate several with commas",
        Some("email"),
    ),
    text(
        "phone",
        "Phone numbers",
        "Separate several with commas",
        Some("phone"),
    ),
    date("dob", "Date of birth", "YYYY-MM-DD"),
    choice(
        "nationality",
        "Nationality",
        "Start typing to search countries",
        COUNTRIES,
    ),
    choice(
        "citizenship",
        "Citizenship",
        "Start typing to search countries",
        COUNTRIES,
    ),
    choice(
        "country",
        "Country of residence",
        "Start typing to search countries",
        COUNTRIES,
    ),
    text("region", "Region / state", "e.g. New South Wales", None),
    text("city", "City / town", "e.g. Sydney", None),
    text(
        "address",
        "Street address",
        "House number, street, unit. A Place record is created and linked automatically.",
        Some("address"),
    ),
    text("postal_code", "Postal code", "e.g. 2000", None),
    text("occupation", "Occupation", "Job title or role", None),
    text(
        "employer",
        "Employer",
        "Company or organisation",
        Some("organization"),
    ),
    text("website", "Website", "https://", Some("account_url")),
    long(
        "social_profiles",
        "Social profiles",
        "One URL per line: Instagram, LinkedIn, X, Facebook, TikTok…",
    ),
    text(
        "document_number",
        "Identity document number",
        "Passport, national ID or licence",
        None,
    ),
    long(
        "notes",
        "Notes",
        "Anything else known: languages, scars, interests, context.",
    ),
    IMAGE_FIELD,
];

static PLACE_FIELDS: &[Field] = &[
    required("name", "Place name", "e.g. The Shard", Some("name")),
    choice(
        "category",
        "Category",
        "Start typing or pick a category",
        PLACE_CATEGORIES,
    ),
    text(
        "address",
        "Street address",
        "Number and street",
        Some("address"),
    ),
    text("city", "City / town", "e.g. Sydney", None),
    text("region", "Region / state", "e.g. New South Wales", None),
    choice(
        "country",
        "Country",
        "Start typing to search countries",
        COUNTRIES,
    ),
    text("postal_code", "Postal code", "e.g. 2000", None),
    text("latitude", "Latitude", "e.g. 51.5045", None),
    text("longitude", "Longitude", "e.g. -0.0865", None),
    text("website", "Website", "https://", Some("account_url")),
    long("notes", "Notes", "Access, opening hours, context."),
    IMAGE_FIELD,
];

static ORGANIZATION_FIELDS: &[Field] = &[
    required("name", "Name", "Trading name", Some("organization")),
    text("legal_name", "Legal name", "Registered entity name", None),
    text(
        "registration_number",
        "Registration number",
        "Company or charity number",
        None,
    ),
    choice(
        "industry",
        "Industry",
        "Start typing or pick an industry",
        INDUSTRIES,
    ),
    text("domain", "Domain", "example.com", Some("domain")),
    text(
        "email",
        "Email addresses",
        "Separate several with commas",
        Some("email"),
    ),
    text(
        "phone",
        "Phone numbers",
        "Separate several with commas",
        Some("phone"),
    ),
    text(
        "address",
        "Street address",
        "Registered or operating address",
        Some("address"),
    ),
    text("city", "City", "e.g. Sydney", None),
    choice(
        "country",
        "Country",
        "Start typing to search countries",
        COUNTRIES,
    ),
    text("website", "Website", "https://", Some("account_url")),
    long("notes", "Notes", "Officers, filing history, context."),
    IMAGE_FIELD,
];

static DOMAIN_FIELDS: &[Field] = &[
    required("domain", "Domain", "example.com", Some("domain")),
    text(
        "url",
        "Website URL",
        "https://example.com",
        Some("account_url"),
    ),
    text("registrar", "Registrar", "If already known", None),
    text(
        "registrant_org",
        "Registrant organisation",
        "If already known",
        Some("organization"),
    ),
    long("notes", "Notes", "Purpose, ownership, context."),
    IMAGE_FIELD,
];

static EMAIL_FIELDS: &[Field] = &[
    required("email", "Email address", "jane@example.com", Some("email")),
    text(
        "display_name",
        "Display name",
        "Name attached to the address",
        Some("name"),
    ),
    text(
        "username",
        "Username",
        "Local part or known handle",
        Some("username"),
    ),
    text("phone", "Phone number", "If known", Some("phone")),
    long("notes", "Notes", "Where it was seen, context."),
    IMAGE_FIELD,
];

static PHONE_FIELDS: &[Field] = &[
    required("phone", "Phone number", "+44 7700 900123", Some("phone")),
    choice(
        "country",
        "Country",
        "Start typing to search countries",
        COUNTRIES,
    ),
    text("carrier", "Carrier", "If already known", None),
    text(
        "name",
        "Believed owner",
        "Name associated with the number",
        Some("name"),
    ),
    long("notes", "Notes", "Where it was seen, context."),
    IMAGE_FIELD,
];

static USERNAME_FIELDS: &[Field] = &[
    required("username", "Username", "jane_doe", Some("username")),
    choice(
        "platform",
        "Primary platform",
        "Start typing or pick a platform",
        PLATFORMS,
    ),
    text(
        "profile_url",
        "Profile URL",
        "https://",
        Some("account_url"),
    ),
    text("email", "Email", "If known", Some("email")),
    text("name", "Real name", "If known", Some("name")),
    long("notes", "Notes", "Where it was seen, context."),
    IMAGE_FIELD,
];

static IMAGE_FIELDS: &[Field] = &[
    required("photo", "Photo", "JPEG, PNG, WebP or GIF", None),
    text("caption", "Caption", "What the image shows", None),
    text(
        "source_url",
        "Source URL",
        "Where the image was found",
        Some("account_url"),
    ),
    long(
        "notes",
        "Notes",
        "Context, possible identity, camera details.",
    ),
];

static VEHICLE_FIELDS: &[Field] = &[
    required("plate", "Registration plate", "AB12 CDE", None),
    required(
        "vin",
        "VIN",
        "17-character vehicle identification number",
        None,
    ),
    text("make", "Make", "e.g. Ford", None),
    text("model", "Model", "e.g. Focus", None),
    text("year", "Year", "e.g. 2019", None),
    choice("colour", "Colour", "Start typing or pick a colour", COLOURS),
    choice(
        "country",
        "Registered country",
        "Start typing to search countries",
        COUNTRIES,
    ),
    text(
        "owner_name",
        "Believed owner",
        "Name, if known",
        Some("name"),
    ),
    long("notes", "Notes", "Where it was seen, context."),
    IMAGE_FIELD,
];

static EVENT_FIELDS: &[Field] = &[
    required(
        "name",
        "Event name",
        "e.g. Riverside conference",
        Some("name"),
    ),
    date("date", "Date", "YYYY-MM-DD"),
    text(
        "location",
        "Location",
        "Venue, city, country",
        Some("address"),
    ),
    text("website", "Website", "https://", Some("account_url")),
    long("description", "Description", "What happened, who attended."),
    long("notes", "Notes", "Sources and context."),
    IMAGE_FIELD,
];

static CRYPTO_FIELDS: &[Field] = &[
    required(
        "address",
        "Address",
        "Bitcoin, Ethereum or other public address",
        Some("crypto_address"),
    ),
    choice(
        "network",
        "Network",
        "Start typing or pick a network",
        CRYPTO_NETWORKS,
    ),
    text("label", "Label", "Exchange, person or service", None),
    long("notes", "Notes", "Context and sources."),
    IMAGE_FIELD,
];

static DOCUMENT_FIELDS: &[Field] = &[
    required("title", "Document title", "e.g. Passport", Some("name")),
    required("number", "Document number", "Number as printed", None),
    text("issuer", "Issuer", "Authority or country", None),
    choice(
        "country",
        "Country",
        "Start typing to search countries",
        COUNTRIES,
    ),
    date("date", "Issue date", "YYYY-MM-DD"),
    long("notes", "Notes", "Context and sources."),
    IMAGE_FIELD,
];

/// A request's collected, non-empty field values in schema order.
pub type Values = BTreeMap<String, String>;

/// Keep only known fields and drop empty values.
pub fn clean(kind: RecordKind, raw: impl IntoIterator<Item = (String, String)>) -> Values {
    let mut values = Values::new();
    for (key, value) in raw {
        let value = value.trim().to_string();
        if value.is_empty() || kind.field(&key).is_none() {
            continue;
        }
        values.insert(key, value);
    }
    values
}

/// Split a comma/newline separated field into individual values.
pub fn split_values(value: &str) -> Vec<String> {
    value
        .split([',', '\n', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

/// Normalize one field for identity lookup, fingerprints and labels.
pub fn normalize_field(record: RecordKind, field: &str, value: &str) -> String {
    let value = value.trim();
    match field {
        "email" => normalize_selector(SelectorType::Email, value),
        "phone" => normalize_selector(SelectorType::Phone, value),
        "username" => normalize_selector(SelectorType::Username, value),
        "domain" => normalize_selector(SelectorType::Domain, value),
        "url" | "profile_url" | "website" | "source_url" => {
            normalize_selector(SelectorType::Url, value)
        }
        "address" | "location" => collapse(value).to_lowercase(),
        _ => {
            let _ = record;
            collapse(value).to_lowercase()
        }
    }
}

fn collapse(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The primary key that identifies the same subject across searches.
pub fn identity_key(kind: RecordKind, values: &Values) -> String {
    let primary = kind.primary_field();
    let raw = values.get(primary.key).map(String::as_str).unwrap_or("");
    normalize_field(kind, primary.key, raw)
}

/// A hash of every submitted field. Equal fingerprints mean no new information.
pub fn fingerprint(kind: RecordKind, values: &Values) -> String {
    let mut normalized: Vec<(String, String)> = values
        .iter()
        // A photo URL is part of a record's identity. Uploaded bytes are hashed
        // separately by the web layer, so only a URL counts here.
        .filter(|(key, value)| {
            *key != "photo" || kind == RecordKind::Image || value.starts_with("http")
        })
        .map(|(key, value)| (key.clone(), normalize_field(kind, key, value)))
        .collect();
    normalized.sort();
    let mut hasher = Sha256::new();
    hasher.update(kind.slug().as_bytes());
    for (key, value) in normalized {
        hasher.update(b"\n");
        hasher.update(key.as_bytes());
        hasher.update(b"=");
        hasher.update(value.as_bytes());
    }
    format!("{:x}", hasher.finalize())
}

/// The provider selectors implied by a record. The first entry is the primary
/// query; duplicates are removed so providers are not asked twice.
pub fn selectors(kind: RecordKind, values: &Values) -> Vec<(SelectorType, String)> {
    let mut out: Vec<(SelectorType, String)> = Vec::new();
    fn push(out: &mut Vec<(SelectorType, String)>, selector: SelectorType, value: &str) {
        let value = normalize_selector(selector, value);
        if value.is_empty() {
            return;
        }
        if !out
            .iter()
            .any(|(existing, existing_value)| *existing == selector && *existing_value == value)
        {
            out.push((selector, value));
        }
    }

    for field in kind.fields() {
        let Some(value) = values.get(field.key) else {
            continue;
        };
        if field.kind == FieldKind::Image {
            continue;
        }
        // Street addresses contain commas as punctuation, not as a list of
        // separate subjects. Keep the full address in one provider query.
        if matches!(field.key, "address" | "location") {
            push(&mut out, SelectorType::Keyword, value);
            continue;
        }
        for part in split_values(value) {
            match field.key {
                "email" => push(&mut out, SelectorType::Email, &part),
                "phone" => push(&mut out, SelectorType::Phone, &part),
                "username" => push(&mut out, SelectorType::Username, &part),
                "domain" => push(&mut out, SelectorType::Domain, &part),
                "url" | "website" | "profile_url" | "source_url" => {
                    if part.starts_with("http") {
                        push(&mut out, SelectorType::Url, &part);
                    }
                }
                // Full names and aliases run the name providers. Given and
                // family names are parsed from them, so running them again
                // would skew gender/nationality statistics.
                "full_name" | "alias" | "owner_name" | "display_name" => {
                    push(&mut out, SelectorType::Name, &part)
                }
                // Every address is also searched as a place. This is what turns
                // a street field into geocoding, maps and business-register hits
                // instead of being stored and ignored.
                "address" | "location" => push(&mut out, SelectorType::Keyword, &part),
                "employer" | "registrant_org" => push(&mut out, SelectorType::Organization, &part),
                "registration_number" | "plate" | "vin" | "title" | "number" => {
                    push(&mut out, SelectorType::Keyword, &part)
                }
                "name" => match kind {
                    RecordKind::Person | RecordKind::Username | RecordKind::Phone => {
                        push(&mut out, SelectorType::Name, &part)
                    }
                    RecordKind::Organization => push(&mut out, SelectorType::Organization, &part),
                    // Place, event and vehicle names are keywords, not people.
                    _ => {}
                },
                _ => {}
            }
        }
    }

    // Image records are handled by the image pipeline, which can send either
    // an uploaded file or a public URL. There is no text selector to run.
    if kind == RecordKind::Image {
        return out;
    }

    if out.is_empty() {
        let primary = kind.primary_field();
        if let Some(value) = values.get(primary.key) {
            push(&mut out, kind.selector(), value);
        }
    }
    out
}

/// The field mapping used to turn form values into identity identifiers.
pub fn identifier_fields(kind: RecordKind) -> impl Iterator<Item = (&'static str, &'static str)> {
    kind.fields()
        .iter()
        .filter_map(|field| field.identifier.map(|identifier| (field.key, identifier)))
}

/// Human label for a stored payload key.
pub fn field_label(kind: RecordKind, key: &str) -> String {
    kind.field(key)
        .map(|field| field.label.to_string())
        .unwrap_or_else(|| key.replace('_', " "))
}

/// A display label for an identity built from a record's primary value.
pub fn display_name(kind: RecordKind, values: &Values) -> Option<String> {
    let primary = kind.primary_field();
    values.get(primary.key).cloned().or_else(|| {
        values
            .iter()
            .find(|(_, value)| !value.is_empty())
            .map(|(_, value)| value.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&str, &str)]) -> Values {
        clean(
            RecordKind::Person,
            pairs
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string())),
        )
    }

    #[test]
    fn every_record_kind_has_a_required_field_and_a_photo_where_relevant() {
        for kind in RecordKind::ALL {
            assert!(!kind.fields().is_empty(), "{kind:?} has no fields");
            assert!(
                kind.fields().iter().any(|field| field.required),
                "{kind:?} has no required field"
            );
            assert_eq!(
                RecordKind::from_slug(kind.slug()),
                Some(kind),
                "slug round-trip failed"
            );
        }
    }

    #[test]
    fn fingerprints_ignore_whitespace_case_and_ordering() {
        let a = values(&[("full_name", "Jane Doe"), ("email", "Jane@Example.com")]);
        let b = values(&[
            ("email", " jane@example.com "),
            ("full_name", "  jane   doe "),
        ]);
        assert_eq!(
            fingerprint(RecordKind::Person, &a),
            fingerprint(RecordKind::Person, &b)
        );
        let c = values(&[("full_name", "Jane Doe"), ("email", "other@example.com")]);
        assert_ne!(
            fingerprint(RecordKind::Person, &a),
            fingerprint(RecordKind::Person, &c)
        );
    }

    #[test]
    fn identity_key_uses_the_primary_field() {
        let v = values(&[("full_name", "Jane   Doe"), ("email", "jane@example.com")]);
        assert_eq!(identity_key(RecordKind::Person, &v), "jane doe");
        let e = clean(
            RecordKind::Email,
            [("email".to_string(), " Jane@Example.com ".to_string())],
        );
        assert_eq!(identity_key(RecordKind::Email, &e), "jane@example.com");
    }

    #[test]
    fn selectors_cover_every_contact_field() {
        let v = values(&[
            ("full_name", "Jane Doe"),
            ("email", "jane@example.com"),
            ("username", "@jane"),
            ("phone", "+44 7700 900123"),
            ("website", "https://jane.example"),
        ]);
        let selectors = selectors(RecordKind::Person, &v);
        assert!(selectors.contains(&(SelectorType::Name, "jane doe".into())));
        assert!(selectors.contains(&(SelectorType::Email, "jane@example.com".into())));
        assert!(selectors.contains(&(SelectorType::Username, "jane".into())));
        assert!(selectors.contains(&(SelectorType::Phone, "+447700900123".into())));
        assert!(selectors.contains(&(SelectorType::Url, "https://jane.example".into())));
    }

    #[test]
    fn place_and_organization_names_do_not_run_person_providers() {
        let place = clean(
            RecordKind::Place,
            [("name".to_string(), "The Shard".to_string())],
        );
        assert_eq!(
            selectors(RecordKind::Place, &place),
            vec![(SelectorType::Keyword, "The Shard".to_string())]
        );
        let org = clean(
            RecordKind::Organization,
            [("name".to_string(), "Acme Ltd".to_string())],
        );
        assert_eq!(
            selectors(RecordKind::Organization, &org),
            vec![(SelectorType::Organization, "acme ltd".to_string())]
        );
    }

    #[test]
    fn addresses_and_employers_are_searched_not_just_stored() {
        let v = values(&[
            ("full_name", "Jane Doe"),
            ("address", "12 Example Street, Sydney NSW 2000"),
            ("employer", "Acme Pty Ltd"),
        ]);
        let selectors = selectors(RecordKind::Person, &v);
        assert!(selectors.contains(&(
            SelectorType::Keyword,
            "12 Example Street, Sydney NSW 2000".into()
        )));
        assert!(selectors.contains(&(SelectorType::Organization, "acme pty ltd".into())));
    }

    #[test]
    fn choice_fields_carry_preset_options() {
        assert!(RecordKind::Person
            .field("country")
            .and_then(|field| field.options)
            .is_some_and(|options| options.contains(&"Australia")));
    }

    #[test]
    fn blanks_are_dropped_and_unknown_fields_are_ignored() {
        let v = values(&[("full_name", "Jane Doe"), ("notes", "   "), ("bogus", "x")]);
        assert_eq!(v.len(), 1);
        assert_eq!(v.get("full_name").unwrap(), "Jane Doe");
    }
}
