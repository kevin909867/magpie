# Magpie - Plan

> **This is the human-readable summary. For the full engineering specification, see [`IMPLEMENTATION.md`](./IMPLEMENTATION.md).** That document contains the architecture, module manifest reference, complete catalog plan, API, data model, UI tokens, security model, Docker/Cloudflare details, milestones and risks. If the two ever disagree, `IMPLEMENTATION.md` is authoritative.

Magpie is an all-in-one, self-hosted OSINT workbench: a single Rust web application in a single Docker container, reachable on port 80, with a clean Material Design UI and one settings row per tool containing an enable toggle and a **Setup** button.

Every person or organization investigated gets a permanent **identity record** with a stable ID. Name, email, phone, username, address, photos, searches and scan history all live under that one record, even across cases.

Access is protected by a real login system - `axum-login`, server-side sessions, Argon2id, TOTP, recovery codes and lockout - and everything at rest is encrypted: the database with SQLCipher, files and secrets with XChaCha20-Poly1305, all under one password-wrapped data key.

---

## What it does

- **Investigate one selector at a time** - username, email, phone, domain, IP, URL, image, name, organization, hash, crypto address, and more. Paste it, Magpie detects the type, and offers the modules that accept it.
- **Run real tools** - clones each upstream tool from its own repository on demand, pins it to a commit, builds it under `/data/tools`, smoke-tests it, then runs it as an unprivileged subprocess.
- **Normalize everything** - every tool's output becomes typed observations with provenance, timestamps, confidence, raw output and source URLs.
- **Keep cases** - targets, findings, graph, notes, evidence (hashed artifacts), audit trail and exports.
- **Pivot** - any value in a result can become the next selector, carrying case and provenance forward.
- **Consolidate one identity** - paste every detail you have (name, emails, phones, usernames, addresses, a photo). Magpie resolves them to one identity or creates it, then stores everything learned under that record.
- **Run the whole identity at once** - the planner picks the modules for each identifier and executes them in the background as one campaign.
- **Keep every search** - free-form intake, quick lookup, module run, external link and rescan each get a search ID and land in the identity's history. Related searches are linked by derivation, shared identifier and rescan lineage.
- **Rescan on demand** - `Incremental`, `Refresh` or `Full`. Magpie reuses prior results, runs only what can add information, and shows what is new, changed or gone.
- **Correlate identities** - results are matched against each other with explainable signals to propose accounts, aliases and addresses belonging to the same person, then expand again from what it finds.
- **Merge and split** - duplicates can be merged with a preview and undone for 30 days; a wrong merge can be split without losing history.
- **Watch every tool live** - an admin debug mode streams each tool's stdout, stderr and parser decisions as they happen.
- **Log in securely** - a maintained Rust auth stack, TOTP, recovery codes, durable lockout, session revocation and step-up for dangerous actions.
- **Encrypt everything at rest** - SQLCipher database, encrypted evidence and photos, encrypted secrets, one key hierarchy, and a printed recovery key.
- **Search through a chain, not one engine** - every capability has at least three providers, a circuit breaker, quota tracking and a keyless baseline, so an expired API key degrades results instead of breaking the app.

Everything that is *not* an individual OSINT tool is Rust: HTTP server, UI, auth, provider chains, encryption, job queue, installer, process supervision, parsers, storage, search, graph and export. No Node runtime, no SPA, no external database.

---

## The honest part about "everything in Awesome OSINT"

The list has **1,395 entries**, but only **158 distinct GitHub repositories** (~11%) and **1,097 distinct domains**. Most entries are websites, paid services, Telegram bots or desktop apps. They cannot be installed into a container, and pretending otherwise would produce a dishonest tool.

Magpie therefore treats the list as a **catalog** with four module kinds:

| Kind | Count | Setup | What it is |
|---|---|---|---|
| **Native** | ~16 | none | Rust implementations: DNS, RDAP, certificate transparency, IP intel, email auth, TLS, HTTP fingerprint, EXIF, text extraction, phone parsing, Wayback, dorks |
| **CLI** | ~46 | clone + build | Sherlock, Maigret, holehe, GHunt, theHarvester, subfinder, dnsx, httpx, Amass, Nuclei, ExifTool, PhoneInfoga, sn0int, and more |
| **Service** | ~8 | clone + build + supervise | SearXNG, changedetection.io, SpiderFoot, Cyberbro, Seekr, Taranis, VoidAccess |
| **Link** | ~1,230 | none | External sources opened with the selector prefilled (Shodan, crt.sh, Archive.today, Telegram search, company registries, …) |

