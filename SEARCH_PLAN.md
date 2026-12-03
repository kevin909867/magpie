# Magpie search coverage plan

This document is the working plan for turning every intake field into real
research, with Australian sources first and global sources alongside them. It
describes what runs today, what each field should reach, how results are scored
and linked, and the order in which the remaining sources will be added.

No part of this plan uses private data, stolen credentials, paywalled records or
authentication bypasses. Every source is a public page or a public API used
within its terms.

## 1. Design rules

1. A field is not "saved", it is a query. Every non-empty field must either run
   a provider or deliberately document why it does not.
2. One search fans out across every selector at once. A person with a name,
   email, phone and address should cost one provider round, not four.
3. Every fact keeps its source, URL, timestamp and confidence. Nothing is
   presented as fact because two pages repeated the same sentence.
4. Strong identifiers (email, phone, crypto address) can attach records
   automatically. Weak identifiers (name, address, username) only suggest a
   link and need confirmation before a merge.
5. Australia is the default bias for place, business, phone and media lookups.
   Global providers still run, but Australian sources are routed first and are
   scored slightly higher for Australian records.
6. HTML scraping is a fallback, not the design. JSON APIs are preferred, then
   structured data, then HTML extraction.
7. A provider that is blocked, rate limited or empty is still recorded, so the
   activity log shows what was attempted and what was not.

## 2. How a field becomes coverage today

The pipeline is:

1. `magpie-core/intake.rs` defines the field schema and the selector extraction.
2. `intake::selectors` turns fields into typed queries (name, email, phone,
   username, domain, URL, organization, keyword, crypto, image).
3. `magpie-search` routes each selector to providers in `run_filtered`.
4. Providers run concurrently, with a 20 second job budget and per-request
   timeouts.
5. Findings are merged, deduplicated by provider, kind and value, then stored
   with the search outcome.
6. The results page polls a status endpoint and swaps in the results when the
   search finishes. It does not reload itself on a timer.

Addresses now do three things instead of nothing:

1. The full address runs as a keyword search (OpenStreetMap, Wikipedia,
   Wikidata, DuckDuckGo, ABN Lookup when relevant).
2. The address is geocoded through Nominatim.
3. A Place record is created with the full address, category, city, region,
   country, postcode, latitude, longitude and a map link. The owning person,
   organization or event is linked to it.

## 3. Field matrix

Legend: `live` means implemented in this build. `key` means a public API exists
but requires a free or paid key. `next` means planned. `manual` means a link is
generated but no automated extraction is attempted.

### 3.1 Identity (person)

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Full name | Name | Wikipedia, Wikidata, DuckDuckGo, OpenAlex, ORCID, Crossref, Open Library, SEC EDGAR, ABN Lookup, Genderize, Nationalize, Agify, name structure | Articles, entity IDs, researcher profiles, publications, businesses, statistical gender and nationality, age estimate, parsed name parts | Trove (key), Google Books, news RSS, people-search directories |
| Given, middle, family name | Name (via full name) | as above | Name variants for matching | Initial and reversed-name expansion, transliteration |
| Aliases and nicknames | Name | as above | Additional name matches | Dedicated alias search, username derivation |
| Usernames | Username | GitHub, GitLab, Codeberg, Hacker News, Keybase, Bluesky, Reddit, DEV, Stack Exchange, npm, Steam, Telegram, Mastodon, Wikipedia, Docker Hub, crates.io, Chess.com, Lichess, Codewars, Duolingo, Minecraft, PyPI, Lemmy, Roblox | Profile text, real name, location, bio, avatars, account age, counts | WhatsMyName and Sherlock site lists, HackerOne, TryHackMe, Kaggle, Letterboxd |
| Email addresses | Email | Gravatar, OpenPGP keys, reachability, MX and SPF, host detection, RDAP | Name, photo, linked accounts, mailbox provider, key publication, domain owner | Holehe-style account existence with strict rate limits, HIBP (key), Epieos |
| Phone numbers | Phone | libphonenumber, Australian numbering plan | Validity, E.164, mobile or landline, state or territory | Carrier APIs (key), messaging account existence where terms allow |
| Date of birth | none | not sent to third parties | Used only for matching and age sanity checks | Optional age-consistency check against public records |
| Nationality, citizenship | none | Countries list for input quality | Used to bias country-specific sources | Route to country-specific registers |
| Country, region, city | none | Used to qualify address and business queries | Locality context | Statistical area lookup, local government area |
| Street address | Keyword + Place | OpenStreetMap, Wikipedia, Wikidata, DuckDuckGo, ABN Lookup, geocoding | Coordinates, address components, category, map link, linked Place record | Overpass nearby places, ABS area profile, state address verification |
| Postal code | Place context | geocoding | Postcode and locality | Australia Post and ABS postcode data |
| Occupation | none | shows on profile | Matching context | Occupation-specific registers and professional licences |
| Employer | Organization | GLEIF, SEC EDGAR, ABN Lookup, Wikipedia, Wikidata, DuckDuckGo, Nominatim | Company identity, registration, address | ASIC, OpenCorporates, LinkedIn public pages (manual) |
| Website | URL | page title, description, server, certificate transparency, RDAP | Site identity and hosting | Technology fingerprint, sitemap and robots |
| Social profiles | Username and URL | platform providers by extracted handle | Cross-platform IDs | Direct profile fetchers per platform |
| Document number | Keyword | Wikipedia, Wikidata, DuckDuckGo | Issuer context only | Offline format and checksum checks, never sent to third parties by default |
| Notes | none | shows on profile | Analyst context | Full-text search across local records |
| Photo | Image pipeline | Google Lens upload, Yandex, Bing, TinEye, Gravatar and provider avatars | Reverse matches, avatars, profile pictures | Perceptual hash, EXIF, face search opt-in, SauceNAO |

