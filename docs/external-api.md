# External API

External clients are managed by an authenticated account at
`/api/v1/api-clients`. Each client is bound to that account, uses its current
workspace membership, and receives only the scopes selected at creation.
Administration roles do not grant or bypass API-client scopes.

## Credentials

Create a client with `POST /api/v1/api-clients`:

```json
{
  "name": "Bookkeeping integration",
  "scopes": ["transactions:read", "accounts:read"]
}
```

The response contains the client ID and secret. The secret is shown only once.
Exchange them for a one-hour access token:

```sh
curl -X POST https://budgets.example/api/v1/oauth/token \
  -H 'Content-Type: application/x-www-form-urlencoded' \
  --data-urlencode 'grant_type=client_credentials' \
  --data-urlencode 'client_id=CLIENT_ID' \
  --data-urlencode 'client_secret=CLIENT_SECRET'
```

Send the token as `Authorization: Bearer ACCESS_TOKEN`. Tokens and client
secrets are stored as SHA-256 hashes. A client has at most one active access
token; issuing another invalidates the previous token. `DELETE
/api/v1/api-clients/{id}` revokes the client and its token. The client list and
revocation are limited to the signed-in account that owns each client.

## Scope-to-operation map

| Scope | Existing operation |
| --- | --- |
| `workspace:read` | `GET /api/v1/workspace` |
| `categories:read` | `GET /api/v1/finance/categories`, `GET /api/v1/finance/categories/archived` |
| `categories:write` | `POST /api/v1/finance/categories`, `PATCH /api/v1/finance/categories/{id}` |
| `categories:archive` | `DELETE /api/v1/finance/categories/{id}`, `POST /api/v1/finance/categories/{id}/restore` |
| `accounts:read` | `GET /api/v1/finance/accounts`, `GET /api/v1/finance/accounts/archived` |
| `accounts:write` | `POST /api/v1/finance/accounts`, `PATCH /api/v1/finance/accounts/{id}` |
| `accounts:archive` | `DELETE /api/v1/finance/accounts/{id}`, `POST /api/v1/finance/accounts/{id}/restore` |
| `transactions:read` | `GET /api/v1/finance/transactions` (including optional `tag` filter), `GET /api/v1/finance/classification-rules` |
| `transactions:write` | `POST /api/v1/finance/transactions` and `PATCH /api/v1/finance/transactions/{id}` (optional `tags` array), create/update/delete `/api/v1/finance/classification-rules` |
| `transactions:delete` | `DELETE /api/v1/finance/transactions/{id}` |
| `allocations:read` | `GET /api/v1/finance/month`, `GET /api/v1/finance/alerts?month=YYYY-MM-01`, `GET /api/v1/finance/alert-settings` |
| `allocations:write` | `POST /api/v1/finance/allocations`, `PUT /api/v1/finance/alert-settings` |
| `recurring:read` | `GET /api/v1/finance/recurring`, `GET /api/v1/finance/cash-flow?days=30`, `?days=60`, or `?days=90` |
| `recurring:write` | `POST /api/v1/finance/recurring`, `PUT /api/v1/finance/recurring/{id}` (edit schedule), `PATCH /api/v1/finance/recurring/{id}` (pause/resume) |
| `recurring:process` | `POST /api/v1/finance/recurring/{id}/record` or `/skip` |
| `reports:read` | `GET /api/v1/finance/reports` |

The API reuses the existing finance use cases and validation. In particular,
deleting a category or account archives it to preserve history; transaction
deletion remains a real delete; recurring schedules are processed only through
the existing record/skip actions. No unsupported PATCH or DELETE operation is
introduced.
