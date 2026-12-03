# magpie

An all-in-one, self-hosted OSINT workbench. A single Rust application in a single
container, reachable on port 80, with a clean, server-rendered interface.

The full engineering specification is in [`IMPLEMENTATION.md`](./IMPLEMENTATION.md);
the human-readable summary is [`PLAN.md`](./PLAN.md); the per-field search
coverage and source roadmap is [`SEARCH_PLAN.md`](./SEARCH_PLAN.md). This README covers running
what exists today.

## What works

- **Workspace:** `magpie-core`, `magpie-db`, `magpie-auth`, `magpie-search`,
  `magpie-web`, `magpie-cli`; `magpie-catalog` is still a placeholder.
- **Schema:** all six migrations apply to an empty SQLite database (48 tables,
  foreign keys clean), including identities, the search ledger, providers, debug
  capture and auth hardening.
- **Login:** `axum-login` + `tower-sessions` with server-side sessions, Argon2id
  passwords, durable lockout counters, a one-time setup token, uniform failure
  messages and timing parity for unknown users.
- **Encryption:** envelope keys in `/data/keyring.json` (0600). A random data key is
  wrapped by an Argon2id-derived key, with a separate recovery wrap. After a restart
  the instance is locked (`423`-style redirect to `/unlock`) until the password or
  recovery key unwraps the data key. Secret and file encryption helpers are tested.
  **The SQLite file itself is not yet SQLCipher-encrypted**; that is the next step.
- **Pages:** setup, login, unlock, typed search intake, per-type history, identity
  detail, search results, search ledger, cases and settings (including provider
  switches). The interface is built from Leptos 0.8 components rendered on the
  server; there is no WASM bundle, no Node and no browser JavaScript. Every action
  is a regular form post.
- **Typed intake:** identity (person), place, organisation, domain, email, phone,
  username, image, vehicle, event, crypto address and document records each have
  their own field set, from names and nationalities through addresses, coordinates,
  registration numbers, VINs and document numbers. A photo can be attached to any
  record; image records require one.
- **Identities:** every intake search is saved under a new or existing identity of
  the same type, with identifiers extracted from the fields and the remaining
  profile stored alongside. Identity pages link their photos and searches.
- **Live search:** all supplied names, emails, usernames, phones, domains and URLs
  run keyless providers in parallel; an attached photo also runs reverse image
  search. Results and every provider attempt are stored with the search, and each
  provider can be switched off in settings.
- **Dedup and rescan:** an identical repeated submission opens the existing search
  with a rescan action. A changed record for the same subject creates a linked
  rescan and shows exactly which fields are new.
- **Ledger:** every search gets a UUIDv7 and a row before it executes. Searches run
  in the background, and the results page refreshes until the run completes.

## Interface

The UI is Rust end to end: axum handlers build typed Leptos views, which are
rendered to HTML on the server. Navigation, search, settings and locking are plain
links and form posts, so the app works with JavaScript disabled. A small
first-party script upgrades navigation and live search when JavaScript is on. The stylesheet is
hand-written and served from `/static`.

Leptos runs in SSR mode (`ssr` feature) rather than with a hydration bundle. That
keeps deployment to one native binary and avoids a `wasm32` / `cargo-leptos` build
step; hydration can be added later without changing the routes.

## Search providers

The built-in providers need no API keys and send queries directly to the public
source. Fallback chains are used where a second source exists:

- **Domains:** RDAP (with a Verisign fallback), DNS over HTTPS (Cloudflare then
  Google, including A/AAAA/MX/NS/TXT/CAA/SOA), certificate transparency (crt.sh
  then AlienVault OTX), guarded HTTP page metadata, hosting network and ASN,
  urlscan.io, AlienVault OTX reputation and Wayback availability.
- **Usernames:** GitHub, GitLab, Codeberg, Hacker News, Keybase, Bluesky, Reddit,
  DEV Community, Stack Exchange, npm, Steam, Telegram, Mastodon, Wikipedia user,
  Docker Hub and crates.io.