### 3.2 Place

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Place name | Keyword | OpenStreetMap, Wikipedia, Wikidata, DuckDuckGo, ABN Lookup, NHTSA when VIN-shaped | Coordinates, category, description, business records | Overpass amenities, Gazetteer of Australia |
| Category | input preset | OpenStreetMap class and type | Place classification | Category-specific sources |
| Address | Keyword | Nominatim, ABN Lookup | Full formatted address, components, map link | State land and property data |
| City, region, country, postcode | query context | Nominatim | Normalized locality | ABS statistical areas |
| Latitude, longitude | none | map link in the UI | Map and nearby search anchor | Reverse geocode, nearby places, timezone, sunrise |
| Website | URL | page and domain providers | Site and owner clues | Same as domain |
| Notes | none | profile | Analyst context | Full-text local search |
| Photo | Image pipeline | reverse image providers | Visual matches | Street-level and satellite references |

### 3.3 Organization

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Name | Organization | ABN Lookup, GLEIF, SEC EDGAR, Wikipedia, Wikidata, DuckDuckGo, Nominatim | Entity name, registration, LEI, CIK, address, filings | ASIC Connect, OpenCorporates, ACNC, NZBN, Companies House |
| Legal name | Organization (via name) | as above | Matching legal entity | Name-change history |
| Registration number | Keyword | ABN Lookup (11 digit ABN) | Entity name and status | ACN and ARBN checks, Companies House number |
| Industry | none | input preset | Filtering | Industry codes (ANZSIC) in ABN results |
| Domain | Domain | RDAP, DNS, CT, website, hosting, urlscan, OTX, Wayback, HackerTarget | Ownership, subdomains, hosting, history | Technology fingerprint, mail security report |
| Email | Email | Gravatar, PGP, MX, reachability | Contacts and provider | Pattern discovery from public pages |
| Phone | Phone | parsing and AU numbering | Region and type | Carrier lookup (key) |
| Address | Keyword + Place | Nominatim and ABN Lookup | Registered and operating location | ASIC registered office, state property data |
| City, country | query context | addresses | Normalized locality | Statistical area |
| Website | URL | page, CT, RDAP | Site identity | Same as domain |
| Notes | none | profile | Analyst context | Local full-text search |
| Photo | Image pipeline | reverse image providers | Logo and premises matches | Logo detection |