Coverage is enforced by CI: `magpie catalog verify` fails if any vendored upstream entry has no mapping. The UI is explicit about which rows run locally and which open an external site.

---

## UI direction

Simple, clean, Material Design 3, and deliberately **not** "AI-looking":

- Flat surfaces, 1 px outlines, one muted blue accent, no gradients, glass, glow or purple.
- Dense tables and visible labels; monospace for identifiers; status shown as text, not color alone.
- Nav rail + top search bar; no hero sections, mascots, emoji icons or marketing copy.
- Light theme by default, dark follows the system, WCAG AA contrast, full keyboard support.
- Server-rendered Leptos (SSR); plain forms and links, with one small first-party script for client-side navigation and live search. Works with JavaScript disabled.

Main screens: Home (greeting, free-form intake, featured tool grid), Identity list, Identity dossier (identifiers, photos, searches, timeline, cases), Search ledger, Case subject, Campaign, Investigate, Run detail, Case workspace, Settings → Modules, Settings → Debug, Module detail, About (with coverage and AGPL source offer).

---

## Identity consolidation: one person, one record

The engine is the default workflow, not a separate feature. Every person gets a durable **Identity** with a stable UUID and its own database record. You paste a free-form block - a name, two emails, a phone, three usernames, a photo - and Magpie extracts editable typed seeds and resolves them to an existing identity or a new one. A case-scoped **Subject** attaches that identity to the case. Nothing runs until the seeds and identity are confirmed.

The planner uses each module's declared `consumes`/`produces` metadata to build a capability graph, then proposes tasks by expected value against cost and risk. It works in waves:

1. Native validators and cheap context on what you supplied.
2. High-yield passive tools (Sherlock, Maigret, holehe, theHarvester, subfinder).
3. Tools for high-confidence discoveries (an account yields a linked domain; a domain yields emails).
4. Deeper infrastructure and archive checks on derived domains and URLs.
5. Suggestions only - external links and active tools.

Derived identifiers are enqueued only above a confidence threshold, only within depth, run and time budgets, with cycle detection. Active scanning is opt-in; intrusive tools are never automatic.

Every result is normalized and then correlated using deterministic signals: shared normalized email, phone, account URL, avatar hash, PGP key, username reuse, name similarity, address text, bio similarity, co-occurring contacts. Scores are 0–100 from named points, with negative evidence and a veto. **85+ with at least two independent signals, one of them strong,** can be auto-linked; **55–84** is a proposed hypothesis that a human must accept; below 55 is ignored. Automatic links are labeled distinctly from user-confirmed claims, and accepting a match never silently confirms every claim. Every score decomposes into reasons.

Budgets are server-enforced: 40/120/300 runs, 10/20/60 minutes, depth 2/2/3 for guided/auto/deep modes, with hard caps of 500 runs, 4 hours and depth 4. Cancel kills running process groups. A campaign that hits a limit produces a partial dossier that says why.

**Identity records, photos and rescans.**

- Identifiers are typed and carry origin (`you`, `derived`, `imported`), confidence and status (`confirmed`, `unverified`, `rejected`). Strong identifiers such as email, phone, PGP key and crypto address are unique across identities; a collision offers attach or merge, never silent reassignment.
- Every identity-capable search must carry an identity ID. Every search - including a failed query or an external link that was only opened - is stored before it executes and appears in the identity's history. Related searches link by `derived_from`, `same_identifier`, `rescan_of` or a manual link.
- Photos are uploaded to the identity, hashed and stored under `/data`. A per-photo **Reverse image search** opens Google Lens, Yandex, Bing, TinEye, Lenso, Search4faces, PimEyes or FaceCheck in a new tab after a warning. Magpie never uploads the image, never calls a face API, never stores a face template and never imports results; you record a finding manually.
- **Rescan** at any time. `Incremental` runs never-run modules plus time-sensitive sources whose `rescan_after_hours` elapsed; `Refresh` reruns all time-sensitive modules; `Full` reruns everything after confirmation. Prior observations are reused, fresh pairs are skipped, and the result is a delta: new, changed, removed and new matches.
- Duplicate identities can be merged with a preview; the loser keeps its ID and `merged_into`. A merge is reversible for 30 days, and a split can always move identifiers, photos and searches to a new identity.

