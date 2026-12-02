# Security review and maintenance criteria

This is the living security checklist for Boilerplate Budgets. It records
security boundaries, controls to preserve, gaps to track, and evidence to gather
when reviewing changes. It is not a security certification or a penetration-test
report.

The application handles personal financial records and authentication
credentials. Treat confidentiality, integrity, and availability of both the
database and backups as security-sensitive.

## Scope and trust boundaries

```text
Browser
  │ same-origin session cookie (web UI) or Bearer token (external API client)
  ▼
Nginx edge ─────► React/Vite frontend
  │
  └─────────────► Axum API ─────► PostgreSQL
                                  └─ persisted sessions, API clients,
                                     financial records, and audit events
```

The checked-in Compose stack is for local development: it uses the Vite
development server, binds the published Nginx port to loopback, and does not
publish PostgreSQL or the API port directly. It is not a production deployment
template. A production deployment must provide TLS, a production frontend,
restricted network paths, secrets management, database/backup protection, and
an edge proxy configuration appropriate to its topology.

Primary assets:

- Passwords, session cookies, API client secrets, and access tokens.
- Financial accounts, transactions, budgets, reports, and backups.
- Workspace membership, administrative permissions, and audit history.
- Availability and integrity of the API and PostgreSQL database.

## STRIDE threat model

| Threat | Example for this application | Existing controls | Review / follow-up |
| --- | --- | --- | --- |
| **Spoofing** | Password guessing, stolen session, or stolen API secret/token | Argon2 password hashes; generic invalid-credential response; 256-bit random session/API secrets; database stores session/API secret hashes; login/token Nginx rate limits | Add and test maximum password input sizes; verify rate limits remain effective at the actual public edge; assess MFA/passkeys for admin accounts |
| **Tampering** | Change another user's transactions, bypass a scope, or alter SQL through input | Use cases authorize operations; SQL values are bound parameters; sort SQL uses closed allowlists; workspace-scoped persistence; scoped API clients | Preserve authorization tests for every new route and object identifier; reject invalid or oversized inputs before expensive work |
| **Repudiation** | Deny an administrative change or a session action | User activity events record successful sign-in/sign-out and administrative changes; request IDs correlate API logs | Decide retention, access, and tamper-resistance requirements for audit events; failed sign-ins and client IPs are intentionally not recorded today |
| **Information disclosure** | Read another workspace's data, leak credentials in logs, or expose a backup | Workspace membership predicates; generic API error bodies; raw tokens are not stored in DB; operational guide warns to protect backups; no query-string logging in the documented trace | Verify production TLS and database/backup encryption and access policy; check cache headers on every sensitive response |
| **Denial of service** | Brute force, oversized requests/imports, expensive reports, or request floods | Nginx request limits; 24 MiB edge body cap; import batches capped at 250; transaction pages capped at 100; API pool capped at 5 DB connections | Edge rate limits are IP-based and proxy-dependent; add explicit password length bounds and resource budgets for expensive endpoints; test behavior under concurrency |
| **Elevation of privilege** | Gain admin permissions or use a client outside its granted scopes | Server-side role/permission checks; API scopes checked per operation; disabled users lose sessions and API-client access; data isolated by workspace | Test role changes, account deactivation, token revocation, and cross-workspace object IDs as negative cases |

## OWASP Top 10 review checklist

Use the OWASP Top 10 as a triage taxonomy, not as a substitute for application
threat modeling. Recheck the relevant items whenever routes, persistence,
authentication, uploads, or deployment configuration change.

### A01: Broken Access Control

- [x] Authenticate protected routes on the server; never rely on hidden UI
  controls.
- [x] Check the required permission or API scope for each operation.
- [x] Derive workspace access from the authenticated user and constrain reads,
  writes, updates, and deletes to that workspace.
- [ ] Add/retain negative tests for guessed IDs, cross-workspace IDs, inactive
  users, missing permissions, and insufficient API scopes for every new route.