### 3.4 Domain

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Domain | Domain | RDAP, DNS (A, AAAA, MX, NS, TXT, CAA, SOA), certificate transparency, website, hosting, urlscan, OTX, Wayback, HackerTarget | Registrar, dates, nameservers, subdomains, page title, IP, ASN, hosting country, historical snapshot | SecurityTrails (key), Shodan, Censys, DNS brute force with a curated wordlist |
| Website URL | URL | page fetch, CT, RDAP | Canonical page, server, redirect chain | Screenshot and technology fingerprint |
| Registrar | none | RDAP output | Registrar name | Registrar abuse contact |
| Registrant organization | Organization | GLEIF, SEC, ABN | Legal entity | RDAP redacted fields are not requested |
| Notes | none | profile | Analyst context | Local full text |

Additional domain checks to add, in order: robots.txt and sitemap discovery,
TLS certificate subject and SANs, favicon hash, HTTP security headers, mail
authentication grade, DNSSEC, dangling CNAME detection, common takeover
fingerprints, and passive DNS from a keyed source.

### 3.5 Email

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Email | Email | Gravatar, OpenPGP, reachability, DNS, provider, RDAP | Profile, avatar, linked accounts, key, provider, domain owner | HIBP (key), account existence checks with a strict allowlist and rate limit |
| Display name | Name | name providers | Public identity | Avatar and profile matching |
| Username | Username | platform providers | Accounts using the handle | Handle derivation from the local part |
| Phone | Phone | phone providers | Region | Cross-link to person record |
| Notes | none | profile | Analyst context | Local full text |
| Photo | Image pipeline | reverse image providers | Visual matches | Gravatar and avatar correlation |

### 3.6 Phone

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Phone | Phone | libphonenumber, Australian numbering plan | Validity, E.164, national format, mobile or landline, state or territory | Carrier lookup (key) |
| Country | none | input preset and numbering plan | Country context | Country-specific reverse directories |
| Carrier | none | not guessed | Nothing | Keyed carrier API only |
| Believed owner | Name | name providers | Public name matches | Reverse phone directories where lawful |
| Notes | none | profile | Context | Local full text |

Reverse phone lookup is deliberately limited. Most free "reverse phone" sites
are aggregators of unclear provenance, and automated scraping of them is both
unreliable and often against their terms. The plan uses official numbering
data, then a keyed carrier source, then manual links.

### 3.7 Username

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Username | Username | 25 platform providers | Existence, profile, real name, bio, location, avatar, counts | WhatsMyName and Sherlock lists, 100+ sites |
| Primary platform | none | input preset | Routing hint | Prefer the named platform first, then the rest |
| Profile URL | URL | page fetch | Page identity | Direct platform profile extraction |
| Email | Email | email providers | Linked contact | Cross-link |
| Real name | Name | name providers | Identity candidates | Name-to-account matching |
| Notes | none | profile | Context | Local full text |
| Photo | Image pipeline | reverse image providers | Visual matches | Avatar matching |

### 3.8 Image

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Photo upload | Image | Google Lens upload, Yandex, Bing, TinEye links | Reverse search entry points and provider results where available | Perceptual hash, EXIF, OCR, face search opt-in |
| Photo URL | Image | Lens, Yandex, Bing, TinEye | Reverse search by URL | Download with SSRF protection for hashing |
| Caption | Keyword | Wikipedia, Wikidata, DuckDuckGo | Context | OCR-derived caption |
| Source URL | URL and Image | page, image providers | Page and image context | Archive and timestamp checks |
| Notes | none | profile | Context | Local full text |

### 3.9 Vehicle

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Registration plate | Keyword | Wikipedia, Wikidata, DuckDuckGo | Very limited public context | State registration checks where a lawful public service exists |
| VIN | Keyword | NHTSA VIN decode | Make, model, year, body, engine, fuel, plant, series, trim | Recall lookups, stolen vehicle checks |
| Make, model, year, colour | none | profile | Matching | Recall and complaint databases |
| Registered country | none | input preset | Jurisdiction | Country-specific registries |
| Believed owner | Name | name providers | Name matches | Only with a lawful record source |
| Notes | none | profile | Context | Local full text |
| Photo | Image pipeline | reverse image providers | Vehicle image matches | Plate OCR |

Australian PPSR and state registration data are paid or restricted and will not
be scraped. The plan links to official services instead of inventing coverage.

