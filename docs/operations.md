# Operational guide

This document records the day-to-day operation and troubleshooting steps for
the local Docker Compose application, including the finance workflows added to
the admin area.

## Start and inspect the local stack

Run from the repository root:

```sh
docker compose up -d
docker compose ps
```

The local web application is served at `http://127.0.0.1:8190`. Nginx proxies
`/api/` to the Rust API and all other paths to the Vite development server.

Useful health checks:

```sh
curl -i http://127.0.0.1:8190/
curl -i http://127.0.0.1:8190/health
docker compose logs --tail=100 nginx frontend api
docker stats --no-stream
```

`/health` is an API liveness check proxied through Nginx. API responses include
an `X-Request-ID`; the same ID appears in the Rust HTTP trace span together with
the method, path, status, and request latency. Use it to correlate a slow browser
request with API logs without logging query parameters or financial search text.

## PostgreSQL backup and restore verification

The Compose workflow backs up the application database (schema and data) to a
custom-format PostgreSQL dump. It does not back up Docker volumes, application
images, `.env` secrets, or PostgreSQL cluster roles; store those separately as
part of the deployment's disaster-recovery plan. Keep dumps off the application
host as well, and encrypt them when transferring or storing them outside a
trusted local environment.

Compose also runs an automatic backup service when started with the default
Compose configuration. Each dump is restored into a unique disposable database
and checked for application tables and migration records before it is published
with its SHA-256 file; expired dumps are then pruned. Configure its schedule and
retention with:

```dotenv
BACKUP_INTERVAL_HOURS=24
BACKUP_RETENTION_DAYS=30
BACKUP_HOST_DIR=./backups
```

`BACKUP_HOST_DIR` must point to durable storage with sufficient free space.
Keep an off-host copy and encrypt backups outside a trusted local environment.
The service retries failed backups hourly; inspect it with
`docker compose logs --tail=100 backup`. Automatic pruning applies only to
matching database dump files in the configured backup directory.
The PostgreSQL role used by the backup service needs permission to create
disposable databases (`CREATEDB`) for restore verification. The default Compose
database user has this permission.

To create an additional one-off dump manually:

```sh
scripts/backup-postgres.sh
```

By default files are written under the ignored `backups/` directory with
restrictive file permissions. An optional argument chooses another directory:

```sh
scripts/backup-postgres.sh /secure/path/budgets-backups
```

Verify a dump by checking its checksum and archive structure, then actually
restoring it into a uniquely named, disposable database in the Compose
PostgreSQL container. This is also useful for rechecking older backups; the
active application database is never overwritten:

```sh
scripts/verify-postgres-backup.sh backups/budgets_YYYYMMDDTHHMMSSZ.dump
```

The verification script removes only the temporary database it created. For an
actual recovery, restore into a *new* database name (the script refuses to use
the active application database or overwrite an existing database):

```sh
scripts/restore-postgres-backup.sh backups/budgets_YYYYMMDDTHHMMSSZ.dump budgets_recovered
```

This restores the dump and checks for application tables and migration records.
It keeps the new database for review and does not change the app's `DATABASE_URL`.
Before cutover, stop application writes, preserve the current database, validate
the recovered data, then follow the deployment-specific database-switch
procedure. Dumps intentionally omit PostgreSQL ownership and ACLs; the restore
assigns objects to the configured Compose database user. Run verification
regularly and before relying on a backup; a successful dump alone does not prove
recoverability. Never restore directly over the live application database.

For an unresponsive page, inspect all three signals:

1. Browser DevTools **Console** and **Network**. In development, main-thread
   tasks over 50 ms are warned in the console; failed TanStack queries log their
   query family and error.
2. `docker stats --no-stream` and `docker compose logs --tail=100 frontend api nginx`.
3. The request's `X-Request-ID` and matching API trace. A fast successful API
   response alongside long-task warnings points to frontend rendering; slow API
   latency points to the API/database path.

Frontend queries retry at most once (and do not retry HTTP 4xx responses), and
month changes retain the last successful overview while the new period loads.

## Frontend/Vite memory and slow browser response

The Compose frontend runs Vite in development mode with HMR. Import only the
date-fns locales the UI uses (`date-fns/locale/en-GB` and
`date-fns/locale/es`); importing the full locale barrel previously made Vite
serve a transformed module of about 3.15 MB.

If Vite's memory use grows over a long development session or hot reloads become
unresponsive:

1. Check `docker stats --no-stream` and `docker compose logs --tail=100 frontend`.
2. Restart only the frontend development server:

   ```sh
   docker compose restart frontend
   ```

3. Wait for Vite to report that it is ready, then hard-reload the browser
   (`Cmd+Shift+R` on macOS).
4. Check Nginx syntax and responses:

   ```sh
   docker compose exec -T nginx nginx -t
   curl -i http://127.0.0.1:8190/
   curl -i http://127.0.0.1:8190/health
   ```

