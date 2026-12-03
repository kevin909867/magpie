# Magpie - Full Implementation Plan

| | |
|---|---|
| **Document** | `IMPLEMENTATION.md` - authoritative engineering plan |
| **Status** | Draft for build |
| **Version** | 1.0 |
| **Date** | 2026-12-03 |
| **License** | Code: AGPL-3.0. Catalog data: CC BY-SA 4.0 (see §16) |
| **Upstream snapshot** | `jivoi/awesome-osint` @ `4913750` era, vendored under `catalog/upstream/` |
| **Target** | Single-container, self-hosted, web-accessible OSINT workbench |

> Human-readable summary: see [`PLAN.md`](./PLAN.md). That document is deliberately short. This one is the build reference: if the two disagree, this file wins.

Contents: [0 Reading guide](#0-how-to-read-this-document) · [1 Summary](#1-executive-summary) · [2 Goals](#2-goals-non-goals-success-criteria) · [3 Product](#3-product-definition) · [4 Coverage](#4-coverage-model--everything-in-awesome-osint) · [5 Architecture](#5-architecture) · [6 Module system](#6-module-system) · [7 Catalog](#7-module-catalog) · [8 Data model](#8-data-model) · [9 HTTP](#9-http-interface) · [10 UI](#10-ui-specification) · [11 Security](#11-security) · [12 Deployment](#12-deployment) · [13 Performance](#13-performance-and-capacity) · [14 Observability](#14-observability) · [15 Testing](#15-testing-strategy) · [16 Legal](#16-legal-ethics-and-licensing) · [17 Roadmap](#17-roadmap-and-milestones) · [18 Risks](#18-risks-and-mitigations) · [19 Unified engine](#19-unified-investigation-engine) · [20 Debug mode](#20-debug-mode-and-live-diagnostics) · [21 Appendices](#21-appendices)

---

## 0. How to read this document

Sections 1–4 define **what** is being built and why the scope is shaped the way it is. Sections 5–7 define the **module architecture and catalog**, which is the heart of the project. Sections 8–10 define **data, API and UI**. Sections 11–13 cover **security, deployment and Cloudflare Tunnel compatibility**. Sections 14–18 cover **quality, legal, schedule and risks**. Sections 19–20 specify the **identity engine, search ledger, rescans and live debug mode**. Section 21 is the appendices.

Every requirement that matters has an ID (`FR-*`, `NFR-*`, `SEC-*`, `DEP-*`) so implementation and review can reference it. Milestones in §17 map requirements to delivery.

Conventions used:

- **MUST / SHOULD / MAY** follow RFC 2119.
- `monospace` is a path, command, identifier or schema field.
- "Tool" means third-party upstream software cloned from its own repository. "Module" means the Magpie-facing unit that wraps a tool, a native Rust capability, a long-running service, or a catalog link.
- "Selector" means a typed piece of input (username, email, domain, …).

---

## 1. Executive summary

Magpie is a self-hosted OSINT workbench: one web UI, one Rust service, one Docker container, port 80. It gives an investigator a single place to run username, email, phone, domain, IP, image, social-media and infrastructure checks, keep the results in cases, pivot across identifiers, and export evidence.

The Rust application owns everything that is not an individual OSINT tool: HTTP server, authentication, UI, job queue, process supervision, parsing, normalization, storage, search, graph, export and settings. Third-party tools are **never vendored into the image**. Each one is cloned from its own upstream repository on demand, pinned to a commit, built in an isolated directory under `/data/tools/<id>`, smoke-tested, and then invoked as a subprocess. The web UI exposes one row per module with an enable toggle and a **Setup** button.

The full Awesome OSINT list is treated as a **catalog**, not as a binary distribution. The upstream list has 1,395 entries but only 158 distinct GitHub repositories (~11%); the remaining ~89% are websites, paid services, Telegram bots, desktop applications or dead projects. Magpie therefore has four module kinds:

| Kind | Count (target) | Setup required | Runs where |
|---|---|---|---|
| `native` | ~16 | No - built into the binary | In-process Rust |
| `cli` | ~45 | Yes - clone + build | Subprocess, unprivileged |
| `service` | ~8 | Yes - clone + build + supervise | Loopback HTTP process |
| `link` | ~1,230 | No | Browser, opens upstream site with selector templated in |

This is the only honest way to deliver "basically everything in Awesome OSINT" in one tool: anything with a usable repository becomes runnable; everything else remains one click away, with its category, description and a prefilled query. Coverage is enforced mechanically - a CI check fails if an upstream entry has no catalog mapping.

The UI is built from server-rendered Leptos components. There is no Node build step, no WASM bundle, no SPA and no browser JavaScript. Styling is a small hand-written stylesheet with a restrained, data-first treatment: flat surfaces, 1 px outlines, one accent color, dense tables, visible labels, no gradients, glass, glow, emoji or hero marketing. WCAG AA contrast, keyboard-first operation, light theme.

Deployment is a multi-arch image listening on plain HTTP port 80, with `/data` as the only persistent volume. It never redirects HTTP to HTTPS and never assumes it terminates TLS, which makes it work unchanged behind Cloudflare Tunnel. Long-running work is asynchronous and streamed over SSE with 15-second heartbeats, because Cloudflare closes idle streams at roughly 100 seconds and caps proxied request bodies at 100 MB on Free/Pro.

The primary workflow is **identity-centric**, not tool-centric. Every person or organization gets a durable identity record with a stable ID. Multiple identifiers and photos for that identity are entered together, planned across modules, executed as a bounded recursive campaign, correlated into claims and explainable match hypotheses, and reviewed in a dossier. Every investigative search - quick lookup, module run, external link, rescan - receives its own ID and is recorded in that identity's search history, with related searches linked. An identity can be rescanned at any time to collect what changed. A live debug console exposes each tool's output and parser decisions. The home page greets the operator in the host's timezone and surfaces a curated launcher for reverse-image, identity and infrastructure sources.

---

## 2. Goals, non-goals, success criteria

### 2.1 Goals

- **G1 - One workspace.** A user can investigate a selector end-to-end without leaving the app: choose modules, run them, read normalized results, pivot to a new selector, save to a case, export.
- **G2 - Real tool integration.** At least 40 upstream tools installable from their own repos and runnable through the UI, with typed inputs and parsed outputs - not just links.
- **G3 - Complete catalog.** Every entry in the vendored Awesome OSINT snapshot is present in the app, searchable and categorized; entries backed by a usable repo are installable; the rest are one-click link modules.
- **G4 - Operational simplicity.** `docker compose up -d` → working instance on port 80, first-run admin setup, no external database, no Redis, no message broker, no Node runtime.
- **G5 - Edge-friendly.** Works behind Cloudflare Tunnel (and plain nginx) without code changes: no redirect loops, no idle-stream kills, no oversized requests, correct client IP handling.
- **G6 - Defensible defaults.** Auth on by default, no default password, no secrets in logs, untrusted tool output escaped, active scanning opt-in with explicit consent, auditable runs.
- **G7 - Maintainable module system.** Adding a tool is a manifest plus (usually) no Rust code; updating a tool is a pinned ref change; a broken upstream degrades to a clear error without taking down the app.
- **G8 - Unified investigation.** One identity can hold many identifiers and photos; a planner uses the capability graph to run the right modules in the background, derive new seeds, correlate records and produce a reviewable dossier with explainable matches.
- **G9 - Live transparency.** An admin debug mode streams every tool's stdout, stderr and parser decisions in real time, with redaction, retention and strict access control.
- **G10 - Identity consolidation.** Every identity and every search has a stable ID and a database record. Searches attach to the identity they concern, related searches are linked, duplicates can be merged or split, and any identity can be rescanned without redoing work.

### 2.2 Non-goals (v1)

- **NG1** - Multi-tenant SaaS. One instance = one trust boundary, one admin, optional additional users later.
- **NG2** - Bundling breach corpora, credential dumps, or scraped personal data. Magpie queries sources; it does not ship datasets.
- **NG3** - Automated credential attacks, password spraying, CAPTCHA solving, or ban-evasion. Modules that do this upstream are excluded from the default catalog or flagged `prohibited`.
- **NG4** - A plugin marketplace with remote code execution from arbitrary manifests. Manifests are local, reviewed, and versioned with the app.
- **NG5** - Mobile apps, public API for third parties, billing, teams/roles (v1).
- **NG6** - Implementing Cloudflare Tunnel itself. Magpie only guarantees compatibility; the user runs `cloudflared`.
- **NG7** - Perfect sandboxing of untrusted third-party tools. Isolation is best-effort and documented honestly (§11.8); the container is the real boundary.
- **NG8** - Automated biometric identification or face matching. Reverse-image search is a manual browser action on a photo the user supplies; no templates, embeddings or 1:N comparison.

### 2.3 Success criteria

| ID | Criterion | Measure |
|---|---|---|
| SC-1 | Cold start to usable UI | < 3 s on 2 vCPU, empty `/data` |
| SC-2 | First-run flow | Admin password set, one native module run completed in < 2 min |
| SC-3 | Tool install | `sherlock` installed from repo in < 90 s on 4 vCPU; visible progress; failure is actionable |
| SC-4 | Run throughput | 4 concurrent tool runs; UI stays responsive; page TTFB < 200 ms |
| SC-5 | Coverage | 100% of vendored upstream entries mapped; `magpie catalog verify` exits 0 |
| SC-6 | Cloudflare | Full user journey through a tunnel with no 5xx/524, no redirect loop, SSE survives 10 min idle |
| SC-7 | Security | Auth bypass, CSRF, XSS and SSRF test suites pass; no secret in logs |
| SC-8 | Export | Case export produces a self-contained archive with provenance and hashes |
| SC-9 | Unified campaign | Five mixed identifiers produce a bounded campaign and a dossier with at least one explained match; no duplicate runs; cancel kills children |
| SC-10 | Correlation quality | Precision ≥ 0.90 and recall ≥ 0.70 on the labeled fixture set; every match exposes its signals |
| SC-11 | Debug | Python and Go tool output streams live; parser trace matches observations; no secret appears in any capture |
| SC-12 | Identity consolidation | A second search for the same email resolves to the existing identity; all prior searches are visible under it; a rescan produces a reviewable delta; merge and split preserve audit history |
| SC-13 | Photos | A user uploads a photo and records a manual reverse-image search under the identity; the app never uploads the image itself |

---

## 3. Product definition

### 3.1 Users

| Persona | Needs | Constraints |
|---|---|---|
| **Solo investigator / researcher** | Fast ad-hoc lookups, saved cases, reproducible evidence | Runs on a VPS or homelab; exposes via tunnel; not a Linux expert |
| **Threat intel analyst** | Domain/IP/infrastructure pivots, breach and reputation checks, case notes | Cares about provenance and export |
| **Journalist / fact-checker** | Username/email/image/archive checks, timeline of captures | Legal caution, minimal footprint |
| **Developer / maintainer** | Add modules, pin versions, debug adapters | Wants manifests, logs, deterministic tests |

### 3.2 Core concepts

- **Selector** - a typed identifier. Canonical types: `username`, `email`, `phone`, `domain`, `ip`, `url`, `person_name`, `organization`, `image`, `video`, `hash`, `crypto_address`, `vehicle_plate`, `vin`, `mac`, `onion`, `asn`, `certificate`, `keyword`. Each has a parser, normalizer and validator. The UI auto-detects type on paste and orders modules by relevance.
- **Module** - a unit of capability with a stable `id`, manifest, risk level and lifecycle state. One module may wrap one tool, one native routine, one long-running service, or one external link.
- **Run** - one module executed against one selector inside a case. Runs are asynchronous jobs with logs, status, timing, resource usage and a raw output artifact.
- **Observation** - a normalized, typed result produced by a run. It carries provenance, confidence, attributes and zero or more extracted entities.
- **Entity / Edge** - deduplicated graph nodes derived from observations, and labeled relationships between them (`account_on`, `resolves_to`, `registered_by`, `same_as`, `mentions`, …).
- **Case** - the workspace that groups targets, runs, observations, notes, evidence and an audit trail.
- **Pivot** - launching a new run from an entity or observation value, carrying case and provenance forward.
- **Evidence** - an immutable artifact (screenshot, downloaded document, raw tool output, archived page) with SHA-256, source URL, capture time and chain-of-custody metadata.
- **Identity** - the durable, instance-wide record of one person or organization. It owns a stable UUIDv7 that never changes, a display name, identifiers, photos, notes, tags, search history, scan history and merge lineage. The identity is the consolidation point for everything learned about that person.
- **Identity identifier** - a typed value attached to an identity (`name`, `alias`, `email`, `phone`, `username`, `account_url`, `address`, `dob`, `organization`, `domain`, `pgp_key`, `crypto_address`), with origin, confidence, status (`unverified`, `confirmed`, `rejected`) and first/last seen. Strong identifiers are unique across identities.
- **Search record** - one investigative query against a source: a free-form intake, quick lookup, module run, campaign task, external link open, manual reverse-image search, import or rescan. It has its own stable ID, the identity it concerns, the normalized selector, the module, status, result count and links to related searches.
- **Rescan** - a new campaign for an existing identity that reuses prior results and runs only what can produce new information (`incremental`), time-sensitive modules again (`refresh`), or everything (`full`), producing a scan delta.
- **Subject** - a case-scoped investigation attached to exactly one identity. It holds the seeds being examined in that case and is the unit correlation and recursion operate on. The identity is the durable record; the subject is the case view.
- **Seed** - an identifier supplied by the user (`user`) or discovered by a module (`derived`), linked to a subject with a role and confidence.
- **Claim** - an interpreted assertion about a subject (name, alias, address, account, phone, email), derived from one or more observations, with provenance and confidence. Observations are what a tool said; claims are what Magpie concluded.
- **Match** - a scored hypothesis that two records, accounts or identities refer to the same entity. Matches carry named signals, a score and a review status (`proposed`, `accepted`, `rejected`).
- **Campaign** - one orchestrated investigation of a subject: a planned, budgeted, recursive set of runs that expands seeds and correlates results in the background.

### 3.3 Primary user journeys

**J1 - Quick username sweep.**
Paste `@johndoe` on the dashboard → Magpie detects `username`, offers Sherlock, Maigret, Blackbird, social-analyzer (installed ones first) → user selects three → runs queue, results stream in → a table groups hits by site with status and URL → user clicks "Save to case" → pivot chips for each discovered email/URL.

**J2 - Domain footprint.**
Enter `example.com` → modules: native DNS/RDAP/CT, subfinder, theHarvester, httpx, Amass (active) → results dedupe into subdomains, IPs, certs, emails → graph shows domain → subdomain → IP → ASN → user exports a technical report.

**J3 - First install.**
Settings → Modules → filter "Username" → Sherlock row shows `Not installed` → **Setup** → drawer streams clone, build, smoke test → row flips to `Ready` with version and size → toggle enabled → appears in Investigate.

**J4 - Evidence capture.**
Run `exiftool` on an uploaded image → GPS coordinates, camera model, timestamps → "Map" opens coordinates; "Archive original" stores the file with hash in the case; export includes the artifact manifest.

**J5 - Behind a tunnel.**
Operator starts the container, points `cloudflared` at `http://localhost:80`, visits the public hostname → first-run setup → logs in → runs a 6-minute Amass job → closes the laptop, returns, run completed; SSE reconnects and replays missed events.

**J6 - "Everything I know about this person."**
The homepage intake accepts a free-form block: a name, two emails, a phone number, three usernames and a photo. Magpie extracts typed seeds, resolves the emails, phone and username against existing identities, and offers `Attach to John Doe (id 0193…)` or `New identity`. The user confirms the chips and uploads the photo to that identity. `Start investigation` creates a case-scoped Subject and a Campaign under the same identity. In the background the engine runs native and installed tools for each seed, records every query as a search, derives new selectors, correlates accounts across sources, proposes aliases and addresses, and stops at its budget. The dossier shows confirmed identifiers, proposed matches with reasons, the photo, a timeline and the search history behind every claim. The user accepts two matches, rejects one, and resumes expansion from the accepted aliases.

**J7 - Live debug.**
The admin turns on Debug in Settings, runs Sherlock against a username, opens the Debug console, picks the live run, and watches stdout and stderr arrive line by line alongside parser decisions (`line → site hit → observation`). They filter to one module, pause follow, copy an error, and download the full log with secrets redacted.

**J8 - Consolidate and rescan.**
A month later the same identity is opened directly. Its page shows every search across two cases, the identifiers confirmed so far, and the photo added earlier. The user adds a new email and clicks `Rescan → Incremental`. Magpie reuses prior observations, reruns only modules whose sources may have changed, and returns a delta: four new accounts, one changed display name, one removed profile and two new match proposals. The rescan and every run it created are appended to the same search history and linked to the searches they extend.

### 3.4 UX principles

1. **Data first.** Every screen prioritizes values an investigator can act on; chrome recedes.
2. **One primary action per screen.** Dashboard = search; Run = run; Settings = save.
3. **Visible state.** Queued/running/succeeded/failed/timeout are always labeled, never implied by color alone.
4. **Progressive disclosure.** Advanced options and raw output are one click away, not on the main surface.
5. **No surprises.** Destructive actions confirm; active scanning warns; uninstalled modules are unmistakably unavailable.
6. **Explain the boundary.** Link modules are labeled `External`; a click leaves Magpie. Never pretend a link is a local run.

---

## 4. Coverage model - "everything in Awesome OSINT"

### 4.1 Measured upstream shape

Taken from the vendored snapshot at planning time:

| Metric | Value |
|---|---|
| Bullet entries with links | **1,395** |
| Distinct GitHub repositories | **158** (~11.3%) |
| Distinct external domains | **1,097** |
| Telegram links (`t.me` / `telegram.me`) | 54 |
| Category headings | 71 |

Of the 158 repositories, a further subset is not a runnable OSINT tool: awesome-lists, desktop GUI apps, browser extensions, dead projects, data-only repos, and libraries without a CLI. Estimated genuinely installable tools: **55–70**. That is the number the module catalog is built around.

### 4.2 Classification rules

Every upstream entry is classified deterministically, with manual overrides where the rules are wrong:

| Rule | Result kind | Installable |
|---|---|---|
| URL host is `github.com` / `gitlab.com`, repo has a release or build entrypoint, license permits use | `cli` or `service` | Yes, after manual manifest |
| Repo is an awesome-list, dataset, desktop-only app, browser extension, or archived > 3 years | `link` (with `repo` metadata) | No |
| URL is a website, API, SaaS, Telegram bot, or app store listing | `link` | No |
| Entry duplicates another (same normalized URL) | merged, aliases kept | - |
| Entry is explicitly harmful/illegal (credential attacks, CSAM-adjacent, doxxing marketplaces) | excluded with reason | No |

Classification is data, not code: `catalog/entries/<id>.toml` contains `kind`, `installable`, `excluded_reason`, `overrides`.

### 4.3 Catalog pipeline (mechanically enforced coverage)

```
catalog/upstream/awesome-osint.README.md   (vendored snapshot, CC BY-SA 4.0)
            │
            ▼  magpie catalog sync
   parse headings → categories
   parse bullets  → name, url, description
   normalize URL  → dedupe key
   classify       → kind + installable
   merge overrides (catalog/overrides/*.toml)
            │
            ▼
   catalog/entries/<slug>.toml  +  catalog/coverage.json
            │
            ▼  magpie catalog verify  (CI gate)
   fail if: unmapped entry, duplicate id, missing license for installable,
            bad selector template, dead pinned ref, schema violation
```

- FR-CAT-1: The sync tool MUST be deterministic; running it twice produces byte-identical output.
- FR-CAT-2: The sync MUST preserve upstream name, URL, description and category verbatim in fields, with our slug separate.
- FR-CAT-3: `magpie catalog verify` MUST fail CI when any vendored entry lacks an output entry.
- FR-CAT-4: Link templates MUST only interpolate percent-encoded selector values; no arbitrary URL construction from user text.
- FR-CAT-5: Catalog data MUST be loaded from disk at runtime (`/app/catalog`), not embedded in the binary, so the license boundary in §16 is clean and the catalog can be updated independently.

### 4.4 Link modules are first-class, not filler

A link module has: category, description, upstream URL, icon letter, selector template (optional), required selector type, and tags (`free`, `paid`, `signup`, `api-key`, `telegram`). The UI:

- shows them in the same category grid as runnable modules, sorted after installed tools;
- labels them `External` with an outbound icon;
- disables the row when the required selector type is not present, with a tooltip explaining why;
- records the click as a `link` search with status `opened` and in the audit trail; the link goes through `/go/:module_id`, which validates the catalog entry and redirects, so the record is written before the browser leaves;
- never iframes third-party sites by default (X-Frame-Options, CSP, privacy, and phishing risk).

Example template: `https://www.shodan.io/search?query={selector|urlencode}` with `input = "ip"`.

### 4.5 Coverage report

`/settings/about` and `magpie catalog verify --report` show:

```
Upstream entries        1395
Mapped                  1395  (100.0%)
  native                  16
  cli                     46
  service                  8
  link                  1325
Excluded (policy)          0
Installable now           62
Broken pins                0
Last sync             2026-12-03
```

---

## 5. Architecture

### 5.1 System context

```
                    Public internet
                          │
                   HTTPS (443, edge TLS)
                          │
                 ┌────────▼────────┐
                 │  Cloudflare     │  proxy, WAF, optional Access
                 └────────┬────────┘
                          │  tunnel (outbound-only from host)
                 ┌────────▼────────┐
                 │   cloudflared   │  user-managed, not part of Magpie
                 └────────┬────────┘
                          │  plain HTTP → localhost:80
┌─────────────────────────▼──────────────────────────────────────────┐
│ magpie container                                                    │
│                                                                     │
│  axum router ── auth ── CSRF ── rate limit ── security headers      │
│      │                                                              │
│      ├── Leptos SSR views + local static assets     │
│      ├── HTML pages (full document)                                 │
│      ├── JSON API + SSE stream                                      │
│      │                                                              │
│      ├── job queue (SQLite) ──► runner workers (tokio)              │
│      │                            ├── native module (in-process)     │
│      │                            ├── cli module (subprocess)        │
│      │                            └── service supervisor (loopback)  │
│      │                                                              │
│      └── repositories ──► SQLite WAL  /data/magpie.db               │
│                                                                     │
│  /data/tools/<id>/      cloned repos, venvs, binaries               │
│  /data/evidence/        content-addressed artifacts                 │
│  /data/cache/           pip/go/cargo caches, build logs             │
│  /data/keyring.json     wrapped data key (database, files, secrets)            │
└─────────────────────────────────────────────────────────────────────┘
```

### 5.2 Process model

- **One OS process.** Tokio multi-thread runtime; no sidecar API, no message broker.
- **HTTP server:** axum 0.8 on `0.0.0.0:80` (configurable `MAGPIE_BIND`).
- **Workers:** a fixed pool (default 4) claims jobs from SQLite. Job rows survive restart. `tokio::sync::Notify` wakes workers; a 2 s poll is the fallback.
- **Installer:** serialized (one build at a time) to avoid CPU/network thrash and interleaved pip/go caches.
- **Service supervisor:** starts enabled `service` modules on boot, restarts with exponential backoff (max 5 attempts/10 min), stops them on shutdown.
- **Native modules:** run in a blocking pool or async tasks with a hard timeout and a cancellation token; never on the HTTP handler's critical path.
- **Startup sequence:** load config → ensure `/data` layout → acquire instance lock (`/data/magpie.lock`, flock) → run migrations → load catalog → validate installed modules → start service modules → bind listener → print readiness line.

### 5.3 Repository layout

```
magpie/
├── Cargo.toml                  # workspace
├── crates/
│   ├── magpie-core/            # selectors, observations, entities, errors, config types
│   ├── magpie-db/              # sqlx pool, migrations, repositories, job queue
│   ├── magpie-catalog/         # manifest schema, validation, catalog sync, coverage
│   ├── magpie-install/         # git clone, toolchains, build jobs, checksum verify
│   ├── magpie-search/          # provider registry, fallback chains, health, result merge
│   ├── magpie-runner/          # process supervision, PTY, limits, adapters
│   ├── magpie-drivers/         # per-tool parsers (only where declarative mapping fails)
│   ├── magpie-auth/            # axum-login backend, Argon2id, TOTP, lockout, sessions
│   ├── magpie-web/             # axum routes, SSE, Leptos views, static
│   └── magpie-cli/             # binary `magpie`: serve, migrate, catalog, module, doctor
├── crates/magpie-web/src/ui/  # Leptos components (SSR)
├── static/                     # css, js, fonts, icons (vendored, hashed)
├── migrations/                 # sqlx migrations, forward-only
├── catalog/
│   ├── upstream/               # vendored Awesome OSINT snapshot + NOTICE
│   ├── entries/                # generated link + module entries (CC BY-SA)
│   ├── overrides/              # manual corrections (CC BY-SA)
│   └── coverage.json
├── deploy/
│   ├── Dockerfile
│   ├── docker-compose.yml
│   ├── entrypoint.sh
│   └── cloudflared.example.yml
├── docs/
│   ├── modules/                # per-module notes, quirks, flags
│   ├── compliance/             # ASVS evidence, generated self-assessment, gap register
│   └── operations.md
├── tests/
│   ├── fixtures/               # golden tool outputs
│   └── e2e/                    # optional fantoccini suite
└── xtask/                      # catalog sync, license audit, release helpers
```

### 5.4 Request lifecycle (HTML)

1. `tower-http` assigns request ID, applies security headers, compression (except SSE), body limit.
2. Auth middleware resolves session cookie → user; unauthenticated HTML requests redirect to `/login` with `next` validated to a local path.
3. CSRF middleware validates `Origin`/`Sec-Fetch-Site` for mutating methods and a signed token for forms.
4. Rate limiter keys on trusted client IP.
5. Handler loads state through repositories and renders a Leptos view.
6. If `HX-Request: true`, render a fragment; otherwise render the full layout. Both paths share the same template partial.
7. Response sets `Cache-Control: no-store` for HTML/API; static assets use immutable hashed names.

### 5.5 Run lifecycle

```
POST /api/runs
  validate selector, module installed+enabled, consent for active modules
  insert runs(status=queued) + run_events(seq=0,event=queued)
  202 { run_id }
        │
        ▼
worker claims (BEGIN IMMEDIATE … UPDATE status=running)
  emit started
  build CommandSpec (driver/manifest)
  spawn in /data/tools/<id>/runs/<run_id>/ with minimal env
  stream stdout/stderr → append run_events (throttled) + broadcast
  parse on completion → observations, entities, edges in one transaction
  store raw artifact gzip + sha256
  emit done { status, counts, duration }
        │
        ▼
UI: EventSource /api/runs/:id/events?last_event_id=N
  replay persisted events > N, then live; heartbeat every 15 s
```

Run states: `queued → running → (succeeded | failed | timeout | cancelled | interrupted)`. `interrupted` is assigned at boot to rows left `running`.

### 5.6 Install lifecycle

```
POST /api/modules/:id/install  → job(install) queued
  resolve manifest → verify kind=cli|service, license allowlist
  mkdir /data/tools/<id>, write manifest.lock.json
  git init + fetch --depth 1 origin <commit> + checkout FETCH_HEAD
  verify HEAD == pinned commit  (hard fail otherwise)
  strategy build (venv/go/cargo/node/release)
  smoke test (argv, expected exit, timeout)
  write module_state(installed, version, size, built_at)
  emit ready
Failure → state=broken(reason), logs retained, row shows "Setup failed - view log".
```

Uninstall removes `/data/tools/<id>` and marks `not_installed`; case data is retained (observations reference module id + version, not the binary).

### 5.7 Concurrency and limits

| Resource | Default | Config |
|---|---|---|
| Concurrent runs | 4 | `MAGPIE_MAX_RUNS` |
| Concurrent builds | 1 | fixed |
| Per-module concurrent runs | 1 | manifest `max_concurrency` |
| Run wall clock | 15 min | manifest `timeout_secs`, cap 60 min |
| stdout capture | 8 MiB | hard |
| stderr capture | 1 MiB | hard |
| Raw artifact | 32 MiB gzip | truncate with marker |
| Upload | 50 MiB app cap | `MAGPIE_MAX_UPLOAD_MB` (Cloudflare Free/Pro caps at 100 MB) |
| DB pool | 8 readers + 1 writer | sqlx |
| SSE connections per user | 10 | reject 429 beyond |

### 5.8 Technology choices

Versions verified at planning time; pin exact versions in `Cargo.lock` at bootstrap.

| Concern | Choice | Version | Why |
|---|---|---|---|
| Language | Rust, edition 2024 | 1.9x | User requirement; memory safety; single binary |
| Async runtime | `tokio` | 1.54 | axum ecosystem standard |
| HTTP | `axum` + `tower` + `tower-http` | 0.8.9 / 0.5 / 0.7.1 | Type-safe routing, middleware, SSE support |
| UI | `leptos` (ssr) | 0.8.23 | Typed Rust components, server rendered, no WASM bundle |
| DB | SQLite via `sqlx` | 0.9.1 | Embedded, WAL, async, migrations, no server |
| FTS | SQLite FTS5 | bundled | Search without extra service |
| Sessions | `tower-sessions` + SQLite store | current | Cookie sessions, server-side revocation |
| Password | `argon2` (Argon2id) | 0.6 | Modern KDF |
| IDs | `uuid` v7 | 1.x | Time-sortable |
| HTTP client | `reqwest` (rustls) | 0.12 | No OpenSSL in image; custom resolver for SSRF |
| DNS | `hickory-resolver` | 0.26.4 | Native DNS module |
| Certificates | `x509-parser` + `rustls` | current | TLS cert inspection |
| EXIF | `kamadak-exif` | 0.6.2 | Native metadata module |
| Phone | `phonenumber` | 0.3 | E.164 parsing/formatting |
| PTY | `portable-pty` | 0.9 | Interactive/stateful tools |
| Static assets | `rust-embed` | 8.14 | One binary + data dir |
| Frontend | none | - | Plain forms and links; no browser JavaScript |
| Fonts/icons | system UI stack, inline SVG | - | Offline, no CDN, CSP-safe |
| Logging | `tracing` + `tracing-subscriber` | current | Structured JSON to stdout |
| Testing | `cargo test`, `insta`, `reqwest` integration | current | Fast, deterministic |

No JavaScript framework, no bundler and no npm at runtime. Leptos renders on the server; navigation and CRUD are links and form posts. One first-party script upgrades same-origin links into in-place page swaps, polls running searches, and filters association lists. With JavaScript disabled every page still works as a normal server-rendered form and link flow.

### 5.9 Error taxonomy

All errors implement `AppError` with a stable code used by API and UI:

| Code | HTTP | Meaning |
|---|---|---|
| `auth.required` | 401 | No/invalid session |
| `auth.forbidden` | 403 | Authenticated but not allowed |
| `auth.csrf` | 403 | CSRF token invalid |
| `input.invalid` | 422 | Selector/manifest/body invalid |
| `module.not_found` | 404 | Unknown module id |
| `module.not_installed` | 409 | Module requires setup |
| `module.disabled` | 409 | Toggle off |
| `module.busy` | 429 | Per-module concurrency reached |
| `module.broken` | 502 | Installed but smoke test failing |
| `run.not_found` | 404 | Unknown run |
| `run.timeout` | 504 | Wall clock exceeded |
| `run.cancelled` | 409 | Cancelled by user |
| `limit.rate` | 429 | Rate limit |
| `limit.upload` | 413 | Body too large |
| `identity.not_found` | 404 | Unknown identity id |
| `identity.conflict` | 409 | Strong identifier already owned; body carries the owner |
| `identity.scan_in_progress` | 409 | A rescan is already active for this identity |
| `search.ledger_unavailable` | 500 | Ledger insert failed; the query was not executed |
| `storage.full` | 507 | Disk threshold hit |
| `internal` | 500 | Unhandled; logged with request id |

Error bodies for JSON: `{ "error": { "code": "...", "message": "...", "request_id": "..." } }`. HTML errors render a small page with the same code and request id.

---

## 6. Module system

### 6.1 Module kinds

| Kind | Execution | Install | UI affordance |
|---|---|---|---|
| `native` | In-process Rust, async or blocking pool | None | Toggle only; Setup disabled with "Built in" |
| `cli` | Subprocess, one-shot | Clone + build | Toggle + Setup + Update + Uninstall |
| `service` | Long-running loopback process | Clone + build + supervise | Toggle + Setup + Start/Stop + Open |
| `link` | Browser navigation | None | Toggle only; row opens upstream |

A module id is lowercase `[a-z0-9_]{2,40}`, globally unique, stable forever. Renaming requires an alias entry.

### 6.2 Manifest reference

Manifests live in the Rust repository under `catalog/entries/` for built-in definitions and are copied to `/data/tools/<id>/manifest.toml` at install time. **Never** read a manifest from the cloned upstream repo - upstream content is untrusted.

Illustrative manifest (flags and output shapes MUST be verified against the pinned revision before merge):

```toml
schema = 1
id = "sherlock"
name = "Sherlock"
category = "username"
kind = "cli"
description = "Hunt social media accounts by username across public sites."
homepage = "https://github.com/sherlock-project/sherlock"
repo = "https://github.com/sherlock-project/sherlock"
license = "MIT"
license_file = "LICENSE"
upstream = { ref = "v0.16.0", commit = "0000000000000000000000000000000000000000" }

[install]
strategy = "git-python"
requires = ["git", "python3"]
build = [
  ["python3", "-m", "venv", ".venv"],
  [".venv/bin/pip", "install", "--no-cache-dir", "-e", "."],
]
entrypoint = ".venv/bin/sherlock"
smoke = { argv = [".venv/bin/sherlock", "--version"], expect_status = 0, timeout_secs = 60 }
size_mb = 45

[run]
argv = ["{entrypoint}", "{selector}", "--json", "{workdir}/results.json", "--timeout", "20"]
stdin = "none"
timeout_secs = 180
max_concurrency = 1
workdir = "run"
artifacts = ["results.json"]
env = { PYTHONUNBUFFERED = "1" }

[adapter]
type = "file-json"
path = "results.json"

[[inputs]]
name = "selector"
type = "username"
required = true

[[outputs]]
kind = "social_account"
from = "$.sites[*]"
map = { value = "$.url_main", label = "$.site_name", present = "$.status" }

[risk]
level = "passive"
tos_risk = "medium"
requires_auth = false
requires_api_key = []
active_scan = false

[ui]
group = "Identity"
order = 10
enabled_by_default = false
docs = "docs/modules/sherlock.md"
```

Field rules:

| Field | Required | Rule |
|---|---|---|
| `schema` | yes | Must equal the app's supported manifest schema |
| `id` | yes | Unique, lowercase, stable |
| `kind` | yes | One of the four kinds |
| `repo` | for cli/service | `https://` only; host allowlist (`github.com`, `gitlab.com`, `codeberg.org`) |
| `upstream.commit` | for cli/service | Full 40-char SHA; tags are not sufficient |
| `license` | for cli/service | SPDX id; must be in the allowlist (§16.2) |
| `install.strategy` | for cli/service | See §6.3 |
| `install.build` | for cli/service | Array of argv arrays; never shell strings |
| `install.entrypoint` | for cli/service | Relative path inside module dir; no `..` |
| `run.argv` | for cli | Argv array; placeholders allowed; no shell |
| `run.timeout_secs` | yes | 10–3600 |
| `run.max_concurrency` | no | Default 1 |
| `inputs[].type` | yes | Selector type from §3.2 |
| `outputs[].from` | if adapter declarative | JSONPath (RFC 9535) or regex with named groups |
| `risk.level` | yes | `passive`, `active`, `intrusive` |
| `risk.tos_risk` | yes | `low`, `medium`, `high` |

Placeholders permitted in `run.argv`: `{entrypoint}`, `{workdir}`, `{selector}`, `{selector_type}`, `{case_id}`, `{run_id}`, and any declared API key as `{secret:NAME}`. Substitution is argv-level, not string-concatenated; values are validated against the selector grammar first.

### 6.3 Install strategies

| Strategy | Steps | Typical tools | Failure modes |
|---|---|---|---|
| `git-python` | clone → `python3 -m venv .venv` → `pip install -e .` or `-r requirements.txt` → entrypoint | Sherlock, Maigret, holehe, GHunt, theHarvester, Photon | missing system lib, build isolation, Python version |
| `git-go` | clone → `go build -trimpath -ldflags=-s -w -o bin/<n> ./cmd/<n>` | subfinder, dnsx, httpx, nuclei, phoneinfoga, leaker | modules requiring CGO, version mismatch |
| `git-cargo` | clone → `cargo build --release --locked` → copy binary | sn0int, check-if-email-exists | Rust version, long build |
| `git-node` | clone → `npm ci --omit=dev` → node entry | social-analyzer, Web-Check | native modules, lockfile drift |
| `git-perl` | clone → `perl Makefile.PL && make` or use bundled script | ExifTool | missing Perl modules; prefer vendored `exiftool` script |
| `git-release` | resolve pinned tag → download asset for `{os}-{arch}` → verify SHA-256 → extract | tools with reliable release binaries | asset naming drift, checksum mismatch |
| `native` | none | DNS, RDAP, CT, EXIF | - |

Rules:

- FR-MOD-1: Clone MUST use `git init` + `git fetch --depth 1 origin <commit>` or `git clone --filter=blob:none` then checkout, followed by `git rev-parse HEAD` equality check.
- FR-MOD-2: No install step may execute a shell string. Every build/run command is an argv array executed with `Command::new`, never `sh -c`.
- FR-MOD-3: Builds run with `HOME=/data/tools/<id>/home`, `TMPDIR=/data/tmp/<job>`, `PIP_CACHE_DIR=/data/cache/pip`, `GOCACHE=/data/cache/go`, `CARGO_HOME=/data/cache/cargo`, and a minimal `PATH`.
- FR-MOD-4: A failed build leaves logs at `/data/tools/<id>/build.log` (tail 2000 lines in UI) and sets `state=broken`.
- FR-MOD-5: Uninstall MUST refuse while a run or build for that module is active.
- FR-MOD-6: `git-release` assets MUST have per-platform SHA-256 values in the manifest; missing checksum = not installable.

### 6.4 Toolchains in the image

Two image variants:

| Variant | Contents | Approx size | Supports |
|---|---|---|---|
| `magpie:slim` | binary, `git`, `ca-certificates`, `tzdata`, `curl` | 90–120 MB | native + link modules |
| `magpie:full` | slim + `python3`, `python3-venv`, `pip`, `build-essential`, `go`, `perl`, `nodejs`, `unzip`, `xz-utils` | 850 MB–1.1 GB | all strategies |

The default compose file uses `full`. `WITH_TOOLCHAINS=false` builds slim. Version pins for Go/Node/Python are build args so rebuilds are reproducible. Toolchain presence is checked at install time and reported as a clear error (`missing toolchain: go`) rather than a cryptic build failure.

Toolchain sourcing matters: Debian bookworm's packaged Go (1.19) is **too old** for current ProjectDiscovery tools, which need 1.21+. The full image therefore installs Go from the official `go.dev/dl` tarball at a pinned version with a per-arch SHA-256, and Node from the official tarball rather than Debian's package. Python 3.11 from bookworm is acceptable; `python3-venv` and headers are installed. This is a hard requirement - building subfinder/httpx/nuclei against the distro Go will fail at compile time.

### 6.5 Runner contract

For every run the runner produces a `CommandSpec`:

```rust
pub struct CommandSpec {
    pub program: PathBuf,          // absolute, inside /data/tools/<id>
    pub args: Vec<OsString>,       // already substituted and validated
    pub cwd: PathBuf,              // /data/tools/<id>/runs/<run_id>
    pub env: BTreeMap<OsString, OsString>,
    pub stdin: StdinMode,          // None | Selector | File(path)
    pub timeout: Duration,
    pub stdout_cap: usize,
    pub stderr_cap: usize,
    pub pty: bool,
}
```

Execution rules:

- New process group (`setsid`), so cancellation kills the whole tree.
- `RLIMIT_NOFILE=1024`, `RLIMIT_CPU=timeout+30`, `RLIMIT_FSIZE=64 MiB`, `RLIMIT_CORE=0`.
- `PR_SET_NO_NEW_PRIVS` set in `pre_exec` on Linux.
- Environment is cleared, then only manifest `env`, declared secrets, `PATH`, `HOME`, `TMPDIR`, `LANG=C.UTF-8` are set.
- Cancel = `SIGTERM` to the group, wait 5 s, then `SIGKILL`.
- On timeout, status is `timeout`, partial output is still parsed and stored, and the UI labels it partial.
- Exit codes: `0` success; `1` tool-reported failure with stderr shown; `127` missing entrypoint (state → broken); signal death → failed with signal name.

### 6.6 Adapters and parsers

Two levels, declarative first:

**Declarative adapters** (no Rust code):

| Adapter | Input | Mapping |
|---|---|---|
| `json` | one JSON document | JSONPath per output |
| `jsonl` | JSON per line | JSONPath per line |
| `csv` | delimited text | column → field |
| `regex` | text | named capture groups |
| `table` | fixed-width/whitespace table | column indices |
| `file-json` / `file-jsonl` | artifact file | as above |
| `link-list` | one URL per line | value = URL |
| `none` | raw only | no observations (log-only modules) |

Mapping supports scalar coercion (`string`, `int`, `bool`, `timestamp`), presence flags, and a `confidence` expression (`static`, `field`, or `default`). Missing fields produce `null`, never an error, except when `required = true`.

**Rust drivers** implement the trait below and are registered in `magpie-drivers`:

```rust
pub trait Driver: Send + Sync {
    fn id(&self) -> &'static str;
    fn validate(&self, input: &Selector) -> Result<(), InputError>;
    fn command(&self, ctx: &RunContext) -> Result<CommandSpec, DriverError>;
    fn parse(&self, ctx: &ParseContext<'_>) -> Result<Vec<Observation>, ParseError>;
}
```

Driver selection is by manifest `driver = "name"`; absence means declarative. Rules:

- FR-MOD-7: Parsers MUST never panic on malformed input; they return `ParseError` with an offset and a redacted sample.
- FR-MOD-8: Parsers MUST cap observations per run (default 5,000) and merge duplicates by `(kind, value)`.
- FR-MOD-9: Raw output MUST always be retained even when parsing fails, so the user can inspect it.
- FR-MOD-10: Every driver needs a golden fixture test (`tests/fixtures/<id>/`) covering success, empty and malformed outputs.

### 6.7 Observation model

```json
{
  "id": "0193b2f0-7c1a-7c3e-9d1f-2f6a1b0c9e11",
  "run_id": "0193b2f0-...",
  "case_id": "0193b2e0-...",
  "module_id": "sherlock",
  "module_version": "v0.16.0@abc1234",
  "kind": "social_account",
  "selector": { "type": "username", "value": "johndoe" },
  "value": "https://github.com/johndoe",
  "label": "GitHub",
  "confidence": 0.95,
  "observed_at": "2026-12-03T10:00:00Z",
  "source_url": "https://github.com/johndoe",
  "raw_ref": "sha256:8f14e45fceea167a5a36dedd4bea2543",
  "attributes": { "status": "claimed", "http_status": 200 },
  "entities": [
    { "type": "username", "value": "johndoe", "role": "subject" },
    { "type": "url", "value": "https://github.com/johndoe", "role": "account" }
  ]
}
```

Kinds (extensible, validated by enum in `magpie-core`): `social_account`, `profile`, `email`, `phone`, `dns_record`, `subdomain`, `ip_address`, `asn`, `whois_record`, `certificate`, `http_service`, `technology`, `breach`, `document`, `image_metadata`, `video_metadata`, `geo_point`, `crypto_address`, `organization`, `person`, `note`, `error`.

Confidence guidance: `1.0` authoritative API; `0.9` direct page hit with positive signal; `0.7` tool heuristic; `0.5` inferred/guessed (must be labeled in UI); `<0.5` not stored as a finding, only raw.

### 6.8 Capabilities, risk and consent

| Flag | Effect |
|---|---|
| `risk.level = passive` | Normal run button |
| `risk.level = active` | Amber badge; first run per module per session requires a consent dialog |
| `risk.level = intrusive` | Red badge; global `MAGPIE_ALLOW_INTRUSIVE=false` default; per-run typed confirmation `RUN` |
| `active_scan = true` | Excluded from "Run all"; shows scope reminder |
| `requires_auth = true` | Setup instructs how to link an account; warns about ban risk |
| `requires_api_key = [..]` | Settings asks for keys before enabling; keys stored encrypted |
| `tos_risk = high` | Warning in module detail and consent dialog; not enabled by default |

Consent is recorded in `audit_log` with user, module, selector hash, timestamp and the exact warning version. There is no way to silently run an intrusive module.

### 6.9 Failure handling and health

- Retries: only for install/download steps, max 2, exponential backoff (2 s, 8 s). Runs are never auto-retried.
- Circuit breaker per module: 3 consecutive failures → `degraded` for 10 minutes; UI shows the last error and offers raw output.
- Health: `smoke` test result is stored; a daily background check (opt-in) can re-run it for installed modules and mark `broken`.
- Upstream repo disappears: install fails with a clear message; existing installs keep working.
- Disk guard: refuse new installs/runs when `/data` free space < 1 GiB; surface `storage.full`.

### 6.10 Updates, pinning and supply chain

- Pin: every installable module pins a tag **and** a full commit. `update` changes both, rebuilds, re-runs smoke tests, and keeps the previous directory until success (`<id>.prev`).
- Update check: `magpie module outdated` queries upstream tags (cached 24 h) and reports available versions; it never auto-updates.
- Reproducibility: after a successful build, write `manifest.lock.json` with resolved tool versions (`pip freeze`, `go version -m`, `cargo metadata`), commit, asset checksums, and build timestamps. Two builds at the same commit should produce the same locked dependency set; deviations are reported.
- Allowlist: license must be in §16.2. Repos with no license are not installable.
- Integrity: `git fsck --no-progress` after checkout; release assets verified by SHA-256.
- No remote manifest fetching, no post-install scripts from upstream beyond declared `build` steps, no `sudo`, no writes outside `/data`.

### 6.11 Service modules

Long-running upstream apps (SearXNG, changedetection.io, SpiderFoot, Cyberbro, Seekr, Osint-ToolKit, Taranis, VoidAccess) need different handling:

- Started by the supervisor on boot if enabled and installed; bound to `127.0.0.1:<allocated>` only.
- Ports allocated from 18000–18999 and persisted in `services` table.
- Proxy path `/svc/<id>/*` via a reverse proxy that:
  - strips hop-by-hop headers and Magpie cookies;
  - sets `X-Forwarded-Prefix: /svc/<id>`, `X-Forwarded-Proto` from the inbound request;
  - rewrites `Location` and `Set-Cookie` `Path` when the app supports subpaths;
  - enforces a response size cap for proxied HTML (8 MiB).
- Subpath support is verified in the smoke test; apps that hardcode absolute paths are marked `subpath = false`. For those the UI shows an "Open" button only when `MAGPIE_EXPOSE_SERVICE_PORTS=true`, with a warning that the port must be published separately.
- Service modules have their own health endpoint and are restarted with backoff; logs are captured to `/data/tools/<id>/service.log`.
- Resource caps: `MemoryMax` via cgroup v2 if available, otherwise advisory limits; UI shows memory/CPU from `/proc`.

### 6.12 Interactive / PTY modules

Some tools only expose an interactive shell (Osintgram and similar). Requirements:

- Use `portable-pty`; spawn the shell, send a **fixed recipe** of commands derived from the manifest, then `exit`.
- No raw user keystrokes reach the tool in v1; selectors are validated and quoted by the driver.
- Capture the full transcript, strip ANSI, and feed it to a transcript parser.
- Hard timeout and idle timeout (60 s without output → cancel).
- Interactive modules are `risk.tos_risk = high`, disabled by default, and labeled "Account required" in the UI.

### 6.13 Adding a module - checklist

1. Confirm license and that the repo is live; record stars/last push in the PR.
2. Create `catalog/entries/<id>.toml`; validate with `magpie catalog verify`.
3. Determine selector type(s) and output shape by running the tool manually against a benign target.
4. Prefer a declarative adapter; write a driver only if output is unstable.
5. Add golden fixtures (real output, redacted).
6. Pin tag + commit; verify build from a clean `/data`.
7. Document flags, caveats and ToS risk in `docs/modules/<id>.md`.
8. Add to the coverage matrix and the appropriate wave in §7.

### 6.14 Planning metadata for the unified engine

The orchestrator (§19) needs to know what a module can consume and produce without hardcoding a second catalog. Manifests carry an optional planning block:

```toml
[planning]
consumes = ["username"]          # selector types accepted; defaults to [[inputs]].type
produces = ["social_account", "email", "url"]
cost = "cheap"                   # cheap | medium | expensive
latency_secs = 20                # median expectation, used for scheduling
information_gain = "high"        # low | medium | high
auto = true                      # eligible for unattended campaigns
rescan_after_hours = 168         # refresh after this age; null = deterministic/static
```

| Field | Default | Rule |
|---|---|---|
| `consumes` | `inputs[].type` | Must be a subset of declared inputs |
| `produces` | empty | Only selector types the parser can actually emit |
| `cost` | `medium` | `expensive` requires an explicit per-run budget |
| `latency_secs` | 120 | Used for time estimates, not enforcement |
| `information_gain` | `medium` | Planner heuristic only |
| `auto` | `false` for `active`/`intrusive`, `true` for `passive` | Link modules are always `false` |
| `rescan_after_hours` | `null` | Used only by rescan modes; `null` means the source is deterministic or static |

Rules:

- FR-PLAN-1: The capability graph is derived from the union of `consumes` and `produces`; an unknown selector type is a validation error.
- FR-PLAN-2: A module that declares `produces` it never emits is a catalog bug; the verifier runs fixture outputs against the declaration.
- FR-PLAN-3: `auto = true` requires `risk.level = passive` and `tos_risk != high`.
- FR-PLAN-4: The planner MUST NOT auto-run a module whose manifest lacks planning metadata; it may suggest it for manual review.
- FR-PLAN-5: Link modules are never executed by a campaign; they surface as suggested manual sources in the dossier.
- FR-PLAN-6: `rescan_after_hours` MUST be null for deterministic native lookups and set for sources that change (social profiles, archives, breach indexes); the verifier rejects a time-sensitive module that lacks it.

---

## 7. Module catalog

The catalog is delivered in waves so the app is useful before the long tail is complete. Wave 1 is the release blocker; later waves can ship as catalog updates because manifests are data.

### 7.1 Upstream categories → Magpie groups

| Magpie group | Upstream headings merged in | Dominant kind |
|---|---|---|
| **Identity** | Username Check, People Investigations, Email Search, Phone Number Research | cli + link |
| **Social** | Social Media Tools (Twitter, Facebook, Instagram, TikTok, Reddit, VK, Telegram, Steam, GitHub, …) | cli + link |
| **Domains & IP** | Domain and IP Research, DNS, Code Search, Speciality Search Engines | native + cli + link |
| **Infrastructure** | Threat Actor Search, Live Cyber Threat Maps, Threat Intelligence, Maritime | link + service |
| **Web** | General Search, Meta Search, Privacy Search, Google Dorks, National Search, File Search, Pastebins, Web History, Web Monitoring | link + native + service |
| **Media** | Image Search, Image Analysis, Video Search, Document and Slides Search, Data Visualization | native + cli + link |
| **Geo** | Geospatial Research and Mapping Tools, Vehicle Research | native + link |
| **Companies** | Company Research, Job Search, Expert Search, Q&A | link |
| **Research** | Academic Resources, News, Fact Checking, Data and Statistics, Language Tools | link |
| **Reference** | Browsers, Offline Browsing, VPN, Privacy and Encryption, Social Network Analysis, Other Tools, Other Resources, OSINT Videos/Blogs/RSS | link |
| **Platform** | Agentic/LLM OSINT, Gaming Platforms, Music Streaming | cli + link |

Every upstream heading maps to exactly one group; the mapping lives in `catalog/overrides/groups.toml` so the sync is deterministic.

### 7.2 Wave 0 - native Rust modules (16)

No install, always available, usable on the slim image. Each still has a toggle.

| id | What it does | Implementation | Input | Key outputs | Phase |
|---|---|---|---|---|---|
| `dns_lookup` | Resolve A/AAAA/MX/TXT/NS/SOA/CAA/SRV | `hickory-resolver`, configurable resolver (default Cloudflare 1.1.1.1 + system fallback) | domain | `dns_record` | M2 |
| `rdap_whois` | Registration data via RDAP bootstrap | `reqwest` → `https://rdap.org/...`, no key | domain, ip, asn | `whois_record` | M2 |
| `ct_logs` | Certificate transparency subdomains | crt.sh JSON, CertSpotter fallback, cached 1 h | domain | `subdomain`, `certificate` | M2 |
| `ip_intel` | ASN, prefix, country, rDNS, Tor exit check | Team Cymru DNS + RDAP + Tor bulk exit list | ip | `ip_address`, `asn` | M2 |
| `email_auth` | SPF, DMARC, DKIM selectors, MTA-STS, BIMI posture | TXT parsing with explicit record validation | domain | `dns_record`, `technology` | M2 |
| `tls_cert` | Fetch and inspect a TLS certificate | `rustls` + `x509-parser` | domain, ip | `certificate` | M2 |
| `http_fingerprint` | Headers, title, server, favicon hash | `reqwest` + `mmh3` compatible hashing | url, domain | `http_service`, `technology` | M2 |
| `exif_meta` | EXIF/XMP basics, GPS, camera, timestamps | `kamadak-exif` | image | `image_metadata`, `geo_point` | M2 |
| `text_extract` | Pull emails, phones, URLs, IPs, hashes, crypto addresses from pasted text | regex set + `url` + `phonenumber` | keyword (text) | many | M2 |
| `phone_parse` | Validate, normalize E.164, carrier prefix hints | `phonenumber` + metadata | phone | `phone` | M2 |
| `wayback_lookup` | CDX snapshots and first/last capture | `reqwest` → CDX API | url, domain | `document` | M3 |
| `url_unfurl` | Split, decode, normalize, validate URLs | `url` + percent-decoding rules | url | `document` | M3 |
| `dork_builder` | Compose dorks from a reviewed template library | Static TOML set derived from GHDB categories | keyword, domain | `document` (query) | M3 |
| `hash_identify` | Identify hash type by length/charset | Static table | hash | `hash` | M3 |
| `username_variants` | Generate username permutations for manual pivoting | Rules from separators/leet/number suffixes | username | `username` | M3 |
| `mac_lookup` | OUI vendor lookup | Vendored IEEE OUI subset + update job | mac | `technology` | M4 |

Native module rules: every outbound HTTP call goes through the shared client with caching, per-host rate limiting (default 1 req/s), a descriptive User-Agent, and the SSRF guard. Native results include `source_url` and a `raw_ref` pointing at the exact response body.

### 7.3 Wave 1 - flagship CLI modules (12, release blocker)

Chosen to cover the most common investigations, to exercise every install strategy, and to prove the adapter model.

| id | Repo | Lang / install | License | Risk | Adapter | Notes |
|---|---|---|---|---|---|---|
| `sherlock` | sherlock-project/sherlock | Python / git-python | MIT | passive, ToS med | file-json | Username → sites; most popular entry point |
| `maigret` | soxoj/maigret | Python / git-python | MIT | passive, ToS med | json | Richer dossiers, 3k+ sites; slower |
| `holehe` | megadose/holehe | Python / git-python | GPL-3.0 | passive, ToS med | regex | Email registration checks |
| `theharvester` | laramies/theHarvester | Python / git-python | GPL-2.0 | passive | json | Emails, subdomains, hosts |
| `subfinder` | projectdiscovery/subfinder | Go / git-go | MIT | passive | jsonl | Fast passive subdomains |
| `dnsx` | projectdiscovery/dnsx | Go / git-go | MIT | active (DNS) | jsonl | Bulk resolution, wildcard filtering |
| `httpx` | projectdiscovery/httpx | Go / git-go | MIT | active | jsonl | Liveness, titles, tech, TLS |
| `amass` | owasp-amass/amass | Go / git-go | verify (NOASSERTION) | active | jsonl | Deep enumeration; long runtime; 10 min default |
| `exiftool` | exiftool/exiftool | Perl / git-perl | GPL-3.0 | passive | json (`-j`) | Full metadata coverage |
| `phoneinfoga` | sundowndev/phoneinfoga | Go / git-go | GPL-3.0 | passive | json | Phone footprint |
| `waybackurls` | tomnomnom/waybackurls | Go / git-go | verify (none) | passive | link-list | Historical URLs; license gap → link-only until clarified |
| `sn0int` | kpcyrd/sn0int | Rust / git-cargo | GPL-3.0 | mixed | json | Framework; expose a curated subset, not arbitrary modules |

Release gate: all 12 install from a clean state, pass smoke tests, produce parsed observations, and have golden fixtures. `waybackurls` ships as `link` if the license remains unlicensed at build time (no license = no redistribution/install).

### 7.4 Wave 2 - identity and social (18)

| id | Repo | Lang | License | Risk | Notes |
|---|---|---|---|---|---|
| `blackbird` | p1ngul1n0/blackbird (repo redirected; resolve at pin time) | Python | verify | ToS high | Username + email across 600+ sites |
| `social_analyzer` | qeeqbox/social-analyzer | Node | AGPL-3.0 | ToS high | 1000+ sites; run as CLI, not its web app |
| `nexfil` | thewhiteh4t/nexfil | Python | MIT | ToS med | Lightweight username checks |
| `ghunt` | mxrch/GHunt | Python | verify (NOASSERTION) | ToS high, auth | Google account OSINT; requires cookies |
| `h8mail` | khast3x/h8mail | Python | verify | ToS high | Breach hunting; some providers paid |
| `check_email_exists` | reacherhq/check-if-email-exists | Rust | MIT | passive | SMTP verification; needs outbound 25 (often blocked) |
| `mailaccess` | KatrielMoses/MailAccess | Python | verify | ToS high | Multi-source email OSINT |
| `user_scanner` | kaifcodec/user-scanner | Python | verify | ToS med | Email/username across dev+social sites |
| `osintgram` | Datalux/Osintgram | Python | GPL-3.0 | ToS high, auth, PTY | Instagram; account required; disabled by default |
| `toutatis` | megadose/toutatis | Python | GPL-3.0 | ToS high | Instagram account info |
| `instaloader` | instaloader/instaloader | Python | MIT | ToS high | Public profile/media metadata |
| `telerecon` | sockysec/Telerecon | Python | verify | ToS high, auth | Telegram research; API creds |
| `tosint` | drego85/tosint | Python | verify | passive | Telegram bots/channels from URLs |
| `tme_s` | axmaier/tme-s | Python | verify | passive | Reads t.me/s preview, no account |
| `tg_chat_dump` | renkagod/tg-chat-dump | Python | verify | ToS high, auth | Archive channels to SQLite |
| `the_endorser` | eth0izzle/the-endorser | Python | verify | ToS high | LinkedIn endorsement graph |
| `linkedin_dumper` | l4rm4nd/LinkedInDumper | Python | verify | ToS high | Company employees |
| `gitrecon` | atiilla/gitrecon | Node | verify | passive | GitHub email/name discovery |

Every module in this wave is disabled by default, shows a ToS warning, and requires explicit per-run consent when `tos_risk = high`. Instagram and LinkedIn modules are catalog-present but not enabled in the default profile.

### 7.5 Wave 3 - infrastructure and web (16)

| id | Repo | Lang | License | Risk | Notes |
|---|---|---|---|---|---|
| `nuclei` | projectdiscovery/nuclei | Go | MIT | **intrusive** | Active vulnerability templates; off by default, scope warning, 20 min cap |
| `photon` | s0md3v/Photon | Python | GPL-3.0 | active | Crawler; respects depth/page caps |
| `waybackpack` | jsvine/waybackpack | Python | MIT | passive | Bulk snapshot download |
| `wayback_archive` | GeiserX/Wayback-Archive | Python | verify | passive | Full-site archive |
| `opensquat` | atenreiro/opensquat | Python | verify | passive | Typosquat domain feeds |
| `squatm3gator` | david3107/squatm3gator | Python | verify | passive | Domain permutations |
| `bbot` | blacklanternsecurity/bbot | Python | GPL-3.0 | active | Optional replacement when Amass is too slow |
| `web_check` | Lissy93/web-check | Node | MIT | passive | Run as **service**; exposes its own UI |
| `dorkcraft` | juandresrodca/DorkCraft | verify | verify | passive | Dork generation; may fold into native `dork_builder` |
| `atdork` | amnottdevv/atdork | verify | verify | active | Dork automation; CAPTCHA/ban avoidance → policy review before inclusion |
| `whatsmyname_data` | (dataset) | JSON | verify | passive | Feed native `username_variants`/link templates rather than a subprocess |
| `buscawhite` | GeiserX/BuscaPaginasBlancas | Python | verify | passive | Spanish white pages |
| `wayback_diff` | GeiserX/Wayback-Diff | Python | verify | passive | Snapshot diffs |
| `topic_watch` | 0xzerolight/topic_watch | Python | verify | passive | LLM-assisted monitoring; needs key |
| `searxng` | searxng/searxng | Python | AGPL-3.0 | passive | **service**; powers in-app web search |
| `changedetection` | dgtlmoon/changedetection.io | Python | Apache-2.0 | passive | **service**; monitoring |

Runtime budgets matter: `nuclei` and `amass` are capped at 20 and 10 minutes respectively by default, emit progress events, and are excluded from "Run all".

### 7.6 Wave 4 - services and monitoring (12)

| id | Repo | License | Type | Notes |
|---|---|---|---|---|
| `spiderfoot` | smicallef/spiderfoot | MIT | service | 200+ modules; run its server on loopback, proxy under `/svc/spiderfoot/`; resource heavy |
| `cyberbro` | stanfrbd/cyberbro | MIT | service | IOC reputation, clean Docker-native design |
| `seekr` | seekr-osint/seekr | GPL-3.0 | service | Notes + username checking |
| `osint_toolkit` | ayxkaddd/Osint-ToolKit | verify | service | Similar feature set; review before inclusion |
| `taranis` | taranis-ai/taranis-ai | EUPL-1.2 | service | News/OSINT pipeline; heavy, optional |
| `voidaccess` | KatrielMoses/voidaccess | MIT | service | Dark-web workflow; Tor dependency; high risk |
| `instagram_monitor` | misiektoja/instagram_monitor | GPL-3.0 | cli (daemon) | Monitoring job type; not a one-shot run |
| `github_monitor` | misiektoja/github_monitor | GPL-3.0 | cli (daemon) | Same |
| `steam_monitor` | misiektoja/steam_monitor | GPL-3.0 | cli (daemon) | Same |
| `spotify_monitor` | misiektoja/spotify_monitor | GPL-3.0 | cli (daemon) | Same |
| `lastfm_monitor` | misiektoja/lastfm_monitor | GPL-3.0 | cli (daemon) | Same |
| `psn_monitor` / `xbox_monitor` / `lol_monitor` | misiektoja/* | GPL-3.0 | cli (daemon) | Same pattern; catalog as one family |

Daemon-style monitors need a fifth execution shape beyond one-shot runs: **watchers**. A watcher has a schedule, persistent state, and emits observations over time. v1 exposes watchers as an experimental settings tab (`MAGPIE_WATCHERS=true`), running one process per watcher with log capture and restart policy. If watchers are not ready, these modules ship as links and the docs say so.

### 7.7 Wave 5 - long tail and link catalog (~1,230)

The sync generates a link entry for every remaining upstream bullet. Link entries are grouped by the mapping in §7.1, ordered by upstream order within a group. Each carries:

```toml
schema = 1
id = "shodan_search"
name = "Shodan"
kind = "link"
category = "domains_ip"
group = "Domains & IP"
description = "Search engine for internet-connected devices."
url = "https://www.shodan.io/search?query={selector|urlencode}"
input = "ip"
tags = ["freemium", "signup"]
featured = true
featured_group = "infrastructure"
featured_order = 20
source = { upstream = "awesome-osint", heading = "Speciality Search Engines", line = 214 }
```

Rules for link entries: percent-encode interpolations; require `https` when available; strip tracking parameters from the upstream URL; dedupe by normalized host+path; preserve the description verbatim (CC BY-SA attribution); mark `dead` only with evidence (HTTP 404/410 or park page), never by guessing. `featured*` is optional and only valid on entries with a real `input` type or a plain external URL; the verifier caps each group at eight and rejects duplicate order values. Link modules are never auto-run by a campaign.

Link coverage is not an excuse for a hollow product. The UI sorts by `runnable > installed > link`, and the Investigate page shows a clear count: "6 tools can run here · 23 external sources".

### 7.8 Policy exclusions

Excluded from the catalog with a recorded reason:

- Tools whose primary purpose is credential stuffing, password cracking against live accounts, or CAPTCHA defeat.
- Tools that mass-harvest breach data and ship it, rather than query a source.
- Telegram bots offering illegal lookup services (many are scams or sell illicit data). They remain as link entries only if they are clearly lawful public-search tools; otherwise excluded.
- Anything with no license for installable distribution (link only).
- Anything archived and non-functional for > 3 years (link only, marked `unmaintained`).

`catalog/overrides/exclusions.toml` is the single source of truth and requires a one-line justification per entry.

### 7.9 Catalog entry schema (validation rules)

| Field | Link | Native | CLI | Service |
|---|---|---|---|---|
| `id`, `name`, `kind`, `category`, `description` | required | required | required | required |
| `url` | required | - | - | - |
| `input` | optional | optional | required | optional |
| `repo`, `license`, `upstream.commit` | - | - | required | required |
| `install` block | - | - | required | required |
| `run` block | - | - | required | - |
| `service` block (port range, health, subpath) | - | - | - | required |
| `risk` block | optional | required | required | required |
| `ui.group`, `ui.order` | required | required | required | required |

### 7.10 Prioritization rules

When effort is constrained, modules are added in this order: (1) passive, no-account, JSON output, permissive license; (2) passive with account/API key; (3) active but scoped; (4) intrusive, interactive, or unlicensed - last, and only with explicit warnings. This ordering also drives the default enabled set: native + wave 1 passive tools only.

### 7.11 Search engines, providers and fallback chains

No capability depends on a single search engine. Every query that needs to find something on the internet resolves through a **provider chain**: an ordered set of engines that can answer the same capability, attempted in order until one returns usable results. A dead API key, an exhausted free tier, a rate-limited instance or a vendor retiring an endpoint degrades the result set; it does not break the feature.

A **provider** is not a module. Modules are what the user runs (`dns_lookup`, `sherlock`, `shodan_search`); providers are the engines underneath a module that declares `search.backend = "web"` (or `news`, `code`, …). Providers are catalog data (`catalog/providers/*.toml`), not code: adding an engine is a data change plus one of the existing adapters (JSON, JSONL, HTML list, RSS/Atom). Each provider gets a row in Settings → Search with an enable toggle and a Setup/Test button, the same interaction as module settings. The 1,230 catalog link entries are the long tail of the same idea: each is a saved, selector-templated query against a source that cannot be automated, surfaced in Investigate and reached through `/go/:module_id`, so "every available search engine" includes the ones only a browser can use.

**Capabilities and minimum chain depth.** The verifier fails the build if any capability has fewer than the stated number of enabled-capable providers, or if a capability has no keyless baseline.

| Capability | Used by | Min providers | Keyless baseline |
|---|---|---|---|
| `web` | general lookup, dorking, research | 6 | SearXNG, Marginalia, DDG Lite |
| `news` | monitoring, chronology | 4 | SearXNG, GDELT |
| `images` | media search, photo provenance | 4 | SearXNG, Openverse |
| `video` | media search | 3 | SearXNG |
| `code` | leaked code, dorking | 3 | grep.app, GitHub |
| `documents` | file search, archives | 3 | Common Crawl, Wayback CDX |
| `academic` | research, citations | 3 | OpenAlex, Crossref, arXiv |
| `archive` | deleted content, history | 3 | Wayback CDX, archive.today (link) |
| `people` | identity resolution | 4 | Wikidata, SearXNG, WhitePages (link) |
| `breach` | exposure checks | 3 | HIBP, Intelligence X (link) |
| `domain` / `certificate` | infrastructure | 4 / 3 | RDAP, crt.sh |
| `ip` / `threat` | infrastructure | 4 / 4 | RDAP, Team Cymru DNS, OTX |
| `maps` | geolocation | 2 | Nominatim, Overpass |
| `company` | corporate records | 2 | Wikidata, OpenCorporates (link) |
| `social` | public profile search | 3 | SearXNG, Mastodon, Bluesky |
| `crypto` | wallet attribution | 2 | Block explorers' public APIs |

Access modes decide what may be automated. They are enforced by the verifier and by a runtime assert, not by convention.

| Mode | Meaning | Allowed automation |
|---|---|---|
| `builtin` | Open-source engine shipped or supervised by Magpie | yes, subject to its own upstream limits |
| `api` | Official, documented API with a key | yes |
| `public` | Documented public endpoint or open dataset with published limits | yes, 1 req/s, identifying User-Agent, `robots.txt` respected, response cached |
| `link` | No automation permitted (ToS, login wall, CAPTCHA, biometric service) | no; the user opens it and Magpie records the search |
| `prohibited` | Credential use, CAPTCHA solving, bulk scraping of a service that forbids it | never, not even behind a flag |

**7.11.1 Web, news and general search**

| Provider | Engine | Access | Capabilities | Auth | Notes |
|---|---|---|---|---|---|
| `searxng` | SearXNG (bundled service) | builtin | web, news, images, video, academic, documents | none | Default first choice; aggregates ~70 upstream engines; their per-engine limits still apply |
| `brave` | Brave Search API | api | web, news, images, video | key | Independent index; paid tiers; strongest commercial fallback |
| `google_cse` | Google Programmable Search | api | web, images | key + `cx` | Official API only; 100 queries/day free; Google is never scraped |
| `serper` | Serper.dev | api | web, news, images | key | Google SERP reseller; paid; review its terms before enabling on a public deployment |
| `serpapi` | SerpAPI | api | web, news, images, maps, academic | key | Paid; one key covers regional engines (Baidu, Naver, Yandex) |
| `exa` | Exa | api | web, academic, company | key | Neural search; paid |
| `tavily` | Tavily | api | web, news | key | Agent-oriented; paid |
| `mojeek` | Mojeek API | api | web | key | Independent index; small free tier |
| `kagi` | Kagi Search API | api | web, news | key | Paid; strong result quality |
| `marginalia` | Marginalia Search | public | web, documents | none | Small non-commercial index; best for obscure and personal sites |
| `ddg_lite` | DuckDuckGo Lite endpoint | public | web | none | No key; brittle and rate limited; **off by default**, opt-in with a ToS acknowledgement |
| `gdelt` | GDELT 2.0 | public | news | none | Free, no key; excellent for chronology and monitoring |
| `newsapi` | NewsAPI | api | news | key | Paid for production use |
| `wikipedia` | MediaWiki API | public | reference | none | Always available; entity disambiguation |
| `wikidata` | Wikidata Query Service | public | reference, people, company | none | Structured claims; backbone of name disambiguation |
| `startpage`, `baidu`, `yandex_web`, `naver` | Search engines | link | web | none | Link-only: their terms do not permit server-side automation without a contract |

**7.11.2 Code, archive, documents and academic**

| Provider | Engine | Access | Capabilities | Auth | Notes |
|---|---|---|---|---|---|
| `github_code` | GitHub code search | api | code, social | token | Authenticated search; 30 req/min |
| `grep_app` | grep.app | public | code | none | Fast public code search |
| `publicwww` | PublicWWW | api | code, web | key | Source-code and snippet search; paid |
| `commoncrawl` | Common Crawl index | public | web, documents | none | URL index over monthly crawls; not a text search |
| `wayback_cdx` | Wayback CDX | public | archive, documents | none | First/last capture, snapshot lists |
| `archive_today` | archive.today | link | archive | none | No API; link-only |
| `openalex` | OpenAlex | public | academic, people, company | none | Free scholarly graph |
| `crossref` | Crossref | public | academic | none | DOI metadata |
| `semanticscholar` | Semantic Scholar | api | academic | key (optional) | Free tier with key |
| `arxiv` | arXiv API | public | academic | none | Preprints |
| `openverse` | Openverse | public | images | none | CC-licensed media |
| `flickr` | Flickr API | api | images | key | Public geo-tagged photos |

**7.11.3 Infrastructure, DNS and threat intelligence**

| Provider | Engine | Access | Capabilities | Auth | Notes |
|---|---|---|---|---|---|
| `rdap` | RDAP bootstrap | public | domain, ip, asn | none | Replaces WHOIS; no key |
| `crt_sh` | crt.sh | public | certificate, domain | none | Certificate transparency; cache 1 h, frequently overloaded |
| `certspotter` | Cert Spotter | api | certificate | key (optional) | Fallback for crt.sh |
| `securitytrails` | SecurityTrails | api | domain, dns | key | Historical DNS; paid |
| `shodan` | Shodan | api | ip, domain, threat | key | Paid; credits per query |
| `censys` | Censys | api | ip, certificate | key | Paid |
| `fofa` | FOFA | api | ip, domain | key | Regional coverage; paid |
| `zoomeye` | ZoomEye | api | ip, domain | key | Regional coverage; paid |
| `netlas` | Netlas | api | ip, domain, certificate | key | Paid |
| `criminalip` | Criminal IP | api | ip | key | Paid |
| `virustotal` | VirusTotal | api | domain, ip, url, hash | key | 4 req/min free |
| `otx` | AlienVault OTX | api | threat, ip, domain | key (optional) | Free |
| `greynoise` | GreyNoise | api | ip, threat | key | Community tier free |
| `abuseipdb` | AbuseIPDB | api | ip | key | Free tier |
| `urlscan` | urlscan.io | api | url, domain | key (optional) | Public submissions need no key |
| `team_cymru` | Team Cymru DNS | public | ip, asn | none | DNS-based ASN and prefix lookup |
| `tor_exit` | Tor bulk exit list | public | ip | none | Exit-node check |
| `nominatim` | Nominatim | public | maps | none | 1 req/s, identifying UA required |
| `overpass` | Overpass API | public | maps | none | OSM queries; rate limited |

**7.11.4 People, contact, breach and images**

| Provider | Engine | Access | Capabilities | Auth | Notes |
|---|---|---|---|---|---|
| `hibp` | Have I Been Pwned | api | breach, email | key | Paid API key; the password k-anonymity endpoint is free |
| `dehashed` | DeHashed | api | breach | key | Paid; returns personal data - lawful basis required before use |
| `intelx` | Intelligence X | api | breach, documents, people | key | Paid tiers |
| `leakcheck` | LeakCheck | api | breach | key | Paid |
| `epieos` | Epieos | link | people, email, phone | none | No automation; opens in a new tab |
| `truecaller` | Truecaller | link | phone | none | Link-only |
| `wmn_data` | WhatsMyName dataset | builtin | people, social | none | Vendored JSON; powers native username checks with no network call |
| `tineye` | TinEye | link | images | none | API exists but is paid; v1 ships link-only |
| `google_lens` | Google Lens | link | images, face | none | Manual upload only |
| `yandex_images` | Yandex Images | link | images, face | none | Manual upload only |
| `bing_visual` | Bing Visual Search | link | images | none | Manual upload only |
| `pimeyes` | PimEyes | link | face | none | Biometric service with its own legal constraints; manual, warning shown |
| `facecheck` | FaceCheck.ID | link | face | none | Same constraint |
| `lenso` | Lenso.ai | link | face | none | Same constraint |
| `search4faces` | Search4faces | link | face | none | Same constraint |

The `link` providers in this table are the entire implementation of face search: Magpie never uploads a photo, never calls a face API and never imports a match (§11.13). They are excluded from every automated chain, so "run everything" cannot leak a face image to a third party.

**7.11.5 Fallback algorithm**

1. Resolve the capability and normalize the query. Build the chain: providers pinned by the operator first (Settings order), then enabled providers sorted by `priority`, then EWMA success rate, then cost tier.
2. Drop providers whose circuit is open, whose daily/monthly quota is exhausted, or whose declared secret is missing. Dropping is silent in the UI and visible in the attempt log.
3. Execute with a per-provider timeout: 4 s for `web`, 8 s for `api`, 15 s for `intel`. Total search deadline 20 s.
4. A response is `ok` when it parses and returns ≥ 1 usable result. An empty but well-formed response is `empty`: move to the next provider but do not penalize health.
5. An error is classified `auth`, `quota`, `rate`, `timeout`, `network`, `parse` or `blocked`. `auth`/`quota` open the circuit until the secret changes or the quota window resets; `rate` opens it for the advertised `Retry-After` (minimum 60 s); `network`/`timeout` count toward the breaker; `parse` raises a debug event because it is a bug signal.
6. Never retry the same provider more than once inside one search, and only for idempotent `GET` with jittered backoff.
7. Stop at `max_success` (default 3) successful providers or `max_attempts` (default 6). Both come from server-side budgets, never from client input.
8. Merge, dedupe and rank. Return partial results with a per-provider status line; never a fabricated empty success.
9. Write one `search_attempts` row per attempt; the `searches` row records the winning provider. A search that used fallback shows the chain on its detail page.

**7.11.6 Health, breaker and quotas**

| Signal | Rule |
|---|---|
| Consecutive failures | 5 → circuit open for 10 min |
| Auth or quota failure | circuit open until secret rotation or quota reset |
| Rate limited | open for `Retry-After`, minimum 60 s |
| Half-open probe | one request; success closes, failure reopens for 30 min |
| Health score | EWMA of success (α = 0.3), decaying 1% per idle day |
| Quota tracking | `provider_state.quota_used` in the provider's own window (day/month), reset by time, not by restart |
| Persistence | circuit and quota state live in SQLite, so a restart cannot be used to bypass a limit |

**7.11.7 Merging and provenance**

Dedupe key: `sha256(registrable_domain + normalized_path + sorted_query_params)`. Two results on the same key merge into one, keeping the best title/snippet and a `seen_on: [provider…]` array. Near-duplicates (same host, Jaro-Winkler title similarity ≥ 0.92) merge the same way. Rank = provider priority + in-provider position + freshness, capped at 200 merged results per search. Every merged result keeps the URL that produced it, so a claim can always be traced to the engine that returned it. Merging never invents a snippet.

**7.11.8 Access policy and legality**

- Only `api`, `builtin` and `public` providers may be called server-side. `link` and `prohibited` are rejected by the manifest verifier and by a runtime assert.
- `public` providers get a descriptive User-Agent with the instance URL, 1 req/s, conditional requests and a cached response for the documented TTL. Bulk crawling of a `public` endpoint is a bug.
- A provider whose terms forbid automated access is catalogued as `link` with a one-line justification in `catalog/overrides/exclusions.toml`.
- No provider may be used to defeat a paywall, a login, a CAPTCHA or a rate limit. There is no CAPTCHA-solving code path in the binary.
- Settings → Search lists every enabled provider and what it receives. A query is only sent to providers the operator enabled; fallback never widens disclosure silently (§11.16, SEC-77).

**7.11.9 Degradation**

| State | UI |
|---|---|
| Chain has ≥ 1 success | Normal results with `also found on` provenance |
| Some providers failed | Amber strip `2 of 3 sources responded`, expandable attempt list |
| All providers failed | `Sources unavailable` panel with the reason per provider and an `Open in browser` list of the same query on `link` engines |
| No provider configured | Setup card linking to Settings → Search, plus a one-click keyless baseline (SearXNG) install |
| Quota exhausted | Provider row shows `Quota reached - resets 14:00`; the chain skips it |

**7.11.10 Configuration**

```toml
schema = 1
defaults = { max_attempts = 6, max_success = 3, timeout_ms = 6000, merge_cap = 200 }

[chains.web]
order = ["searxng", "brave", "google_cse", "mojeek", "marginalia", "ddg_lite"]

[chains.breach]
order = ["hibp", "intelx", "dehashed"]

[providers.brave]
enabled = true
secret = "BRAVE_API_KEY"
rate = { rps = 1, burst = 2, daily = 2000 }
cost = "paid"

[providers.searxng]
enabled = true
base_url = "http://127.0.0.1:8080"
rate = { rps = 2, burst = 4 }
cost = "free"
```

Provider secrets use the same encrypted store as module secrets (§11.7) and are injected only into the provider adapter, never into a subprocess.

**7.11.11 Verification**

`magpie catalog verify` fails when a capability chain is shorter than its minimum, a `link`/`prohibited` provider appears in an automated chain, a provider id is unknown, an `api` provider has no declared secret name, a capability has no keyless baseline, or two providers claim the same id. `magpie provider chain <capability>` prints the resolved order and `magpie provider test <id> --query …` performs one live call with redacted output.

---

## 8. Data model

### 8.1 Entity relationship (logical)

```
users ─┬─ session_meta
       ├─ user_totp / user_recovery_codes / user_passkeys
       ├─ login_attempts / auth_events
       ├─ api_tokens
       └─ audit_log

identities ─┬─ identity_identifiers
            ├─ identity_photos
            ├─ identity_events
            └─ searches ─┬─ search_links
                         └─ search_attempts ── provider_state

cases ─┬─ subjects ── identities
       ├─ case_targets ── selectors
       ├─ runs ─┬─ run_events
       │        ├─ observations ── observation_entities ── entities ── edges
       │        └─ evidence
       ├─ notes
       └─ taggings ── tags

campaigns ── subjects / identities
modules ─┬─ jobs
         └─ services

settings, http_cache, schema_migrations
```

Single SQLite file, WAL mode. All timestamps are integer Unix milliseconds (UTC). Entity ids are UUIDv7 stored as TEXT (canonical UUID form for debuggability); append-only log tables (`audit_log`, `login_attempts`, `search_attempts`) use an INTEGER rowid. `journal_mode=WAL` is persistent in the file; `foreign_keys`, `busy_timeout` and `synchronous` are applied **per connection** via `SqliteConnectOptions`, not only in the migration.

### 8.2 Schema (authoritative DDL, migration `0001_init.sql`)

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
PRAGMA synchronous = NORMAL;

CREATE TABLE users (
  id                  TEXT PRIMARY KEY,
  username            TEXT NOT NULL UNIQUE COLLATE NOCASE,
  display_name        TEXT,
  role                TEXT NOT NULL DEFAULT 'admin' CHECK (role IN ('admin','member')),
  password_hash       TEXT NOT NULL,     -- Argon2id PHC string, parameters in §11.2
  password_updated_at INTEGER NOT NULL,
  mfa_required        INTEGER NOT NULL DEFAULT 0 CHECK (mfa_required IN (0,1)),
  failed_logins       INTEGER NOT NULL DEFAULT 0,
  locked_until        INTEGER,
  last_login_at       INTEGER,
  last_login_ip       TEXT,
  disabled_at         INTEGER,
  created_at          INTEGER NOT NULL
);

-- Session rows themselves belong to tower-sessions (table `tower_sessions`, created by the
-- store's idempotent migrate() at boot). This table is the UI's session list and revoke index;
-- deleting a row here MUST be paired with store.delete(session_id).
CREATE TABLE session_meta (
  id           TEXT PRIMARY KEY,        -- tower-sessions session id
  user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at   INTEGER NOT NULL,
  auth_at      INTEGER NOT NULL,        -- last full authentication; step-up checks use this
  last_seen_at INTEGER NOT NULL,
  expires_at   INTEGER NOT NULL,
  ip           TEXT,
  user_agent   TEXT,
  auth_method  TEXT NOT NULL DEFAULT 'password' CHECK (auth_method IN ('password','password_totp','passkey','recovery_code')),
  revoked_at   INTEGER
);
CREATE INDEX session_meta_user ON session_meta(user_id, last_seen_at DESC);
CREATE INDEX session_meta_expires ON session_meta(expires_at);

CREATE TABLE settings (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,             -- JSON
  updated_at INTEGER NOT NULL
);

CREATE TABLE modules (
  id            TEXT PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('native','cli','service','link')),
  enabled       INTEGER NOT NULL DEFAULT 0,
  state         TEXT NOT NULL CHECK (state IN ('builtin','not_installed','installing','ready','broken','degraded')),
  version       TEXT,
  pinned_commit TEXT,
  install_path  TEXT,
  size_bytes    INTEGER,
  installed_at  INTEGER,
  last_error    TEXT,
  updated_at    INTEGER NOT NULL
);

CREATE TABLE jobs (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL CHECK (kind IN ('install','update','uninstall','smoke','watcher')),
  module_id   TEXT REFERENCES modules(id) ON DELETE CASCADE,
  status      TEXT NOT NULL CHECK (status IN ('queued','running','succeeded','failed','cancelled')),
  priority    INTEGER NOT NULL DEFAULT 100,
  attempts    INTEGER NOT NULL DEFAULT 0,
  progress    INTEGER NOT NULL DEFAULT 0,  -- 0..100
  log_path    TEXT,
  error       TEXT,
  created_at  INTEGER NOT NULL,
  started_at  INTEGER,
  finished_at INTEGER
);
CREATE INDEX jobs_queue ON jobs(status, priority, created_at);

CREATE TABLE cases (
  id          TEXT PRIMARY KEY,
  title       TEXT NOT NULL,
  summary     TEXT,
  status      TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed','archived')),
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL
);

CREATE TABLE selectors (
  id          TEXT PRIMARY KEY,
  case_id     TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  type        TEXT NOT NULL,
  value       TEXT NOT NULL,            -- normalized
  raw_value   TEXT NOT NULL,            -- as entered
  label       TEXT,
  created_at  INTEGER NOT NULL,
  UNIQUE (case_id, type, value)
);
CREATE INDEX selectors_value ON selectors(type, value);

CREATE TABLE runs (
  id           TEXT PRIMARY KEY,
  case_id      TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  selector_id  TEXT NOT NULL REFERENCES selectors(id) ON DELETE CASCADE,
  module_id    TEXT NOT NULL,
  module_ver   TEXT,
  status       TEXT NOT NULL CHECK (status IN ('queued','running','succeeded','failed','timeout','cancelled','interrupted')),
  exit_code    INTEGER,
  pid          INTEGER,
  params       TEXT,                    -- JSON: extra module options
  started_at   INTEGER,
  finished_at  INTEGER,
  duration_ms  INTEGER,
  obs_count    INTEGER NOT NULL DEFAULT 0,
  error        TEXT,
  raw_path     TEXT,
  raw_sha256   TEXT,
  created_by   TEXT REFERENCES users(id)
);
CREATE INDEX runs_case ON runs(case_id, started_at DESC);
CREATE INDEX runs_status ON runs(status);

CREATE TABLE run_events (
  run_id     TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  seq        INTEGER NOT NULL,
  ts         INTEGER NOT NULL,
  event      TEXT NOT NULL,             -- log | status | observation | done | error
  data       TEXT NOT NULL,             -- JSON
  PRIMARY KEY (run_id, seq)
) WITHOUT ROWID;

CREATE TABLE observations (
  id           TEXT PRIMARY KEY,
  run_id       TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  case_id      TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  module_id    TEXT NOT NULL,
  kind         TEXT NOT NULL,
  value        TEXT NOT NULL,
  label        TEXT,
  confidence   REAL NOT NULL DEFAULT 1.0,
  source_url   TEXT,
  observed_at  INTEGER NOT NULL,
  raw_ref      TEXT,
  attributes   TEXT NOT NULL DEFAULT '{}',  -- JSON
  UNIQUE (run_id, kind, value)
);
CREATE INDEX observations_case ON observations(case_id, kind, observed_at DESC);
CREATE INDEX observations_value ON observations(value);

CREATE TABLE entities (
  id        TEXT PRIMARY KEY,
  case_id   TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  type      TEXT NOT NULL,
  value     TEXT NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen  INTEGER NOT NULL,
  UNIQUE (case_id, type, value)
);
CREATE INDEX entities_value ON entities(value);

CREATE TABLE edges (
  id       TEXT PRIMARY KEY,
  case_id  TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  src_id   TEXT NOT NULL REFERENCES entities(id) ON DELETE CASCADE,
  dst_id   TEXT NOT NULL REFERENCES entities(id) ON DELETE CASCADE,
  relation TEXT NOT NULL,
  source   TEXT,                       -- module id
  run_id   TEXT REFERENCES runs(id) ON DELETE SET NULL,
  weight   REAL NOT NULL DEFAULT 1.0,
  UNIQUE (case_id, src_id, dst_id, relation)
);
CREATE INDEX edges_src ON edges(src_id);
CREATE INDEX edges_dst ON edges(dst_id);

CREATE TABLE notes (
  id         TEXT PRIMARY KEY,
  case_id    TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  body       TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE evidence (
  id          TEXT PRIMARY KEY,
  case_id     TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  run_id      TEXT REFERENCES runs(id) ON DELETE SET NULL,
  filename    TEXT NOT NULL,
  media_type  TEXT NOT NULL,
  size_bytes  INTEGER NOT NULL,
  sha256      TEXT NOT NULL,
  source_url  TEXT,
  captured_at INTEGER NOT NULL,
  storage_key TEXT NOT NULL UNIQUE,     -- evidence/<sha256[0:2]>/<sha256>
  meta        TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE tags (
  id    TEXT PRIMARY KEY,
  name  TEXT NOT NULL UNIQUE COLLATE NOCASE,
  color TEXT
);
CREATE TABLE taggings (
  tag_id   TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  target_kind TEXT NOT NULL CHECK (target_kind IN ('case','run','observation','entity','note')),
  target_id   TEXT NOT NULL,
  PRIMARY KEY (tag_id, target_kind, target_id)
);

CREATE TABLE audit_log (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  ts         INTEGER NOT NULL,
  user_id    TEXT,
  action     TEXT NOT NULL,
  target     TEXT,
  ip         TEXT,
  meta       TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX audit_ts ON audit_log(ts DESC);

CREATE TABLE http_cache (
  key        TEXT PRIMARY KEY,          -- sha256(method + url + body)
  status     INTEGER NOT NULL,
  headers    TEXT NOT NULL,
  body       BLOB NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);

CREATE TABLE services (
  module_id   TEXT PRIMARY KEY REFERENCES modules(id) ON DELETE CASCADE,
  port        INTEGER NOT NULL UNIQUE,
  pid         INTEGER,
  status      TEXT NOT NULL DEFAULT 'stopped',
  subpath     INTEGER NOT NULL DEFAULT 1,
  last_start  INTEGER,
  last_error  TEXT
);

CREATE TABLE secret_values (
  name       TEXT PRIMARY KEY,
  ciphertext BLOB NOT NULL,
  nonce      BLOB NOT NULL,
  created_at INTEGER NOT NULL
);
```

### 8.3 Unified investigation schema (migration `0002_subjects.sql`)

```sql
CREATE TABLE subjects (
  id           TEXT PRIMARY KEY,
  case_id      TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  display_name TEXT,
  kind         TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person','organization','unknown')),
  status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','merged','archived')),
  merged_into  TEXT REFERENCES subjects(id) ON DELETE SET NULL,
  confidence   REAL NOT NULL DEFAULT 1.0,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
);
CREATE INDEX subjects_case ON subjects(case_id);

CREATE TABLE subject_seeds (
  subject_id  TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  selector_id TEXT NOT NULL REFERENCES selectors(id) ON DELETE CASCADE,
  role        TEXT NOT NULL DEFAULT 'supporting' CHECK (role IN ('primary','supporting')),
  origin      TEXT NOT NULL CHECK (origin IN ('user','derived')),
  confidence  REAL NOT NULL DEFAULT 1.0,
  created_at  INTEGER NOT NULL,
  PRIMARY KEY (subject_id, selector_id)
);

CREATE TABLE claims (
  id            TEXT PRIMARY KEY,
  subject_id    TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  kind          TEXT NOT NULL,   -- name | alias | email | phone | address | account | employer | dob | photo
  value         TEXT NOT NULL,
  normalized    TEXT NOT NULL,
  confidence    REAL NOT NULL,
  status        TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','confirmed','rejected')),
  source_run_id TEXT REFERENCES runs(id) ON DELETE SET NULL,
  source_url    TEXT,
  first_seen    INTEGER NOT NULL,
  last_seen     INTEGER NOT NULL,
  attributes    TEXT NOT NULL DEFAULT '{}',
  UNIQUE (subject_id, kind, normalized)
);
CREATE INDEX claims_subject ON claims(subject_id, kind);

CREATE TABLE matches (
  id         TEXT PRIMARY KEY,
  case_id    TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  left_kind  TEXT NOT NULL,
  left_id    TEXT NOT NULL,
  right_kind TEXT NOT NULL,
  right_id   TEXT NOT NULL,
  score      REAL NOT NULL,
  status     TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','accepted','rejected','auto')),
  weights_version TEXT NOT NULL DEFAULT 'v1',
  reasons    TEXT NOT NULL,      -- JSON array of {signal, points, detail}
  created_at INTEGER NOT NULL,
  reviewed_by TEXT REFERENCES users(id),
  reviewed_at INTEGER,
  UNIQUE (subject_id, left_kind, left_id, right_kind, right_id)
);
CREATE INDEX matches_subject ON matches(subject_id, status, score DESC);

CREATE TABLE campaigns (
  id          TEXT PRIMARY KEY,
  case_id     TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  subject_id  TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  mode        TEXT NOT NULL CHECK (mode IN ('guided','auto','deep')),
  status      TEXT NOT NULL CHECK (status IN ('planned','running','paused','succeeded','budget_exhausted','cancelled','failed')),
  budget      TEXT NOT NULL,             -- JSON: runs, seconds, depth, domain_rps, derived
  used        TEXT NOT NULL DEFAULT '{}',
  depth       INTEGER NOT NULL DEFAULT 2,
  created_at  INTEGER NOT NULL,
  started_at  INTEGER,
  finished_at INTEGER,
  created_by  TEXT REFERENCES users(id)
);

CREATE TABLE campaign_tasks (
  id          TEXT PRIMARY KEY,
  campaign_id TEXT NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
  wave        INTEGER NOT NULL,
  module_id   TEXT NOT NULL,
  selector_id TEXT NOT NULL REFERENCES selectors(id) ON DELETE CASCADE,
  run_id      TEXT REFERENCES runs(id) ON DELETE SET NULL,
  status      TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned','queued','running','done','skipped','failed')),
  priority    REAL NOT NULL DEFAULT 0,
  reason      TEXT,                      -- planner justification, shown in UI
  UNIQUE (campaign_id, module_id, selector_id)
);
CREATE INDEX campaign_tasks_queue ON campaign_tasks(campaign_id, status, wave, priority DESC);

-- lineage: every campaign task becomes a normal run, executed by the shared worker pool
ALTER TABLE runs ADD COLUMN campaign_id TEXT REFERENCES campaigns(id) ON DELETE SET NULL;
CREATE INDEX runs_campaign ON runs(campaign_id, started_at DESC);

-- one canonical claim, many pieces of evidence
CREATE TABLE claim_sources (
  claim_id   TEXT NOT NULL REFERENCES claims(id) ON DELETE CASCADE,
  run_id     TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  source_url TEXT NOT NULL DEFAULT '',
  confidence REAL NOT NULL,
  seen_at    INTEGER NOT NULL,
  PRIMARY KEY (claim_id, run_id, source_url)
);
```

Seed dedupe key is `(selector.type, selector.normalized_value)` per case; recursion tracks visited keys to prevent cycles. `matches` may reference observation ids, entity ids or claim ids via `left_kind`/`right_kind` (`observation|entity|claim`). Match rows are stored with the pair canonically ordered - `(left_kind, left_id) < (right_kind, right_id)` lexicographically - so the same pair cannot appear twice in reverse. `claims` holds the canonical assertion; `claim_sources` preserves every source that supports it, so corroboration is visible rather than overwritten.

Migration `0003_identities.sql` (§8.4) then adds the durable identity layer, photo records and search ledger; `subjects.identity_id` links each case-scoped subject to its instance-wide identity.

### 8.4 Identity consolidation and search ledger (migration `0003_identities.sql`)

```sql
CREATE TABLE identities (
  id           TEXT PRIMARY KEY,
  display_name TEXT,
  kind         TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person','organization','unknown')),
  status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived','merged')),
  merged_into  TEXT REFERENCES identities(id) ON DELETE SET NULL,
  notes        TEXT NOT NULL DEFAULT '',
  tags         TEXT NOT NULL DEFAULT '[]',
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL,
  last_scan_at INTEGER,
  scan_seq     INTEGER NOT NULL DEFAULT 0,
  created_by   TEXT REFERENCES users(id)
);
CREATE INDEX identities_status ON identities(status, updated_at DESC);
CREATE INDEX identities_name ON identities(display_name COLLATE NOCASE);

CREATE TABLE identity_identifiers (
  id             TEXT PRIMARY KEY,
  identity_id    TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  kind           TEXT NOT NULL CHECK (kind IN ('name','alias','email','phone','username','account_url','address','dob','organization','domain','pgp_key','crypto_address')),
  namespace      TEXT NOT NULL DEFAULT '',
  value          TEXT NOT NULL,
  normalized     TEXT NOT NULL,
  normalizer_ver TEXT NOT NULL DEFAULT 'v1',
  status         TEXT NOT NULL DEFAULT 'unverified' CHECK (status IN ('unverified','confirmed','rejected')),
  origin         TEXT NOT NULL CHECK (origin IN ('user','derived','imported')),
  confidence     REAL NOT NULL DEFAULT 1.0,
  first_seen     INTEGER NOT NULL,
  last_seen      INTEGER NOT NULL,
  expires_at     INTEGER,
  attributes     TEXT NOT NULL DEFAULT '{}',
  UNIQUE (identity_id, kind, namespace, normalized)
);
CREATE INDEX identity_identifiers_identity ON identity_identifiers(identity_id, kind, status);
CREATE INDEX identity_identifiers_lookup ON identity_identifiers(kind, normalized);
CREATE UNIQUE INDEX identity_identifiers_strong
  ON identity_identifiers(kind, normalized)
  WHERE kind IN ('email','phone','pgp_key','crypto_address') AND status != 'rejected';

CREATE TABLE identity_photos (
  id                 TEXT PRIMARY KEY,
  identity_id        TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  sha256             TEXT NOT NULL,
  storage_key        TEXT NOT NULL,
  media_type         TEXT NOT NULL,
  size_bytes         INTEGER NOT NULL,
  width              INTEGER,
  height             INTEGER,
  phash              TEXT,
  caption            TEXT NOT NULL DEFAULT '',
  source             TEXT NOT NULL DEFAULT 'upload' CHECK (source IN ('upload','url','module','import')),
  source_url         TEXT,
  face_search_opt_in INTEGER NOT NULL DEFAULT 0 CHECK (face_search_opt_in IN (0,1)),
  face_search_at     INTEGER,
  status             TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','rejected')),
  created_at         INTEGER NOT NULL,
  created_by         TEXT REFERENCES users(id),
  UNIQUE (identity_id, sha256)
);
CREATE INDEX identity_photos_identity ON identity_photos(identity_id, created_at DESC);

CREATE TABLE identity_events (
  id          TEXT PRIMARY KEY,
  identity_id TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL CHECK (kind IN ('created','identifier_added','identifier_confirmed','identifier_rejected','identifier_removed','photo_added','photo_removed','search_linked','scan_started','scan_finished','merged','split','archived','restored','exported')),
  actor_id    TEXT REFERENCES users(id),
  detail      TEXT NOT NULL DEFAULT '{}',
  created_at  INTEGER NOT NULL
);
CREATE INDEX identity_events_identity ON identity_events(identity_id, created_at DESC);

CREATE TABLE searches (
  id               TEXT PRIMARY KEY,
  identity_id      TEXT REFERENCES identities(id) ON DELETE SET NULL,
  case_id          TEXT REFERENCES cases(id) ON DELETE SET NULL,
  subject_id       TEXT REFERENCES subjects(id) ON DELETE SET NULL,
  campaign_id      TEXT REFERENCES campaigns(id) ON DELETE SET NULL,
  run_id           TEXT REFERENCES runs(id) ON DELETE SET NULL,
  photo_id         TEXT REFERENCES identity_photos(id) ON DELETE SET NULL,
  parent_search_id TEXT REFERENCES searches(id) ON DELETE SET NULL,
  kind             TEXT NOT NULL CHECK (kind IN ('intake','quick','module','campaign_task','link','reverse_image','rescan','import')),
  selector_type    TEXT NOT NULL,
  raw_query        TEXT NOT NULL,
  normalized       TEXT NOT NULL,
  module_id        TEXT,
  provider_id      TEXT,                -- winning provider when the search was federated
  source_page      TEXT NOT NULL,
  status           TEXT NOT NULL DEFAULT 'recorded' CHECK (status IN ('recorded','queued','running','succeeded','failed','partial','opened','skipped')),
  result_count     INTEGER,
  attributes       TEXT NOT NULL DEFAULT '{}',
  created_at       INTEGER NOT NULL,
  created_by       TEXT REFERENCES users(id)
);
CREATE INDEX searches_identity ON searches(identity_id, created_at DESC);
CREATE INDEX searches_lookup ON searches(selector_type, normalized);
CREATE INDEX searches_provider ON searches(provider_id, created_at DESC);
CREATE INDEX searches_case ON searches(case_id, created_at DESC);
CREATE INDEX searches_campaign ON searches(campaign_id, created_at DESC);
CREATE UNIQUE INDEX searches_run ON searches(run_id) WHERE run_id IS NOT NULL;

CREATE TABLE search_links (
  id             TEXT PRIMARY KEY,
  from_search_id TEXT NOT NULL REFERENCES searches(id) ON DELETE CASCADE,
  to_search_id   TEXT NOT NULL REFERENCES searches(id) ON DELETE CASCADE,
  relation       TEXT NOT NULL CHECK (relation IN ('derived_from','same_identifier','rescan_of','manual')),
  confidence     REAL NOT NULL DEFAULT 1.0,
  created_at     INTEGER NOT NULL,
  created_by     TEXT REFERENCES users(id),
  UNIQUE (from_search_id, to_search_id, relation),
  CHECK (from_search_id <> to_search_id)
);
CREATE INDEX search_links_to ON search_links(to_search_id);

ALTER TABLE subjects ADD COLUMN identity_id TEXT REFERENCES identities(id) ON DELETE SET NULL;
CREATE INDEX subjects_identity ON subjects(identity_id);
CREATE UNIQUE INDEX subjects_case_identity ON subjects(case_id, identity_id) WHERE identity_id IS NOT NULL;

ALTER TABLE campaigns ADD COLUMN identity_id TEXT REFERENCES identities(id) ON DELETE SET NULL;
ALTER TABLE campaigns ADD COLUMN trigger TEXT NOT NULL DEFAULT 'initial' CHECK (trigger IN ('initial','manual_rescan','scheduled_rescan','derived'));
ALTER TABLE campaigns ADD COLUMN scan_scope TEXT NOT NULL DEFAULT 'incremental' CHECK (scan_scope IN ('incremental','refresh','full'));
ALTER TABLE campaigns ADD COLUMN previous_campaign_id TEXT REFERENCES campaigns(id) ON DELETE SET NULL;
ALTER TABLE campaigns ADD COLUMN scan_delta TEXT NOT NULL DEFAULT '{}';
CREATE INDEX campaigns_identity ON campaigns(identity_id, created_at DESC);
```

The identity layer is deliberately separate from cases. A case is a workspace; an identity is the durable record of a person and is shared across the instance. A subject is the per-case investigation that attaches a case to an identity. Every search is written to the ledger before it executes, so a failed or cancelled query is still accounted for.

- All ids are UUIDv7. An identity ID is never reused or changed; a merge keeps the losing row with `merged_into`.
- Strong identifiers (`email`, `phone`, `pgp_key`, `crypto_address`) are unique across identities. A conflict returns `409` with the owning identity and offers `Attach to existing` or `Merge`; it never silently reassigns. Rejecting an identifier frees the value for another identity; confirming a previously rejected value re-checks the index and returns `409` on conflict.
- Names, usernames, addresses and domains may repeat. A repeated weak identifier produces a merge suggestion, not an automatic merge.
- Every new identity-capable search MUST have `identity_id`: `person_name`, `email`, `phone`, `username`, `account_url`, `image`, `address`, `organization`. Infrastructure selectors (`domain`, `ip`, `url`, `hash`, …) may be case-only, but still get a search record. Backfilled legacy rows that cannot be matched are marked `source_page = 'legacy'` and listed in an `Unattached` queue until explicitly linked; they are never silently assigned to a person.
- `subjects.identity_id` is required in application code after backfill; the column is nullable only so the migration is safe on existing data. One subject per `(case_id, identity_id)`.
- Photos are stored under `/data/identity-photos/<aa>/<sha256>`, deduped per identity and never used to compute a biometric template.
- Existing runs and subjects are backfilled on first boot by an idempotent job: one identity per subject, one `searches` row per historical run. A shared strong identifier attaches to the earliest identity and later subjects are flagged for merge review rather than silently merged. A migration marker ensures it runs once.

### 8.5 Full-text search

External-content FTS5 table over observations, plus one over notes:

```sql
CREATE VIRTUAL TABLE observations_fts USING fts5(
  value, label, attributes_text,
  content='observations', content_rowid='rowid',
  tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER observations_ai AFTER INSERT ON observations BEGIN
  INSERT INTO observations_fts(rowid, value, label, attributes_text)
  VALUES (new.rowid, new.value, new.label, new.attributes);
END;
CREATE TRIGGER observations_ad AFTER DELETE ON observations BEGIN
  INSERT INTO observations_fts(observations_fts, rowid, value, label, attributes_text)
  VALUES ('delete', old.rowid, old.value, old.label, old.attributes);
END;
CREATE TRIGGER observations_au AFTER UPDATE ON observations BEGIN
  INSERT INTO observations_fts(observations_fts, rowid, value, label, attributes_text)
  VALUES ('delete', old.rowid, old.value, old.label, old.attributes);
  INSERT INTO observations_fts(rowid, value, label, attributes_text)
  VALUES (new.rowid, new.value, new.label, new.attributes);
END;
```

Query handling: user input is tokenized; FTS operators are escaped; `*` suffix allowed for prefix search; results highlighted with `<mark>` after HTML escaping. Search is scoped to a case or global (global requires the case filter to remain visible).

### 8.6 Migrations

- Forward-only, numbered, embedded via `sqlx::migrate!`.
- Every migration must be safe on an existing database with data; destructive changes require a two-step migration (add → backfill → drop later).
- On boot: acquire lock, `PRAGMA wal_checkpoint(TRUNCATE)`, run migrations, run pending idempotent backfills, then start workers.
- Apply order is the migration number, not document position: `0004_debug.sql` is defined in §20 alongside its subsystem, while `0005_auth.sql` and `0006_providers.sql` are in §8.8 and §8.9.
- Downgrade is not supported; the upgrade path requires a `/data` backup and is documented.

### 8.7 Retention and export

- Raw artifacts: default retain 90 days or 5,000 runs, whichever first; configurable; evidence is exempt (user-created, explicit delete only).
- Case deletion is soft for 7 days (`archived`) then hard, and requires typing the case title.
- Search records follow their identity and case retention. They are append-only; a purge anonymizes `raw_query` and `normalized` instead of rewriting history.
- Identity photos are retained until the identity is archived and purged; they are included in an identity export only when the user ticks `Include photos`.
- Export formats: JSON bundle (everything), CSV (observations), Markdown report (findings + provenance), GEXF (graph for Gephi), and a ZIP containing raw artifacts with a SHA-256 manifest.
- Export is streamed and generated in a temp dir, then served as an attachment; no export is cached on disk after completion.

### 8.8 Login hardening schema (migration `0005_auth.sql`)

```sql
CREATE TABLE user_totp (
  user_id      TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  secret_ct    BLOB NOT NULL,
  secret_nonce BLOB NOT NULL,
  algorithm    TEXT NOT NULL DEFAULT 'SHA1' CHECK (algorithm IN ('SHA1','SHA256')),
  digits       INTEGER NOT NULL DEFAULT 6,
  period       INTEGER NOT NULL DEFAULT 30,
  confirmed_at INTEGER,
  last_step    INTEGER,                -- replay guard: reject any step <= last_step
  created_at   INTEGER NOT NULL
);

CREATE TABLE user_recovery_codes (
  id         TEXT PRIMARY KEY,
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  code_hash  TEXT NOT NULL,            -- Argon2id PHC, single use
  used_at    INTEGER,
  created_at INTEGER NOT NULL
);
CREATE INDEX user_recovery_codes_user ON user_recovery_codes(user_id, used_at);

CREATE TABLE user_passkeys (
  id            TEXT PRIMARY KEY,
  user_id       TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  credential_id BLOB NOT NULL UNIQUE,
  public_key    BLOB NOT NULL,
  counter       INTEGER NOT NULL DEFAULT 0,
  transports    TEXT NOT NULL DEFAULT '[]',
  aaguid        BLOB,
  name          TEXT NOT NULL DEFAULT 'Passkey',
  created_at    INTEGER NOT NULL,
  last_used_at  INTEGER
);

CREATE TABLE webauthn_challenges (
  id          TEXT PRIMARY KEY,
  user_id     TEXT REFERENCES users(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL CHECK (kind IN ('register','authenticate')),
  state       BLOB NOT NULL,           -- webauthn-rs ceremony state
  created_at  INTEGER NOT NULL,
  expires_at  INTEGER NOT NULL,
  consumed_at INTEGER
);
CREATE INDEX webauthn_challenges_expires ON webauthn_challenges(expires_at);

CREATE TABLE login_attempts (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  ts              INTEGER NOT NULL,
  username        TEXT,                -- as submitted, max 255 chars, never silently normalized
  user_id         TEXT REFERENCES users(id) ON DELETE SET NULL,
  ip              TEXT NOT NULL,
  ip_prefix       TEXT NOT NULL,       -- /24 v4 or /48 v6, for spray detection
  outcome         TEXT NOT NULL CHECK (outcome IN ('success','bad_password','unknown_user','locked','mfa_failed','mfa_replayed','rate_limited','disabled')),
  user_agent_hash TEXT,
  request_id      TEXT
);
CREATE INDEX login_attempts_ip ON login_attempts(ip, ts DESC);
CREATE INDEX login_attempts_user ON login_attempts(user_id, ts DESC);
CREATE INDEX login_attempts_prefix ON login_attempts(ip_prefix, ts DESC);

CREATE TABLE auth_events (
  id         TEXT PRIMARY KEY,
  ts         INTEGER NOT NULL,
  user_id    TEXT REFERENCES users(id) ON DELETE SET NULL,
  kind       TEXT NOT NULL CHECK (kind IN ('login','logout','login_failed','locked','unlocked','password_changed','totp_enrolled','totp_disabled','recovery_generated','recovery_used','passkey_added','passkey_removed','session_revoked','setup_completed','cli_reset')),
  ip         TEXT,
  detail     TEXT NOT NULL DEFAULT '{}',
  request_id TEXT
);
CREATE INDEX auth_events_ts ON auth_events(ts DESC);

CREATE TABLE api_tokens (                              -- P2, schema present from v1
  id           TEXT PRIMARY KEY,
  user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name         TEXT NOT NULL,
  prefix       TEXT NOT NULL,          -- first 8 chars, indexed lookup
  token_hash   TEXT NOT NULL,          -- sha256 of the full token
  scopes       TEXT NOT NULL DEFAULT '[]',
  created_at   INTEGER NOT NULL,
  last_used_at INTEGER,
  expires_at   INTEGER,
  revoked_at   INTEGER
);
CREATE UNIQUE INDEX api_tokens_prefix ON api_tokens(prefix);
```

`login_attempts` is durable on purpose: in-memory token buckets reset on restart, so an attacker who can force a restart must not get a fresh lockout budget. Rows are pruned after 90 days.

### 8.9 Search provider state (migration `0006_providers.sql`)

```sql
CREATE TABLE provider_state (
  provider_id      TEXT PRIMARY KEY,   -- catalog provider id; not a FK, providers are data
  enabled          INTEGER NOT NULL DEFAULT 1,
  consecutive_fail INTEGER NOT NULL DEFAULT 0,
  health           REAL NOT NULL DEFAULT 1.0,
  circuit          TEXT NOT NULL DEFAULT 'closed' CHECK (circuit IN ('closed','open','half_open')),
  open_until       INTEGER,
  last_error_kind  TEXT,
  last_ok_at       INTEGER,
  last_error_at    INTEGER,
  quota_used       INTEGER NOT NULL DEFAULT 0,
  quota_limit      INTEGER,
  quota_window     TEXT CHECK (quota_window IN ('day','month')),
  quota_reset_at   INTEGER,
  updated_at       INTEGER NOT NULL
);

CREATE TABLE search_attempts (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  search_id    TEXT NOT NULL REFERENCES searches(id) ON DELETE CASCADE,
  provider_id  TEXT NOT NULL,
  attempt      INTEGER NOT NULL,
  status       TEXT NOT NULL CHECK (status IN ('ok','empty','auth','quota','rate','timeout','network','parse','blocked','skipped')),
  http_status  INTEGER,
  latency_ms   INTEGER,
  result_count INTEGER,
  error        TEXT,
  ts           INTEGER NOT NULL
);
CREATE INDEX search_attempts_search ON search_attempts(search_id, attempt);
CREATE INDEX search_attempts_provider ON search_attempts(provider_id, ts DESC);
```

`provider_id` is intentionally not a foreign key: providers are catalog data that can be added or retired without a migration. The attempt table is append-only, like the ledger it belongs to.

---

## 9. HTTP interface

### 9.1 Conventions

- All UI pages are HTML; all mutations from JS use JSON under `/api/*`.
- HTML forms also POST to the same paths and receive `303 See Other`, so the app works without JavaScript.
- Requests are same-origin only. Absolute URLs are generated only when `MAGPIE_PUBLIC_URL` is set, and then only for display/export.
- `Cache-Control: no-store` on HTML and API; `X-Content-Type-Options: nosniff`; `Referrer-Policy: same-origin`.
- Mutating form requests are checked for a same-origin `Origin` or `Sec-Fetch-Site`; `SameSite=Lax` is the second layer.
- Pagination: `?limit=50&cursor=<opaque>`; default 50, max 200.
- Every response carries `X-Request-Id`.

### 9.2 Routes

| Method | Path | Auth | Purpose |
|---|---|---|---|
| GET | `/healthz` | none | Liveness: process + DB ping; 200/503 JSON |
| GET | `/readyz` | none | Readiness: migrations done, catalog loaded |
| GET | `/setup` | none (only before first user) | First-run wizard |
| POST | `/setup` | none (guarded by one-time token) | Create admin, generate keys, set timezone/retention |
| GET/POST | `/unlock` | none (locked instance only) | Unlock with password or recovery key after a restart |
| POST | `/lock` | session | Drop the data key and pause workers |
| GET/POST | `/login` | none | Password step; rate limited; sets a pending MFA state |
| GET/POST | `/login/totp` | pending | Second factor; completes login and cycles the session id |
| POST | `/login/webauthn/start` | pending | Passkey assertion options (P2) |
| POST | `/login/webauthn/finish` | pending | Verify assertion and complete login (P2) |
| POST | `/logout` | session | Destroy the session and its store row |
| GET | `/settings/security` | session | Password, MFA, passkeys, active sessions |
| GET | `/settings/search` | admin | Provider toggles, keys, chains and health |
| GET | `/` | session | Dashboard |
| GET | `/identities` | session | Identity list |
| GET | `/identities/:id` | session | Consolidated identity dossier |
| GET | `/searches` | session | Search ledger |
| GET | `/investigate` | session | Selector + module picker |
| GET | `/cases` | session | Case list |
| POST | `/cases` | session | Create case |
| GET | `/cases/:id` | session | Case workspace |
| PATCH | `/cases/:id` | session | Rename/close/archive |
| DELETE | `/cases/:id` | session | Soft delete (typed confirmation) |
| GET | `/runs/:id` | session | Run detail + live stream |
| GET | `/modules/:id` | session | Module detail |
| GET | `/settings` | admin | General settings |
| GET | `/settings/modules` | admin | Module list with toggles/setup |
| GET | `/settings/about` | session | Version, licenses, coverage, source link |
| POST | `/api/selectors/detect` | session | Classify pasted text |
| POST | `/api/runs` | session | Queue a run |
| GET | `/api/runs/:id` | session | Run status + counts |
| GET | `/api/runs/:id/events` | session | SSE stream (replay + live) |
| POST | `/api/runs/:id/cancel` | session | Cancel |
| GET | `/api/runs/:id/raw` | session | Raw output download |
| POST | `/api/subjects` | session | Create a subject with one or more seeds |
| GET | `/api/subjects/:id` | session | Dossier: seeds, claims, matches, campaigns |
| POST | `/api/subjects/:id/seeds` | session | Append identifiers; optionally expand |
| POST | `/api/subjects/:id/merge` | session | Merge another subject into this one |
| POST | `/api/identities` | session | Create an identity, optionally with identifiers |
| POST | `/api/identities/resolve` | session | Resolve an identifier to candidate identities |
| GET | `/api/identities/:id` | session | Identity, identifiers, photos, searches and scans |
| PATCH | `/api/identities/:id` | session | Rename, tag or archive |
| POST | `/api/identities/:id/identifiers` | session | Add an identifier; `409` carries the owning identity |
| PATCH | `/api/identities/:id/identifiers/:identifier_id` | session | Confirm, reject or edit |
| DELETE | `/api/identities/:id/identifiers/:identifier_id` | session | Remove with audit |
| POST | `/api/identities/:id/photos` | session | Upload a photo (multipart) |
| DELETE | `/api/identities/:id/photos/:photo_id` | session | Remove a photo |
| POST | `/api/identities/:id/photos/:photo_id/reverse-search` | session | Record a manual reverse-image search and return engine links |
| POST | `/api/identities/:id/rescan` | session | Start an incremental, refresh or full rescan |
| POST | `/api/identities/:id/merge/preview` | session | Preview counts and collisions before merging |
| POST | `/api/identities/:id/merge` | session | Merge a duplicate identity |
| POST | `/api/identities/:id/undo-merge` | session | Undo a merge within 30 days |
| POST | `/api/identities/:id/split` | session | Split identifiers and photos into a new identity |
| GET | `/api/identities/:id/export` | session | Export the identity dossier |
| GET | `/api/searches` | session | List/filter the search ledger |
| GET | `/api/searches/:id` | session | Search record with related links |
| POST | `/api/searches/:id/links` | session | Link a related search |
| POST | `/api/searches/:id/result` | session | Record a manual result URL for a link or reverse-image search |
| DELETE | `/api/search-links/:id` | session | Remove a manual link |
| GET | `/api/identities/:id/photos/:photo_id` | session | Download a photo as an attachment |
| DELETE | `/api/identities/:id` | session | Archive, or hard purge with typed confirmation |
| POST | `/api/campaigns` | session | Start a guided/auto/deep campaign |
| GET | `/api/campaigns/:id` | session | Status, waves, budget usage, tasks |
| GET | `/api/campaigns/:id/events` | session | SSE campaign stream |
| POST | `/api/campaigns/:id/pause` | session | Pause scheduling |
| POST | `/api/campaigns/:id/resume` | session | Resume scheduling |
| POST | `/api/campaigns/:id/cancel` | session | Cancel campaign + running runs |
| GET | `/api/matches?subject_id=&status=` | session | List scored match hypotheses |
| POST | `/api/matches/:id/accept` | session | Accept a match, promote claims |
| POST | `/api/matches/:id/reject` | session | Reject a match |
| GET | `/api/debug/stream` | admin + debug | Multiplexed live tool/app log stream (SSE) |
| GET | `/api/debug/runs/:id` | admin + debug | Full debug capture for a run |
| POST | `/api/settings/debug` | admin | Enable/disable debug, retention, level |
| POST | `/api/modules/:id/toggle` | admin | Enable/disable |
| POST | `/api/modules/:id/install` | admin | Queue install job |
| POST | `/api/modules/:id/update` | admin | Queue update job |
| POST | `/api/modules/:id/uninstall` | admin | Queue uninstall |
| POST | `/api/modules/:id/smoke` | admin | Re-run smoke test |
| GET | `/api/jobs/:id` | admin | Job status |
| GET | `/api/jobs/:id/events` | admin | Job log SSE |
| GET | `/api/search` | session | FTS across case/global |
| POST | `/api/evidence` | session | Upload artifact (multipart, 50 MiB cap) |
| GET | `/api/evidence/:id` | session | Download as attachment |
| POST | `/api/cases/:id/notes` | session | Add note |
| GET | `/api/cases/:id/graph` | session | Nodes + edges (capped) |
| POST | `/api/pivot` | session | Create selector from entity, return run options |
| POST | `/api/settings/secrets` | admin | Store/rotate a secret |
| POST | `/api/auth/password` | session | Change password (current password + step-up) |
| POST | `/api/auth/totp/enroll` | session | Begin TOTP enrollment; secret and `otpauth://` URI returned once |
| POST | `/api/auth/totp/confirm` | session | Confirm a code and enable TOTP |
| POST | `/api/auth/totp/disable` | session | Disable TOTP (password + code) |
| POST | `/api/auth/recovery-codes` | session | Regenerate recovery codes; shown once |
| POST | `/api/auth/passkeys/register/start` | session | Passkey registration options (P2) |
| POST | `/api/auth/passkeys/register/finish` | session | Store the credential (P2) |
| GET | `/api/auth/sessions` | session | Active sessions with IP, user agent and last seen |
| DELETE | `/api/auth/sessions/:id` | session | Revoke one session |
| POST | `/api/auth/sessions/revoke-others` | session | Sign out everywhere else |
| GET | `/api/providers` | admin | Provider list with circuit, quota and health |
| POST | `/api/providers/:id/toggle` | admin | Enable or disable one provider |
| POST | `/api/providers/:id/test` | admin | One live test query, redacted output, no ledger row |
| POST | `/api/search/federated` | session | Capability search across the provider chain |
| GET | `/api/searches/:id/attempts` | session | Per-provider attempts for one search |
| GET | `/api/export/case/:id` | session | `?format=json|zip|csv|md|gexf` |
| GET | `/go/:module_id` | session | Record a `link` search and redirect to the validated catalog URL |
| GET | `/svc/:module/*path` | session | Reverse proxy to a service module |

`/healthz` body: `{ "ok": true, "version": "0.1.0", "db": "ok", "queue": 2, "disk_free_mb": 5120 }`. It never includes secrets or counts that help enumerate users.

### 9.3 Authentication, sessions and login mechanics

The login stack is assembled from maintained crates rather than hand-written auth code. `axum-login` owns the authentication state machine and the route guards; `tower-sessions` owns the session cookie and store. Magpie implements only `AuthUser` and `AuthnBackend` against SQLite.

| Concern | Crate | Version at planning | Why |
|---|---|---|---|
| Auth state and guards | `axum-login` | 0.19 | The de-facto axum auth middleware: `AuthSession` extractor, `login_required!`/`permission_required!` macros, pluggable backend |
| Sessions | `tower-sessions` + `tower-sessions-sqlx-store` | 0.15 / 0.15.1 | Server-side sessions in the same SQLite file; no signed-cookie state to get wrong |
| Password hashing | `argon2` (RustCrypto) | 0.6 | Argon2id, PHC strings, constant-time verification, parameter upgrade |
| TOTP | `totp-rs` | pin at build | RFC 6238; no custom HMAC code |
| Passkeys (P2) | `webauthn-rs` | pin at build | Kanidm's WebAuthn/FIDO2 implementation with RP ID and origin validation |
| Constant-time compare | `subtle` | 1.x | Token and code comparison |
| Randomness | `getrandom` | pin at build | OS CSPRNG only; never a seeded PRNG for tokens |

Pin the exact compatible pair in `Cargo.toml`: `axum-login` 0.19 tracks `tower-sessions` 0.15, and `tower-sessions-sqlx-store` must match its `tower-sessions-core` version.

**Password step.** `POST /login` verifies the Argon2id hash. On success, if the account has a confirmed TOTP factor, the session receives `pending_user_id` + `pending_expires_at` and the response is `303 /login/totp`. The user is **not** logged in, so `login_required` still rejects every other route. Only after the second factor does the handler call `auth_session.login(&user)`.

**Session lifecycle.** `Session::cycle_id()` runs on login, password change, TOTP enrollment or removal, role change and "sign out everywhere", which defeats session fixation. `tower-sessions` stores the session server-side; the cookie carries only an opaque id. `session_meta` mirrors the id, user, timestamps, IP, user agent and auth method for the session list; revoking deletes the store row and marks the meta row. Idle timeout 24 h, absolute 14 days, both enforced by store expiry and re-checked in `AuthnBackend::get_user`. `auth_at` records the last full authentication and drives step-up (§11.14).

**Cookie.** `magpie_session` (or `__Host-magpie_session` when the edge is HTTPS), `HttpOnly`, `SameSite=Lax`, `Path=/`, `Secure` iff `X-Forwarded-Proto: https` or direct TLS. No `Domain` attribute, so a sibling subdomain cannot set it. Because the app must remain tunnel-compatible it never redirects HTTP→HTTPS and never sets HSTS (§12.4); the `Secure` flag is the only TLS-dependent behavior and is driven by the trusted proxy header.

**Lockout.** Failures are counted in `login_attempts` (durable across restarts) and in in-memory token buckets (fast path). 10 failures per account in 60 min sets `locked_until`, starting at 30 min and doubling to a 24 h cap. 20 failures per IP per hour returns `429` with `Retry-After`. 200 failures per instance per hour returns `503` and writes an audit alert. A successful login clears the account counter. Admins unlock with `magpie user unlock`; users self-unlock with TOTP or a recovery code.

**Timing and enumeration.** Unknown usernames are verified against a fixed dummy Argon2id hash so the response time matches a wrong password. The message is always `Incorrect username or password.` The page never reveals whether a username exists, and `/setup` returns `404` once a user exists.

**MFA.** TOTP secrets are XChaCha20-Poly1305 encrypted under the data key (§11.17) and stored in `user_totp`. A code is accepted only for steps `t-1..t+1`, and `last_step` rejects replay of an already-used code. Ten recovery codes are generated at enrollment, shown once, stored as Argon2id hashes and consumed individually. A recovery login requires password + code and then forces TOTP re-enrollment.

**Passkeys (P2).** `webauthn-rs` ceremonies live server-side in `webauthn_challenges`, single-use with a 5-minute TTL, bound to the user and the RP ID. Origin and RP ID come from `MAGPIE_PUBLIC_URL`; if it is unset, passkey registration is disabled rather than guessed. User verification is required.

**First run.** `/setup` exists only while `users` is empty. It requires the one-time token printed to container logs and stored at `/data/setup.token` (0600), valid for 30 minutes after first boot and single-use. The token is compared in constant time and the POST is limited to 5 attempts per 15 minutes.

### 9.4 SSE protocol

Endpoint: `GET /api/runs/:id/events`. Response headers:

```
Content-Type: text/event-stream; charset=utf-8
Cache-Control: no-cache, no-store, no-transform
X-Accel-Buffering: no
Connection: keep-alive
```

Frames:

```
retry: 3000

: connected

id: 17
event: status
data: {"status":"running","seq":17}

id: 18
event: log
data: {"stream":"stdout","line":"[+] checking github.com"}

id: 19
event: observation
data: {"kind":"social_account","value":"https://github.com/johndoe","label":"GitHub"}

id: 20
event: done
data: {"status":"succeeded","observations":12,"duration_ms":8421}
```

Rules:

- On connect, send `retry`, a comment heartbeat, then replay persisted events with `seq > Last-Event-ID` (or from 0).
- Heartbeat comment `: ping` every **15 s**, always. This is what keeps Cloudflare from closing an idle stream (~100 s) and keeps intermediaries from buffering.
- Log lines are coalesced to at most 10 events/s per run; the raw artifact keeps everything.
- If the run is already terminal, replay all events and close after `done`.
- Client reconnects with exponential backoff (1 s → 30 s) and always sends `Last-Event-ID`.
- Server closes idle streams after 30 min; the client reconnects and replays.
- Connection limit: 10 per user, 100 total; excess gets `429` with `Retry-After`.

### 9.5 Run creation

```http
POST /api/runs
Content-Type: application/json

{
  "case_id": "0193...",
  "module_id": "sherlock",
  "selector": { "type": "username", "value": "johndoe" },
  "options": { "timeout_secs": 120 },
  "consent": { "accepted": true, "warning_version": "2026-12-01" }
}
```

Response `202`: `{ "run_id": "...", "status": "queued", "events_url": "/api/runs/.../events" }`.

Validation: selector parses and matches a module input; module state `ready`; enabled; per-module concurrency free; case open; consent present for active/intrusive; disk guard passes. Violations return the §5.9 codes with a field pointer.

### 9.6 Job (install) streaming

Same SSE mechanics at `/api/jobs/:id/events`, events `phase` (`clone|verify|build|smoke|done`), `progress` 0–100, `log` lines. The install log is also persisted at `/data/tools/<id>/build.log`.

### 9.7 Identity, subject and campaign creation

An identity is resolved or created before a subject. Exact strong-identifier matches return the existing identity; ambiguous names return candidates and never auto-attach.

```http
POST /api/identities
Content-Type: application/json

{
  "display_name": "John Doe",
  "kind": "person",
  "identifiers": [
    { "kind": "email",    "value": "john@example.com", "status": "confirmed", "origin": "user" },
    { "kind": "phone",    "value": "+14155550100",     "status": "confirmed", "origin": "user" },
    { "kind": "username", "namespace": "github", "value": "jdoe", "status": "unverified", "origin": "user" }
  ]
}
```

Response `201`: `{ identity_id, identifiers, conflicts: [], warnings: [] }`. A strong-identifier conflict returns `409` with `{ conflict: { kind, normalized, identity_id, display_name } }`; the client offers attach or merge.

```http
POST /api/identities/resolve
Content-Type: application/json

{ "type": "email", "value": "john@example.com" }
```

Response `200`: `{ exact: { identity_id, display_name, status } | null, candidates: [...], merged_into: null }`. Resolution follows `merged_into` to the surviving identity.

```http
POST /api/subjects
Content-Type: application/json

{
  "case_id": "0193...",
  "identity_id": "0193...",
  "display_name": "John Doe",
  "kind": "person",
  "raw_input": "John Doe\njohn@example.com\n+1 415 555 0100\n@jdoe",
  "seeds": [
    { "type": "email",    "value": "john@example.com", "role": "primary" },
    { "type": "phone",    "value": "+14155550100",     "role": "supporting" },
    { "type": "username", "value": "jdoe",             "role": "supporting" }
  ],
  "start_campaign": { "mode": "guided" }
}
```

Response `201`: `{ subject_id, campaign_id, seeds: [...], rejected_seeds: [...], warnings: [...] }`. Seeds that fail parsing are returned with a reason rather than silently dropped. `start_campaign` is optional; `ADD DETAILS` later appends seeds and can trigger an incremental campaign.

```http
POST /api/campaigns
Content-Type: application/json

{
  "case_id": "0193...",
  "subject_id": "0193...",
  "mode": "auto",
  "include_active": false,
  "budget": { "max_runs": 120, "max_seconds": 1200, "max_depth": 2, "max_derived": 200, "domain_rps": 1 }
}
```

Response `202`: `{ campaign_id, planned_tasks, estimated_seconds, warnings }`. `include_active` defaults to false; `deep` implies a larger default budget but never enables intrusive modules. Budget values are clamped to the server maxima in §19.9, not rejected, and the clamped values are echoed back.

A rescan is a campaign for an existing identity, optionally attached to a case:

```http
POST /api/identities/0193.../rescan
Content-Type: application/json

{
  "case_id": "0193...",
  "mode": "auto",
  "scope": "incremental",
  "include_unverified": false,
  "include_active": false
}
```

Response `202`: `{ campaign_id, identity_id, scan_seq, previous_campaign_id, planned_tasks, reused_observations, warnings }`. `scope` is `incremental|refresh|full`; `full` requires `confirm: "rescan-all"`. The effective budget and scope are echoed back.

---

## 10. UI specification

### 10.1 Design principles (the anti-slop contract)

These are requirements, not taste notes. A PR that violates them is rejected.

**Do**

- Flat surfaces; separation by 1 px `outline-variant` borders and background steps, not shadows.
- One accent color, used only for primary actions, selection and focus.
- Dense, scannable tables; 44–52 px rows; numbers right-aligned; identifiers monospace.
- Visible field labels above inputs; helper text only when it prevents an error.
- Real content in empty states (what this page does, what to do next).
- 4/8 px spacing rhythm; consistent 12 px card radius.
- Light theme by default; dark follows `prefers-color-scheme`, user override in Settings.
- Motion only for state change (120–200 ms), disabled under `prefers-reduced-motion`.

**Don't**

- No gradient meshes, aurora backgrounds, glassmorphism, neon glows, drop-shadow stacks.
- No purple/indigo "AI" palette, no sparkle icons, no "Powered by AI" copy.
- No emoji as UI icons; Material Symbols only.
- No oversized hero headings, centered marketing sections, or illustrated mascots.
- No decorative charts; every chart must answer a question the investigator asked.
- No auto-playing animation, parallax, cursor effects, or confetti.
- No card grids where a table is clearer; no pill-shaped everything.
- No placeholder-only labels, no icon-only buttons without `aria-label` and tooltip.
- No fake data, skeleton shimmer loops, or lorem ipsum in production screens.

### 10.2 Design tokens

Material Design 3 naming, implemented as CSS custom properties in `static/css/tokens.css`.

| Token | Light | Dark |
|---|---|---|
| `--md-primary` | `#35566B` | `#9FC6D8` |
| `--md-on-primary` | `#FFFFFF` | `#0B2836` |
| `--md-primary-container` | `#D6E4EC` | `#24414F` |
| `--md-on-primary-container` | `#102A38` | `#D6E4EC` |
| `--md-surface` | `#FBFCFD` | `#111416` |
| `--md-surface-container` | `#F1F4F6` | `#1A1E21` |
| `--md-surface-container-high` | `#E8EDF0` | `#242A2E` |
| `--md-on-surface` | `#1A1C1E` | `#E2E5E7` |
| `--md-on-surface-variant` | `#5A6066` | `#B3BAC0` |
| `--md-outline` | `#8A9197` | `#6B7378` |
| `--md-outline-variant` | `#D5DBDF` | `#333A3F` |
| `--md-error` | `#B3261E` | `#F2B8B5` |
| `--md-warning` | `#8A5A00` | `#E8C07A` |
| `--md-success` | `#2E6B3F` | `#9BD3A8` |
| `--md-focus` | `#35566B` | `#9FC6D8` |

Type: Roboto 400/500/600; `display 28/36`, `headline 22/28`, `title 16/24`, `body 14/20`, `label 12/16`, `mono 13/20` (Roboto Mono). Spacing: 4, 8, 12, 16, 24, 32, 48. Radius: 4 (inputs), 8 (buttons), 12 (cards/dialogs), 999 (chips). Elevation: 0 or 1 only (1 px border + 2% tint). Focus: 2 px ring, 2 px offset.

### 10.3 Layout

```
┌──────────────────────────────────────────────────────────────┐
│  Magpie        [ Search: username, email, domain, IP … ]  ⚙  │ 56px top bar
├──────┬───────────────────────────────────────────────────────┤
│ Home │  Page title                              [primary]    │
│ Look │                                                       │
│ Cases│  content: max-width 1280, 24px gutter                 │
│ Data │                                                       │
│      │                                                       │
│ ⚙    │                                                       │
└──────┴───────────────────────────────────────────────────────┘
 80px
nav rail
```

- Nav rail: icon + 12 px label, active state = primary-container pill, never an animated indicator. Items: Home, Identities, Searches, Cases, Data; Settings pinned at the bottom.
- Top bar search is global: submitting detects selector type and goes to `/investigate?q=...`.
- Mobile (< 720 px): rail collapses to bottom navigation with 4 items; tables become stacked definition lists; no horizontal scroll for primary content.

### 10.4 Component inventory

| Component | Spec |
|---|---|
| Selector chip | Type icon + monospace value + copy + remove; max 40 chars then ellipsis with title |
| Seed chip | Selector chip + origin badge (`You` / `Derived`) + confidence dot; editable before campaign start |
| Match card | Two records side by side, score, named reasons with point values, accept/reject/merge actions |
| Identity header | Stable ID with copy, display name, kind, status, confirmed/unverified counts, `Add details`, `Add photo`, `Rescan`, `Merge` |
| Photo tile | Thumbnail, caption, short SHA-256, source badge, `Reverse image search`, `Download stripped copy`, remove. No face box, landmark overlay or biometric UI |
| Search row | Search ID, time, kind, module or link, normalized query, status, result count, related-search count; links to identity and run |
| Wave bar | Segmented progress by wave (0–4) with counts queued/running/done/failed; no animation beyond fill |
| Live log viewer | Monospace virtualized stream, per-run/module filter, pause-follow, search, copy, download |
| Module row | Name, one-line description, kind badge (`Built-in`, `Installed`, `External`, `Needs setup`), risk badge, enable toggle, and a Setup/Manage button. Every row always renders both controls; Setup is disabled with an explicit reason (`Built in`, `External - no setup`) where it does not apply, so the settings surface stays consistent |
| Status pill | Dot + label; text always present (`Queued`, `Running`, `Done`, `Failed`, `Timeout`) |
| Data table | Sticky header, 52 px rows, sortable columns, selectable rows, bulk actions in a contextual bar |
| Run log | Monospace, virtualized above 2,000 lines, follow-tail toggle, download |
| Progress drawer | Right-side 420 px drawer for install/run progress; ESC closes but job continues |
| Consent dialog | Names the module, risk, what it sends, and the target; requires checkbox for intrusive |
| Toast | Bottom-left, 6 s, one action max, never for errors that need a decision |
| Graph canvas | Force layout, 500-node soft cap, filters, click → entity panel |
| Empty state | One sentence + one action; no illustration |

### 10.5 Pages

**`/` Home.** Server-rendered greeting - `Good morning` 05:00–11:59, `Good afternoon` 12:00–16:59, `Good evening` 17:00–21:59, `Good night` otherwise - in the configured timezone, with the resolved zone and local date beneath it. Primary panel `What do you know?`: a free-form textarea accepting a name, emails, phones, usernames, domains and an image upload; on submit it extracts editable seed chips, resolves identity-capable values against existing identities (`Attach to John Doe (id 0193…)` or `Create new identity`) and starts the guided investigation only after seeds and identity are confirmed. Secondary control: `One identifier` search, which resolves an email, phone or username to its identity and offers to open the record. Below: the featured tool grid (§10.9), `Active campaigns`, `Recent identities and cases`, and a compact `System` strip. No marketing hero, no illustrations, no per-tile network calls.

**`/identities` Identity list.** Search by name, email, phone, username or identity ID; filter `Active`, `Archived`, `Merged`. Columns: label, short ID, confirmed identifiers, last scan, updated, cases. Primary action `New identity`. The empty state explains that the first identity-capable search creates a record automatically.

**`/identities/:id` Identity dossier.** Header: display name, full stable ID with copy, kind, status, counts, and actions `Add details`, `Add photo`, `Rescan`, `Merge`. Tabs: `Overview` (confirmed and unverified identifiers grouped by kind, each with origin, source run and first case), `Photos` (grid with the per-photo reverse-search action), `Searches` (all searches across cases, newest first, with related links), `Timeline` (identity events, claims, scan deltas), `Cases` (subjects and cases attached to this identity), `Matches`, `Graph`, `Export`. A merged identity shows a banner pointing at the surviving identity and no edit controls.

**`/searches` Search ledger.** Filters: identity, kind (`intake`, `quick`, `module`, `link`, `reverse_image`, `rescan`), module, status, date. Columns: time, search ID, identity, selector, module or source, status, results, related. Global search is read-only; the ledger is not a place to re-run queries in bulk.

**`/searches/:id` Search record.** Query, normalized value, identity, case, subject, campaign, run or external source, timestamps, status, result count and every related search with its relation (`derived from`, `same identifier`, `rescan of`, `manual`). `Link related search` opens a picker. Opening a search never triggers a new outbound request.

**`/investigate`.** Top: selector chips with type detected; if ambiguous, a segmented control to pick type. Middle: module list grouped by category, with a filter row (`All`, `Runnable`, `External`, `Installed`) and a count line. Footer bar (sticky): `Run 3 modules` primary button, `Save to case` secondary. Selecting an uninstalled module opens its detail, not a run.

**`/runs/:id`.** Header: module name, selector chip, status pill, duration, Cancel. Tabs: `Results` (table of observations with confidence and source), `Raw` (monospace output, download), `Log` (SSE stream), `About` (module version, command, limits, provenance). Pivot chips under each result. On completion, `Add to case` and `Export`.

**`/cases/:id`.** Tabs: `Overview` (targets, counts, timeline), `Findings` (filterable table), `Graph`, `Notes`, `Evidence`, `Runs`, `Export`. Overview shows a provenance summary: modules used, date range, sources count. No decorative dashboards.

**`/settings/modules`.** Search + category filter + state filter. Table columns: Module, Kind, Risk, Version, Size, State, Enabled, Actions. Setup opens a drawer with streamed phases and a copyable error. Bulk actions: enable/disable selected. A top note explains that tools are cloned from their own repositories at the pinned commit.

**`/settings`.** General (instance name, timezone, retention, max concurrent runs, upload cap), Security (see below), Proxy (trust forwarded headers, public URL, Cloudflare mode), Secrets (API keys), Data (backup, export all, purge raw).

**`/settings/security`.** Password change (current password required, step-up enforced), TOTP enrollment with QR and manual secret, recovery codes shown once with a download button, passkeys (P2), and an active-session table (device, IP, last seen, auth method) with per-row revoke and `Sign out everywhere else`. Disabling MFA requires password plus a current code. Every action here is audited with `auth_events`.

**`/settings/search`.** Provider table grouped by capability: Provider, Engine, Access (`builtin`/`api`/`public`/`link`), Capabilities, Auth (`Ready`, `Needs key`, `Quota reached`, `Circuit open`), Enabled toggle, and a `Setup`/`Test` button. Setup opens a 420 px drawer for the key with a `Test query` action that shows latency and result count without writing a ledger row. Above the table: chain order per capability (drag handles, keyboard reorder), the `max_attempts`/`max_success` controls, and a plain-language note listing exactly which third parties receive a query. `Quota reached - resets 14:00` and `Circuit open - retrying 14:12` are text states, not colour alone.

**`/settings/about`.** Version, build commit, Rust version, license, source link (AGPL §13), catalog attribution (CC BY-SA), coverage table (§4.5), installed tool licenses, third-party notices, health diagnostics, and a `Copy diagnostics` button that redacts secrets.

**Module detail `/modules/:id`.** What it does, inputs, risk, ToS note, repo link, pinned commit, license, install size, last build log, docs excerpt, and Run/Setup actions.

**`/subjects/:id` Case subject.** Case-scoped investigation of one identity; the header links to `/identities/:id` and shows the identity ID, this case's seed count and status, `Add details`, `Start campaign`. Tabs: `Summary` (this case's confirmed identifiers with source), `Matches` (match cards with reasons and accept/reject/merge), `Timeline`, `Graph`, `Sources`, `Campaigns`, `Export`. The header surfaces `3 matches need review`; proposed matches are visually distinct from confirmed claims. Data gathered outside this case is visible only through the identity link, labeled with its origin case.

**`/campaigns/:id` Campaign.** Status, mode, elapsed vs budget, wave bar, and a task table (wave, module, selector, status, planner reason). Actions: pause, resume, cancel, open live log. Counters are text; no decorative charts.

**`/settings/debug` Debug.** Admin-only. Master switch, capture level, retention, disk usage, active runs, multiplexed log console, per-run debug detail and download. Detailed spec in §20.

### 10.6 Server-rendered UI patterns

- Navigation and mutations are ordinary links and form posts; there is no client-side router.
- Every page is a full document rendered by a Leptos component; the browser performs a normal navigation.
- One first-party browser script is shipped. The CSP sets `script-src 'self'` and loads no third-party code.
- Long-running searches use a meta refresh while the record is queued or running.
- `crates/magpie-web/src/ui/` holds the shell, icons and page components; `routes.rs` gathers data and renders.

### 10.7 States and feedback

- **Loading:** a 2 px top progress bar for navigation; skeletons only inside tables and only for < 1 s; no shimmer loops.
- **Empty:** "No runs yet. Pick a module and a selector to start." + `Investigate` action.
- **Error:** inline banner with code, human message, request id, and a `Copy details` action. Never a raw Rust backtrace.
- **Partial:** a run that timed out shows results with an amber `Partial results` banner and the timeout reason.
- **Destructive:** dialog names the object and requires typing the case title for deletion.

### 10.8 Accessibility

- WCAG 2.2 AA contrast in both themes; verified with automated checks on the token pairs.
- Full keyboard operation: skip link, logical tab order, visible focus, `Escape` closes overlays, arrow keys in tables/menus.
- `aria-live="polite"` for run status changes; `aria-busy` during swaps.
- Tables use `<caption>`, `<th scope>`; forms use `<label for>`; errors linked with `aria-describedby`.
- Reduced motion honored; no flashing content; log auto-scroll pauses on user scroll.
- Target size ≥ 44×44 px for touch controls.

### 10.9 Home greeting, timezone and featured tools

- Setting `timezone`: `inherit` (default) or any IANA zone. `inherit` resolves in this order: `TZ` environment variable (empty counts as unset), `/etc/localtime` symlink, `/etc/timezone`, then `UTC`. Docker Compose passes the host `TZ` when set; mounting `/etc/localtime:ro` is documented as optional.
- The greeting is computed server-side with `chrono-tz`; the browser clock is never trusted. This keeps the greeting consistent for remote users and behind a tunnel.
- Boundaries: morning 05:00–11:59, afternoon 12:00–16:59, evening 17:00–21:59, night otherwise. Tests cover DST spring-forward and fall-back dates for at least three zones.
- Settings shows the resolved source (`Inherited from host: Europe/London` or `Override: America/New_York`). The footer shows local time and zone with a `Change` link; changing the setting takes effect without a restart.
- Featured tool grid is data-driven from catalog entries (`featured = true`, `featured_group`, `featured_order`). Groups: Reverse image, Identity, Contact, Infrastructure, Archive, Deep web. Max 8 tiles per group; the verifier enforces unique order and a valid `input` or external URL.
- Tiles do not fetch favicons or make any client-side request to third parties. Use a two-letter mark and the source name; external tiles point at `/go/:module_id` with `rel="noopener noreferrer"`, which records the search and redirects, so every opened source is in the ledger.
- Reverse-image tiles open the engine's own page; Magpie never uploads a user's image to a third party automatically. The user uploads it manually after choosing a source. This is stated on the tile and in the consent copy.
- Identity photos follow the same rule. `Reverse image search` on a photo opens the selected engine in a new tab and records a `reverse_image` search against the identity; the app neither uploads the file nor imports results. A metadata-stripped copy is available for engines that reject EXIF.

**Featured grid v1** (catalog data; order is a starting point, not a hardcode):

| Group | Tile | Kind | Input |
|---|---|---|---|
| Reverse image | Google Lens | External | image (opens engine page) |
| | Yandex Images | External | image |
| | Bing Visual Search | External | image |
| | TinEye | External | image |
| | PimEyes | External | image (face; manual, warning shown) |
| | FaceCheck.ID | External | image (face; manual, warning shown) |
| | Lenso.ai | External | image |
| | Search4faces | External | image |
| Identity | Sherlock | Runnable | username |
| | Maigret | Runnable | username |
| | Blackbird | Runnable | username/email |
| | WhatsMyName | External | username |
| | IDCrawl | External | username |
| | UserSearch | External | name/username |
| Contact | holehe | Runnable | email |
| | GHunt | Runnable (account) | email |
| | Have I Been Pwned | External | email |
| | EmailRep | External | email |
| | PhoneInfoga | Runnable | phone |
| | Truecaller | External | phone |
| Infrastructure | DNS lookup | Native | domain |
| | RDAP / WHOIS | Native | domain, ip |
| | Certificate transparency | Native | domain |
| | Shodan | External | ip, domain |
| | Censys | External | domain, ip |
| | urlscan | External | url |
| Archive | Wayback Machine | Native + external | url |
| | archive.today | External | url |
| | Wayback CDX | Native | domain |
| Deep web | Ahmia | External | keyword |
| | onion-lookup | External | onion |
| | Intelligence X | External | email, phone, domain |

Uninstalled runnable tiles are never hidden: they render `Needs setup` and open the module detail, so the homepage teaches what the instance can do and what it could do after setup.

### 10.10 Copy guidelines

- Sentence case, imperative, specific: "Run 3 modules", not "Let's go!".
- Never anthropomorphize the app. No "I found…", no "Oops!".
- Explain consequences: "This sends requests to the target and may be logged by it."
- Name the source of every claim: "Reported by subfinder v2.6.7".
- Use "external source" for links, "tool" for upstream binaries, "module" for the Magpie unit.

---

## 11. Security

### 11.1 Threat model

| Asset | Adversary | Vector | Primary controls |
|---|---|---|---|
| Case data, evidence | Internet visitor | Auth bypass, IDOR | Session auth on every route; all queries scoped by case ownership (single-tenant admin model in v1); no sequential ids |
| Login | Internet attacker | Credential stuffing, spraying, fixation | `axum-login` sessions, Argon2id, durable lockout, TOTP, step-up (§11.14) |
| Host/container | Malicious upstream tool | Supply-chain compromise, postinstall script | Pinned commit, no remote manifests, unprivileged user, read-only rootfs, dropped caps, no docker socket, resource limits |
| Internal network | SSRF via user URL | Fetching metadata/private IPs | Resolve-then-pin guard, private-range denial, redirect re-validation, scheme allowlist |
| Credentials | Log reader | Secrets in logs/errors | Redaction layer, encrypted secrets, no secret echo in UI |
| Browser session | CSRF/XSS | Tool output containing HTML/JS | Auto-escaping, CSP, SameSite, CSRF tokens, no `innerHTML` with untrusted data |
| Availability | Abusive client | Run flooding, huge uploads | Rate limits, queue caps, body limits, disk guard |
| Reputation/legal | Operator misuse | Active scanning of third parties | Risk labels, consent, audit, acceptable-use gate, no default intrusive modules |

Explicit non-goal: Magpie is not a hardened multi-tenant sandbox. Operators exposing it publicly should use Cloudflare Access, a VPN, or an authenticated reverse proxy in front.

### 11.2 Authentication and login hardening

The implementation is specified in §9.3; this section states the requirements it must satisfy. SEC-1…SEC-7 keep their numbers, and the login controls added in this revision are SEC-60…SEC-85.

- SEC-1: No default credentials. Setup requires the one-time token from container logs, is single-use and expires 30 minutes after first boot.
- SEC-2: Passwords are hashed with Argon2id `m=19456 KiB, t=2, p=1` through the `argon2` crate; parameters are re-checked on login and the hash is upgraded when they change.
- SEC-3: Sessions are server-side via `tower-sessions`; the session id is cycled with `cycle_id()` on login, password change, MFA change, role change and sign-out-everywhere.
- SEC-4: Cookies are `HttpOnly`, `SameSite=Lax`, `Path=/`, `Secure` on HTTPS, `__Host-` prefixed when secure, and never carry a `Domain` attribute.
- SEC-5: Login limits are enforced per account, per IP and per instance **before** any Argon2 work begins (§11.14).
- SEC-6: Password minimum 12 characters, maximum 256, no composition rules, screened against a breach corpus, never truncated.
- SEC-7: Admin-only routes enforce role server-side through `permission_required!`, never by hiding navigation.

### 11.3 CSRF

- SEC-8: All mutating requests require either an `Origin`/`Sec-Fetch-Site` same-origin check **or** a valid double-submit CSRF token; both is the default for forms.
- SEC-9: Tokens are random 32 bytes, bound to the session, compared in constant time, and rotated on login.
- SEC-10: `GET` must never mutate state. Bulk actions use `POST`.
- SEC-11: JSON endpoints require `Content-Type: application/json`; form-encoded bodies are rejected there, preventing simple-request CSRF.

### 11.4 SSRF and outbound requests

- SEC-12: Only `http` and `https` schemes for user-supplied URLs. No `file:`, `gopher:`, `ftp:`, `dict:`.
- SEC-13: Custom `reqwest` DNS resolver rejects `0.0.0.0/8`, `10/8`, `100.64/10`, `127/8`, `169.254/16` (including `169.254.169.254`), `172.16/12`, `192.168/16`, `::1`, `fc00::/7`, `fe80::/10`, and IPv4-mapped equivalents.
- SEC-14: Connect to the resolved IP with the original `Host`/SNI, so a second DNS answer cannot rebind.
- SEC-15: Max 3 redirects; every hop re-validated; cross-host redirects drop auth headers.
- SEC-16: 10 s connect, 30 s total timeout, 10 MiB response cap for native fetches.
- SEC-17: Tools run as subprocesses and are not covered by this guard. The module detail page states this, and active modules require consent. Optional `MAGPIE_EGRESS_PROXY` routes subprocess traffic through a filtering proxy.
- `/go/:module_id` only redirects to a catalog link module's validated `https` URL. It never accepts a destination from the request, so it is not an open redirect.

### 11.5 Injection and output handling

- SEC-18: Leptos escapes interpolated text. Raw HTML injection is forbidden for anything derived from tool output, filenames, notes or selectors.
- SEC-19: Raw output is rendered inside `<pre>` with escaped text; no Markdown rendering of tool output in v1.
- SEC-20: CSP: `default-src 'self'; img-src 'self' data: https:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`. No `unsafe-inline`, no inline event handlers, no `unsafe-eval`.
- SEC-21: All sqlx queries are parameterized; no dynamic SQL string building. Dynamic sort columns use an allowlist enum.
- SEC-22: Filenames from uploads are never used as paths; storage keys are content hashes. Download sets `Content-Disposition: attachment` and the stored media type, validated by magic bytes.
- SEC-23: CSV exports guard against formula injection by prefixing `= + - @` cells with `'`.

### 11.6 File uploads and evidence

- SEC-24: Multipart cap 50 MiB; per-file cap 25 MiB; max 10 files per request.
- SEC-25: Streaming hash while writing to a temp file, then atomic rename into `evidence/<aa>/<sha256>`; duplicates dedupe by hash.
- SEC-26: Media type determined by magic bytes, not the client header. HTML/SVG uploads are stored but always served as `application/octet-stream` with `attachment`.
- SEC-27: Evidence is immutable; deletion is audited and requires admin.
- SEC-28: Disk guard refuses uploads below 1 GiB free.
- Identity photos are stored separately from case evidence under `/data/identity-photos/<aa>/<sha256>` with the same magic-byte, hash and immutability rules. They are sensitive personal data: session-only access, explicit exports and audited deletion.
- A photo is marked `Use for reverse image search` only by an explicit per-photo confirmation. Magpie never uploads it, never computes a face template or embedding, and never imports results automatically. A metadata-stripped copy can be downloaded for manual upload.

### 11.7 Secrets

- SEC-29: The former single `MAGPIE_SECRET` master key is replaced by the data-key hierarchy in §11.17. A legacy key is accepted once, used to decrypt and re-encrypt under the data key, then erased.
- SEC-30: Values are encrypted with XChaCha20-Poly1305, a random 192-bit nonce per value, key = HKDF(DEK, `secrets`), AAD = secret name.
- SEC-31: Secrets are write-only in the UI (show `••••` + last 4), never returned by any API, never logged, never written to job logs.
- SEC-32: Secret access is per-module: the runner injects only the keys the manifest declares.
- SEC-33: Redaction filter on all log sinks: `Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, values matching known secret plaintexts, and common token patterns.

### 11.8 Process isolation

- SEC-34: Container runs as uid 10001, `cap_drop: ALL`, `no-new-privileges`, read-only root filesystem, `/tmp` tmpfs, only `/data` writable.
- SEC-35: Tool processes inherit the same uid; no setuid binaries are installed in the runtime image.
- SEC-36: `setsid` + process-group kill ensures no orphaned children.
- SEC-37: Resource limits per §6.5; a runaway tool cannot fill the disk (RLIMIT_FSIZE + output caps + disk guard).
- SEC-38: Optional stronger isolation documented, not enabled: run the container under gVisor (`runsc`), or set `MAGPIE_TOOL_SANDBOX=bwrap` if `bubblewrap` is present (network allowed, filesystem limited to the module dir + `/tmp`).
- SEC-39: Never mount the Docker socket, never grant `--privileged`, never publish the tool service ports by default.

### 11.9 Rate limits and quotas

| Scope | Limit |
|---|---|
| Login (password step) | 10 failures / 60 min per account; 20 / hour per IP; 60 / hour per /24 or /48 prefix |
| Login (MFA step) | 5 / 15 min per pending session |
| Setup | 5 / 15 min per IP; token single-use |
| Federated search | 60 / hour per user; 6 provider attempts per search |
| Run creation | 10 / min per user, 60 / hour |
| API general | 120 / min per IP |
| SSE connections | 10 per user, 100 total |
| Uploads | 20 / hour |
| Rescans | 6 / hour per identity, 20 / hour per user |
| Installs | 5 / hour (admin) |
| Queue depth | 200 queued; 429 beyond |
| Case size | 100k observations soft warning, 500k hard cap |

Limits are token buckets in memory, rebuilt on boot; they are abuse controls, not billing.

### 11.10 Audit

Logged events: login success/failure, logout, password change, secret set/rotate, module install/update/uninstall/smoke, toggle change, run create/cancel, consent acceptance, case create/delete/export, evidence upload/delete, external source opened, settings change, identity create/merge/split/archive/purge, identifier add/confirm/remove, photo add/remove, reverse-image search opened, rescan start/cancel. Search records are application data, not audit rows; the audit row records the action that created them. Each row: timestamp, user, action, target, client IP (trusted header only when configured), JSON meta without secrets. Audit is append-only from the app's perspective and viewable in Settings (P2 UI; table exists from M1).

### 11.11 Supply chain

Covered in §6.10. Additional: `cargo audit` and `cargo deny` in CI; `npm` is not used for the app; vendored JS/fonts are pinned with SHA-256 in `static/VENDOR.md`; the Docker build uses `--locked`; base images are pinned by digest in release builds.

### 11.12 Vulnerability disclosure

`SECURITY.md` with a private contact, supported versions, 90-day disclosure window, and a scope statement that explicitly excludes upstream tools (report those upstream).

### 11.13 Person investigations and automated correlation

The unified engine (§19) materially raises risk: it profiles people and can infer relationships incorrectly. Requirements:

- SEC-40: A campaign MUST require an explicit lawful-basis acknowledgement naming the subject, separate from the general acceptable-use gate.
- SEC-41: No automated facial recognition, biometric templates, face embeddings or 1:N matching. Image modules produce cryptographic and perceptual hashes plus EXIF only. A user may run a manual reverse-image or face search on a photo they supplied, one photo and one engine at a time, after an explicit warning; Magpie opens the engine, records the search, and never uploads the file or imports results itself.
- SEC-42: No automated contact, messaging, account-access attempts, credential use, or CAPTCHA solving.
- SEC-43: Derived seeds MUST be marked `derived` with confidence and expire after 30 days unless confirmed; confirmed seeds persist with the case.
- SEC-44: Matches below the auto-accept threshold MUST NOT be presented as fact. The UI labels them `Unconfirmed hypothesis` and requires human acceptance.
- SEC-45: Every match MUST expose its component signals and points; no opaque scores.
- SEC-46: Campaign budgets and depth limits are enforced server-side; a crafted request cannot make the orchestrator run unbounded.
- SEC-47: Identity records are instance-wide by design, but automatic correlation MUST NOT merge two distinct identities across case boundaries. Attaching an existing identity to another case is an explicit, audited action; the dossier labels every identifier with the case that first supplied it.
- SEC-48: `Delete subject and derived data` removes seeds, claims, matches, campaign tasks and derived observations; user-created evidence is retained with an audit note. Deleting a subject does not delete its identity.
- SEC-49: Campaign logs and dossiers inherit case retention; debug capture is separate and shorter (§20.6).
- SEC-50: Every identity and every investigative search MUST have a stable ID and a database row before the query executes. An identity-capable search without an identity is rejected; a non-identity selector may be case-only but is still recorded in the ledger.
- SEC-51: Strong identity identifiers are globally unique. A collision MUST return the owning identity and require attach or merge; it MUST NOT silently reassign the value or create a second canonical owner.
- SEC-52: Identity photos are sensitive personal data. Upload requires explicit confirmation of the right to hold the image; reverse-image search is manual, per photo, per engine, and audited. No biometric template, embedding or automated comparison is stored or computed.
- SEC-53: The search ledger is append-only. Status may advance and links may be added or removed with audit; `raw_query` and `normalized` are never rewritten. Local filters and full-text reads are not source queries and are not logged.
- SEC-54: A rescan inherits the identity's lawful-basis acknowledgement, budget ceilings and rate limits. It cannot be triggered unauthenticated or with a crafted budget above the server maximum.
- SEC-55: Identity merge and split are user-initiated, previewed, audited and reversible for 30 days. A merge never deletes the losing identity; it sets `merged_into`.
- SEC-56: Identity hard purge requires typing the display name or ID, deletes identifiers, photos and events, and anonymizes the search ledger while retaining a minimal audit trail.

Ethics note: false positives can defame real people. The dossier must always separate `Confirmed` from `Proposed`, show sources, and never generate a narrative biography.

### 11.14 Login attack resistance

| Attack | Control | Verification |
|---|---|---|
| Password guessing, one account | SEC-60: durable per-account counter in `login_attempts`; 10 failures/60 min locks for 30 min, doubling to a 24 h cap; success resets | integration test, `magpie auth audit` |
| Password spraying, many accounts | SEC-61: per-IP (20/h) and per-prefix (60/h) counters independent of username; `429` + `Retry-After`; a spray does not lock the targeted accounts | test: 40 usernames from one IP |
| Credential stuffing | SEC-62: breach screening on password set, optional TOTP, uniform failure, per-IP limits; a documented Cloudflare WAF rule is the recommended outer layer | HIBP range test, runbook |
| Username enumeration | SEC-63: fixed dummy Argon2id hash for unknown users, identical body and status, timing delta < 15 ms measured in CI | p95 timing over 200 requests |
| Login CSRF | SEC-64: `Origin`/`Sec-Fetch-Site` check plus a double-submit token on the login form; `SameSite=Lax` | cross-origin POST → 403 |
| Open redirect | SEC-65: `next` parsed as a local path only; scheme, `//`, backslash, control chars and absolute URLs rejected; default `/` | fuzz corpus |
| Session fixation | SEC-66: `cycle_id()` on login and privilege change; a session id is never accepted from a query parameter or a body field | cookie-before/after test |
| Session hijacking | SEC-67: `HttpOnly`, `Secure` at the edge, `__Host-` prefix, no `Domain`, 24 h idle / 14 d absolute, IP and UA recorded, per-session revoke | session list + revoke test |
| Stolen session after password change | SEC-68: password change revokes every other session and re-issues the current one | test |
| TOTP replay | SEC-69: `last_step` guard, ±1 step window, no code reuse inside the window | unit + integration |
| MFA fatigue / push bombing | SEC-70: no push channel exists; TOTP and passkeys only; 5 attempts per 15 min then the pending state is destroyed | test |
| Recovery-code brute force | SEC-71: 10 single-use 128-bit codes, Argon2id-hashed, rate limited like a password | test |
| Passkey ceremony replay / MITM | SEC-72: `webauthn-rs` with RP ID and origin validation, server-side single-use challenge, 5 min TTL, UV required | unit + browser e2e |
| Setup takeover | SEC-73: one-time token, constant-time compare, 30 min expiry, `/setup` 404 after the first user, 5 attempts/15 min | test |
| Argon2 denial of service | SEC-74: semaphore of 2 concurrent hashes, 256-byte password cap, 16 KiB body cap on `/login`, 5 s queue timeout → `503` | load test |
| Credential leakage in logs | SEC-75: request bodies are never logged on `/login*`; redaction covers `password`, `totp`, `recovery`, `Authorization` | log scan test |
| Step-up bypass | SEC-76: privileged actions (secrets, installs, identity purge, user admin, debug enable) require `auth_at` within 15 min, else `401 step_up_required` | route matrix test |

**Step-up policy.** Password changes, TOTP or passkey changes, secret writes, module installs, identity hard purge, debug enable and user management require a full authentication no older than 15 minutes. The UI prompts in place and returns to the same form; the CLI uses an interactive token, never a bypass flag.

### 11.15 Compliance baseline

Magpie targets **OWASP ASVS 5.0.0 Level 2** for the whole application, with **Level 3** applied to the chapters that matter most for software holding personal data: V6 Authentication, V7 Session Management and V16 Security Logging and Error Handling. ASVS 5.0.0 was published 30 May 2025 and contains roughly 350 requirements across 17 chapters; requirement IDs are cited as `v5.0.0-<chapter>.<section>.<requirement>` so a claim is unambiguous about the version it was assessed against.

Wording is deliberate: this is a **self-assessment with published evidence and a public gap register**, not a certification. No application is "fully compliant" in the abstract. A compliance claim is only meaningful with a standard, a version, a level, a scope and evidence - all four are stated here.

| ASVS 5.0 chapter | In scope | Implemented by | Evidence |
|---|---|---|---|
| V1 Encoding and Sanitization | yes | SEC-18–23, Leptos escaping, CSP | XSS suite, ZAP baseline |
| V2 Validation and Business Logic | yes | manifest verifier, budgets, state machines | unit + integration tests |
| V3 Web Frontend Security | yes | CSP, CSRF, security headers | header tests, ZAP |
| V4 API and Web Service | yes | JSON-only mutations, content-type checks, limits | API suite |
| V5 File Handling | yes | SEC-24–28, magic bytes, content-addressed storage | upload matrix |
| V6 Authentication | yes, **L3** | §9.3, §11.14 | auth suite, timing test |
| V7 Session Management | yes, **L3** | §9.3, SEC-66–68 | session tests |
| V8 Authorization | yes | role checks, case scoping, no sequential ids | IDOR tests |
| V9 Self-contained Tokens | partial | API tokens (§11.16) | token tests |
| V10 OAuth and OIDC | n/a in v1 | future Cloudflare Access JWT | - |
| V11 Cryptography | yes | SQLCipher, XChaCha20-Poly1305, Argon2id, HKDF, OS CSPRNG | `cargo deny`, crypto review |
| V12 Secure Communication | **edge** | Cloudflare/nginx TLS, no app TLS or HSTS | deployment checklist |
| V13 Configuration | yes | env validation, debug off in release, pinned images | config tests |
| V14 Data Protection | yes | retention, purge, encrypted secrets, export controls | privacy tests |
| V15 Secure Coding and Architecture | yes | Rust, `#![forbid(unsafe_code)]` in app crates, threat model | clippy, review |
| V16 Logging and Error Handling | yes, **L3** | audit_log, auth_events, redaction | log scan tests |
| V17 WebRTC | n/a | not used | - |

**NIST SP 800-63B-4 (AAL2 profile).** Synchronous or single-factor authenticators are permitted only as a first step; TOTP or a passkey is offered for every account and required for admin. Rate limiting, breach screening, no composition rules and a 12-character minimum follow section 5.1.1.2 of the guideline. AAL2's reauthentication requirement is met with the 15-minute step-up window for privileged actions (§11.14) rather than forcing a full login every 12 hours.

**ISO/IEC 27001:2022 Annex A.** The mapping exists so an operator can reuse it in their own ISMS; Magpie is not certified.

| Annex A control | Magpie evidence |
|---|---|
| A.5.15 Access control | Single admin role in v1, server-side enforcement, no default account |
| A.5.17 Authentication information | Argon2id, no default credentials, one-time setup token, MFA |
| A.8.5 Secure authentication | §11.14 attack matrix |
| A.8.8 Technical vulnerability management | `cargo audit`, `cargo deny`, ZAP, 90-day disclosure policy |
| A.8.9 Configuration management | Pinned base images by digest, forward-only migrations, startup validation |
| A.8.15 Logging | `audit_log`, `auth_events`, append-only from the app's perspective |
| A.8.16 Monitoring | `/healthz`, metrics, auth-failure alerting |
| A.8.24 Use of cryptography | SQLCipher, XChaCha20-Poly1305, Argon2id, HKDF, documented key hierarchy (§11.17) |
| A.8.28 Secure coding | Rust, clippy `-D warnings`, review checklist, no `unsafe` in app crates |
| A.5.34 Privacy and PII protection | Retention, purge, no biometric templates, manual face search |

**CIS Docker Benchmark.** Non-root uid 10001, `cap_drop: ALL`, `no-new-privileges`, read-only rootfs, `/tmp` tmpfs, `pids_limit`, memory and CPU limits, no Docker socket, no published service ports, healthcheck defined, images pinned by digest for releases.

**Automated evidence.** `xtask compliance` reads the official ASVS 5.0.0 CSV, joins it with `compliance/mapping.toml` (`met` / `partial` / `n/a` + evidence pointer) and writes `docs/compliance/ASVS-5.0.0-L2.csv` plus a Markdown summary. CI fails when a `met` row has no evidence file or test name, or when a `partial` row in V6/V7/V8/V11/V16 has no linked issue. ZAP baseline and API scans run against a seeded instance on every release candidate, and the SBOM (`cargo cyclonedx`) is published with the image.

**Known exclusions, stated rather than hidden.**

- TLS termination, HSTS and HTTP→HTTPS redirect are edge responsibilities (§12.4) because the app must stay tunnel-compatible. They are satisfied by the documented Cloudflare/nginx configuration and marked `edge`, not `met`, in the assessment.
- Multi-tenant isolation is out of scope: Magpie is a single-team instance, as §11.1 says.
- Cloned upstream tools are outside the assessed boundary. Their licenses and risks are shown before install, and `SECURITY.md` directs reports upstream.
- SOC 2 and ISO certification are organisational audits, not product properties.

**Release gate.** No open High or Critical finding in the self-assessment for V6, V7, V8, V11, V13, V14 or V16; ZAP baseline clean except documented informational alerts; `cargo audit` and `cargo deny` clean; the gap register reviewed and dated.

### 11.16 Search provider privacy and supply chain

Search is the main way data leaves the instance, so the provider layer is treated as a security boundary.

- SEC-77: A query goes only to providers the operator enabled, and the first run of a capability shows the resolved chain. Fallback never adds a provider that was not already listed. Disabling a provider takes effect on the next request with no cached credential path.
- SEC-78: Provider secrets live in `secret_values`, are decrypted only inside the adapter for the duration of one request, are never passed to a subprocess, and never appear in `search_attempts.error`, logs or exports.
- SEC-79: A `link` or `prohibited` provider cannot be reached through the automated path; the registry returns `ProviderNotAutomated` before an HTTP client is constructed.
- Provider responses are untrusted input: 2 MiB cap, schema validation, HTML stripped, rendered escaped. A result URL is displayed but never fetched automatically by the UI.
- Provider configuration ships with the release and is covered by the signed artifact; operator overrides live in `/data/providers.toml` and are validated against the same schema before use.
- Outbound provider calls use the SSRF guard (§11.4), a fixed User-Agent naming the instance and version, no cookies, and gzip. Redirects are followed only within the provider's registered host.
- A provider that violates its declared shape (for example a search endpoint returning bulk personal records) trips a `provider_contract_violation` debug event and is disabled pending review rather than ingested.

### 11.17 Encryption at rest and key management

Scope: the SQLite database and its FTS index, evidence files, identity photos, exports, backups and secret values. Threat addressed: a stolen disk, volume snapshot, backup copy or object-storage leak. Not addressed: a compromised running process or host root while the instance is unlocked (§11.1).

**Key hierarchy (envelope encryption).**

| Layer | Value | Stored where | Changes when |
|---|---|---|---|
| Password verifier | Argon2id(password, `salt_v`) | `users.password_hash` | password change |
| KEK | Argon2id(password, `salt_k`, m=64 MiB, t=3, p=4) → HKDF-SHA256(`magpie/kek/v1`) | never stored | password change |
| DEK | 32 random bytes from the OS CSPRNG | wrapped by the KEK in `/data/keyring.json` (0600) | `magpie db rekey` |
| Subkeys | HKDF-SHA256(DEK, `db` / `files` / `secrets`) | derived in memory only | with the DEK |
| Recovery key | 32 random bytes, shown once at setup | separate wrap of the DEK in `keyring.json` | regenerated while unlocked |

Why the stored hash is not the key: the verifier hash sits on the same disk an attacker copies. Keying the database from it would hand over the lock and the key together. The KEK is derived from the password with an independent salt and is never persisted; the verifier stays a verifier. One password, two independent derivations, no shared bytes.

**Database.** SQLCipher 4 through `libsqlite3-sys` with `bundled-sqlcipher-vendored-openssl` (AES-256-CBC with HMAC-SHA512 per page, per-page IV; the PBKDF2 passphrase path is bypassed by supplying a raw key). Opened with `PRAGMA key = "x'<64 hex>'"` using a subkey of the DEK, plus `cipher_memory_security = ON`, `temp_store = MEMORY`, `secure_delete = ON`, `foreign_keys = ON`. WAL and temp files are encrypted; the `-shm` file holds page indices, not content. `sqlx` keeps the repository layer and the migration runner works unchanged over the encrypted connection.

M1 spike gate: prove SQLCipher links cleanly through `sqlx`'s `libsqlite3-sys` with feature unification. If it does not, use `rusqlite` + `deadpool-sqlite` behind the same repository traits. The decision is recorded in `docs/operations.md`; the schema and the rest of the plan do not change.

**Files.** Evidence and identity photos are encrypted with XChaCha20-Poly1305 using the `aead` STREAM construction (`EncryptorBE32`, 64 KiB chunks): key = HKDF(DEK, `files` ‖ sha256), random 24-byte nonce prefix in a `MGP1` header, per-chunk counter in the AAD. Dedupe hashes are computed over plaintext before encryption, so content addressing is unchanged. Downloads decrypt through a streaming reader; a missing or tampered chunk fails the tag and returns `410 evidence_corrupt`, never partial plaintext.

**Unlock lifecycle.**

- Setup generates the DEK, wraps it under the KEK, prints the recovery key once, and requires an explicit "I have stored this" confirmation.
- After a restart the database is locked. `/healthz` reports `locked: true`; every route except `/login`, `/unlock` and static assets returns `423 Locked`.
- A successful login derives the KEK, unwraps the DEK, verifies it by opening the pool, holds it in `SecretBox<[u8; 32]>` (zeroized on drop, excluded from `Debug`), then starts workers and scheduled jobs.
- Logout and idle timeouts do not lock the instance; `magpie lock` and process exit do. Locking pauses running jobs at the next checkpoint.
- `MAGPIE_UNLOCK_FILE` supports unattended restarts (0400 file or a systemd credential). This is a documented trade-off: it protects stolen disks and backups, not a stolen running host.
- Memory hygiene: `zeroize` on drop, best-effort `mlockall` at boot with a logged warning if denied, `RLIMIT_CORE=0`, and a no-swap recommendation in the operations guide.

**Password change.** Only the KEK changes: re-derive, rewrap the same DEK, atomically replace `keyring.json` (temp file, fsync, rename). No database rekey and no downtime; other sessions remain valid unless revoked. `magpie db rekey` generates a new DEK, runs `PRAGMA rekey`, and re-encrypts files as a resumable background job with progress.

**Recovery.** Setup generates a 32-byte recovery key, wrapped separately. `/unlock` or `magpie unlock --recovery` accepts it once and requires a new password. Losing both the password and the recovery key makes the data unrecoverable. That is stated in the setup dialog, the README and the operations guide. There is no backdoor and no vendor escrow.

**Backups and exports.** `magpie backup` uses SQLite's online backup API on the encrypted connection, so the database copy is ciphertext; the keyring is re-encrypted under the recovery key and included. A backup without its keyring is useless and the CLI says so. Passphrase-encrypted exports (P2) use `age` with a scrypt recipient, so an exported dossier can leave the instance safely.

**Controls.**

- SEC-80: The database is always SQLCipher-encrypted with a raw 256-bit key; passphrase-derived database keys are not supported because they hide weak parameters.
- SEC-81: The DEK is random and wrapped by a password-derived KEK; the stored verifier hash is never used as key material.
- SEC-82: File and secret encryption uses XChaCha20-Poly1305 with HKDF-separated subkeys, random nonces, and context in the AAD; no nonce is ever reused across keys.
- SEC-83: A locked instance serves no data: `423` everywhere except `/login`, `/unlock` and static assets.
- SEC-84: The recovery key is shown once, never logged, and there is no recovery bypass. Data loss is a documented, confirmed risk, not a surprise.
- SEC-85: Ciphertext integrity failures are reported as corruption, never downgraded to an empty result or a partial read.

---

## 12. Deployment

### 12.1 Container image

```dockerfile
# syntax=docker/dockerfile:1.7
FROM rust:1.90-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY static ./static
COPY migrations ./migrations
COPY catalog ./catalog
RUN cargo build --release --locked -p magpie-cli

FROM debian:bookworm-slim AS runtime
ARG WITH_TOOLCHAINS=true
# checksum placeholders: real per-arch values are injected by the release workflow
ARG GO_VERSION=1.23.4
ARG GO_SHA256_AMD64=0000000000000000000000000000000000000000000000000000000000000000
ARG GO_SHA256_ARM64=0000000000000000000000000000000000000000000000000000000000000000
ARG NODE_VERSION=22.12.0

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates git tzdata curl \
 && if [ "$WITH_TOOLCHAINS" = "true" ]; then \
      apt-get install -y --no-install-recommends \
        python3 python3-venv python3-pip build-essential \
        perl unzip xz-utils; \
      arch="$(dpkg --print-architecture)"; \
      case "$arch" in amd64) sha="$GO_SHA256_AMD64" ;; arm64) sha="$GO_SHA256_ARM64" ;; esac; \
      curl -fsSLo /tmp/go.tgz "https://go.dev/dl/go${GO_VERSION}.linux-${arch}.tar.gz"; \
      echo "${sha}  /tmp/go.tgz" | sha256sum -c -; \
      tar -C /usr/local -xzf /tmp/go.tgz; rm /tmp/go.tgz; \
      case "$arch" in amd64) node_arch=x64 ;; arm64) node_arch=arm64 ;; esac; \
      node_file="node-v${NODE_VERSION}-linux-${node_arch}.tar.xz"; \
      curl -fsSLo "/tmp/${node_file}" "https://nodejs.org/dist/v${NODE_VERSION}/${node_file}"; \
      ( cd /tmp && curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/SHASUMS256.txt" \
          | grep " ${node_file}$" | sha256sum -c - ); \
      tar -C /usr/local --strip-components=1 -xJf "/tmp/${node_file}"; rm "/tmp/${node_file}"; \
    fi \
 && rm -rf /var/lib/apt/lists/*
ENV PATH=/usr/local/go/bin:/usr/local/bin:$PATH

RUN useradd --uid 10001 --gid nogroup --home-dir /data --shell /usr/sbin/nologin magpie \
 && mkdir -p /data/tools /data/evidence /data/cache /data/tmp /data/debug /app \
 && chown -R 10001:nogroup /data

COPY --from=builder /src/target/release/magpie /usr/local/bin/magpie
COPY catalog /app/catalog
COPY deploy/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod 0555 /usr/local/bin/magpie /usr/local/bin/entrypoint.sh

ENV MAGPIE_BIND=0.0.0.0:80 \
    MAGPIE_DATA=/data \
    MAGPIE_CATALOG=/app/catalog \
    RUST_LOG=info

VOLUME ["/data"]
EXPOSE 80
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
  CMD ["curl", "-fsS", "http://127.0.0.1:80/healthz"]
USER 10001:65534
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
CMD ["serve"]
```

`entrypoint.sh` does only: ensure `/data` subdirectories exist, refuse to start if the data dir is unwritable, `exec magpie "$@"`. No `chown` of bind mounts (non-root cannot); the error message tells the user to run `chown -R 10001:65534 ./data`.

### 12.2 Compose file

```yaml
services:
  magpie:
    image: ghcr.io/OWNER/magpie:latest
    container_name: magpie
    restart: unless-stopped
    ports:
      - "80:80"
    volumes:
      - ./data:/data
      # - /etc/localtime:/etc/localtime:ro   # optional host-timezone inheritance
    environment:
      MAGPIE_BIND: "0.0.0.0:80"
      MAGPIE_MAX_RUNS: "4"
      MAGPIE_TRUST_PROXY: "cloudflare"   # or "none" for direct/LAN
      # MAGPIE_PUBLIC_URL: "https://osint.example.com"
      # MAGPIE_ALLOW_INTRUSIVE: "false"
      # Host timezone: pass TZ from the shell/.env, or mount /etc/localtime:ro below.
      # Empty means Magpie falls back to /etc/localtime (if mounted), then UTC.
      TZ: "${TZ:-}"
    sysctls:
      # lets uid 10001 bind port 80 without capabilities
      net.ipv4.ip_unprivileged_port_start: "0"
    read_only: true
    tmpfs:
      - /tmp:size=256m,mode=1777
    cap_drop: ["ALL"]
    security_opt:
      - no-new-privileges:true
    healthcheck:
      test: ["CMD", "curl", "-fsS", "http://127.0.0.1:80/healthz"]
      interval: 30s
      timeout: 5s
      retries: 3
      start_period: 20s
    logging:
      driver: json-file
      options: { max-size: "10m", max-file: "3" }
```

If the runtime rejects the sysctl, set `MAGPIE_BIND=0.0.0.0:8080` and publish `80:8080`. Both are documented in `docs/operations.md`; the public URL is still port 80.

### 12.3 Paths and persistence

| Path | Contents | Backup |
|---|---|---|
| `/data/magpie.db` (+ `-wal`, `-shm`) | All structured data, SQLCipher-encrypted | Yes, with checkpoint |
| `/data/tools/` | Cloned repos, venvs, binaries, lockfiles | Optional (rebuildable), useful to avoid re-downloads |
| `/data/evidence/` | Content-addressed artifacts | Yes |
| `/data/identity-photos/` | Content-addressed identity photos | Yes |
| `/data/cache/` | pip/go/cargo caches | No |
| `/data/debug/` | Debug captures (`<run_id>.ndjson.gz`) | No |
| `/data/keyring.json` | Wrapped data key + recovery wrap | **Yes - without it the database and files cannot be decrypted** |
| `/data/setup.token` | One-time first-run token | No |

Backup procedure: `magpie backup --out /backup/magpie-$(date +%F).tar.zst` performs an online SQLite backup over the encrypted connection and includes `evidence/`, `identity-photos/`, `keyring.json` and a manifest. The copy is ciphertext, and the keyring is re-encrypted under the recovery key, so a restore needs the account password or the recovery key. A manual `VACUUM INTO` is equally ciphertext; `sqlite3` without the key cannot read either form.

### 12.4 Port 80

The app listens on `0.0.0.0:80` inside the container. It never terminates TLS, never redirects HTTP→HTTPS, and never sets HSTS. Those are deliberate requirements for tunnel and reverse-proxy compatibility; TLS is always someone else's job (Cloudflare, nginx, Caddy).

### 12.5 Cloudflare Tunnel compatibility

Magpie does not implement tunnels. It guarantees that a standard `cloudflared` setup works without code changes.

Canonical flow:

```
cloudflared tunnel --url http://localhost:80
# or, in the same Docker network:
# ingress: osint.example.com → http://magpie:80
```

| Concern | Cloudflare behaviour | Magpie requirement |
|---|---|---|
| Origin TLS | none needed; tunnel speaks HTTP to origin | Listen plain HTTP; **never** redirect to HTTPS |
| Public scheme | HTTPS at edge; origin sees `X-Forwarded-Proto: https` | Trust it only for cookie `Secure` and absolute-link display |
| Client IP | `CF-Connecting-IP` (single IP), `True-Client-IP` | When `MAGPIE_TRUST_PROXY=cloudflare`, use it for rate limits/audit; otherwise peer IP |
| Host header | Public hostname is preserved | Do not validate `Host` against a fixed value; accept any host |
| SSE | supported; idle stream closed near 100 s; possible buffering | Heartbeat every 15 s; `Cache-Control: no-transform`; `X-Accel-Buffering: no` |
| Long requests | 524 if no response headers within 125 s | All long work is async; HTTP responses < 30 s |
| Uploads | 100 MB Free/Pro, 200 MB Business, 413 beyond | 50 MiB app cap; show the edge limit in the UI |
| Response buffering | can be configured per zone (2026+) | Streams already keepalive; document the `None` setting if events lag |
| WebSockets | supported | Not required; SSE only |
| Caching | caches static by extension | Hashed assets immutable; HTML/API `no-store` |
| Access | optional JWT at edge | Optional `Cf-Access-Jwt-Assertion` verification (P3, fail closed) |
| Health | - | `/healthz` unauthenticated, cheap, no secrets |

Required environment when tunneled: `MAGPIE_TRUST_PROXY=cloudflare`, optional `MAGPIE_PUBLIC_URL`. Do **not** enable an app-level HTTPS redirect, HSTS, or strict host checking. Cloudflare's own "Always Use HTTPS" is edge-level and safe.

Example `cloudflared` config (documentation only, shipped as `deploy/cloudflared.example.yml`):

```yaml
tunnel: 00000000-0000-0000-0000-000000000000
credentials-file: /etc/cloudflared/creds.json
ingress:
  - hostname: osint.example.com
    service: http://magpie:80
  - service: http_status:404
```

### 12.6 Plain reverse proxy (nginx)

Equivalent rules: `proxy_pass http://magpie:80;`, `proxy_set_header Host $host;`, `X-Forwarded-Proto $scheme;`, `X-Forwarded-For $proxy_add_x_forwarded_for;`, `proxy_buffering off;` for `/api/runs/*/events`, `proxy_read_timeout 3600s;`, `client_max_body_size 50m;`. Do not add an extra HTTPS redirect in front of an HTTP-only origin unless nginx itself terminates TLS.

### 12.7 Upgrade and rollback

1. Run `magpie backup` and verify the archive opens with the recovery key.
2. Pull the new image; migrations run on boot.
3. If startup fails, the previous image still works with the pre-migration backup (restore procedure documented).
4. Tool installs survive image upgrades because `/data` is external; manifests are versioned with the app, so a module may need reinstall after a schema change (UI flags it).

### 12.8 Architectures

Build `linux/amd64` and `linux/arm64`. Some Go/Rust tools build cleanly on both; Python tools with native wheels may not. Manifests may declare `arch = ["amd64"]`; the UI disables Setup with `Not available on this architecture` rather than failing at build time. CI builds both images and runs the smoke suite on amd64; arm64 is build-only plus native-module tests.

---

## 13. Performance and capacity

### 13.1 Targets

| Metric | Target | Measurement |
|---|---|---|
| Page TTFB (cached assets) | < 100 ms p50, < 250 ms p95 | `oha` against 2 vCPU / 2 GB |
| HTML page size | < 60 KB gzip | build check |
| CSS + JS total | < 80 KB gzip | build check |
| Idle RSS | < 120 MB | container stats |
| RSS with 4 concurrent Python tools | < 900 MB | container stats |
| Search (10k observations) | < 50 ms p95 | criterion benchmark |
| Run event fanout | 1,000 events/s without dropped frames | synthetic test |
| Install (Sherlock, cold) | < 90 s on 4 vCPU | CI measurement |
| Cold boot (migrated DB) | < 2 s | startup log |
| Max case size | 500k observations | hard cap test |

### 13.2 Design choices that protect performance

- Server-rendered HTML with fragments; no client-side data fetching waterfall.
- SQLite WAL with a single writer and short transactions; observation inserts batched per run (chunks of 200).
- SSE replay reads from `run_events` by primary key range; no full scan.
- Virtualized log rendering above 2,000 lines; the DOM never holds an unbounded stream.
- Static assets hashed and served with `immutable`, compressed once at build.
- Native HTTP cache table prevents repeat calls to crt.sh/Wayback/RDAP during a session.
- Per-module concurrency 1 protects fragile upstreams and bounds memory.

### 13.3 Known scaling limits

Single-node by design. Beyond ~50k observations per case or ~20 concurrent users, the UI must paginate aggressively and the operator should split cases. There is no clustering, no read replicas, no object storage backend in v1.

---

## 14. Observability

- **Logs:** `tracing` JSON to stdout, `MAGPIE_LOG_FORMAT=json|pretty`. Fields: `ts`, `level`, `target`, `request_id`, `run_id`, `module_id`, `msg`. Secrets redacted at the layer, not at the sink.
- **Audit:** §11.10, durable in SQLite, viewable and exportable.
- **Health:** `/healthz` (liveness), `/readyz` (migrations + catalog). `/healthz` includes queue depth and disk free, nothing sensitive.
- **Metrics (optional):** `MAGPIE_METRICS=on` exposes Prometheus text at `/metrics`, bound to loopback by default or protected by a bearer token. Counters: runs by status, install failures, SSE connections, HTTP latency histogram, queue depth, DB size, disk free.
- **Doctor:** `magpie doctor` prints versions, writable paths, toolchain detection, DB integrity (`PRAGMA quick_check`), catalog validity, installed module health, and egress reachability for the native providers.
- **Support bundle:** Settings → About → `Copy diagnostics` builds a redacted JSON blob (no selectors, no case data, no secrets).

---

## 15. Testing strategy

### 15.1 Layers

| Layer | Tool | Scope | Gate |
|---|---|---|---|
| Unit | `cargo test` | selectors, manifest validation, parsers, URL normalization, SSRF guard, CSRF, redaction | every PR |
| Golden | `insta` | one fixture per driver: success, empty, malformed | every PR |
| Integration | axum + temp SQLite + `fake` module | auth, runs, SSE replay, identity resolution, search ledger writes, install flow against a local `file://` git fixture | every PR |
| Security | custom suite | XSS payloads in output, SSRF matrix, path traversal, auth bypass, CSRF, upload magic-byte spoofing | every PR |
| Catalog | `magpie catalog verify` | 100% coverage, schema, license, pinned refs (offline mode uses a fixture index) | every PR |
| DB | migrations test | apply all migrations to an empty DB and to a seeded vN-1 DB | every PR |
| E2E | `fantoccini` (optional, `--features e2e`) | first-run, login, run a fake module, create a case, export | nightly |
| Tunnel | manual checklist | Cloudflare Tunnel end-to-end, SSE 10 min, 60 MB upload | release |
| Load | `oha` | 100 concurrent dashboard requests; 10 SSE clients | release |
| Crypto | `cargo test` + fixtures | SQLCipher open with wrong key, tampered page, tampered file chunk, secret rewrap, rekey job | every PR |
| Auth abuse | custom suite | lockout, spray, enumeration timing, TOTP replay, session fixation, step-up | every PR |
| Provider fallback | fault-injection server | 401/429/500/timeout/bad JSON, breaker, quota, merge, link-only rejection | every PR |
| Compliance | `xtask compliance` + ZAP baseline | mapping complete, no High finding in V6/V7/V8/V11/V16 | release |

### 15.2 The `fake` module

A built-in test-only module (`kind = "cli"`, manifest points at a small shell script committed under `tests/fixtures/fake/`) lets the whole pipeline run without network or upstream builds. It emits JSONL on demand, can sleep, can emit 10 MB, can exit non-zero, and can hang (timeout test). It is compiled only with `--features test-module` and never present in release builds.

### 15.3 Install tests

- Create a bare git repo in a temp dir with a `hello` script; install via `file://` URL using `git-python`/`git-go` shims; assert state transitions, lockfile, and `not_installed` after uninstall.
- Simulate failures: wrong commit, missing license, missing toolchain, failing smoke test, network abort. Each must produce the documented error code and a `broken` state without corrupting other modules.

### 15.4 Security test matrix (minimum)

| Case | Expected |
|---|---|
| `<script>alert(1)</script>` in a tool result | rendered as text, CSP blocks inline |
| Selector `http://169.254.169.254/latest/meta-data/` | rejected by SSRF guard |
| Hostname resolving to `127.0.0.1` | rejected after resolution |
| POST without CSRF token, cross-origin | 403 |
| Session cookie replayed after logout | 401 |
| `../` in evidence filename | stored hashed, download unaffected |
| Upload `.html` named `.jpg` | stored and served as attachment/octet-stream |
| 200 MB body | 413 before buffering |
| `/go/` with a user-supplied destination | 404; only catalog module ids are accepted |
| Strong email already on another identity | 409 with the owning identity; no second owner row |
| Reverse-image search link opened | `reverse_image` search written with status `opened`; zero outbound requests from the app |
| Merge then undo | identifiers, photos, searches and subjects restored |
| Hard purge of an identity | queries anonymized, photos deleted, minimal audit retained |
| Manifest with `sh -c` | rejected at validation |
| Repo commit mismatch | install fails, state unchanged |
| Database opened with a wrong key | open fails with `db_locked`; no partial schema, no write |
| One ciphertext page flipped | SQLCipher integrity check fails; the app reports corruption instead of returning rows |
| One evidence chunk flipped | AEAD tag fails, download returns `410 evidence_corrupt`, no partial plaintext |
| Password changed, old password tried on a copied keyring | unwrap fails; the database key is unchanged, no rekey needed |
| Locked instance, any data route | `423 Locked`; only `/unlock`, `/login` and static assets respond |
| 11th failed login | account locked, `429`/`423` with `Retry-After`, one audit row, no oracle |
| 40 usernames from one IP | spray limit trips; targeted accounts remain unlocked |
| Provider 401 then a healthy fallback | fallback answers, circuit opens, attempt rows `auth` then `ok` |

### 15.5 Release checklist

`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo audit`, `cargo deny check`, catalog verify, identity consolidation fixture, rescan fixture, Docker build (both arches), compose smoke test, Cloudflare tunnel checklist, backup/restore drill, license audit, SBOM generated (`cargo cyclonedx`), `SECURITY.md` present, `CHANGELOG.md` updated, ASVS self-assessment generated and dated, ZAP baseline reviewed, key-rotation and recovery drills executed once on a copy of a real database.

---

## 16. Legal, ethics and licensing

### 16.1 Project license (AGPL-3.0)

The repository ships AGPL-3.0 (existing `LICENSE`). Obligations that affect the product:

- **§13 network use:** every user interacting over the network must be offered the Corresponding Source of the running version. The footer and `/settings/about` link to `MAGPIE_SOURCE_URL` (default: the project repository) and display the exact build commit. The link must be present on every page without login.
- Modifications deployed by an operator must be offerable to their users. `docs/operations.md` explains this in plain language.
- The source offer must point to the same version that is running; the binary embeds the commit hash, and `/api/version` returns it.

### 16.2 Catalog data license

The vendored Awesome OSINT snapshot and derived catalog entries are **CC BY-SA 4.0**. Consequences:

- `catalog/` contains a `NOTICE` with: title, author (jivoi and contributors), source URL, license, snapshot date, and a statement of modifications (parsed, normalized, reorganized, links retained).
- The catalog is distributed as a **separate data artifact** under `/app/catalog`, not embedded in the AGPL binary. This keeps the boundary clear: code is AGPL-3.0; data is CC BY-SA 4.0.
- Derived catalog entries (including this project's generated TOMLs) are shared under CC BY-SA 4.0. The About page states this and links to the license.
- If the operator modifies the catalog, they must share alike under CC BY-SA 4.0.

This is the conservative interpretation. A lawyer should confirm before release; if embedding the catalog in the binary is desired, re-derive the data from scratch or obtain counsel rather than assuming compatibility.

### 16.3 Upstream tool licenses

Installable license allowlist: MIT, Apache-2.0, BSD-2/3-Clause, ISC, MPL-2.0, LGPL-2.1/3.0, GPL-2.0/3.0, AGPL-3.0, Unlicense, CC0-1.0, EUPL-1.2. Unknown/`NOASSERTION` licenses require manual review and default to link-only. Each module's license, repo and pinned commit are shown before install and in the About page. Tools are downloaded by the operator, not redistributed by Magpie, which reduces but does not eliminate obligations (especially AGPL tools invoked over a network).

### 16.4 Acceptable use

First-run requires accepting an acceptable-use statement: use only lawful purposes, respect platform terms and local law, do not use for harassment or stalking, do not scan systems without authorization, and do not use identity consolidation or reverse-image search without a lawful basis. It is recorded in `audit_log`. The UI repeats scope reminders for active modules. This is not legal advice and does not transfer responsibility away from the operator.

### 16.5 Privacy

- No telemetry, no analytics, no phone-home. The only outbound traffic is what a module explicitly performs.
- Case data stays in `/data`; exports are user-initiated.
- Identity records intentionally consolidate data across cases on the same instance. This is disclosed in the UI; a hard purge anonymizes the search ledger while retaining a minimal audit trail.
- Identity photos and reverse-image search records are sensitive personal data. They are excluded from debug captures and support bundles by default, and are never sent to a third party by the app.
- Retention controls exist for raw artifacts; evidence is user-managed.
- Operators are responsible for data-subject requests and for complying with GDPR/CCPA-style rules in their jurisdiction.
- Logs never contain selector values by default at `info`; `debug` logs must be explicitly enabled and warn about sensitivity.

### 16.6 Ethics and safety

- No default intrusive modules; explicit consent per run.
- No credential attacks, no CAPTCHA bypass, no mass-harvesting.
- Rate limits and polite defaults for native fetchers; robots.txt respected by native crawlers.
- A visible warning when a module may notify the target (e.g., SMTP verification, profile views).
- Reverse-image and face search are manual, per photo and warning-gated; no automated biometric processing.
- A clear statement that results can be wrong, and a confidence value on every observation.

---

## 17. Roadmap and milestones

Estimates assume one experienced Rust developer, part-time design review, and no upstream emergencies. Total ~36 weeks to v1.0.

### M0 - Planning (this document) - done
Deliverables: `PLAN.md`, `IMPLEMENTATION.md`, catalog analysis.
**Exit:** both documents reviewed and accepted.

### M1 - Foundation, authentication and encryption (4 weeks)
Workspace, config, `/data` layout, SQLCipher + migrations, envelope encryption and unlock lifecycle, `axum-login` + `tower-sessions` + Argon2id, setup flow, lockout, TOTP and recovery codes, session management UI, base layout with design tokens, static asset pipeline, `/healthz`, request IDs, error pages, CI skeleton.
**Exit:** a fresh instance creates keys, unlocks after restart with the password or recovery key, survives a wrong-key open attempt, encrypts a file and a secret, and enforces lockout; `cargo test` and clippy pass.

### M2 - Native modules and runs (3 weeks)
Selector engine, catalog loader, job queue, runner skeleton, SSE, 8 native modules (`dns_lookup`, `rdap_whois`, `ct_logs`, `ip_intel`, `email_auth`, `tls_cert`, `http_fingerprint`, `exif_meta`), run page with results/raw/log.
**Exit:** run DNS + RDAP + CT on a domain, see normalized results streamed, cancel a run, restart mid-run and see `interrupted`.

### M3 - Installer and flagship tools (3 weeks)
All install strategies, build queue, module settings UI with toggle + Setup, build log drawer, smoke tests, lockfiles; 12 flagship modules.
**Exit:** clean `/data` → install Sherlock, subfinder, exiftool → run each → parsed results; a deliberately broken pin fails cleanly with an actionable log.

### M4 - Cases, search, evidence, export (3 weeks)
Cases, selectors, observations persistence, FTS, notes, evidence upload/hash/download, case workspace, JSON/CSV/Markdown export.
**Exit:** a full investigation can be saved, searched, reopened and exported with provenance; 10k observations search < 50 ms.

### M5 - Catalog completeness and providers (3 weeks)
`catalog sync`, overrides, groups, 1,395 link entries, coverage gate in CI, About coverage panel, link module behavior (External badge, selector templating, audit), provider registry, fallback chains, breaker/quota state, federated search API, Settings → Search.
**Exit:** `magpie catalog verify` reports 100% coverage and every capability meets its minimum chain depth; with the primary provider forced to 401, a search still returns results from the fallback and the attempt log explains the chain.

### M6 - Graph and pivots (3 weeks)
Entity/edge derivation, dedupe, graph API + canvas view, pivot flow, GEXF export, connection lists on entity pages.
**Exit:** username → email → domain → IP graph survives reload, caps at 500 nodes, exports to Gephi.

### M7 - Services and watchers (3 weeks)
Service supervisor, loopback proxy, 8 service modules, watcher framework (experimental), per-service logs and health.
**Exit:** SearXNG and changedetection.io install, start, proxy, stop cleanly; a failing service restarts with backoff and surfaces its log.

### M8 - Unified campaigns (4 weeks)
Identity records, identity resolution on intake, search ledger writes for every run/link, subject model, free-form intake parser, capability graph, planner, campaign scheduler, budgets/depth/cycle guards, campaign UI, guided and auto modes.
**Exit:** paste five identifiers, resolve them to one identity, receive a plan, run ~40 tasks within budget, pause/resume/cancel, and observe no duplicate selector runs; every task has a search record; active modules remain excluded by default.

### M9 - Identity consolidation, correlation and dossier (5 weeks)
Claims, match signals and weights, alias/address extraction, auto-accept thresholds, review UI, identity merge/split, photo upload and manual reverse-image search, rescan modes and scan deltas, related-search linking, incremental expansion from accepted matches.
**Exit:** a second search for a known email resolves to the same identity and shows its history; a rescan produces a delta without duplicate runs; a fixture dataset of three people with overlapping identifiers yields the correct clusters; a known false-positive pair is rejected; every match explains itself with named signals.

### M10 - Debug console and home experience (2 weeks)
Timezone inheritance and greeting, featured tool grid, unified intake polish, debug settings, multiplexed SSE stream, per-run debug view, parser trace, redaction and retention.
**Exit:** live logs work for a running Python tool and a Go tool; parser trace matches produced observations; no secret appears in any capture; home renders in < 100 ms.

### M11 - Hardening, compliance and release (3 weeks)
Security suite, auth-abuse and provider fault-injection suites, SSRF/XSS/CSRF and campaign-abuse fixes, Cloudflare validation, ASVS 5.0.0 self-assessment plus ZAP baseline, multi-arch images, SBOM, backup/restore and key-rotation drills, docs, `SECURITY.md`, `CHANGELOG.md`, release workflow.
**Exit:** all release-checklist items pass; the ASVS report shows no open High finding in V6/V7/V8/V11/V13/V14/V16; a 10-minute tunneled session with a long campaign succeeds; images published; PLAN/IMPLEMENTATION updated.

### Post-1.0 candidates
Passkeys, Cloudflare Access JWT, multi-user roles with per-user data-key wraps, scheduled watchers GA, screenshot capture (headless Chromium sidecar, opt-in), Aleph/OpenSanctions integrations, STIX/MISP export, saved searches, browser extension companion, CLI client.

---

## 18. Risks and mitigations

| # | Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|---|
| R1 | Upstream tools break, change flags, or disappear | High | Medium | Pin commits; lockfiles; smoke tests; per-module `degraded`; catalog update is data-only; raw output always retained |
| R2 | Install times and image size balloon | High | Medium | Two image variants; serialized builds; shared caches; prefer release binaries where checksummed; document minimum specs |
| R3 | Running third-party code is unsafe | Medium | High | Unprivileged, dropped caps, read-only rootfs, no secrets by default, consent, optional bwrap/gVisor, explicit non-goal statement |
| R4 | ToS/legal exposure from scrapers | Medium | High | Off by default, labeled high risk, no credential attacks, acceptable-use gate, jurisdiction note, link-only for questionable tools |
| R5 | Scope creep makes v1 unreachable | High | High | Wave gates; link modules satisfy coverage; M3 is the functional core; cut graph/watchers before cutting flagship tools |
| R6 | Cloudflare buffering/timeouts degrade UX | Medium | Medium | Async jobs, SSE heartbeat 15 s, `no-transform`, short HTTP responses, upload cap, documented zone settings |
| R7 | SQLite contention under concurrent runs | Low | Medium | WAL, single writer, batched inserts, short transactions, queue caps |
| R8 | SSRF or auth bug in a public deployment | Medium | Critical | Security suite, no host validation tricks, default auth, setup token, CF Access recommendation, audit |
| R9 | Catalog license mistake (CC BY-SA) | Low | High | Separate data artifact, NOTICE, attribution UI, legal review before release |
| R10 | Tool output formats drift across versions | High | Low | Golden fixtures per pinned version; declarative mappings; version in observation provenance |
| R11 | Operator exposes without auth | Medium | High | Auth mandatory, one-time setup token, warning when a proxy is detected but `MAGPIE_TRUST_PROXY` is `none`, docs |
| R12 | Disk fills with raw artifacts | Medium | Medium | Retention policy, gzip, caps, disk guard, purge UI |
| R13 | Recursive expansion runs away in time, cost or request volume | High | High | Server-enforced depth/node/time/domain budgets, cycle detection, priority scheduling, cancel cascades, no auto-retry |
| R14 | False identity matches defame or mislead | High | High | Decomposed signals, calibrated thresholds, human review, negative evidence, never auto-merge identities |
| R15 | Doxxing or unlawful profiling | Medium | Critical | Lawful-basis gate, acceptable-use policy, no automated face recognition, no automated contact, derived-data expiry, audit |
| R16 | Debug captures leak personal data or secrets | Medium | High | Admin-only, redaction layer, short retention, size caps, audited downloads, off by default |
| R17 | Over-merging contaminates an identity with someone else's data | High | High | Strong-identifier uniqueness, weak matches require review, merge preview, reversible split, per-identifier origin and source, full audit |
| R18 | Face photos create biometric or privacy-law exposure | Medium | Critical | Manual per-photo search only, no templates or automated comparison, no scraping or auto-import, explicit consent, legal review before release |
| R19 | The search ledger becomes a sensitive, unbounded history | Medium | Medium | Retention follows identity/case, append-only with purge/anonymize, admin-only export, no local filter logging, debug exclusion |
| R20 | Upstream search providers change terms, quotas or shut down | High | Medium | Provider registry as data, minimum chain depth enforced in CI, health scoring and breaker, keyless baseline, link-only fallback, one-file overrides |
| R21 | Account takeover through the login surface | Medium | Critical | `axum-login` + server-side sessions, Argon2id, durable lockout, TOTP, timing parity, step-up, session revoke, §11.14 matrix in CI |
| R22 | Lost password and recovery key make the data unrecoverable | Medium | Critical | Recovery key at setup with explicit confirmation, documented no-backdoor policy, restore and unlock drill in the release checklist |
| R23 | Encryption is claimed but never verified | Medium | High | Wrong-key, tamper, rewrap and rekey tests in CI; locked-state route matrix; key-rotation drill before release |
| R24 | Compliance drifts after the release it was assessed for | High | Medium | Versioned ASVS mapping, generated evidence, CI gate, dated gap register reviewed every release |

---

## 19. Unified investigation engine

### 19.1 One tool, not a bag of tools

The unified engine is the **default workflow**, not a separate product. A user supplies everything they know about an identity; Magpie plans which modules to run for each identifier, executes them in the background, feeds discoveries back as new identifiers, correlates the results, and produces a reviewable dossier. Every query is written to the identity's search ledger, including the ones that never become runs. Single-module runs remain available for precision work and module testing, and both paths use the same runner, observations, SSE stream, provenance and storage. There is no second execution stack.

Two rules keep it honest:

- The orchestrator is a **coordinator**: it never parses tool output itself, never bypasses the runner, and never invents data. It schedules existing modules and interprets their normalized observations.
- The engine only runs `cli`, `service` and `native` modules. Link modules become suggested manual sources; they are never presented as executed.

### 19.2 Identity, subject and campaign lifecycle

```
identity (instance-wide, stable ID)
   │  first identity search creates it, or an existing identity is chosen
   ▼
identity identifiers + photos + search history
   │  attach to a case
   ▼
subject (case-scoped) ──► campaign (one scan) ──► wave 0 … 4
   │                          │
   │                          ├─ runs (module + selector)
   │                          └─ searches (every query, including links/rescans)
   ▼
dossier: confirmed | automatic | proposed | suggested | timeline | sources
```

An identity may be attached to many cases over time; a subject belongs to exactly one case and one identity (`UNIQUE(case_id, identity_id)`). Creating a subject for an identity already present in the case reuses it. Merging identities repoints subjects, searches and photos to the winner; the loser keeps its ID and `merged_into` forever.

States: `identity.active → archived|merged`; `subject.active → merged|archived`; `campaign.planned → running → succeeded|budget_exhausted|cancelled|failed`; individual `campaign_task.planned → queued → running → done|skipped|failed`; `search.recorded → queued|opened → running → succeeded|failed|partial`.

### 19.3 Intake: many details, one person

- A single textarea accepts arbitrary text. The native `text_extract` module plus type-specific parsers extract candidate seeds: emails, phones (with country hint), usernames (`@handle`, platform URLs), domains, URLs, IPs, hashes, crypto addresses, and image uploads.
- Identity resolution runs before seeds are saved. Exact matches on email, phone, account URL or another strong identifier select the existing identity; ambiguous matches show candidates with their identifiers and last activity; `Create new identity` is always available.
- An identity-capable value can never be saved without an identity. Infrastructure values (`domain`, `ip`, `url`, `hash`) may be case-only, but they are still written to the search ledger.
- Photo uploads attach to the identity, not to the campaign. The intake can create the identity before the campaign is confirmed.
- Bare words are ambiguous. `johndoe` is presented as a chip with a segmented control: `Username` (default) or `Name`. A 10-digit number without a country code is presented as `Phone` only after a country is chosen; otherwise `Unknown`.
- Every extracted seed is confirmed or removed before a plan is generated. Nothing is silently enrolled.
- Duplicate seeds collapse by normalized value across types that normalize to the same key; the UI shows `3 duplicates merged`.
- Images are stored as evidence first, then parsed for EXIF. The image itself never leaves the instance unless the user explicitly opens a manual reverse-image-search link.
- The raw pasted block is stored as a case note marked `intake`, so the origin of every seed is auditable.
- If the user supplies a display name, it becomes a `person_name` seed and the subject label. If not, the label is the strongest identifier (email > phone > username).

### 19.4 Planning: capability graph, not guesswork

Manifests declare `consumes` and `produces` (§6.14). The union forms a directed graph:

```
username ──sherlock──► social_account ──┬──► url
   │                                    └──► display_name
   ├──maigret──► social_account
   └──native.username_variants──► username (derived, low confidence)

email ──holehe──► account_presence
  │   └──ghunt──► google_account ──► person_name
  └──native.email_auth──► dns_record
```

Planning query for a seed: all modules where `consumes ∋ selector.type`, installed, enabled, `auto = true`, risk allowed, and not already run for this seed. Each candidate gets a priority:

```
priority = (gain_weight × source_confidence × module_priority)
           / (cost_weight × latency_weight)
           − risk_penalty − recent_failure_penalty
```

`gain_weight`: high 1.0, medium 0.6, low 0.3. `cost_weight`: cheap 1.0, medium 1.8, expensive 3.2. `risk_penalty`: passive 0, active 1.5, intrusive excluded unless explicitly allowed. Modules that failed twice recently are demoted, not removed.

Modes:

| Mode | Behaviour | Default for |
|---|---|---|
| `guided` | Planner proposes tasks; user reviews the plan, can deselect, then starts | Every first campaign; default in the UI |
| `auto` | Planner runs all eligible passive tasks wave by wave; no per-task approval | Returning users who opt in |
| `deep` | Auto plus lower derived-seed threshold, archive and historical sources, larger budget | Explicit selection only |

Active modules are never included by `auto` or `deep` unless the user ticks `Include active modules` in the plan review. Intrusive modules are never included automatically under any mode.

The plan view lists every task with its reason (`High-yield username coverage`, `Derived from email local-part`), and a `Skipped` section explaining exclusions: not installed, disabled, no planning metadata, risk policy, already run. This is the main defense against a black-box feeling.

Rescans use the same planner with `trigger = manual_rescan`. `incremental` selects modules never run for the identity plus time-sensitive modules whose `rescan_after_hours` has elapsed; `refresh` selects all time-sensitive modules; `full` selects everything eligible. A `(module, selector)` pair that is still fresh is skipped unless the scope allows refresh, so a rescan never duplicates work silently.

No LLM is involved in planning or matching in v1. The planner is deterministic given the catalog, manifest metadata and budgets, which makes it testable and explainable.

### 19.5 Waves, derivation and recursion

| Wave | Runs | Purpose |
|---|---|---|
| 0 | Native validators/enrichers on the supplied seeds | Normalize, validate, cheap context (DNS, RDAP, phone parse, email auth, EXIF, URL unfurl) |
| 1 | High-yield passive modules on primary seeds | Accounts, breach presence, subdomains, emails |
| 2 | Modules for derived identifiers with confidence ≥ 0.70 | Email → accounts; account → linked domain; domain → emails |
| 3 | Deeper infrastructure and archives on derived domains/URLs | Subdomains, certs, historical URLs, technology |
| 4 | Suggestions only | External sources, active modules, expensive tools |

After each wave the correlation pass emits derived seeds. A derived seed is enqueued automatically only when:

- confidence ≥ `auto_enqueue_threshold` (default 0.70, deep 0.55);
- the canonical `(type, normalized)` key has not been visited in this campaign;
- depth < `max_depth`;
- derived-seed budget remains;
- the source module has `planning.auto = true`, and low-confidence heuristics never auto-enqueue.

Seeds between 0.40 and the threshold are shown as `Suggested` in the dossier with an `Add and expand` action. Below 0.40 they are stored as claims but do not become seeds.

Stop conditions: depth reached, run/time/derived budget exhausted, no new seed above threshold for two consecutive waves, user cancel, or three consecutive module failures of the same family. On stop the dossier is finalized as partial and states why.

Incremental and rescan campaigns: adding details later attaches them to the identity and creates a campaign scoped to the new seeds; `Rescan` creates a campaign for existing identifiers. Both reuse prior observations, skip fresh `(module, selector)` pairs, and record every new query in the search ledger (§19.16). The user does not pay twice for the same work, and the delta is shown against the previous scan.

### 19.6 Pivot matrix - what "everything" means per identifier

This is the concrete expansion policy. Each row is implemented as native logic plus catalog-declared modules; nothing here is hardcoded to a specific external site.

| Seed type | Native steps | Runnable modules | Derived selectors | Suggested manual sources |
|---|---|---|---|---|
| `username` | normalize, variants (separators/leet/suffixes), avatar hash from profile | Sherlock, Maigret, Blackbird, social-analyzer, Nexfil, user-scanner | profile URLs, display names, emails in bio, linked personal domains | name search, GitHub, forum and paste search |
| `email` | validate, MX, gravatar hash, local-part patterns, plus-tag strip for comparison | holehe, GHunt, h8mail, check-if-email-exists, MailAccess | accounts, username from local part, employer domain, PGP key | HIBP, DeHashed, Epieos, breach indexes |
| `phone` | E.164, country/region, carrier prefix, variant formats | PhoneInfoga | owner-name links, address links, WhatsApp/Telegram presence links | Truecaller, Sync.me, reverse-phone directories |
| `person_name` | casefold, diacritics strip, token sort, initials, username candidates | none by default (name search is external) | username guesses (low confidence), organization | search engines, registries, court and property records |
| `organization` | normalize, domain guess, registry identifiers | theHarvester | domains, employee emails, people names | OpenCorporates, GLEIF, OpenSanctions, national registries |
| `domain` | DNS, RDAP, CT, TLS, email auth, fingerprint | subfinder, Amass, theHarvester, httpx, dnsx, Photon | subdomains, IPs, certificates, emails, URLs | Shodan, Censys, urlscan, SecurityTrails, ViewDNS |
| `ip` | RDAP, ASN, rDNS, geo, Tor exit check | httpx, dnsx | certified hostnames, co-hosted domains | Shodan, AbuseIPDB, GreyNoise, IPinfo |
| `url` | unfurl, redirects, headers, favicon hash, archive lookup | Photon, waybackurls, waybackpack | domain, IP, emails, assets | urlscan, VirusTotal, archive.today |
| `image` | EXIF/XMP, GPS, camera, timestamps, perceptual hash; attach to an identity photo | exiftool, ExifLooter | geo point, camera model, capture date, related media | Google Lens, Yandex, Bing Visual, TinEye, PimEyes, FaceCheck (manual, per photo, no auto-upload) |
| `video` | metadata, thumbnails, subtitle tracks | yt-dlp | channel, upload date, geotags, transcript | YouTube Geofind, Filmot, archive search |
| `crypto_address` | validate, chain detect | Orbit (if enabled) | transactions, counterparties | block explorers, sanctions lists |
| `hash` | type identification | none | - | VirusTotal, MalwareBazaar |
| `mac` | OUI vendor lookup | none | vendor, device class | WiGLE, geolocation services |
| `vehicle_plate` / `vin` | normalize, country rules | none (mostly paid) | make/model/year where derivable | registry and history services |
| `onion` | normalize, Ahmia lookup | OnionScan (if enabled) | mirrors, titles, services | Ahmia, onion-lookup |
| `address` | normalize, postcode/country extraction | none by default | geo links, associated people | geocoders, property and people search |
| `asn` | RDAP, prefixes | dnsx | IP ranges, organization, domains | BGP.tools, bgpview |
| `certificate` | parse SANs, issuer, validity | ct_logs | domains, subdomains, organization | crt.sh, Censys |

The matrix is data in `catalog/pivots.toml`, not code, so it can evolve without a release. The verifier checks that every referenced module and selector type exists.

### 19.7 Correlation and identity resolution

Correlation answers one question: **do these two records describe the same entity?** It is deterministic, signal-based and explainable. It runs on one case subject at a time and may use the attached identity's confirmed identifiers as reference points. It never compares two distinct identities across cases without an explicit cross-case review request.

**Candidate generation (blocking).** Pairs are only scored if they share at least one blocking key: normalized email, phone, username, personal domain, account URL, avatar SHA-256, PGP fingerprint, crypto address. This avoids an O(n²) comparison across a case and keeps the result focused on plausible links.

**Signals and weights.** Scores are 0–100. Weights are versioned in `correlation.toml`; the version is stored with every match.

| Signal | Points | Notes |
|---|---|---|
| Exact normalized email | 40 | Strongest common identifier |
| Exact normalized phone | 38 | E.164 |
| Exact account URL (host + handle) | 36 | Same profile on the same platform |
| Same avatar SHA-256 | 35 | Exact image reuse |
| Same PGP key / fingerprint | 32 | Very strong, uncommon |
| Exact username on ≥2 different sites | 26 | Handle reuse |
| Co-occurring email + phone in one profile | 25 | Mutual reinforcement |
| Avatar pHash Hamming distance ≤ 6 | 20 | Recompressed/cropped image |
| Shared unique personal domain | 20 | Blog, portfolio, personal site |
| Display name Jaro-Winkler ≥ 0.92 | 15 | Diacritics and token order normalized |
| Address text match + same country | 18 | Conservative; not authoritative |
| Username edit distance 1 or token subset | 12 | `john.doe` vs `johndoe` |
| Bio/text cosine similarity ≥ 0.80 | 12 | Trigram TF-IDF, not embeddings |
| Account creation within 90 days + same site family | 5 | Weak corroboration only |
| Same employer or organization string | 8 | Only with normalized match |

**Negative evidence** subtracts points and can veto auto-accept: conflicting verified legal names (−30), conflicting countries of residence (−10), explicit different-person disclaimer in a bio (−15), two different verified organization domains (−5). A veto forces `proposed` even if the sum is high.

**Decision thresholds.**

- `auto` (system-linked, shown in its own dossier section and never merged into user-confirmed claims): score ≥ 85 **and** at least two independent signals **and** at least one signal ≥ 25 **and** no veto.
- `proposed`: 55–84, or any score with a veto. Requires human accept/reject.
- `ignored`: < 55. Stored internally for audit but never shown as a finding.

Accepting a match does not silently confirm every claim. It creates a `same_as` edge, links the evidence, and lets the user confirm individual claims. Rejected matches suppress re-proposal for 30 days for the same pair. Promoting identifiers from an accepted match uses the strong-identifier conflict path: if an email or phone already belongs to another identity, promotion pauses and offers merge; it never reassigns the value.

**Identity merges** are user-initiated only, previewed, audited, and reversible for 30 days (§19.15): identifiers, photos, subjects and searches move to the winner, and the losing identity keeps `status = merged` and `merged_into`, so data is never destroyed by a mistaken merge. A merge into itself, into an archived identity, or into a cycle is rejected. A merge does not confirm every claim; it only states that the two records are the same person.

**Reproducibility.** Every match stores the signal list, points, weights version, contributing run ids and the blocking key that caused the comparison. Re-running correlation with the same inputs and weights produces the same score.

### 19.8 Aliases, addresses and candidate generation

- **Aliases** come from display names, username variants, email local-parts, profile handles and name-order permutations. They are claims of kind `alias`, never facts.
- **Username variants** are capped at 40 per seed, marked `derived` with low confidence, and are **not** auto-enqueued unless the user enables `Expand username variants` (off by default). This prevents trivial combinatorial explosion.
- **Addresses** are text claims: normalized whitespace, common abbreviation expansion, postcode and country extraction. Magpie does not geocode by itself; geocoding is a link or an installed module. Address equality is never treated as authoritative identity.
- **Email local-part heuristics** (`first.last`, `flast`, `first_last`, `first`) produce username candidates with confidence ≤ 0.35; they appear as suggestions only.
- **Phone variants** (E.164, national, spaced, dashed) normalize to one key and do not create duplicate runs.

### 19.9 Budgets, scheduling and hard limits

The orchestrator cannot run forever, and a malicious request cannot remove the limits.

| Budget | Guided | Auto | Deep | Hard cap |
|---|---|---|---|---|
| Module runs | 40 | 120 | 300 | 500 |
| Wall clock | 10 min | 20 min | 60 min | 4 h |
| Depth | 2 | 2 | 3 | 4 |
| Derived seeds | 60 | 200 | 500 | 1,000 |
| Requests per domain | 1/s | 1/s | 1/s | 2/s |
| Concurrent runs (campaign) | 2 | 3 | 4 | global max |
| Active modules | excluded | opt-in | opt-in | explicit only |
| Intrusive modules | excluded | excluded | excluded | never automatic |

- Budgets are clamped server-side; the response echoes the effective values.
- The orchestrator has no private workers. Each task enqueues a normal `runs` row with `campaign_id` set, and the shared pool executes it; the scheduler only decides which tasks become runs, and campaign concurrency is enforced before insertion.
- The scheduler picks the highest-priority task among eligible waves, with fairness: no seed may consume more than 40% of a campaign's runs.
- Campaign concurrency is a sub-limit of the global worker pool; single-module runs still work while a campaign runs.
- Pause stops scheduling new tasks but lets running tasks finish. Cancel kills queued tasks and running process groups (SIGTERM, then SIGKILL).
- Restart recovery: tasks left `running` become `failed` with `interrupted`; the campaign resumes from `planned` tasks on explicit resume.

### 19.10 Review, dossier and export

The dossier is the product surface for the engine. It has seven fixed sections:

1. **Identity header** - stable ID, display name, photos, last scan and every case the identity is attached to.
2. **Confirmed identifiers** - user-confirmed or directly supplied, grouped by kind, each with every source run, timestamp and link.
3. **Automatically linked** - score ≥ 85 with at least two independent signals, labeled `Linked automatically`, not `Confirmed`.
4. **Proposed matches** - score, signals, side-by-side records, accept/reject/merge.
5. **Suggested seeds** - derived identifiers below the auto-enqueue threshold, with `Add and expand`.
6. **Timeline** - first/last seen per identifier, account creation windows where known, archive captures, scan deltas.
7. **Sources and gaps** - modules run, failed, skipped; what could not be checked and why; every search that produced the dossier.

Rules: confirmed, automatic and proposed are never mixed in one list; every row has a source; no generated prose biography; export preserves the separation and the reasons. Formats: JSON, Markdown, CSV, GEXF. A dossier with zero confirmed matches is a valid, useful result and says so.

### 19.11 Explainability requirements

- FR-ORCH-1: Every task shows the planner reason that created it.
- FR-ORCH-2: Every claim shows the run, module version, timestamp and source URL that produced it.
- FR-ORCH-3: Every match shows its blocking key, signals, points and weights version.
- FR-ORCH-4: Every budget stop is explained in the dossier (`Stopped: run budget reached at 120/120`).
- FR-ORCH-5: No hidden scoring. If a signal is removed or reweighted in a release, the version changes and old matches keep their original version.
- FR-ORCH-6: The UI never says "verified" for anything the user has not accepted.

### 19.12 Safety and lawful use

§11.13 applies in full. Additional engine-specific requirements:

- A campaign requires a lawful-basis acknowledgement that names the identity and states the purpose. It is stored with the identity and campaign and shown in exports.
- No automated facial recognition, no automated contact, no account access, no CAPTCHA handling, no credential testing. A manual, per-photo reverse-image search is allowed under §11.13 and §19.15.
- Automatic correlation never merges two distinct identities across cases. A match query always includes `case_id`; attaching an identity to a second case is explicit and audited.
- Derived seeds expire after 30 days unless confirmed; deleting a subject removes its derived data and leaves user evidence with an audit note. The identity and its ledger persist until separately archived or purged.
- A rescan cannot bypass the lawful-basis gate, budgets or rate limits, and cannot be started by an unauthenticated request.
- If the subject may be a minor or a protected person, the UI advises stopping and does not offer special automation.
- The engine is not a decision-making system: it produces leads with confidence, never verdicts.

### 19.13 Failure modes

| Failure | Behaviour |
|---|---|
| Module broken mid-campaign | Task `failed`, campaign continues, dossier lists the gap and the module state |
| Parser error | Raw output retained, task marked `partial`, no fabricated observations |
| All modules for a seed unavailable | Seed shown with `No runnable modules`, install suggestions listed |
| Correlation error | Campaign continues; dossier shows `Correlation unavailable for wave 2` and a retry action |
| Budget exhausted | Status `budget_exhausted`, partial dossier, `Resume with more budget` |
| App restart | `running` tasks become `failed/interrupted`; campaign stays paused until resumed |
| Duplicate request | Idempotency by `(campaign, module, selector)` unique constraint; no duplicate runs |
| Search ledger insert fails | The run or link open is not started; the API returns `500 ledger_unavailable` rather than performing an untracked query |
| Rescan requested while one is active | `409 scan_in_progress` with the active campaign id; the button is disabled with the same message |
| Identity merge conflict | Merge preview lists colliding identifiers and requires explicit resolution; no partial merge |

### 19.14 Acceptance criteria

- Five mixed seeds produce a plan, execute at least 30 tasks, and yield a dossier with at least one explained match.
- A cyclic fixture (A derives B, B derives A) terminates without duplicate runs.
- A crafted request with `max_runs: 100000` is clamped to 500 and the response says so.
- Cancel terminates running subprocesses within 5 seconds.
- On a labeled fixture set, match precision ≥ 0.90 and recall ≥ 0.70; every false positive is reviewable.
- Every claim in the dossier resolves to a run and a source URL.

### 19.15 Identity records, photos and rescans

**Creation and resolution**

- An identity is created explicitly (`New identity`) or automatically when an identity-capable search is confirmed. There is no anonymous identity search: the UI either attaches to an existing record or creates a new one first.
- Identity-capable types: `person_name`, `email`, `phone`, `username`, `account_url`, `image`, `address`, `organization`. Infrastructure selectors (`domain`, `ip`, `url`, `hash`, `asn`, `certificate`, `crypto_address`) may stay case-only; they still get a search record.
- Resolution order: exact strong identifier → follow `merged_into` → exact `account_url` → `username` + namespace → candidate list from name/address blocking. Names alone never auto-attach.
- The identity list shows the stable ID. Copying it into notes or another case is the supported way to refer to the same person.

**Consolidation rules**

- User-supplied identifiers are `confirmed`; module discoveries are `unverified` until accepted. `rejected` identifiers stay in the record with a reason so a bad lead is not proposed again.
- Claims stay case-scoped. Confirming a claim upserts the canonical identity identifier and links the claim as a source; rejecting an identifier rejects the proposed claims in that case but never deletes case data.
- Every identifier shows origin, confidence, first/last seen, the source run and the case that first supplied it. The dossier never hides provenance behind a merged label.
- A repeated weak identifier creates a merge suggestion with side-by-side records; it does not merge. A strong-identifier conflict blocks the add and points at the owner.
- Merge preview shows identifier, photo, search and subject counts plus collisions. On confirm, subjects, searches, photos and events move to the winner. Identifiers dedupe by `(kind, namespace, normalized)`, keeping the earliest `first_seen` and highest status; photos dedupe by SHA-256; if both identities have a subject in the same case, their seeds union, claims re-point, matches are re-evaluated and the losing subject is archived with `merged_into`. The loser becomes `merged` with `merged_into` and remains readable.
- Merge is reversible for 30 days: `Undo merge` restores the rows recorded in the merge event. After 30 days a split is still possible but is a new identity, not a restore.
- Split selects identifiers, photos and searches and creates a new identity. It never rewrites historical searches; it repoints them and adds an event.

**Photos and manual reverse-image search**

- Formats: JPEG, PNG, WebP and HEIC where the decoder supports it; max 25 MiB. The original is immutable and content-addressed; EXIF is parsed, and the photo gets a whole-image SHA-256 and pHash.
- Photos are identity-owned, not run output. `identity_photos` points at `/data/identity-photos/...`; the same image may appear on two identities with one stored blob.
- Per-photo action `Reverse image search` lists Google Lens, Yandex Images, Bing Visual Search, TinEye, Lenso, Search4faces, PimEyes and FaceCheck.ID. Selecting one shows a warning that face-search engines are biometric services with their own terms and legal constraints, then opens the engine in a new tab.
- Magpie never uploads the image, never calls a face-search API, never scrapes results and never computes a face template, embedding or similarity score. The search record stores `photo_id`, the engine module ID, time and status `opened`.
- The user can add a result URL manually; it becomes a claim or an identifier with `origin = user`, not an automatic match. `Same avatar SHA-256` and `pHash distance` are whole-image reuse signals, not facial recognition.
- Deleting a photo sets `searches.photo_id` to null and keeps the search row, so the history still shows that a manual search happened.

**Rescans**

| Mode | Selects | Use |
|---|---|---|
| `incremental` | Modules never run for the identity, plus time-sensitive modules whose `rescan_after_hours` elapsed | Default; cheap and frequent |
| `refresh` | All time-sensitive modules, regardless of age | After a known change or a long gap |
| `full` | Every eligible module for every in-scope identifier | Explicit confirmation; expensive |

- `POST /api/identities/:id/rescan` creates a normal campaign with `trigger = manual_rescan`, `scan_scope`, `previous_campaign_id` and a server-clamped budget. `identity.scan_seq` increments.
- Only one rescan may be active per identity at a time; a second request returns `409 scan_in_progress` with the active campaign ID. The identity page disables the button and explains why.
- Scope defaults to confirmed identifiers; `include_unverified` adds unverified identifiers above 0.55 confidence; `include_active` is off. Intrusive modules are never included.
- Fresh `(module, selector)` pairs are skipped unless the scope is `refresh` or `full`; prior observations are reused rather than duplicated. A rescan never deletes old claims; it supersedes them.
- Planner inputs add `rescan_after_hours` (§6.14). A module with `null` is not rerun on `refresh`; `full` reruns it only because the user explicitly asked.
- After each wave the engine computes a delta: new identifiers, changed values, disappeared profiles, new matches, new photos, sources checked and skipped. The delta is stored on the campaign and summarized on the identity.
- Identity header shows `Last scan`, `Next suggested scan`, scan count and a `Rescan` button. The campaign page shows `Since last scan: 12 new, 2 changed, 1 removed`. Every delta row links to the search and run that produced it.
- A rescan is available from the identity, a case subject or a match card; the source page is recorded in the search. Scheduled rescans are post-1.0.
- Cancelling a rescan kills its running process groups and leaves previous data untouched. A failed rescan still writes its delta and is visible in history.
- Hard purge requires typing the display name or ID. It deletes identifiers, photos and their blobs (when no other photo references the hash), events and merge links; archives linked subjects; unlinks campaigns; and anonymizes searches. Case notes, user evidence and case-scoped claims remain with an audit note and must be purged from the case separately; the dialog lists exactly what will remain.

**Acceptance**

- Adding a second email resolves to the same identity and appears in its identifier list.
- Merging two identities moves all subjects and searches, and `Undo merge` restores them.
- Uploading a photo generates no outbound traffic until the user clicks an engine link.
- An incremental rescan on unchanged data creates zero duplicate runs and reports zero new identifiers.

### 19.16 Search ledger and related searches

Every investigative query is a first-class record, whether or not it becomes a run.

**What is recorded**

| Kind | Created when |
|---|---|
| `intake` | A free-form block is parsed on the home page or identity page |
| `quick` | The one-identifier control is submitted |
| `module` | A single-module run is queued from Investigate, a module page or the API |
| `campaign_task` | The planner turns a campaign task into a run |
| `link` | An external catalog link is opened with a selector prefilled |
| `reverse_image` | A photo's reverse-image engine is opened |
| `rescan` | A rescan campaign is started |
| `import` | A search is created from an imported case or identity bundle |

Local full-text searches, table filters and graph queries read data already held; they are not source queries and are not written to the ledger.

**Record contents and lifecycle**

- Fields: search ID, identity, case, subject, campaign, run, photo, parent search, kind, selector type, raw and normalized query, module or link ID, source page, status, result count and attributes.
- Status: `recorded → queued → running → succeeded|failed|partial` for runnable searches; link and reverse-image searches stop at `opened`; either can be `skipped` with a reason. Status updates are monotonic; a terminal status is not overwritten.
- The row is inserted **before** the outbound request or run insertion, in the same transaction as the run when there is one. If the process crashes, the row remains `running` and is reconciled to `failed/interrupted` on boot.
- Raw query text is personal data: it is never written to `tracing` logs, debug captures or error messages, and is redacted in support bundles.
- A search can be attached to an identity later only by an explicit action; automatic linking uses the normalized value and never guesses from a display name.

**Related-search linking**

- **Same identity** is implicit: every search with `identity_id` appears in that identity's history. No row is needed.
- **`same_identifier`** is written when a search for the same normalized weak identifier (username, name, address) appears under a different identity, or when a historical search predates identity assignment. Strong identifiers cannot be owned twice, so they resolve to the same identity instead. One link is stored per pair, not per permutation, and the UI surfaces it as `Another identity has searched this username`.
- **`derived_from`** is written when a seed came from an observation in another search. `parent_search_id` points at the source; the UI shows `Found via <module> on <date>`.
- **`rescan_of`** links a rescan campaign's first task search to the most recent previous search for the same `(module, selector)`. Subsequent rescan searches link the same way.
- **`manual`** is user-created from `/searches/:id` or the identity history, with an optional note in `attributes`.
- Symmetric relations (`same_identifier`, `manual`) are stored in canonical search-ID order, so the same pair cannot appear twice in reverse.
- Links are append-only from the UI's perspective; removing a manual link is audited. Automatic links disappear only if the underlying search is purged.

**UI and API**

- `/searches` is the global ledger; `/identities/:id` embeds the identity's slice; `/searches/:id` shows one record and its neighbours.
- The identity header shows `Searches: 128 · Related: 14`. `Related` counts explicit links only, not the identity's own history.
- `POST /api/searches/:id/links` accepts `{ to_search_id, relation: "manual", note }`; `DELETE /api/search-links/:id` removes a manual link.
- Search records are included in identity and case exports, with raw query text unless the export is marked redacted.
- Retention follows the identity and case. Hard purge anonymizes the query while keeping the ID, timestamp, kind and status for audit.

**Acceptance**

- Every run created through the UI, API or campaign has exactly one `module` or `campaign_task` search row, created before execution.
- A link opened from the catalog creates a `link` search with status `opened` and no run row.
- Searching the same username under two identities creates one `same_identifier` link and a merge suggestion.
- Deleting a run leaves its search row and marks it `failed` or `partial`; deleting an identity anonymizes its rows.

## 20. Debug mode and live diagnostics

### 20.1 Purpose and access

Debug mode is an admin-only, off-by-default setting that exposes the full live output of every tool, the exact command that was executed, and the parser's decisions. It exists for module development, broken-tool diagnosis and trust: a user can see that a result really came from the tool and not from Magpie.

- SEC-57: Debug is disabled by default and can only be enabled by an admin, who must re-enter their password.
- SEC-58: Every debug change is audited (`debug.enabled`, `debug.disabled`, `debug.download`).
- SEC-59: Non-admin sessions cannot read debug data, even with a direct URL.
- `MAGPIE_DEBUG=off` is a deployment-level kill switch: it forces debug off regardless of the UI setting and cannot be overridden from the app.
- It does not alter results, ordering or matching. It only increases capture depth and exposes the stream.

### 20.2 Settings

`/settings/debug`:

| Setting | Default | Values | Effect |
|---|---|---|---|
| `debug.enabled` | off | on/off | Master switch; re-auth required |
| `debug.level` | `standard` | `standard`, `verbose`, `trace` | `verbose` captures full stdout/stderr; `trace` adds parser decisions |
| `debug.retention_days` | 7 | 1–30 | Auto-purge captures after N days |
| `debug.max_storage_mb` | 500 | 50–5000 | Purge oldest captures above the cap |
| `debug.include_app_logs` | on | on/off | Include Magpie's own `tracing` events in the viewer |
| `debug.live_stream` | on | on/off | Enable the multiplexed SSE endpoint |

Changing `retention_days` or `max_storage_mb` applies at the next purge tick (hourly). Turning debug off stops new captures immediately and leaves existing captures until expiry.

### 20.3 Capture pipeline

The runner already produces stdout/stderr and events. In debug mode:

- Capture caps rise from 8/1 MiB to 32 MiB stdout and 8 MiB stderr; the raw artifact is still stored separately.
- Every line is written to `/data/debug/<run_id>.ndjson.gz` with `ts`, `stream`, `seq`, `line`, and optional `parser` metadata. The file is fsynced in chunks and closed on process exit.
- The capture file's SHA-256, size and expiry are recorded in `debug_captures`.
- The recorded command has secrets replaced with `***`; environment is stored as key names only, never values.
- `rusage` (max RSS, CPU time), exit code, signal, spawn time and teardown time are recorded.
- UI streaming remains coalesced at 10 events/s; capture storage accepts up to 50 events/s. The file is the source of truth.

```sql
-- migration 0004_debug.sql
CREATE TABLE debug_captures (
  run_id     TEXT PRIMARY KEY REFERENCES runs(id) ON DELETE CASCADE,
  path       TEXT NOT NULL,
  bytes      INTEGER NOT NULL,
  sha256     TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
```

### 20.4 Live console

`/settings/debug` layout:

```
┌ Active runs ──────────────────────────────┬ Live output ──────────────┐
│ sherlock · johndoe      running  00:42    │ [stdout] [+] checking …    │
│ subfinder · example.com running  01:10    │ [stdout] [*] found …       │
│ amass · example.com     queued   -        │ [stderr] warning: …        │
│                                           │ [parser] line 41 → …       │
│ Filter: [all modules ▾] [all runs ▾]      │                            │
│ Search: ____________________  [Pause]      │ [Follow] [Download]        │
└───────────────────────────────────────────┴────────────────────────────┘
```

- The left list shows active and recent runs grouped by campaign, with module, selector (masked by default), status and elapsed time.
- Clicking a run opens its full console; `All runs` opens the multiplexed stream.
- Controls: follow-tail toggle, pause (client-side buffer), clear, search, wrap, copy, download, open run page.
- The stream never auto-scrolls when the user has scrolled up; a `Jump to latest` pill appears instead.
- Selecting a line shows structured fields when available (stream, timestamp, parser rule, observation id).
- **Grid mode** shows up to four active runs side by side, one pane per tool, each with its own follow/pause, so a campaign's tools can be watched simultaneously. Selecting a pane promotes it to the full console. Layouts: 1, 2 or 2×2; no auto-reshuffling when a run finishes.

Multiplexed SSE: `GET /api/debug/stream?run_id=&module_id=&level=`. Frames:

```
id: 184
event: debug
data: {"run_id":"0193...","module_id":"sherlock","source":"tool","stream":"stdout","seq":42,"ts":1764756000123,"line":"[+] checking github.com"}
```

`source` is `tool`, `app` or `parser`. Heartbeat and replay follow §9.4; `Last-Event-ID` resumes from the capture file. Limits: 5 debug streams per admin, 1,000 events/s total; excess is dropped from the live stream but retained in the file, and the UI shows `stream truncated, download for full log`.

### 20.5 Parser trace

At `trace` level the adapter emits one event per input record:

```json
{
  "source": "parser",
  "line": 41,
  "raw": "[+] GitHub: https://github.com/johndoe",
  "rule": "sherlock.site_hit.v1",
  "fields": { "site": "GitHub", "url": "https://github.com/johndoe" },
  "confidence": 0.95,
  "observation_id": "0193..."
}
```

Unmatched lines emit `rule: null` with a reason (`no pattern matched`, `missing required field`). The console shows a summary: parsed, unmatched, error counts, and the top five unmatched shapes. Trace never changes parser behaviour and never creates observations that would not otherwise exist.

### 20.6 Redaction, retention and sensitivity

- A redaction pass runs on every line before storage and streaming: known secret plaintexts, `Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, bearer tokens, and private-key blocks are replaced with `[redacted]`.
- Debug captures contain selector values and may contain personal data returned by tools. The UI shows a persistent warning: `Debug logs contain personal data. They are visible to admins and expire automatically.`
- Retention: default 7 days, max 30. Deleting a run or case deletes its captures immediately. `max_storage_mb` purges oldest first and records the purge in the audit log.
- Downloads are admin-only, audited, streamed as `application/gzip` attachments, and include the SHA-256 in the filename header.
- Debug data is excluded from case exports and support bundles unless the admin explicitly includes it.

### 20.7 Performance and limits

Debug raises capture and parsing overhead; it is not intended to be left on permanently. The UI says so once per session. Measured budget at release: ≤ 8% CPU overhead on a Python tool emitting 1,000 lines/s, ≤ 120 MB extra RSS per active run, and no more than 500 MB on disk by default. If `/data` free space drops below 1 GiB, debug capture stops and the console shows `debug paused: disk guard`.

### 20.8 Parity with installs and services

Build jobs and service modules reuse the same viewer: build phases and `pip`/`go` output appear under `Install`, service stdout/stderr under `Service`, filtered by `job_id` or `module_id`. There is one log console in the product, not three.

### 20.9 Acceptance criteria

- A running Python tool and a running Go tool both stream line-by-line within 1 second of emission.
- Parser trace for a fixture run matches the produced observations one-to-one, with unmatched counts correct.
- A known secret injected into a tool's environment never appears in the capture, stream or download.
- Captures expire and are purged at the configured retention and size limits.
- A non-admin request to `/api/debug/stream` or a capture download returns 403.
- Debug off produces no capture file and no extra events.

## 21. Appendices

### A. Environment variables

| Variable | Default | Purpose |
|---|---|---|
| `MAGPIE_BIND` | `0.0.0.0:80` | Listen address |
| `MAGPIE_DATA` | `/data` | Persistent root |
| `MAGPIE_CATALOG` | `/app/catalog` | Catalog data path |
| `MAGPIE_UNLOCK_FILE` | unset | 0400 file or systemd credential holding the data key, for unattended unlock |
| `MAGPIE_AUTO_LOCK_MINUTES` | `0` | Lock the instance after N idle minutes; 0 disables |
| `MAGPIE_LEGACY_SECRET` | unset | One-time import of an old `MAGPIE_SECRET` value, then erased |
| `MAGPIE_SEARCH_MAX_ATTEMPTS` | `6` | Provider attempts per federated search |
| `MAGPIE_SEARCH_MAX_SUCCESS` | `3` | Successful providers per federated search |
| `MAGPIE_SEARCH_TIMEOUT_MS` | `6000` | Per-provider timeout |
| `MAGPIE_PROVIDERS` | `/data/providers.toml` | Operator provider overrides |
| `MAGPIE_PUBLIC_URL` | unset | Display/export base URL only |
| `MAGPIE_TRUST_PROXY` | `none` | `none` or `cloudflare` (client IP + proto) |
| `MAGPIE_MAX_RUNS` | `4` | Concurrent run workers |
| `MAGPIE_MAX_UPLOAD_MB` | `50` | Upload cap |
| `MAGPIE_ALLOW_INTRUSIVE` | `false` | Enables intrusive modules |
| `MAGPIE_EXPOSE_SERVICE_PORTS` | `false` | Allow direct service access |
| `MAGPIE_WATCHERS` | `false` | Experimental watchers |
| `MAGPIE_RETENTION_DAYS` | `90` | Raw artifact retention |
| `MAGPIE_LOG_FORMAT` | `json` | `json` or `pretty` |
| `RUST_LOG` | `info` | Log filter |
| `MAGPIE_METRICS` | `off` | Prometheus endpoint |
| `MAGPIE_EGRESS_PROXY` | unset | Proxy for subprocess traffic (optional) |
| `MAGPIE_SOURCE_URL` | project repo | AGPL §13 source offer |
| `TZ` | host / unset | Host timezone; `inherit` reads it for the greeting |
| `MAGPIE_DEBUG` | unset | `off` forces debug off (kill switch); unset lets the UI setting decide |

### B. CLI commands

```
magpie serve                     # default
magpie migrate                   # apply migrations and exit
magpie catalog sync              # regenerate entries from vendored upstream
magpie catalog verify [--report] # CI gate + coverage summary
magpie module list [--json]
magpie module install <id>
magpie module update <id>
magpie module uninstall <id>
magpie module smoke <id>
magpie doctor
magpie identity list [--json]
magpie identity show <id> [--json]
magpie identity export <id> --out <path>
magpie identity rescan <id> [--scope incremental|refresh|full]
magpie lock                      # drop the data key, pause workers
magpie unlock [--recovery]        # unlock after a restart
magpie db rekey                  # new data key, PRAGMA rekey, re-encrypt files
magpie backup --out <path>
magpie restore <path>
magpie user list
magpie user add <name> --role admin
magpie user reset <name>         # prints a one-time reset token and exits
magpie user unlock <name>        # clears a lockout
magpie user disable <name>
magpie auth audit [--since 7d]
magpie provider list [--json]
magpie provider chain <capability>
magpie provider test <id> --query "example"
magpie compliance report --out docs/compliance/
magpie secret set <name>         # reads value from stdin
magpie export case <id> --format zip --out <path>
```

### C. Upstream sync rules

- Parse `##` headings as categories; bullet regex: `^\s*[*-]\s+\[([^\]]+)\]\((https?://[^)]+)\)\s*(?:-\s*(.*))?$`.
- Normalize URL: lowercase host, strip `www.` for the dedupe key only, remove `utm_*`, `ref`, `fbclid`, trailing slash.
- Slug: transliterate name, lowercase, non-alphanumerics → `_`, collapse, trim; append `_2` on collision.
- Preserve `name`, `url`, `description`, `heading` verbatim in the entry; store `line` for traceability.
- Merge duplicates by URL; keep the first description, record aliases.
- Reject entries whose URL is not `http(s)`.
- Emit stable ordering: group, category, upstream line.
- Write `coverage.json` with counts and unmapped ids (must be empty).

### D. Glossary

| Term | Meaning |
|---|---|
| Selector | Typed input identifier (username, email, domain, …) |
| Module | Magpie capability unit (native, cli, service, link) |
| Tool | Third-party upstream software cloned and built on demand |
| Run | One module execution against one selector |
| Observation | Normalized result with provenance and confidence |
| Entity | Deduplicated graph node derived from observations |
| Evidence | Immutable hashed artifact stored with the case |
| Watcher | Scheduled, long-lived monitor (experimental) |
| Link module | Catalog entry that opens an external source with a templated query |
| Identity | Durable instance-wide record of one person or organization, with a stable ID |
| Identity identifier | Typed value attached to an identity, with origin, confidence and status |
| Search record | One investigative query, with an ID, selector, identity, status and related links |
| Subject | A case-scoped investigation attached to one identity |
| Seed | A typed identifier linked to a subject, either user-supplied or derived |
| Rescan | A campaign that revisits an identity's sources and produces a delta |
| Scan delta | New, changed and removed findings since the previous scan |
| Claim | An interpreted assertion about a subject, with provenance and confidence |
| Match | A scored, explainable hypothesis that two records refer to the same entity |
| Campaign | A planned, budgeted, recursive investigation of one subject |
| Capability graph | The `consumes`/`produces` graph derived from module manifests |
| Blocking key | A shared normalized value that makes two records worth comparing |
| Parser trace | Debug record of how one output line became (or failed to become) an observation |
| Provider | A search engine or dataset behind a capability; not a module, and not user-runnable |
| Chain | The ordered providers a capability tries before giving up |
| Access mode | What a provider permits: `builtin`, `api`, `public`, `link`, `prohibited` |
| Circuit breaker | Per-provider switch that stops calls after repeated failures |
| DEK / KEK | Data encryption key (random) / key encryption key (password-derived, never stored) |
| Envelope encryption | Wrapping a random data key with a key derived from a secret, so the secret can change without re-encrypting data |
| AAL2 | NIST authenticator assurance level 2, the target profile for login |
| Step-up | A fresh authentication required before a privileged action |
| ASVS | OWASP Application Security Verification Standard; Magpie targets 5.0.0 Level 2 |

### E. Reference material used for this plan

- Awesome OSINT (vendored): `inspiration/awesome-osint/README.md`, CC BY-SA 4.0.
- Cloudflare Tunnel setup and HTTPS-origin troubleshooting: `developers.cloudflare.com/tunnel/setup`, `/tunnel/troubleshooting/https-origins`.
- Cloudflare HTTP headers (`CF-Connecting-IP`, `X-Forwarded-Proto`): `developers.cloudflare.com/fundamentals/reference/http-headers`.
- Cloudflare 524/125 s proxy read timeout: `developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-5xx-errors/error-524`.
- Cloudflare upload limits (100 MB Free/Pro): `developers.cloudflare.com/support/troubleshooting/http-status-codes/4xx-client-error/error-413`.
- SSE through Cloudflare: community-confirmed 100 s idle window; keepalive required.
- axum 0.8.9, leptos 0.8.23, sqlx 0.9.1, tower-http 0.7.1, tokio 1.54.1, hickory-resolver 0.26.4, kamadak-exif 0.6.2, portable-pty 0.9.0, rust-embed 8.14.0, argon2 0.6.0 (crates.io at planning time).
- Correlation, scheduling and timezone crates: `strsim` (Jaro-Winkler/Levenshtein), `img_hash` (perceptual hashing), `chrono-tz` (IANA zones/DST), `unicode-normalization`.
- Upstream repos verified live during planning: Sherlock, Maigret, holehe, GHunt, theHarvester, Amass, subfinder, dnsx, httpx, nuclei, Photon, PhoneInfoga, social-analyzer, Osintgram, Toutatis, h8mail, ExifTool, yt-dlp, Instaloader, SearXNG, changedetection.io, sn0int, Cyberbro, Seekr, Taranis, VoidAccess, WaybackPack, reacher.
- OWASP ASVS 5.0.0 (published 30 May 2025), 17 chapters, ~350 requirements, IDs cited as `v5.0.0-<chapter>.<section>.<requirement>`: `asvs.owasp.org`, `github.com/OWASP/ASVS/tree/v5.0.0`.
- NIST SP 800-63B-4, *Digital Identity Guidelines: Authentication and Authenticator Management*, July 2025: `csrc.nist.gov/pubs/sp/800/63/b/4/final`.
- OWASP Top 10 and OWASP API Security Top 10 (2023) for awareness and test coverage; OWASP WSTG for manual verification; CIS Docker Benchmark for container hardening.
- Login and crypto crates checked against crates.io during planning: `axum-login` 0.19.0 (MIT), `tower-sessions` 0.15.0, `tower-sessions-sqlx-store` 0.15.1, `argon2` 0.6.0, plus `chacha20poly1305`, `hkdf`, `sha2`, `zeroize`, `secrecy`, `subtle`, `totp-rs`, `webauthn-rs`, and SQLCipher 4 via `libsqlite3-sys/bundled-sqlcipher-vendored-openssl`. Exact versions are pinned in `Cargo.lock` at M1.

---

*End of implementation plan. For the short version, see [`PLAN.md`](./PLAN.md).*