### 3.10 Event

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Event name | Keyword | Wikipedia, Wikidata, DuckDuckGo, OpenStreetMap, ABN | Articles, entities, venue, business context | Eventbrite and Ticketmaster (key), council notices |
| Date | none | matching | Timeline | News archive by date range |
| Location | Keyword + Place | Nominatim, OpenStreetMap | Venue and coordinates | Venue capacity and licence registers |
| Website | URL | page, CT, RDAP | Organizer site | Archive history |
| Description | Keyword | knowledge providers | Context | Local full text |
| Notes | none | profile | Context | Local full text |
| Photo | Image pipeline | reverse image providers | Visual matches | Event photo matching |

### 3.11 Crypto

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Address | Crypto address | blockchain.info for Bitcoin, Ethplorer for Ethereum | Balance, transactions, tokens | Multi-chain adapter, sanctions screening, exchange attribution |
| Network | input preset | address shape detection | Chain routing | Solana, Tron, Litecoin adapters |
| Label | none | profile | Analyst context | Cluster labels from public sources |
| Notes | none | profile | Context | Local full text |
| Photo | Image pipeline | reverse image providers | Visual matches | Not a priority |

### 3.12 Document

| Field | Routed as | Sources live now | What is extracted | Next |
| --- | --- | --- | --- | --- |
| Document title | Keyword | Wikipedia, Wikidata, DuckDuckGo | Document type context | Issuer register links |
| Document number | Keyword | knowledge providers | Very limited context | Offline format and checksum validation only |
| Issuer | none | profile | Context | Issuer verification page links |
| Country | input preset | profile | Jurisdiction | Country-specific document formats |
| Issue date | none | profile | Timeline | Validity calculation |
| Notes | none | profile | Context | Local full text |
| Photo | Image pipeline | reverse image providers | Visual matches | MRZ parsing and check digits, never uploaded to third parties |

Document numbers are sensitive. Automated lookups that transmit a passport or
licence number to a random website are not acceptable. The plan validates
format and checksum locally and produces official verification links.

## 4. Cross-field rules

These rules run before providers and again after findings come back.

| Combination | Rule | Result |
| --- | --- | --- |
| Name + address | Search the name, search the address, and search the pair as a keyword | Person and Place records plus an address link |
| Name + employer | Run the organization path for the employer | Linked Organization record candidate |
| Email + username | Normalize both, run both paths, compare Gravatar and platform avatars | Candidate account cluster |
| Email + phone | Both are strong identifiers | Automatic identity attachment, never a silent merge across different people |
| Domain + organization | Run RDAP, DNS and CT, then GLEIF, SEC and ABN | Domain owner candidates |
| Username + website | Extract the registrable domain from the profile URL | Domain record suggestion |
| Address + organization | Geocode, then search the business name near the address | Place and Organization links |
| Vehicle VIN + make/model | Decode the VIN, compare decoded values | Mismatch warning |
| Place coordinates available | Enable nearby searches | Overpass and map providers |
| Image + username | Reverse image and platform avatars | Candidate profile match |

Name expansion should include: exact form, reversed order, initials, hyphenated
and spaced variants, diacritics removed, common transliterations, and known
aliases. Expansion is capped so one person does not create dozens of provider
rounds.

## 5. Australian coverage

### 5.1 Federal

| Source | Coverage | Access | Status |
| --- | --- | --- | --- |
| ABN Lookup (ABR) | Business names, ABN, entity type, status, location | Public web, no key | Live |
| ASIC registers | Companies, officeholders, business names | Public search, no keyless API | Next, manual links first |
| ACNC Charity Register | Charities, officers, financials | API key | Next |
| AEC | Electoral divisions, donations, results | Public downloads | Next for divisions and donations |
| ABS and ASGS | Statistical areas, population, postcodes | Public APIs and downloads | Next for place enrichment |
| Geoscience Australia Gazetteer | Official place names | Public WFS | Next |
| Trove | Newspapers, images, archives | API key | Next (key) |
| Data.gov.au | Government datasets | CKAN API, currently blocked from this host | Next via key or mirror |
| AustLII | Case law and legislation | Web, currently blocks automated requests | Manual links only |
| Federal Court | Judgments and lists | Public web | Manual links |
| AFSA | Bankruptcy and insolvency | Public registers | Manual links |
| TEQSA | Higher education providers | Public register | Next |
| AHPRA | Health practitioner register | Public search | Manual links |
| ACMA | Phone numbering, licences, spectrum | Public data | Phone numbering rules are live offline |

