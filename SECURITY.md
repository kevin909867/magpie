# Security and compliance assessment

Status date: 2026-12-03 · Version: 0.1.0 · Scope: this repository, single-admin self-hosted deployment.

## Bottom line

**Magpie is not certified as "fully cyber security compliant".** There is no single
standard called that, and no external auditor has assessed this code. This document
records a self-assessment against OWASP ASVS 5.0 Level 1 priorities, the OWASP Top 10
and WCAG 2.2 AA. It separates verified controls from gaps so the claim can be judged
honestly.

The highest-impact gaps are:

1. **The SQLite database is not encrypted at rest.** The envelope keyring is
   encrypted, but `magpie.db` is plaintext. It relies on a 0700 data directory and
   host/volume encryption. SQLCipher is the next storage work item.
2. **No MFA.** TOTP and passkey tables exist in the schema, but enrolment and
   verification are not implemented. A password is the only login factor.
3. **Single-admin authorization.** Any authenticated account is effectively trusted;
   member/admin route enforcement is not implemented.
4. **No external certification or penetration test.** A self-assessment is not
   ISO 27001, SOC 2 or a signed ASVS audit.

Do not describe the instance as "fully compliant" or "encrypted at rest" in
deployments where those statements cannot be backed by the controls below.

## Verified controls

| Area | Control | Evidence |
| --- | --- | --- |
| Passwords | Argon2id, random 16-byte salts, PHC strings. Unknown users still pay a dummy verification. | `magpie-auth/src/password.rs`; unit tests |
| Login abuse | 10 failures per account triggers a 30-minute lockout; expired locks clear the counter. | `magpie-auth/src/user.rs`; durable `users` counters |
| Sessions | Server-side SQLite sessions, 8-hour inactivity expiry, `HttpOnly`, `SameSite=Lax`, `Secure` by default for non-loopback listeners. Session ID is cleared/rotated on login (tested with a fixed pre-login cookie). | `routes.rs`; curl fixation test |
| Setup | One-time 128-bit token, constant-time comparison, 0600 file, deleted after setup. | `routes.rs`, `magpie-cli/src/main.rs` |
| Keyring | XChaCha20-Poly1305 DEK wrapping, HKDF purpose subkeys, Argon2id 64 MiB/t=3/p=4, atomic 0600 save. Key never formatted. | `magpie-auth/src/keyring.rs`; tests |
| CSRF | Mutations require a same-origin `Origin` or `Sec-Fetch-Site`; `SameSite=Lax` is the second layer. Cross-origin POST returns 403. | `same_origin` middleware; curl test |
| Body/input limits | 64 KiB request-body limit; 512-character query cap; 1024-character password cap; 256-character unlock secret cap; 200-character case title. | `routes.rs`; 100 KB POST returned 413 |
| SSRF | HTTP fetches permit only ports 80/443, reject private/loopback/link-local/documentation/benchmarking ranges, re-check every redirect, pin the validated DNS answers in the request client, and stream bodies with a 512 KiB cap. | `magpie-search/src/{providers,extract,lib}.rs`; unit tests; `example.com:8080` attempt recorded `blocked` |
| Output safety | Leptos escapes every interpolated text node; raw HTML is never injected. External finding links are re-parsed and only absolute `http`/`https` URLs reach `href`. | `crates/magpie-web/src/ui`; `views.rs`; unit test for `javascript:`, `data:`, `file:` |
| SQL | All user values are bound through SQLx; no string-built SQL was found in the audit. | repository search |
| Headers | CSP with `script-src 'self'`, `object-src`/`frame-src`/`frame-ancestors 'none'`, `nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: same-origin`, COOP/CORP, Permissions-Policy, `no-store` on pages. | curl header check |
| Dependencies | `cargo audit`: **0 vulnerabilities** after SQLx 0.9 / SQLite 0.40 upgrade. 13 unmaintained/unsound warnings remain (see below). | `cargo audit` |
| Container | Non-root uid 10001, read-only rootfs, all capabilities dropped, `no-new-privileges`, only `/data` persisted. | `deploy/Dockerfile`, compose |
| UI accessibility | axe-core 4 with WCAG 2.0/2.1/2.2 A+AA and best-practice rules: **0 violations** on home, ledger, search detail, settings, mobile home and login after the Leptos rewrite. Headings, captions, focus rings and the icon-only mobile navigation were verified. | axe run against the live instance |

### Session cookie note

`MAGPIE_COOKIE_SECURE` controls the `Secure` flag:

- unset: `Secure` when the bind address is not loopback (the normal container /
  Cloudflare Tunnel case), not set for `127.0.0.1` development;
- `true` / `1` / `always`: always set;
- `false` / `0` / `never`: never set (local HTTP only; do not use in production).

Verified response for a forced-secure listener:
`magpie_session=…; HttpOnly; SameSite=Lax; Secure; Path=/; Max-Age=28800`.