- [ ] Review whether cookie-authenticated state-changing routes need a uniform
  Origin/CSRF policy as the application grows beyond its same-origin UI.

### A02: Cryptographic Failures

- [x] Hash passwords with Argon2id; use operating-system randomness for
  session/API secrets; store only hashes of reusable credentials and tokens.
- [x] Mark the session cookie `HttpOnly` and `SameSite=Lax`; make `Secure` the
  application default.
- [ ] Require HTTPS and `Secure` cookies in every production deployment. Compose
  explicitly disables `Secure` for local HTTP.
- [ ] Define encryption, key management, and access controls for production
  database storage and off-host backups.
- [ ] Consider a `__Host-` cookie name for HTTPS deployments and document key /
  secret rotation procedures.

### A03: Injection

- [x] Bind user-provided SQL values through SQLx parameters.
- [x] Construct dynamic transaction sort expressions only from static
  allowlisted values; keep user strings out of SQL syntax.
- [x] React renders user-controlled text as text; no `dangerouslySetInnerHTML`
  usage was found in the frontend review.
- [ ] Keep parsers and format-specific import/export handling covered by
  adversarial tests; do not interpolate untrusted values into shell, SQL, or
  markup.

### A04: Insecure Design

- [ ] Maintain a lightweight threat model for new features, including actors,
  assets, trust boundaries, abuse cases, and mitigations before release.
- [x] Money uses integer minor units and explicit currencies; transfers are not
  treated as income or expenses.
- [ ] Review abuse cases for high-cost operations (password verification,
  exports, reports, imports, and image uploads), not only their happy paths.
- [ ] Establish a private vulnerability-reporting channel and response process
  before inviting external security testing.

### A05: Security Misconfiguration

- [x] PostgreSQL and the API are not published as host ports by the checked-in
  local Compose stack; Nginx is bound to `127.0.0.1`.
- [x] `.env` files and local build/browser artifacts are ignored by Git; only
  `.env.example` is tracked.
- [ ] Replace all example/default credentials before any non-local deployment.
  Compose has development fallbacks, and `.env.example` contains placeholders.
- [ ] Add production security headers at the public edge: at minimum a suitable
  Content Security Policy, HSTS after HTTPS is established, and
  `X-Content-Type-Options`. Verify headers on both frontend and API responses.
- [ ] Review Nginx header inheritance: API locations define their own
  `add_header`, so server-level headers are not inherited there under standard
  Nginx behavior.
- [ ] Do not deploy the Vite development server as the public frontend. Create
  and review a production deployment configuration separately.

### A06: Vulnerable and Outdated Components

- [ ] Run Rust and JavaScript dependency vulnerability audits in CI and before
  releases; review advisories and apply updates deliberately.
- [x] Lockfiles are checked in for Cargo and pnpm.
- [ ] Pin GitHub Actions to reviewed commit SHAs (or use an automated,
  reviewed update process); major-version tags can move.
- [ ] Track supported runtime/base-image versions and rebuild images for security
  updates.

### A07: Identification and Authentication Failures

- [x] Authentication errors do not distinguish unknown users from wrong
  passwords; sessions expire and are revocable; password changes revoke active
  sessions.
- [x] The Nginx configuration applies separate IP-based limits to login and
  OAuth token issuance.
- [ ] Set and test an explicit maximum password length for login, account
  creation, password changes, and bootstrap configuration. A request-body cap
  alone is not a password policy.
- [ ] Verify login rate limiting in the deployed topology; do not trust arbitrary
  forwarded-IP headers. Configure real client IP handling only for known,
  trusted proxy CIDRs.
- [ ] Consider MFA or stronger authentication for administrative users.
- [ ] Review session revocation and cookie behavior whenever authentication
  flows or proxy topology change.

### A08: Software and Data Integrity Failures

- [x] Migrations are incremental and checked into version control; package
  lockfiles are present.
- [ ] Protect the CI/deployment workflow with least-privilege permissions and
  review third-party actions and release artifacts.
- [ ] Validate backup checksums and test restore into a disposable database;
  protect backup files as sensitive production data.
