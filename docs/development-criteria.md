# Development criteria

This guide defines architecture boundaries and checks for changes. It describes
the current code and how to extend it; product scope is documented in
[`product-scope.md`](product-scope.md).

## Backend: DDD and Clean Architecture

Allowed dependency direction:

```text
main (composition root)
  └── infrastructure (HTTP, PostgreSQL, hashing, tokens)
        └── application (use cases and required ports)
              └── domain (models, invariants, repository ports)
```

- `domain/` contains entities, value objects, enums, and pure rules. It must not
  import Axum, SQLx, or HTTP types.
- `application/` contains use cases that coordinate the domain and depend on
  traits/ports. It must not execute SQL, accept Axum extractors, or serialize
  HTTP responses.
- `infrastructure/http/` is the HTTP adapter: it converts DTOs and cookies into
  use-case calls and maps errors to stable HTTP status codes. Keep handlers
  grouped by capability (auth, finance, notifications, API clients); it contains
  no budgeting rules or SQL queries. `http.rs` composes shared DTOs, errors,
  authentication helpers, and the router.
- `infrastructure/persistence` implements repositories and owns SQL, database
  rows, and database-error translation.
- `infrastructure/security` implements password hashing and token generation
  behind application ports.
- `main.rs` only wires dependencies, runs migrations, initializes services, and
  starts the server.
- Store money as integer minor units with an explicit currency; never use
  floating point for financial calculations. A transfer is neither income nor
  an expense and has no category.
- Every schema change requires a new incremental SQL migration.
- Cover domain rules and use cases with tests that need neither PostgreSQL nor an
  HTTP server; test integrations separately.
- `cargo clippy --all-targets --all-features -- -D warnings` is a backend check.
  The `check_architecture` Cargo binary guards the domain and application
  boundaries without adding a non-Rust runtime dependency.

## Frontend

- `App.tsx` composes session state, services, and screens; it must not contain
  budgeting rules or large UI trees. When changing queries, reuse TanStack Query
  and avoid duplicating server state in effects/local state.
- `components/` contains typed React screens and UI. Components present data and
  emit actions; financial rules belong in the backend. Use
  `@tanstack/react-table` for data tables.
- `services/` contains typed HTTP clients and is the only API boundary;
  `types.ts` contains contracts shared by screens and services.
- Keep React, TypeScript, Tailwind, and the shadcn-style primitives in
  `components/ui/`. Do not add parallel libraries or patterns without a clear
  need.
- All visible text, error messages, accessible labels, help, empty states, and
  navigation labels must use `i18n.tsx` keys. Keep Spanish and English complete;
  do not hard-code UI text in JSX.
- `LanguageSwitcher` and the persisted language preference are part of both the
  authenticated shell and login.
- Do not show navigable actions for unavailable capabilities; hide them or mark
  them as upcoming/disabled.

## Current architecture map

| Area | Status |
| --- | --- |
| Backend | Layered DDD: `domain/`, `application/`, `infrastructure/`; Axum, SQLx, PostgreSQL |
| Authentication and workspaces | Sessions, roles, membership isolation, and persistence implemented |
| Finance | API/UI for accounts, categories, allocations, multi-month plan comparison, integer-minor-unit debt scenarios, tagged/reconciled transactions, configurable budget/account alerts, cash-flow forecasts, filters, pagination, period/account/category reports, and reviewable classification rules |
| Import/export | CSV review and duplicate detection; XLSX export with filters and bulk recurring-rule export |
| Recurring transactions | Persisted; separate list/edit routes, filters, pause/resume, confirmation before recording, and atomic occurrence processing |
| Notifications | PostgreSQL persistence; entity triggers and allocation use case write recipient inbox entries in the source transaction |
| Frontend | React/TypeScript; Query for finance, notifications, and admin users; Table for transactions; ES/EN translations |
| Pending capabilities | See `docs/product-scope.md`; do not present as available until backend, authorization, UI, and tests are complete |

## Acceptance criteria for changes

1. The flow from HTTP adapter to use case and port is traceable, with no SQL in
   handlers or business rules in React.
2. DTOs and frontend models are typed, and dependencies point toward the domain.
3. New text exists in both languages; no visible strings are hard-coded in JSX.
4. Migrations are incremental; relevant tests cover rules, authorization, and
   errors.
5. Run in Docker: `cargo fmt --check`, Clippy with warnings denied, `cargo test`,
   `pnpm lint`, and `pnpm build`. Also run
   `cargo run --bin check_architecture`. Clearly report any checks not run.
6. README, product scope, and UI describe the same capability availability.