---

## Home and timezone

The home page greets you by the configured timezone: *Good morning* (05:00–11:59), *Good afternoon* (12:00–16:59), *Good evening* (17:00–21:59), otherwise *Good night*. The default is `inherit`, resolved from the Docker host's `TZ`, `/etc/localtime` or `/etc/timezone`, falling back to UTC; an IANA override is available in Settings. The greeting is computed server-side, so it is correct for remote users behind a tunnel.

Below the greeting: a free-form **What do you know?** intake, a one-identifier search, and a featured tool grid covering reverse image search (Google Lens, Yandex, Bing Visual, TinEye, PimEyes, FaceCheck), identity (username, email, phone, name), infrastructure (domain, IP, certificate), archives and deep web. The intake resolves identity-capable values to an existing record or creates a new one before any campaign starts. Tiles are catalog data, capped at eight per group, and make no network calls to third parties; reverse-image tiles and identity photos open the engine's page and never upload your image automatically.

---

## Login, security and encryption

**Login is a library, not homework.** Magpie uses `axum-login` 0.19 for authentication state and route guards, `tower-sessions` 0.15 with the SQLite store for server-side sessions, and `argon2` 0.6 for Argon2id password hashing. Magpie implements only two traits against its own database; it does not hand-roll cookies, session ids or password checks.

- **Two-step login.** Password, then TOTP if enrolled. The session is not authenticated until the second factor succeeds, so a half-finished login cannot reach a single data route.
- **Lockout that survives a restart.** 10 failures per account per hour → 30 minutes, doubling to 24 hours. 20 failures per IP per hour → `429`. 60 per subnet per hour catches spraying without locking the accounts being sprayed.
- **No username oracle.** Unknown users are checked against a dummy Argon2id hash, so a bad username costs the same time as a bad password and returns the same message.
- **Session hygiene.** The session id is cycled on login and on any privilege change, idle timeout 24 h, absolute 14 days, no `Domain` cookie, `__Host-` prefix at the edge, and a session list you can revoke from Settings.
- **Step-up.** Changing the password, secrets, installs, identity purge and debug mode require a full authentication from the last 15 minutes.
- **Recovery.** Ten single-use recovery codes, Argon2id-hashed, plus a printed recovery key for the database. Passkeys (WebAuthn via `webauthn-rs`) are schema-ready and ship after 1.0.

**Encryption at rest uses envelope encryption, not the password hash.**

- A random 32-byte **data key** encrypts the database with SQLCipher 4 (AES-256 + HMAC-SHA512 per page) and files with XChaCha20-Poly1305 (the `aead` STREAM construction, 64 KiB chunks).
- A **key-encryption key** derived from your password with Argon2id and its own salt wraps that data key in `/data/keyring.json`. Deriving the key from the stored password *hash* would hand an attacker the lock and the key together, because the hash lives on the same disk; the verifier hash stays a verifier.
- **Password change is instant.** Only the 32-byte wrapped key changes, so there is no database rekey and no downtime. `magpie db rekey` rotates the data key when you want it.
- **After a restart the instance is locked.** `/healthz` says `locked: true` and every data route returns `423` until you unlock with the password or the recovery key. `MAGPIE_UNLOCK_FILE` supports unattended restarts, with the trade-off documented.
- **No backdoor.** Lose the password and the recovery key and the data is unrecoverable. The setup dialog says so before you continue.

**Compliance has a name and a version.** Magpie targets **OWASP ASVS 5.0.0 Level 2**, with Level 3 on authentication, session management and security logging, and follows **NIST SP 800-63B-4 AAL2** for authenticators. `magpie compliance report` generates a per-requirement self-assessment from the official ASVS CSV, with an evidence pointer and a public gap register; ZAP baseline, `cargo audit` and `cargo deny` run in CI, and the SBOM ships with the image. TLS, HSTS and the HTTPS redirect are deliberately the edge's job for Cloudflare Tunnel compatibility and are marked `edge`, not `met`. This is a verified self-assessment, not a certificate - no application is "fully compliant" without naming a version, a scope and evidence.