- [ ] Review import/export parsers for malformed files, resource exhaustion, and
  safe handling of user-controlled cells in downstream spreadsheet software.

### A09: Security Logging and Monitoring Failures

- [x] API traces include method, path, status, latency, and request ID without
  query parameters; operational guidance explains request correlation.
- [x] Successful session and administrative activity is persisted.
- [ ] Define production alerting and retention for authentication failures,
  authorization failures, rate-limit events, service errors, and backup
  failures—without logging passwords, cookies, bearer tokens, or financial
  payloads unnecessarily.
- [ ] Restrict access to audit records and logs; document their retention and
  recovery.

### A10: Server-Side Request Forgery

- [x] The reviewed application flows do not accept arbitrary URLs for the API
  server to fetch.
- [ ] If URL fetching, webhooks, or remote imports are added, require destination
  allowlists, block private/link-local/metadata addresses, validate redirects,
  and set strict time/size limits.

## OWASP / implementation controls

### Input validation

The Rust API is the security boundary. Deserialize into typed DTOs, then validate
business invariants in application/domain code before persistence. Frontend
validation may improve usability, but never replaces server-side validation.

- Validate type, range, length, enum membership, date range, and collection size.
- Bound strings and arrays before database work, hashing, parsing, or iteration.
- Reject unknown or malformed values rather than silently coercing security-
  sensitive fields.
- Keep error responses stable and avoid exposing SQL, stack traces, secrets, or
  internal records.
- Add tests for boundaries (empty, maximum, over-maximum, malformed, and
  conflicting values).
- Do not add a second validation framework such as Zod unless there is a clear
  frontend need; if used, keep server validation authoritative and contracts in
  sync.

### Sessions, API tokens, and OAuth

- Browser authentication is a server-side session using a random opaque token;
  the database stores its SHA-256 hash and an expiry. The token is in an
  `HttpOnly`, `SameSite=Lax` cookie.
- External integrations use client credentials to obtain short-lived opaque
  Bearer access tokens. API client secrets and access tokens are stored as
  hashes, and each API operation checks its required scope.
- Never put credentials or access tokens in URLs, logs, analytics, or error
  messages. Use TLS for every non-local connection.
- Keep revocation, expiry, user deactivation, password-change invalidation, and
  scope enforcement covered by tests.
- Do not introduce JWTs without a specific requirement and a documented plan for
  issuer/audience validation, expiry, key rotation, revocation, and algorithm
  restrictions. Stateful opaque sessions/tokens are the current design.

### Rate limiting and throttling

- The current Nginx configuration uses `limit_req` (leaky-bucket style) keyed by
  the TCP peer IP: 60 requests/minute with burst 60 for `/api/`, 5/minute with
  burst 3 for login, and 10/minute with burst 5 for OAuth token issuance. The
  configured bursts use `nodelay`.
- Keep authentication limits stricter than ordinary API limits and return
  `429` for rejected requests.
- IP limits are only reliable when the edge identifies the real client correctly.
  Never trust arbitrary `X-Forwarded-For`; configure trusted proxy ranges
  explicitly.
- Assess per-user or per-client limits for authenticated APIs and expensive
  endpoints. Use bounded concurrency/timeouts and database query limits as
  complementary controls.
- Avoid adding fixed delays as the only anti-abuse control; combine throttling
  with rate limits where it helps smooth bursts without creating worker
  exhaustion.
- Test that rate limits work through the actual production ingress and that
  direct API access cannot bypass the edge.

## Security review cadence and release gate

Review this checklist:

1. When adding or changing authentication, authorization, a route, a query,
   import/export, file handling, or deployment/CI configuration.
2. Before a production deployment and after significant dependency or proxy
   changes.
3. After a security incident or relevant upstream advisory.

For each review, record the date, files/flows examined, automated checks run,
findings with severity and reproducible evidence, remediation owner, and
verification. Do not mark a checklist item complete without evidence.

Recommended release checks:

