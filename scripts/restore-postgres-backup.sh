#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ $# -ne 2 ]]; then
  echo "Usage: $0 path/to/backup.dump new_database_name" >&2
  exit 2
fi

dump="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
target_db="$2"
checksum="${dump%.dump}.sha256"
if [[ ! "$target_db" =~ ^[a-zA-Z_][a-zA-Z0-9_]{0,62}$ ]]; then
  echo "Target database name must be a PostgreSQL identifier (up to 63 safe characters)." >&2
  exit 2
fi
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
active_db="$(printf '%s\n' "$postgres_env" | sed -n '2p')"
if [[ -z "$db_user" || -z "$active_db" ]]; then
  echo "Could not determine the PostgreSQL user/database from the Compose container." >&2
  exit 1
fi
if [[ "$target_db" == "$active_db" ]]; then
  echo "Refusing to restore over the active application database." >&2
  exit 1
fi

docker compose exec -T postgres pg_restore -U "$db_user" --list < "$dump" >/dev/null
docker compose exec -T postgres createdb -U "$db_user" "$target_db"
created_db=1
restore_succeeded=0
cleanup() {
  if [[ "$created_db" -eq 1 && "$restore_succeeded" -eq 0 ]]; then
    docker compose exec -T postgres dropdb --if-exists -U "$db_user" "$target_db" >/dev/null
  fi
}
trap cleanup EXIT

docker compose exec -T postgres pg_restore \
  -U "$db_user" \
  --exit-on-error \
  --no-owner \
  --no-privileges \
  --dbname="$target_db" < "$dump"
restore_succeeded=1

table_count="$(docker compose exec -T postgres psql -X -A -t -U "$db_user" -d "$target_db" \
  -c "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE'")"
migration_count="$(docker compose exec -T postgres psql -X -A -t -U "$db_user" -d "$target_db" \
  -c 'SELECT count(*) FROM _sqlx_migrations')"
if [[ ! "$table_count" =~ ^[0-9]+$ || "$table_count" -eq 0 || ! "$migration_count" =~ ^[0-9]+$ || "$migration_count" -eq 0 ]]; then
  echo "Restore finished but expected application tables/migration records were not found; database retained for inspection." >&2
  exit 1
fi

echo "Restore completed into new database: $target_db"
echo "Application tables: $table_count; applied migrations: $migration_count"
echo "The active application database was not changed. Review the restored data before any deployment-specific cutover."
