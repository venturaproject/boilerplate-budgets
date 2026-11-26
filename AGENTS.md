# Budgets · agent guide

Start here. Read `docs/development-criteria.md` for detailed architecture and
verification rules. Read `docs/product-scope.md` only when changing product
scope or financial behavior. Do not load every document unless needed.

## Non-negotiable boundaries

- **Backend (Rust):** dependencies point inward: `domain` (pure rules/models) →
  `application` (use cases and ports) → `infrastructure` (HTTP, SQLx, PostgreSQL,
  security). `main.rs` only wires dependencies. Keep SQL/HTTP out of domain and
  application; keep financial rules out of HTTP handlers.
- **Money:** use integer minor units and an explicit currency; never use floating
  point for financial calculations. Transfers are neither income nor expenses.
  Isolate and authorize data by workspace. Schema changes require a new
  incremental SQL migration.
- **Frontend:** `App.tsx` composes session/navigation; components present data and
  emit actions; `services/` is the only HTTP boundary and `types.ts` defines
  contracts. Avoid duplicate server state: use TanStack Query for queries and
  mutations, and TanStack Table for data tables.
- **UI:** keep React, TypeScript, Tailwind, and the shadcn-style primitives in
  `components/ui/`. Do not add a parallel library/pattern without a clear need.
  Put all visible and accessible text in `i18n.tsx`, in both Spanish and English.
- Do not invent endpoints, capabilities, or persisted state. Check existing API
  behavior, domain rules, and tests first. Update product documentation when
  availability changes. Avoid unrelated refactors.

## Change workflow

1. Trace the existing flow and its invariants before editing.
2. Implement the smallest end-to-end change; add translations, tests, or a
   migration only when applicable.
3. Run relevant checks and report what changed and what could not be verified.

## Verification

Run builds, lint, and relevant tests **inside Docker**. See
`docs/development-criteria.md` for canonical commands and acceptance criteria.
If a service is unavailable or a check was not run, say so; never imply it passed.