---

## Search engines and fallbacks

One search engine is a single point of failure, so Magpie has a **provider chain** for every capability: web, news, images, video, code, documents, archive, academic, people, breach, domain, certificate, IP, threat, maps, company, social, crypto.

- **Providers are data, not modules.** About sixty engines live in `catalog/providers/*.toml`: SearXNG, Brave, Google CSE, Serper, SerpAPI, Exa, Tavily, Mojeek, Kagi, Marginalia, DDG Lite, GDELT, Wikipedia, Wikidata, GitHub, grep.app, Common Crawl, Wayback CDX, OpenAlex, Crossref, arXiv, Shodan, Censys, FOFA, ZoomEye, Netlas, VirusTotal, OTX, GreyNoise, AbuseIPDB, urlscan, RDAP, crt.sh, HIBP, DeHashed, Intelligence X, Nominatim, Overpass and more.
- **Every capability has at least three providers**, the web chain has six, and CI fails if a chain is too short or has no keyless option. The bundled SearXNG instance means a fresh install searches the web with no accounts anywhere.
- **Access modes are enforced, not documented.** `api`, `builtin` and `public` may be automated; `link` engines (Google, Bing, PimEyes, FaceCheck, Truecaller) never are. Face search stays manual and Magpie never uploads the photo.
- **Failures are classified.** Auth and quota errors open a circuit until the key changes or the window resets; rate limits respect `Retry-After`; timeouts and 5xx count toward the breaker; bad JSON raises a debug event. Three successes or six attempts per search, whichever comes first.
- **Results merge with provenance.** Dedupe by canonical URL, keep `also found on`, cap at 200, and never invent a snippet. If every provider fails, the UI says `Sources unavailable` and offers the same query as links - it never shows a fake empty result.
- **Settings → Search** has a toggle and a Setup/Test button per provider, chain reordering, quota state and the exact list of third parties that receive a query.

---

## Debug mode

Admin-only and off by default. When enabled, `/settings/debug` shows every active run grouped by campaign, with a live multiplexed console for stdout, stderr, Magpie's own logs and parser decisions. You can filter by module or run, pause follow, search, copy, and download a redacted capture. `trace` level shows how each raw line became an observation - or why it did not.

Captures are redacted, expire after 7 days by default (max 30), capped at 500 MB, and deleted with the run or case. Enabling debug requires re-authentication and is audited. Secrets never appear; selector values do, so the UI warns that debug logs contain personal data.

---

## Architecture at a glance

```
Browser
  │ HTTPS at Cloudflare edge
cloudflared (user-managed)
  │ plain HTTP → localhost:80
┌──────────────────────────────────────────────────────────┐
│ magpie container                                         │
│  axum-login + CSRF + rate limit + security headers       │
│  Leptos pages / JSON API / SSE                           │
│  provider chains (search, news, breach, infra)           │
│  job queue (SQLite) → run workers                        │
│      ├─ native modules (in-process Rust)                 │
│      ├─ cli modules (subprocess, unprivileged)           │
│      └─ service supervisor (loopback, /svc/:id proxy)    │
│  SQLCipher WAL (identities, searches, runs) + keyring    │
│  /data/tools · /data/evidence · /data/identity-photos    │
└──────────────────────────────────────────────────────────┘
```

- One process; no Redis, no broker, no Postgres.
- Jobs and SSE events persist in SQLite, so runs survive restarts and browser reconnects.
- Builds are serialized; runs are concurrent (default 4); each module is concurrency 1.
- Module manifests are data: a tool is a TOML manifest + optional parser, not new application code.

---

## Deployment and Cloudflare Tunnel