- **Email:** Gravatar profile (name, bio, location, picture and linked accounts),
  MX/SPF/DMARC, mail-provider detection (Google Workspace, Microsoft 365, Proton,
  Yahoo, Zoho, iCloud, Mimecast), reachability/disposable/role checks and domain
  RDAP.
- **Names/keywords:** exact-title Wikipedia lookups (loose search hits are
  discarded), DuckDuckGo, name structure parsing, Genderize, Nationalize (given and
  family names) and Agify.
- **Images:** Google Lens upload/by-URL, plus Yandex, Bing Visual Search and TinEye
  links for public image URLs.
- **IP:** RDAP, reverse DNS and geolocation (ipwho.is then ipapi.co).
- **Infrastructure:** RIPE Stat for ASNs, CIRCL hashlookup for hashes,
  mempool.space/Blockchain.info for Bitcoin and maclookup/macvendors for OUIs.

Queries go through a per-provider timeout, a concurrency budget and a private-IP
check for HTTP fetches. Unauthenticated endpoints have rate limits (GitHub is the
strictest); failures are shown as provider attempts rather than hidden.

### Numbered source atlas

Magpie also ships a numbered atlas of 358 sources in
`crates/magpie-search/src/sources/`. Every entry is a Rust definition with its
selector kinds, endpoint, access mode and upstream reference. The settings page
shows all core providers and atlas sources, and each one can be switched off.

Access modes are explicit:

- **Open**: fetched directly, with no account. If the site blocks unattended
  requests the log records `blocked`, `rate` or `network`.
- **API key**: the connector is complete but stays `skipped` until its documented
  environment variable is set. Keys are read from the process environment and are
  never stored in the database or rendered in logs.
- **Authenticated session**: Google GAIA, Google Drive and Microsoft Teams
  connectors require operator supplied session material. They are skipped until
  configured and every request is a single query, not a login attempt.
- **Local**: a native Rust transform, such as dork generation, username and
  typosquat permutations, IOC extraction, decoding, Workspace detection, Entra
  tenant discovery and public Azure container checks.
- **Manual**: a public search page for sources that require a browser session or
  lawful account access. These return a source link, never a fabricated fact.
- **Tor**: only runs when `MAGPIE_TOR_PROXY` points at a SOCKS5 proxy.

Common keys: `MAGPIE_SHODAN_KEY`, `MAGPIE_CENSYS_ID`,
`MAGPIE_CENSYS_SECRET`, `MAGPIE_ZOOMEYE_KEY`, `MAGPIE_FOFA_KEY`,
`MAGPIE_HIBP_KEY`, `MAGPIE_ABUSEIPDB_KEY`, `MAGPIE_VIRUSTOTAL_KEY`,
`MAGPIE_GREYNOISE_KEY`, `MAGPIE_SECURITYTRAILS_KEY`,
`MAGPIE_CRIMINALIP_KEY`, `MAGPIE_BINARYEDGE_KEY`,
`MAGPIE_COMPANIES_HOUSE_KEY`, `MAGPIE_LEAKCHECK_KEY`, `MAGPIE_INTELX_KEY`,
`MAGPIE_DEHASHED_EMAIL`, `MAGPIE_DEHASHED_KEY`, `MAGPIE_WHOISXML_KEY`,
`MAGPIE_FACTCHECK_KEY`, `MAGPIE_DIFFBOT_KEY` and `MAGPIE_OPENSANCTIONS_KEY`. Set `MAGPIE_HTTP_PROXY` to route normal source traffic through an HTTP or SOCKS proxy.

Google: `MAGPIE_GOOGLE_COOKIE`, `MAGPIE_GOOGLE_KEY`, optionally
`MAGPIE_GOOGLE_AUTHORIZATION`. Microsoft: `MAGPIE_TEAMS_TOKEN`. Tor:
`MAGPIE_TOR_PROXY`.

Active scanning, credential login, exploit execution, zone transfers and
provisioning of private resources are deliberately not launched by a search.
Those sources remain visible and link to their upstream tool, so an operator can
run them separately with the proper authority and scope.

## Run it locally

```bash
cargo run -p magpie-cli -- serve
# MAGPIE_BIND defaults to 0.0.0.0:80; for local development:
MAGPIE_BIND=127.0.0.1:8080 MAGPIE_DATA=./.data cargo run -p magpie-cli -- serve
```

