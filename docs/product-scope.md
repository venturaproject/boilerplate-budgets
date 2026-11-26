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
| Budget view, categories, and period selector | Connected to persisted monthly overview; supports copying the previous month's category allocations into the selected month |
| Exact amounts, currency, and transfer rules | Domain model with initial unit tests |
| Personal workspace, categories, and financial accounts | API/persistence; UI supports all category types, hierarchical category creation, and editing/archiving/restoring categories and accounts |
| Monthly overview and transactions | Authenticated API and persistence; overview connected to the UI |
| Create, edit, delete, and filter transactions by month | API/UI available |
| Transaction export | `.xlsx` with applied filters and all result pages |
| CSV import | Column mapping with common English/Spanish header detection, preview, row validation, and duplicate detection for income, expenses, and transfers |
| Recurring transactions | Separate list and edit routes; filters by state, frequency, and account; bulk Excel export; daily, weekly, monthly, or yearly schedules; pause/resume rules and confirmation before recording an occurrence or skipping it |
| Savings goals | Workspace-scoped goals linked one-to-one with savings categories; progress sums categorized contributions in the workspace base currency |
| Financial notification bell | Persistent, per-user notifications emitted transactionally for workspace entity creation/state changes and budget allocation updates; read/dismiss actions use the authenticated API |
| Financial reports | Authenticated reports with date-range filters of up to 36 months, filterable by account and category, with monthly, category, and account breakdowns |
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
3. **Transactions:** date, positive amount, type, account, category, and note;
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
- Complete CSV import/export with column mapping and atomic processing for large
  imports.
- Category balance carry-over (future-month plans can be prepared by copying the previous month's allocations).
- Multi-month plans and debt tracking.
- Unclassified transaction inbox and classification rules.

## Stage 3: collaboration and currencies

- Multi-currency support with an exchange rate fixed per transaction and a
  budget currency.
- Share workspaces with configurable permissions per account/budget.
- Configure currency codes, minor units, and formatting per workspace.
- Audit access changes and shared operations.

## Stage 4: interoperability

- MCP assistants, initially with explicit read-only scopes and workspace
  authorization.
- Apple Wallet import only with a verifiable contract and without collecting
  credentials for other accounts.
- Documented export and backup/restore APIs.

## Domain principles

- Persist amounts as integer minor units (for example, cents), never as floating
  point.
- Preserve each account's and transaction's original amount and currency.
  Conversions must retain the rate, date, and converted amount as evidence.
  Never sum different currencies without explicit conversion.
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
