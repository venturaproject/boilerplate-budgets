![Boilerplate Budgets — personal finance and budget management](docs/header.png)

A web application for managing personal finances and category-based budgets.
This project reuses the Boilerplate Signature stack and uses Econumo as a
functional reference; it does not reuse Econumo code.

## Contents

- [Technology stack](#stack)
- [Architecture and guidelines](#architecture-and-guidelines)
- [Features and product scope](#features-and-product-scope)
- [Security review](docs/security.md)
- [Installation and development](#installation-and-development)
  - [Quality checks](#quality-checks)
- [Status and security notes](#status-and-security-notes)
- [License](#license)

## Stack

- **Backend:** Rust 2024, Axum, SQLx, and PostgreSQL.
- **Frontend:** React, TypeScript, and Vite.
- **Local development:** Docker Compose and Nginx.

Docker Compose is configured at the repository root. Container build files and
the Nginx configuration live under [`infrastructure/`](infrastructure/), while
`backend/` and `frontend/` remain the source/build contexts.

## Architecture and guidelines

The backend separates domain, use cases, HTTP adapters, persistence, and
security; `main.rs` is the composition root. The frontend separates composition,
components, typed HTTP services, and ES/EN translations. See
[`docs/development-criteria.md`](docs/development-criteria.md) for architecture
rules and the current implementation map. Short operational instructions for
coding agents are in [`AGENTS.md`](AGENTS.md).
For local stack commands, Vite/Nginx troubleshooting, and finance workflows, see
[`docs/operations.md`](docs/operations.md).
The operations guide also documents PostgreSQL backup and disposable restore
verification scripts for the local Compose stack.

## Features and product scope

The goal is to implement Econumo capabilities incrementally while preserving
financial behavior and following this repository's architecture. See
[`docs/product-scope.md`](docs/product-scope.md) for feature status, priorities,
and planned work.

Target capabilities include:

- Financial accounts and transactions (income, expenses, and transfers).
- Budgets with calculated available amounts and configurable carry-over.
- Hierarchical categories, tags, and classification rules.
- Recurring transactions with pause/resume, search, and CSV import/export.
- Reports by period, account, and category.
- Six-month views of saved budget allocations and indicative debt payoff scenarios.
- Multiple currencies and explicit conversions.
- Shared access with permissions per account and budget.

Authentication uses server-side sessions and distinguishes admin and user roles.
Budgets, categories, accounts, transactions, reports, and import/export are
connected to the persistent API; see the product scope for availability and
planned features.
Monthly budget plans can copy the previous month's category allocations and
automatically carry positive or negative expense/savings category balances into
future months.
Debt scenarios use the workspace currency, a fixed monthly interest rate and
integer minor units; they are estimates only and never create payment transactions.

Financial accounts can use EUR, USD, GBP, or CHF. Income and expense transactions
in a currency other than the workspace budget currency require a manually entered
exchange rate; original amounts remain in the account currency while budgets and
reports use the saved converted amount. Older foreign-currency transactions with
no known rate are flagged for review rather than assigned an estimate.
The workspace budget currency is currently fixed, and currency-specific minor
unit configuration is not yet available.
Budgets does not connect to banks or request banking credentials.

## Installation and development

Requirements: Docker Engine or Docker Desktop with Compose.

### Quality checks

Run from the project root:

```sh
(cd backend && cargo run --bin check_architecture)
docker compose exec -T api cargo fmt --check
docker compose exec -T api cargo clippy --all-targets --all-features -- -D warnings
docker compose exec -T api cargo test
docker compose exec -T frontend pnpm lint
docker compose exec -T frontend pnpm build
```

The architecture check is a lightweight static guard for the Rust layers. It
prevents domain dependencies on application/infrastructure and application
dependencies on infrastructure/frameworks. `main.rs` remains the composition
root.

```sh
cp .env.example .env
# Change passwords before starting; the initial admin account is created at startup.
docker compose up --build
```

Open <http://localhost:8190> and sign in with `ADMIN_EMAIL` and
`ADMIN_PASSWORD` from `.env`. Development defaults are `admin@localhost` /
`change-this-admin-password` (also listed in `.env.example`). Admins can create
accounts from **Users**. Changing environment variables does not change the
password of an account that already exists in the database.

The API health check is `GET /api/v1/health`.

Passwords are hashed with Argon2id. The session cookie is `HttpOnly`,
`SameSite=Lax`, and expires after seven days; the server stores only the
session token's SHA-256 hash. `BUDGETS_COOKIE_SECURE` defaults to `true` and
must remain enabled for HTTPS deployments (the local Compose setup explicitly
disables it for HTTP). The frontend returns to login when a protected request
detects an expired/revoked session and periodically revalidates active sessions.

## Status and security notes

Budgets is under active development. Before using it with real financial data,
review the documented security, backup, authorization, and test-coverage gaps.
Do not treat it as a banking service or audited financial system.

## License

This project is licensed under the [GNU Affero General Public License v3.0](LICENSE).