### 5.2 State and territory

| Jurisdiction | Sources to add | Notes |
| --- | --- | --- |
| New South Wales | NSW Valuer General sales, BDM indexes, Liquor and Gaming licences, court lists | Sales data is public; BDM historical indexes only |
| Victoria | Land Use Victoria, VIC BDM historical index, VCAT, liquor licences | Some datasets require registration |
| Queensland | QLD Globe, BDM historical index, QCAT, liquor licences | QLD Globe has public services |
| Western Australia | Landgate, BDM historical index, licensed venues | Landgate is largely paid |
| South Australia | SAILIS, BDM historical index, consumer and business services | Paid land titles |
| Tasmania | LIST, BDM historical index, licensing | LIST is public |
| ACT | ACTmapi, BDM, access Canberra licences | Public map services |
| Northern Territory | NT Land Information, BDM, licensing | Limited public data |

The implementation order is: official place names, statistical areas, then
public licensing and court lists, then state property data where a lawful public
API exists. Paid title searches stay manual links.

### 5.3 Media and civil society

| Source | Use | Access |
| --- | --- | --- |
| ABC News, SBS, Guardian Australia RSS | Name and event context | Public RSS |
| News Corp and Nine papers | Local news context | Manual links, no scraping |
| Australian Financial Review | Business context | Manual links, paywalled |
| Crikey, The Saturday Paper | Investigations | Manual links |
| Australian Institute of Company Directors | Director context | Manual links |
| Law societies and professional registers | Licences and discipline | Manual links |
| State libraries | Archives and photographs | API where available |

## 6. Awesome OSINT deep dive

`inspiration/awesome-osint/README.md` was reviewed by section. It is a link
catalogue, not a source tree, so "port the code" means: implement the technique
against the same public endpoint, or import a permissively licensed data file
such as a site list. No code is copied from tools with incompatible licences.

| Awesome OSINT section | High value entries reviewed | Decision |
| --- | --- | --- |
| General search and Google dorks | Google, Bing, DuckDuckGo, Startpage, Searx | DuckDuckGo instant answers live; add Searx and Bing web results next |
| National search engines | Australia: Google.com.au, Trove, ABC | DuckDuckGo live; Trove next (key) |
| Meta search | SearxNG, Mojeek, Brave | Add SearxNG adapter if an instance is configured |
| Data breach search | HIBP, DeHashed, LeakCheck | Skip without a key and explicit consent. Breach data is not a default source |
| Speciality search | Shodan, Censys, ZoomEye, GreyNoise | InternetDB (Shodan) live for IP; Censys and GreyNoise next (key) |
| Dark web | Ahmia, Torch | Out of scope for this instance |
| Visual and similar search | Google Lens, Yandex, Bing, TinEye, SauceNAO | Lens, Yandex, Bing, TinEye live; SauceNAO next |
| Document search | Scribd, SlideShare, Archive.org | Archive.org metadata next |
| Pastebins | Pastebin, psbdmp, Ghostbin | Add psbdmp search next, public pastes only |
| Code search | GitHub, GitLab, Sourcegraph, grep.app | GitHub and GitLab profiles live; add grep.app and Sourcegraph next |
| Social networks | X, Facebook, Instagram, TikTok, Reddit, Telegram, LinkedIn | Reddit, Telegram, Mastodon, Bluesky live; others are manual or require keys |
| Username check | WhatsMyName, Sherlock, Maigret, Namechk | This is the biggest quick win. Import the WhatsMyName JSON and Sherlock MIT site list, implement HEAD and body-match rules in Rust, with per-site backoff |
| People investigations | 192.com, TruePeopleSearch, Whowhatwhere, PEP checks | Australian business and academic records are live; US people search is out of scope for now |
| Email search | Holehe, Epieos, GHunt, Hunter | PGP and Gravatar live; add account-existence checks with a strict allowlist, then keyed providers |
| Phone research | PhoneInfoga, Numverify, Twilio | Offline AU numbering live; keyed carrier lookup next |
| Vehicle research | vPIC, PPSR, state rego | vPIC live; official PPSR links only |
| Company research | OpenCorporates, GLEIF, SEC, Companies House, ASIC, ABN | GLEIF, SEC, ABN live; ASIC, ACNC, OpenCorporates (key), Companies House (key) next |
| Domain and IP research | Amass, theHarvester, DNSDumpster, SecurityTrails, urlscan, OTX, crt.sh, Wayback | Most are live; add Amass-style brute force, DNS history and certificate SAN extraction |
| Geospatial | OpenStreetMap, Overpass, Nominatim, Google Maps, Sentinel | Nominatim live; add Overpass nearby and static map links |
| Image analysis | ExifTool, FotoForensics, PimEyes | Add local EXIF and perceptual hash; face search remains opt-in |
| Academic resources | Google Scholar, OpenAlex, ORCID, Crossref, Semantic Scholar | OpenAlex, ORCID, Crossref, Open Library live; add Semantic Scholar |
| News and fact checking | Google News, Fact Check, Full Fact, AAP FactCheck | Add RSS aggregation and Australian fact-check feeds |
| Data and statistics | data.gov.au, ABS, World Bank, UN | ABS next; data.gov.au currently blocked |
| Web monitoring | Visualping, ChangeDetection | Add scheduled rescans with diff notifications |
| Threat intelligence | OTX, MISP, VirusTotal | OTX live; VirusTotal next (key) |
| Maritime | MarineTraffic, VesselFinder | Skip without a key |
| Gaming | Steam, Roblox, Minecraft, Chess.com, Lichess | Steam, Roblox, Minecraft, Chess.com, Lichess live |
| Music | Last.fm, Spotify | Add Last.fm (key) and MusicBrainz (keyless) next |
| OSINT videos and blogs | Conference talks and tutorials | Used as technique references only |