The first boot prints a setup token:

```
Magpie first-time setup token: 60d2...
Open http://127.0.0.1:8080/setup and paste it.
```

Open `/setup`, create the administrator account, and **store the recovery key**
printed in the log. It is shown once; losing both the password and the recovery key
makes the data unrecoverable.

### Start over

All state lives under `MAGPIE_DATA` (default `/data`; `./.data` in the example
above). Stop the server before deleting it: SQLite keeps the deleted database open,
so a running process continues with the old users until it exits.

```bash
# Stop the server first (Ctrl-C, or kill the PID).
rm -rf .data
MAGPIE_BIND=127.0.0.1:8080 MAGPIE_DATA=./.data cargo run -p magpie-cli -- serve
```

The next boot prints a new setup token. Open `/setup`, paste it, and create the
administrator account again. Make sure the `MAGPIE_DATA` you delete is the one the
server actually uses. The default is `/data`, not `./.data`.

For the container, remove the volume as well:

```bash
docker compose -f deploy/docker-compose.yml down -v
docker compose -f deploy/docker-compose.yml up -d --build
docker compose -f deploy/docker-compose.yml logs magpie
```

## Docker

```bash
docker compose -f deploy/docker-compose.yml up -d --build
```

Then use the token from `docker compose logs magpie`. The container runs as uid
10001, drops all capabilities, has a read-only root filesystem and persists only
`/data`.

The container binds `0.0.0.0`, so cookies are `Secure` by default. That is correct
behind Cloudflare Tunnel, where the browser uses HTTPS. For a **local HTTP-only**
test on `http://localhost/`, set the explicit development override:

```bash
MAGPIE_COOKIE_SECURE=never docker compose -f deploy/docker-compose.yml up -d --build
```

Never use `never` on a network-reachable instance. For a reverse proxy that
terminates TLS on the same host, set `MAGPIE_COOKIE_SECURE=always`.

## Security checks

```bash
cargo test --workspace
cargo clippy --all-targets -- -D warnings
cargo audit
```

The controls, residual risks and deployment requirements are documented in
[`SECURITY.md`](./SECURITY.md). The short version: the keyring is encrypted,
but the SQLite file is **not yet SQLCipher-encrypted**, MFA is not implemented,
and the app must sit behind TLS (Cloudflare Tunnel or a reverse proxy). Do not
expose port 80 directly or call an unhardened deployment "fully compliant".

## Security notes

- No default credentials; setup is guarded by a single-use token.
- Passwords are Argon2id; sessions are server-side, 8-hour idle, rotated on login,
  `HttpOnly`, `SameSite=Lax`, and `Secure` by default for non-loopback listeners.
  Set `MAGPIE_COOKIE_SECURE=always|never` only to override that default.
- Login failures are counted durably (10 per account ⇒ 30-minute lockout); the
  unlock form has a 5-failure/15-minute throttle.
- Cross-origin mutations are rejected; CSP, `X-Frame-Options`, COOP/CORP,
  Permissions-Policy, `nosniff` and `no-store` are set on every response.
- Request bodies are capped at `MAGPIE_MAX_UPLOAD_MB` (default 50 MB) so photos
  fit; uploaded images are limited to 10 MB and validated by magic bytes (JPEG,
  PNG, WebP, GIF). Search queries are capped at 512 characters. The outbound
  fetcher allowlists ports 80/443, blocks private address ranges, pins validated
  DNS answers and caps streamed pages at 512 KiB.
- `cargo audit` reports 0 vulnerabilities with SQLx 0.9 / SQLite 0.40. It still
  reports 13 unmaintained/unsound warnings, including runtime `chrono`; these are
  tracked in [`SECURITY.md`](./SECURITY.md).
- Only one first-party script is loaded; there is no third-party JavaScript and the CSP sets `script-src 'self'`.
- The app never terminates TLS. HSTS and HTTPS redirects belong to the edge so that
  Cloudflare Tunnel deployments keep working.

## License

AGPL-3.0. See [`LICENSE`](./LICENSE).