- [ ] Rust dependency advisory audit and frontend production dependency audit.
- [ ] `cargo fmt --check`, Clippy with warnings denied, Rust tests, architecture
  check, frontend lint, and frontend production build.
- [ ] Authorization tests for cross-user/workspace access, roles, and API scopes.
- [ ] Authentication tests for expiry, logout, deactivation, password change,
  brute-force/rate limits, and malformed credentials.
- [ ] Input/body limits and high-cost endpoints exercised with boundary and
  concurrency tests.
- [ ] Inspect response security headers and cookie attributes through the
  production HTTPS ingress.
- [ ] Restore a protected backup to a disposable database and verify the result.

## Initial review notes (2026-12-02)

This review was a source/configuration review, not a penetration test. Confirmed
controls include parameterized SQL, allowlisted dynamic sorting, Argon2id
password hashing, hashed random opaque tokens, server-side permission/scope
checks, workspace-scoped data access, bounded transaction pages/import batches,
and edge rate limits in the local Nginx configuration.

| Priority | Finding | Evidence / status |
| --- | --- | --- |
| Medium | Passwords have a minimum length but no explicit maximum, including login input. Very large passwords can consume unnecessary request and hashing resources. | `backend/src/application/auth.rs` (`create_user`, `change_password`, `ensure_initial_admin`, `login`); add a common maximum and boundary tests. |
| Medium | Nginx server-level security headers are not inherited by locations that define their own `add_header`; API locations add only `X-Request-ID`. CSP and HSTS are also not configured. | `infrastructure/nginx/default.conf`; verify API and frontend headers through HTTPS production ingress and add appropriate policies. |
| Medium | The checked-in Compose configuration has known development fallback credentials and explicitly disables secure cookies; it is loopback-bound and documented for local development, not production. | `compose.yml`, `.env.example`, `README.md`; keep these defaults out of any public production deployment. |
| Medium / conditional | Rate limits are applied at Nginx by peer IP; they can be bypassed if an API is exposed directly, and a load balancer can collapse clients to one address unless trusted real-IP handling is configured. | `infrastructure/nginx/default.conf`; validate the actual production ingress and proxy trust configuration. |
| Low / hardening | Cookie-authenticated mutations do not share an explicit Origin/CSRF middleware policy. `SameSite=Lax`, JSON content types, no configured CORS, and a specific avatar Origin check currently reduce exposure. | `backend/src/infrastructure/http.rs`, `backend/src/infrastructure/http/auth.rs`; decide and test a uniform policy as routes evolve. |
| Review finding | Dependency audits found no known vulnerability advisories, but RustSec reports `chrono 0.4.45` as unmaintained (no patched release available) and warns that `sha2 0.11.2` is yanked, pulled transitively by SQLx. These are maintenance/yank warnings, not reported vulnerability advisories. | `docker compose run --rm api cargo audit`: completed with two allowed warnings. `docker compose run --rm frontend pnpm audit --prod`: no known vulnerabilities. `cargo-audit 0.23.0` is now installed in the development API image via `infrastructure/backend/Dockerfile.dev`; adding audits to CI remains open. |

Priority items to resolve before public production use:

1. Add a maximum password input length and tests across all password entry
   points, including login and initial admin setup.
2. Verify and correct Nginx security-header inheritance so API responses receive
   the intended headers; define production CSP/HSTS at the HTTPS edge.
3. Ensure all production deployments use HTTPS, strong non-default secrets, and
   the rate-limiting proxy; document trusted proxy handling.
4. Add dependency advisory auditing to CI and decide how to pin/review Actions.
5. Decide whether to add explicit Origin/CSRF checks to all cookie-authenticated
   state-changing routes; current session cookies are `SameSite=Lax`, JSON
   mutations require a non-simple content type, and avatar upload separately
   checks Origin when present.
6. Establish a private vulnerability reporting channel and production
   log/alert/retention policy.

No Zod dependency is currently used. Input validation is performed by Rust DTOs
and application-level rules; frontend validation is not trusted as a security
control.