Licensing notes:

- Sherlock is MIT. Its site definitions can be imported with attribution.
- Maigret is Apache-2.0. Its site configuration format can inform a converter.
- WhatsMyName publishes a JSON dataset. Check its current licence before
  bundling; importing at build time is the fallback.
- Holehe, GHunt, PhoneInfoga, theHarvester, Amass and SpiderFoot are GPL or
  AGPL. Their techniques can be reimplemented, but their code is not pasted
  into this codebase.
- Shodan, Censys, SecurityTrails, Hunter, HIBP and similar services are
  commercial. They are adapters behind a key, disabled by default.

## 7. Provider catalogue and next adapters

Implemented in this build:

- Contact: Gravatar, OpenPGP keys, email DNS, mail provider, reachability,
  phone parsing, Australian numbering plan.
- Usernames: GitHub, GitLab, Codeberg, Hacker News, Keybase, Bluesky, Reddit,
  DEV, Stack Exchange, npm, Steam, Telegram, Mastodon, Wikipedia, Docker Hub,
  crates.io, Chess.com, Lichess, Codewars, Duolingo, Minecraft, PyPI, Lemmy,
  Roblox.
- Names and knowledge: Wikipedia, Wikidata, DuckDuckGo, name structure,
  Genderize, Nationalize, Agify, OpenAlex, ORCID, Crossref, Open Library.
- Organizations and registers: ABN Lookup, GLEIF, SEC EDGAR.
- Places: Nominatim and OpenStreetMap links.
- Domains and network: RDAP, DNS, certificate transparency, website, hosting,
  urlscan, OTX, Wayback, HackerTarget, InternetDB, ipapi.co, IP RDAP, reverse
  DNS, IP geolocation, ASN, CIRCL hash lookup, MAC OUI.
- Vehicles and crypto: NHTSA VIN, blockchain.info, Ethplorer.
- Images: Google Lens, Yandex, Bing, TinEye.

The next adapters, in priority order:

1. WhatsMyName and Sherlock username import, with a shared HTTP probe engine
   and per-site rules.
2. ASIC and ACNC for Australian organizations.
3. Overpass nearby search, Gazetteer of Australia, ABS area profile.
4. Trove and Australian news RSS.
5. Semantic Scholar, MusicBrainz, Last.fm.
6. Certificate SAN extraction and DNS brute force.
7. Keyed adapters: HIBP, Hunter, SecurityTrails, Censys, VirusTotal, Shodan
   full API, Numverify, Companies House, OpenCorporates.

