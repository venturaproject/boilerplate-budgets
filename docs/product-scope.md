# Product scope and Econumo feature parity

Functional reference: [Econumo](https://github.com/econumo/econumo), a
self-hosted personal finance application. The goal is to implement its
capabilities incrementally using this repository's stack and architecture. This
document separates implemented features from planned work; it does not imply
feature parity.

## Current status

| Capability | Status |
| --- | --- |
| Login, sessions, and admin/user roles | Implemented |
| Back office for creating, viewing, editing, searching, activating, and deactivating user accounts, with assignable administration roles and permissions | Implemented |
| Per-user activity tab with successful sign-in/sign-out and administrative change history; excludes failed sign-ins, IP addresses, and browser identifiers | Implemented |
| PostgreSQL backup | Compose service creates custom-format dumps, verifies each by restoring to a disposable database, writes SHA-256 checksums, and enforces configurable interval/retention |
| Budget view, categories, and period selector | Connected to persisted monthly overview; supports copying allocations and carrying positive/negative expense/savings balances into the selected month |
| Exact amounts, EUR/USD/GBP/CHF accounts, fixed per-transaction budget conversions, and transfer rules | Implemented; currencies use two decimal minor units; historical foreign-currency transactions without known rates are flagged for review |
| Personal workspace, categories, and financial accounts | API/persistence; UI supports all category types, hierarchical category creation, and editing/archiving/restoring categories and accounts |
| Monthly overview and transactions | Authenticated API and persistence; overview connected to the UI; transactions support workspace-scoped user-defined tags, reconciliation status and bounded batch reconciliation, tag filtering, and tag export |
| Monthly close checklist | UI review of uncategorized transactions, filterable unreconciled transactions, and categories over plan for a selected month; links open the relevant review area; advisory only, with no automatic changes |
| Create, edit, delete, and filter transactions by month | API/UI available |
| Transaction export | `.xlsx` with applied filters and all result pages, including transaction tags |
| CSV import | Column mapping with common English/Spanish header detection, browser-local reusable mapping profiles per user account, preview, server-side duplicate detection, and bounded batch import with per-row results for income, expenses, and transfers |
| Unclassified transaction inbox | Month-filtered income/expense queue; CSV/manual entries may omit a category; exact normalized-note history and workspace-scoped configurable substring rules suggest categories; conflicting rules do not suggest; applying a suggestion requires review and save |
| Recurring transactions | Separate list and edit routes; filters by state, frequency, and account; bulk Excel export; daily, weekly, monthly, or yearly schedules; pause/resume rules and confirmation before recording an occurrence or skipping it |
| Savings goals | Workspace-scoped goals linked one-to-one with savings categories; progress sums categorized contributions in the workspace base currency; optional monthly contribution gives an indicative target date and never records transactions |
| Financial notification bell | Persistent, per-user notifications emitted transactionally for workspace entity creation/state changes and budget allocation updates; read/dismiss actions use the authenticated API |
| Financial reports | Authenticated reports with date-range filters of up to 36 months, filterable by account and category, with monthly, category, and account breakdowns |
| Cash flow forecast | Per-account 30/60/90-day projection from current balances and active recurring rules; excludes overdue rules and irregular future transactions |
| Financial alerts | Configurable budget warning percentage and account-specific low-balance thresholds; calculated by the backend for the selected month and emitted as persistent, deduplicated notifications when a dashboard snapshot observes a newly active threshold |
| Multi-month planning | Six-month view of saved monthly category allocations; future months remain user-entered plans and are not forecast actuals |
| Debt tracking | Workspace-scoped balance, monthly fixed rate, minimum payment, due date, and up to 120-month indicative payoff scenarios (minimums, highest-rate-first, lowest-balance-first); no automatic payments |
| Net worth | Current assets minus debts grouped by currency; no cross-currency conversion or historical trend |
| Upcoming commitments calendar | Calendar of recurring occurrences from the cash-flow horizon and recorded debt due dates; debt amounts are indicative minimums and never create payments |
| External API clients | Per-account client credentials, one-hour Bearer tokens, revocation, and per-operation scopes over existing finance operations |
| Other Econumo capabilities | Planned |

The administration RBAC is global to the application, following the reference
application. It currently governs user management and role management with the
`users:read`, `users:write`, `roles:read`, and `roles:write` permissions. The
permission catalog is application-defined and read-only; custom roles combine
those known permissions and are assigned to users. Personal finance data remains
isolated by workspace membership and is not shared or granted through these
global administration roles.

External API clients are owned by an active user account and execute through
that account's existing workspace membership. They do not use administration
roles. Client secrets and access tokens are only returned at issuance and stored
as SHA-256 hashes. Access tokens expire after one hour; revoking a client
invalidates its tokens. See [`external-api.md`](external-api.md) for scopes and
supported operations.

Authentication uses a seven-day server-side session with an `HttpOnly`,
`SameSite=Lax` cookie, a hashed token at rest, and secure cookies enabled by
default (disabled explicitly only for local HTTP development). The frontend
revalidates active sessions and returns to login when the API reports an
expired or revoked session.

## Stage 1: finance and budgeting core (MVP)

### Implemented foundation

- Each user account has a personal workspace isolated by membership.
- Authenticated API for retrieving the workspace and listing/creating/editing
  categories and financial accounts:
  `/api/v1/workspace`, `/api/v1/finance/categories`, and
  `/api/v1/finance/accounts`.
- Categories validate their name, type, color, and parent workspace. The form
  supports subcategories under a parent of the same type. Editing preserves the
  category type and parent. Accounts retain their currency and opening balance
  in minor units. Archiving a category preserves historical transactions and
  allocations and prevents its use in new operations.
- `GET /api/v1/finance/month?month=YYYY-MM-01` returns the overview, categories,
  and transactions. `POST /api/v1/finance/allocations` saves allocations.
  `/api/v1/finance/transactions` supports create, update, and delete (POST,
  PATCH, and DELETE).
- `GET /api/v1/finance/transactions` paginates on the server and filters by
  text, type, account, category, and date range within a month.
- Workspaces receive an initial account and categories. The UI persists
  allocations and transactions on the server.
- Transactions can be edited (amount, date, and note); deletion requires
  confirmation. The list supports search, filters, and server-side pagination.
- CSV import provides a downloadable template, configurable column mapping,
  preview, and validation of date, type, account, category, and amount. Common
  English/Spanish headers are mapped automatically and can be adjusted. It detects exact duplicates by
  date/type/account/category/destination/amount/note and leaves duplicates
  unchecked. It supports income, expenses, and transfers.

1. **Monthly budget:** planned, actual, and available income, savings, and
   expenses; month navigation.
2. **Categories:** income/expense categories, colors, and simple hierarchy.
3. **Transactions:** date, positive amount, type, account, category, tags, and note;
   transfers between accounts do not count as income or expenses.
4. **Accounts:** editable opening balance, currency, and balance derived from
   transactions.
5. **Activity:** server-side transaction list, search, filters, and pagination.
6. **Overview:** income, expenses, and available amounts by category.

Run the PostgreSQL integration test with
`docker compose exec api cargo test --test postgres_finance -- --ignored`.
Other capabilities outside the MVP remain planned.

## Stage 2: automation and planning

- Recurring schedules persist each occurrence and its next due date. Rules can
  be paused and resumed; recording or skipping an occurrence advances the
  schedule atomically, and transactions are never created without confirmation.
- Complete CSV import/export with reusable browser-local column mapping profiles
  and atomic processing for large imports.
- Configurable carry-over policies (current behavior carries positive and negative category balances automatically).
- Persistent, deduplicated notifications for budget-threshold and low-balance alerts are implemented; thresholds are reconciled when the selected-month alert snapshot is requested, not by a background job.
- Configurable, persistent classification rules: implemented as reviewable substring suggestions for income and expenses; automatic categorization is intentionally not performed.

## Stage 3: collaboration and currencies

- Workspace-selectable budget currency and currency-specific minor-unit/format configuration beyond the current EUR base and supported two-decimal account currencies (EUR, USD, GBP, CHF).
- Share workspaces with configurable permissions per account/budget.
- Configure currency codes, minor units, and formatting per workspace.
- Audit access changes and shared operations.

## Stage 4: interoperability

- MCP assistants, initially with explicit read-only scopes and workspace
  authorization.
- Apple Wallet import only with a verifiable contract and without collecting
  credentials for other accounts.
- Backup/restore API and automated off-host retention.

## Domain principles

- Persist amounts as integer minor units (for example, cents), never as floating
  point.
- Preserve each account's and transaction's original amount and currency.
  Conversions must retain the rate, date, and converted amount as evidence.
  Never sum different currencies without explicit conversion.
- Income and expenses in a non-budget currency require a manually supplied rate
  (budget currency units per one account-currency unit). Converted minor units
  are rounded half-up and stored with the original amount and fixed-point rate.
  Historical foreign-currency transactions with no known rate remain excluded
  from budget totals until reviewed. Transfers remain same-currency only and are
  excluded from budget totals.
- A transfer has a source and destination and does not change income or expense
  totals.
- Planned budget is distinct from actual spending; available amounts derive from
  allocations, transactions, and the carry-over policy.
- Isolate data by workspace and authorize every operation.
- Treat every import as a reviewable proposal; never silently delete or duplicate
  transactions.
- Sharing is opt-in, revocable, and limited by resource and access level.

## Scope boundaries

- Do not connect to banks using usernames/passwords or store banking credentials.
- Exchange rates and AI/MCP/wallet capabilities are optional adapters; the core
  application must work without them.
- Mark a capability as available only when domain, application, persistence/API,
  authorization, translated UI, and tests are complete.

## References

- [Econumo](https://github.com/econumo/econumo)
- [Econumo user guide](https://econumo.com/docs/user-guide/)
