#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ $# -ne 1 ]]; then
  echo "Usage: $0 path/to/backup.dump" >&2
  exit 2
fi

dump="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
checksum="${dump%.dump}.sha256"
if [[ ! -s "$dump" || ! -s "$checksum" ]]; then
  echo "Backup or its .sha256 checksum file is missing/empty." >&2
  exit 1
fi

expected="$(awk 'NR == 1 {print $1}' "$checksum")"
if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "$dump" | awk '{print $1}')"
else
  actual="$(shasum -a 256 "$dump" | awk '{print $1}')"
fi
if [[ -z "$expected" || "$actual" != "$expected" ]]; then
  echo "Backup checksum does not match." >&2
  exit 1
fi

postgres_env="$(docker compose exec -T postgres sh -c 'printf "%s\n%s\n" "$POSTGRES_USER" "$POSTGRES_DB"')"
db_user="$(printf '%s\n' "$postgres_env" | sed -n '1p')"
db_name="$(printf '%s\n' "$postgres_env" | sed -n '2p')"
if [[ -z "$db_user" || -z "$db_name" ]]; then
  echo "Could not determine the PostgreSQL user/database from the Compose container." >&2
  exit 1
fi

# Use a unique, disposable database; never restore over the active application database.
verification_db="budgets_restore_check_$(date -u +%Y%m%d%H%M%S)_$$"
created_db=0
cleanup() {
  if [[ "$created_db" -eq 1 ]]; then
    docker compose exec -T postgres dropdb --if-exists -U "$db_user" "$verification_db" >/dev/null
  fi
}
trap cleanup EXIT

# Check the custom-format archive before allocating the temporary database.
docker compose exec -T postgres pg_restore -U "$db_user" --list < "$dump" >/dev/null
docker compose exec -T postgres createdb -U "$db_user" "$verification_db"
created_db=1
docker compose exec -T postgres pg_restore \
  -U "$db_user" \
  --exit-on-error \
  --no-owner \
  --no-privileges \
  --dbname="$verification_db" < "$dump"

table_count="$(docker compose exec -T postgres psql -X -A -t -U "$db_user" -d "$verification_db" \
  -c "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE'")"
migration_count="$(docker compose exec -T postgres psql -X -A -t -U "$db_user" -d "$verification_db" \
  -c 'SELECT count(*) FROM _sqlx_migrations')"
if [[ ! "$table_count" =~ ^[0-9]+$ || "$table_count" -eq 0 || ! "$migration_count" =~ ^[0-9]+$ || "$migration_count" -eq 0 ]]; then
  echo "Restore completed but expected application tables/migration records were not found." >&2
  exit 1
fi

echo "Restore verification passed."
echo "Restored into disposable database: $verification_db"
echo "Application tables: $table_count; applied migrations: $migration_count"