## 8. Result model

Today a finding has provider, kind, title, value, detail, URL and confidence.
The next model adds:

| Field | Purpose |
| --- | --- |
| fact_type | email, phone, name, address, employer, account, document, coordinate |
| normalized_value | Canonical value for matching |
| source_id | Provider identifier |
| source_url | Exact page the fact came from |
| observed_at | When the source said it |
| retrieved_at | When Magpie fetched it |
| confidence | Source reliability x directness x agreement x recency |
| evidence | Short quoted snippet or structured path |
| expires_at | When the fact should be refreshed |

Facts are grouped by subject and shown with a provenance line. A fact seen on
one social profile is not presented with the same weight as a government
register.

## 9. Entity resolution

1. Normalize every identifier (email lowercase, phone E.164, domain registrable
   form, name collapsed and case folded, address collapsed).
2. Attach strong identifiers automatically when they are unique.
3. Suggest links for weak identifiers. Show the evidence and require a click.
4. Never merge two records because they share a name.
5. When a merge is confirmed, keep both source records, move identifiers and
   links, and record an audit event.
6. A rescan diffs against the previous scan and highlights changed fields.

## 10. Reliability and limits

- Per request: 5 second connect, 12 second total, 12 MB body cap.
- Per provider job: 20 seconds.
- Search runs currently allow four concurrent searches per process.
- Add a token bucket per host, with Retry-After support.
- Cache GET responses by URL for a short TTL, with a longer TTL for registers.
- Respect robots.txt for HTML sources.
- Stop on 401, 403 and 429 and record the reason.
- Never retry a blocked source in a loop.
- Keep the activity log as the audit trail for every attempt.

## 11. Legal and ethical boundaries

- Public sources only, used within their terms.
- No authentication bypass, no stolen data, no breach dumps by default.
- No automated scraping of paid property, credit or ID verification services.
- Document numbers are validated locally and not shipped to third parties.
- Face search is opt-in per photo.
- The instance keeps an audit log of searches, rescans and settings changes.
- Operators are responsible for lawful purpose, privacy law and applicable
  stalking, harassment and defamation law.
- Australian Privacy Act APP 11 and GDPR data minimisation principles guide
  retention. Add configurable retention and export next.

## 12. Delivery phases

### Phase 1: this build

- Typed intake with 12 record types and searchable preset fields.
- Concurrent multi-field search.
- Address to Place record with geocoding and links.
- Australian business register, AU phone numbering, VIN, Ethereum, academic
  identities, more platforms, InternetDB and ipapi.
- Live results without page reloads.
- Client-side navigation with history.
- Activity log with audit events and provider attempts.
- Fluent icons and image upload or URL.

### Phase 2: breadth

- WhatsMyName and Sherlock importer, 100+ username checks.
- ASIC, ACNC, OpenCorporates and Companies House adapters.
- Overpass nearby, Gazetteer, ABS.
- Trove and Australian news RSS.
- Domain subdomain brute force and certificate SAN extraction.
- Email account existence with allowlist and rate limits.
- Result facts table with provenance and confidence.

### Phase 3: depth

- Entity resolution suggestions with evidence.
- Timeline view across searches.
- Link graph between people, places, organizations and accounts.
- Change detection and scheduled rescans.
- Saved searches and watchlists.
- Export to JSON, CSV and a case bundle.

### Phase 4: operations

- Provider credential management in settings, encrypted at rest.
- Per-provider rate limits and quota display.
- Caching and backoff dashboard.
- Retention policy and audit export.
- Backup and restore of identities and cases.

## 13. Definition of done for a field

A field is considered covered when:

1. It maps to at least one selector and provider.
2. The provider returns structured findings, not just a link, where the source
   allows it.
3. Findings are normalized and stored with provenance.
4. The field appears correctly in the profile, identity page and search results.
5. Empty, blocked and rate-limited outcomes are visible in the activity log.
6. There is a test for normalization, routing or extraction.
7. Australian relevance has been considered before global defaults.

## 14. Numbered source atlas, 001 to 358