Restarting the frontend does not remove the database or its Docker volume. Do
not use `docker compose down -v` as a troubleshooting step; `-v` deletes
persistent volumes.

If links stop responding while API requests still return successfully, note the
exact URL and action, and capture browser Console errors and a performance
profile. Avoid assuming Nginx is at fault solely because it is the reverse
proxy.

## Notifications panel

The notification drawer is opened locally by the bell button; opening it does
not wait for an API response. The notification query is cached and refreshed
every 30 seconds. The drawer uses a short 180 ms entrance/exit animation, and
notification date/currency labels are prepared from the cached data so opening
the panel does less synchronous formatting work.

## Month navigation

The budget month control is shared by the user workspace and embedded
administration finance views. Use the arrows for adjacent months, the month
button to choose a month and year directly, or **This month** to return to the
current period. Selecting a month updates the `month` URL parameter so the
period can be bookmarked or reloaded.

## Monthly category balance carry-over

Expense and savings category balances carry forward automatically, including
negative balances from overspending. The next month's available amount is the
current allocation plus all prior allocations minus all spending through the
previous month and current-month spending. The calculation is derived from
existing allocations and transactions; it does not rewrite prior months or
create artificial transactions. Income categories and transfers are not part
of this carry-over.

## CSV transaction import

From the movements view, choose **Import CSV** and select a UTF-8 CSV file
(maximum 2 MiB and 5,000 rows). The first row is treated as the header. The
importer detects common English and Spanish column names and presents a mapping
step before parsing transactions. Check the required date, type, account,
category, amount, and note mappings; destination is used for transfers.

**Prepare preview** validates each row, checks existing transactions for
duplicates on the server, and leaves likely duplicates unchecked. Review and
select rows before confirming import. Selected rows are sent in bounded batches;
the API revalidates duplicates and returns a result for each row. Each row has a
workspace-scoped idempotency key, stored separately from the transaction, so
request retries replay the original outcome without permanently marking equal
transactions as the same request. A transaction-scoped lock and duplicate check
protect concurrent imports. Successful rows remain successful if another row
fails. Category may
be left blank to send an income or expense to the unclassified inbox; transfers
remain uncategorized by design.
Invalid rows cannot be selected. The provided CSV
template remains the simplest format; mapping supports alternate header names,
not arbitrary date formats or translated transaction type values.

Nginx applies separate per-IP limits to login (5 requests/minute with a burst
of 3) and OAuth token issuance (10 requests/minute with a burst of 5), in
addition to the general API limit. These edge limits are not a substitute for
keeping the API private behind the trusted proxy in a deployment.

## Recurring transactions

The recurring rules list is separate from the transaction list:

| Area | List | Create | Edit |
| --- | --- | --- | --- |
| Admin | `/admin/transactions/recurring` | `/admin/transactions/recurring/new` | `/admin/transactions/recurring/:id/edit` |
| User | `/transactions/recurring` | `/transactions/recurring/new` | `/transactions/recurring/:id/edit` |

The recurring list is not month-scoped; the transaction list is month-scoped.
Recurring rules are schedules, not transactions. Recording an occurrence
creates a real transaction and advances the schedule. Before recording, the UI
asks for confirmation and shows the account, amount, and due date. Skipping an
occurrence advances the schedule without creating a transaction. Rules can also
be paused/resumed or edited.

The list can be filtered by active/paused state, frequency, and account.
Selection supports all rules matching the current filters across table pages.
Excel export is available through the bulk action after selecting rules; there
is no global export button. The workbook includes type, account, category,
amount, currency, frequency, next due date, transfer destination, note, and
active/paused status.

Relevant API operations require the existing `recurring:read`, `recurring:write`,
and `recurring:process` scopes:

- `GET /api/v1/finance/recurring`
- `POST /api/v1/finance/recurring`
- `PUT /api/v1/finance/recurring/{id}` to edit a schedule
- `PATCH /api/v1/finance/recurring/{id}` to pause or resume
- `POST /api/v1/finance/recurring/{id}/record` or `/skip` to process an occurrence

For local development, the database may contain the demonstration rule
“Alquiler mensual (demo)”. It remains only a rule unless an occurrence is
explicitly recorded and confirmed.

## Nginx configuration changes

After editing `nginx/default.conf`, validate and reload Nginx without restarting
the other services:

```sh
docker compose exec -T nginx nginx -t
docker compose exec -T nginx nginx -s reload
```

`nginx -t` must pass before reloading. The local server listens on port `8190`
by default; `BUDGETS_HTTP_PORT` can override it in the environment.

## Frontend verification

Run lint and production compilation in Docker:

```sh
docker compose exec -T frontend pnpm lint
docker compose exec -T frontend pnpm build
```

The build checks TypeScript (`tsc -b`) and generates the production assets.
These checks do not replace exercising the affected routes in a browser.