- Multi-arch Docker image, non-root (uid 10001), read-only rootfs, dropped capabilities, `/data` as the only volume.
- Listens on **plain HTTP port 80**; published as `80:80`. Two variants: `slim` (~100 MB, native + links) and `full` (~1 GB, adds Python/Go/Perl/Node toolchains for tool installs).
- `docker compose up -d`, open `http://host/`, complete first-run setup using the one-time token from the container logs.
- **Cloudflare Tunnel compatible by design, not by integration.** No tunnel code is implemented. The app never redirects HTTP→HTTPS, never sets HSTS, accepts the forwarded host, optionally trusts `CF-Connecting-IP`, sends SSE heartbeats every 15 s (Cloudflare closes idle streams around 100 s), keeps HTTP responses under 30 s (Cloudflare's 524 limit is 125 s), and caps uploads at 50 MiB (Cloudflare Free/Pro cap is 100 MB).
- Documented example `cloudflared` ingress points at `http://magpie:80`; TLS stays at the edge.

---

## Milestones

| Phase | Scope | Weeks |
|---|---|---|
| M0 | These two documents | done |
| M1 | Foundation: config, SQLCipher + envelope keys, login (axum-login, Argon2id, TOTP, lockout), design tokens, layout, health | 4 |
| M2 | Native modules, selector engine, job queue, SSE, run page | 3 |
| M3 | Installer (all strategies), Settings → Modules, 12 flagship tools | 3 |
| M4 | Cases, observations, FTS, evidence, export | 3 |
| M5 | Catalog sync, 1,395 link entries, provider chains and fallback, coverage gate, About panel | 3 |
| M6 | Entities, graph, pivots, GEXF export | 3 |
| M7 | Service modules, supervisor, reverse proxy, experimental watchers | 3 |
| M8 | Unified campaigns: identity records, identity resolution, search ledger, subjects, intake, planner, scheduler, budgets, campaign UI | 4 |
| M9 | Identity consolidation, photos and manual reverse-image search, rescans/deltas, related-search links, correlation, claims, match review, dossier, merges | 5 |
| M10 | Debug console, parser trace, greeting/timezone, featured home grid | 2 |
| M11 | Security suite, campaign-abuse tests, Cloudflare validation, release | 3 |

**~36 weeks to v1.0** for one experienced Rust developer. M3 is the functional core; if schedule slips, cut graph and watchers before cutting correlation, auth hardening or live logs.

---

## Key decisions and trade-offs

1. **Catalog, not bundling.** Websites stay links. This is the only truthful way to claim full list coverage.
2. **Install on demand, pinned by commit.** Keeps the image small, avoids redistributing third-party code, and makes failures recoverable.
3. **Server-rendered Rust (Leptos SSR).** No frontend build chain, fast pages, less to secure, and it satisfies "everything in Rust" better than a React app.
4. **SQLite for everything.** One file to back up, FTS5 included, plenty for a single-node investigator tool.
5. **SSE with persisted events.** Survives Cloudflare's idle timeout and browser disconnects; no WebSocket complexity.
6. **Security defaults over convenience.** No default password, one-time setup token, auth on, active scans opt-in and consented, tool output always escaped.
7. **Licensing boundaries are explicit.** Code is AGPL-3.0; catalog data is CC BY-SA 4.0 and ships as a separate artifact; upstream tool licenses are shown before install.
8. **Deterministic correlation, not opaque AI.** Every match is a sum of named signals with a versioned weight file; no embeddings or LLM decide who someone is.
9. **Bounded recursion.** The engine can chase a lead but cannot run away: depth, run, time and derived-seed budgets are enforced server-side, and active scanning is never automatic.
10. **Identity is the durable unit; cases are views.** A person keeps one ID across cases, searches and rescans. Subjects are case-scoped, identities are not. This is what makes consolidation possible without turning every case into a separate silo.
11. **Manual face search, not biometrics.** Photos are stored and hashed, but Magpie never computes face templates, never calls a face API and never imports matches. Reverse image/face search is a user-initiated browser action recorded in the ledger.
12. **Auth is a maintained library, not custom code.** `axum-login` plus server-side sessions is the boring, widely used choice; rolling our own cookie and session logic would be the risky one.
13. **Envelope encryption, not a password-derived database key.** A random data key is wrapped by a password-derived key, so the stored verifier hash is never key material and a password change rewraps 32 bytes instead of re-encrypting gigabytes.
14. **Provider chains, not a single search vendor.** Any one engine can rate-limit, raise prices or disappear; a ranked chain with health scoring and a keyless baseline keeps the product working.
15. **Compliance is measured, not claimed.** ASVS 5.0.0 L2 with a generated per-requirement report and a public gap register is more useful than a badge, and it is honest about the edge-owned controls.

---

## Main risks

| Risk | Mitigation |
|---|---|
| Upstream tools break or change flags | Pinned commits, lockfiles, smoke tests, per-module degraded state, raw output retained |
| Large image / slow installs | Slim and full variants, serialized builds, shared caches, release binaries where checksummed |
| Running third-party code | Unprivileged, read-only rootfs, no secrets by default, consent, optional bwrap/gVisor |
| Legal/ToS exposure | High-risk tools off by default, no credential attacks, acceptable-use gate, link-only for questionable entries |
| Cloudflare buffering/timeouts | Async jobs, 15 s SSE heartbeat, `no-transform`, short responses, documented zone settings |
| Scope creep | Wave gates and a CI-enforced coverage definition; links satisfy breadth, tools satisfy depth |
| Recursive search runs away in cost or traffic | Server-enforced depth/run/time/domain budgets, cycle detection, cancel cascades |
| False identity matches defame someone | Named signals, calibrated thresholds, human review, negative evidence, no auto-merge |
| Person-profiling misuse or doxxing | Lawful-basis gate, no automated face recognition or contact, derived-data expiry, audit |
| Identity over-merge contaminates a record | Strong identifiers unique, weak matches reviewed, merge preview, reversible split, per-identifier provenance |
| Face photos create biometric-law exposure | Manual per-photo search only, no templates or comparison, explicit consent, no scraping, legal review |
| Search ledger becomes an unbounded sensitive history | Retention follows identity/case, append-only purge/anonymize, admin-only export |
| A search provider changes terms, quotas or shuts down | Provider registry as data, minimum chain depth in CI, breaker and quota state, keyless baseline, link-only fallback |
| Account takeover through the login surface | `axum-login` sessions, Argon2id, durable lockout, TOTP, timing parity, step-up, session revocation |
| Lost password and recovery key mean permanent data loss | Recovery key printed at setup with explicit confirmation, no-backdoor policy documented, restore and unlock drill before release |
| Encryption is claimed but never tested | Wrong-key, tamper, rewrap and rekey tests in CI, plus a locked-state route matrix |
| Compliance drifts after release | Versioned ASVS mapping, generated evidence, CI gate, dated gap register every release |

---

## Repository shape

```
crates/        magpie-core, -db, -catalog, -search, -auth, -install, -runner, -drivers, -web, -cli
               magpie-web/src/ui/ holds the Leptos components (server rendered)
static/        hand-written CSS and a small first-party JavaScript file; no bundler
migrations/    forward-only SQL
catalog/       vendored upstream snapshot (CC BY-SA), entries, providers, overrides
deploy/        Dockerfile, compose, entrypoint, cloudflared example
docs/          per-module notes, operations, compliance evidence
tests/         golden fixtures, integration, fault injection, optional e2e
```

## Definition of done for v1.0

- `docker compose up -d` yields a working instance on port 80 with no external services.
- First-run setup, login, and one native run complete in under two minutes.
- Twelve flagship tools install from a clean state and produce parsed results.
- All 1,395 upstream entries are present and searchable; CI coverage gate passes.
- A case can be created, investigated, searched, graphed, exported and restored from backup.
- An identity with five mixed identifiers and a photo produces a bounded campaign and a dossier with explained matches, reviewable and exportable.
- A second search for a known email resolves to the same identity; merge and split preserve history; an incremental rescan produces a delta with no duplicate runs.
- Every run and external link open appears in the search ledger with a search ID and its related links.
- Debug mode streams a running Python tool and a Go tool live, with parser trace and no secret leakage.
- Home greeting is correct in the inherited host timezone and in an IANA override across DST.
- Full journey works through a Cloudflare Tunnel: no redirect loop, no 524, SSE survives ten minutes idle, 50 MiB upload succeeds.
- Login works end to end with TOTP, recovery codes and lockout; a spray from one IP is throttled without locking the targeted accounts, and an unknown username is indistinguishable from a wrong password.
- A copied database, evidence file and backup yield no plaintext without the password or recovery key; opening with a wrong key fails cleanly; a password change leaves the database key untouched.
- With the primary search provider forced to return 401, a search still returns fallback results and the attempt chain is visible; all providers failing shows `Sources unavailable`, never a fake empty result.
- The ASVS 5.0.0 L2 self-assessment is generated, dated and published with its gap register.
- Security suite passes; no secrets in logs; AGPL source link and catalog attribution visible.