## Findings and gaps

### High

- **Database at rest.** `magpie.db`, WAL and SHM are not SQLCipher-encrypted. The
  0700 directory protects other OS users, but a root/volume compromise exposes the
  ledger. Deploy on an encrypted volume until SQLCipher lands.
- **No MFA for the administrator.** A single password compromise gives full access.
  The schema has `user_totp`, `user_recovery_codes` and `user_passkeys`, but no UI or
  verification path.
- **TLS is an edge responsibility.** The app serves plain HTTP on port 80 and does
  not terminate TLS. Exposing port 80 directly is not compliant. Put Cloudflare
  Tunnel (or another TLS reverse proxy) in front and do not publish the origin port.
  HSTS, TLS versions and certificates belong to that edge.

### Medium

- **Audit log is best-effort and not tamper-evident.** Entries have no source IP
  (the login path records `NULL`), no hash chain/signature, and writes are ignored if
  they fail. `login_attempts` and `auth_events` tables exist but are not populated.
- **Authorization is single-admin.** `Role` exists and setup creates an admin, but
  there is no route-level role check and no user-management UI. Do not add member
  accounts and assume least privilege until this is implemented.
- **Login rate limiting is per account, not per IP.** An attacker can lock the admin
  account (availability) and can try other usernames without a network-level limit.
  The unlock endpoint has a global 5-failure/15-minute throttle, verified with 429.
- **Unmaintained/unsound transitive crates.** `chrono` and `chrono-tz` are runtime
  dependencies (timestamps and IANA zones). `heapless` 0.7 and `atomic-polyfill`
  are build-time dependencies of `phonenumber`'s postcard metadata; `paste` is a
  compile-time macro. `cargo audit` reports 13 warnings and no vulnerabilities.
  None is known to be reachable at runtime, but `chrono` should be migrated
  (`jiff` or `time` + tz data) and the `phonenumber` metadata chain is worth
  replacing.
- **No absolute session lifetime.** 8 hours of inactivity is enforced; a continuously
  active session has no hard maximum.
- **No CSP report endpoint / SIEM.** Security events are local logs only.

### Low / operational

- No backup, retention, export or secure-deletion workflow for sensitive OSINT data.
- No CI gate running `cargo audit`, `cargo deny`, tests or clippy on every change.
- Build images use floating base tags; pin digests for reproducible supply chains.
- `/healthz` and `/api/version` publicly expose version, lock state and uptime.
- No `/.well-known/security.txt` or published vulnerability disclosure contact.
- The setup routine creates the user row before the keyring; a keyring write failure
  can leave an instance requiring manual recovery. Run setup once on a healthy disk.

## Rust UI decision

The first UI used Askama templates plus a vendored Material CSS implementation. It
was replaced with **Leptos 0.8.23** (`ssr` feature), the most widely used Rust web
framework with a regular release cadence. Axum handlers build typed Leptos views,
which render to an HTML string on the server. There is no WASM bundle, no hydration
runtime and no browser JavaScript; navigation and mutations are links and form
posts.

This is a deliberate SSR-only integration. Hydration would require a `wasm32`
target, `wasm-bindgen` and a second build pipeline (`cargo-leptos`). It adds no
capability to the current pages, and the no-JavaScript path is the accessibility
and security baseline. Hydration can be added later without changing the routes.

Styling is a small hand-written stylesheet rather than a component framework.
Beer CSS, Material Web and MUI were removed: none of them is a Rust library, and
the vendored Material bundle was the main cause of the unstyled-content flash.
The CSP sets `script-src 'self'`. One first-party script handles client-side navigation and live search; no inline handlers or third-party scripts are allowed.

Accessibility is checked, not assumed: axe-core 4 (WCAG 2.2 AA plus best practice)
reports **zero violations** on home, ledger, search detail, settings, mobile home
and login after the rewrite. That is not a VPAT or a manual screen-reader audit.

## Deployment checklist

- [ ] Put TLS in front (Cloudflare Tunnel is the intended path); do not expose port 80.
- [ ] Keep `MAGPIE_COOKIE_SECURE` unset (auto) or `always`; never `never` in production.
- [ ] Set `MAGPIE_PUBLIC_URL` to the HTTPS origin.
- [ ] Use an encrypted host volume for `/data`; restrict access to the container user.
- [ ] Back up `/data` (including the keyring) offline; test restore.
- [ ] Keep the recovery key offline; it is shown once.
- [ ] Run `cargo audit` and review the warnings on every release.
- [ ] Do not add member accounts until authorization is implemented.
- [ ] Treat the search ledger as sensitive personal data; define retention.

## Verification commands

```bash
cargo test --workspace
cargo clippy --all-targets -- -D warnings
cargo audit
```

UI audit used axe-core 4 in headless Chromium at 1440×1000 and 390×844 against
`/`, `/searches`, `/searches/{id}`, `/settings` and `/login`.