The atlas lives in `crates/magpie-search/src/sources/`. It is deliberately a
Rust catalogue rather than a JSON import, so every source is compiled, typed and
covered by tests that enforce contiguous numbering, unique ids and valid URL
templates.

| Range | Group | Examples |
| --- | --- | --- |
| 001 to 015 | Search engines and code | Google, Bing, Brave, Yandex, Baidu, SearXNG, Shodan, Censys, GitHub |
| 016 to 045 | Social and platforms | X, Telegram, Reddit, YouTube, Mastodon, Bluesky, Steam, Hacker News |
| 046 to 065 | People and contact | Sherlock, Maigret, Holehe, PGP, Gravatar, SEC EDGAR, RDAP |
| 066 to 085 | Breach and threat | HIBP, paste search, Ahmia, OTX, AbuseIPDB, VirusTotal, URLScan |
| 086 to 115 | Domains and DNS | crt.sh, CertSpotter, HackerTarget, RIPE Stat, Tranco, Common Crawl, Wayback |
| 116 to 150 | Geo, vehicles and data | Nominatim, arXiv, Open Library, VIN, World Bank, Internet Archive |
| 151 to 190 | Communities and media | Discord, Nostr, VK, Roblox, Chess.com, Wikipedia, Wikidata, HuggingFace |
| 191 to 230 | Identity and corporate | email DNS, OpenSanctions, Companies House, ICIJ, IRS 990, crypto, IPinfo |
| 231 to 285 | Attack surface and threat | Criminal IP, BinaryEdge, OSV, MalwareBazaar, Spamhaus, Memento, CISA KEV |
| 286 to 350 | Imagery and analysis | Mapillary, GDELT, Europe PMC, CKAN, SatNOGS, decoders, IOC extraction |
| 351 to 358 | Google and Microsoft ecosystems | GAIA, Drive, Maps, Workspace, Entra, Teams, Azure Blob |

### Execution rules

1. A source only runs for the selector kinds it declares. A domain search does
   not call phone parsers, and an email search does not call ASN lookups.
2. Named sources run in bounded batches of 12, so adding breadth does not create
   a connection storm. Every source still has its own timeout and attempt row.
3. Open sources use the same guarded HTTP client where possible. HTML is parsed
   for result links and titles, JSON is flattened into labelled facts, feeds and
   XML are parsed entry by entry.
4. Keyed sources check the environment before sending anything. A missing key is
   `skipped`, not `failed`, and no partial or empty key is sent to the provider.
5. Manual sources return one clearly labelled source link with confidence 0.35.
   They do not invent a result to make coverage look better.
6. Tor sources use a dedicated SOCKS5 client built from `MAGPIE_TOR_PROXY` and
   are skipped when it is absent. `MAGPIE_HTTP_PROXY` routes ordinary source
   traffic through an operator chosen proxy.

### Google ecosystem

- 351 resolves either an email or a 21 digit GAIA ID through the GHunt People
  API pattern using `MAGPIE_GOOGLE_COOKIE`, `MAGPIE_GOOGLE_KEY` and optional
  `MAGPIE_GOOGLE_AUTHORIZATION`. Email lookups use the lookup endpoint; GAIA
  IDs use the person endpoint. No Google login is performed by Magpie.
- 352 reads public Drive file metadata with `MAGPIE_GOOGLE_KEY`.
- 353 reads public Maps contributor pages.
- 354 confirms Google Workspace MX records for a domain.

### Microsoft ecosystem

- 355 reads the public Entra OpenID configuration and `getuserrealm.srf` to
  report tenant id, namespace type, federation brand and auth URL.
- 356 sends one `GetCredentialType` request per search, with no retry loop, and
  reports the returned account, domain and federation fields.
- 357 uses an authorized Microsoft Graph token from `MAGPIE_TEAMS_TOKEN`.
- 358 checks a maximum of four public Azure storage name permutations and only
  reports containers that return a readable listing.

### Deliberate limits

The atlas includes intrusive tools such as port scanners, brute forcers, zone
transfer testers, bucket permission checkers and credential leak search clients.
Those entries are registered and documented, but a normal search will not launch
active scanning, exploit execution, credential login, dark web crawling or paid
breach queries without explicit credentials and a Tor or API configuration. This
keeps the workbench useful without turning one click into unauthorized access.
