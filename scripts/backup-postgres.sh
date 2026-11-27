#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

backup_dir="${1:-$repo_root/backups}"
umask 077
mkdir -p "$backup_dir"

postgres_env="$(docker compose exec -T postgres sh -c 'printf "%s\n%s\n" "$POSTGRES_USER" "$POSTGRES_DB"')"
db_user="$(printf '%s\n' "$postgres_env" | sed -n '1p')"
db_name="$(printf '%s\n' "$postgres_env" | sed -n '2p')"
if [[ -z "$db_user" || -z "$db_name" ]]; then
  echo "Could not determine the PostgreSQL user/database from the Compose container." >&2
  exit 1
fi

timestamp="$(date -u +%Y%m%dT%H%M%SZ)"
base="$backup_dir/${db_name}_${timestamp}"
tmp_dump="${base}.dump.tmp"
dump="${base}.dump"
tmp_checksum="${base}.sha256.tmp"
checksum="${base}.sha256"
if [[ -e "$dump" || -e "$checksum" ]]; then
  echo "Backup already exists for timestamp $timestamp; refusing to overwrite it." >&2
  exit 1
fi
cleanup() {
  rm -f "$tmp_dump" "$tmp_checksum"
}
trap cleanup EXIT

docker compose exec -T postgres pg_dump \
  -U "$db_user" \
  --format=custom \
  --no-owner \
  --no-acl \
  "$db_name" > "$tmp_dump"

if [[ ! -s "$tmp_dump" ]]; then
  echo "PostgreSQL produced an empty backup; refusing to publish it." >&2
  exit 1
fi

mv "$tmp_dump" "$dump"
if command -v sha256sum >/dev/null 2>&1; then
  digest="$(sha256sum "$dump" | awk '{print $1}')"
else
  digest="$(shasum -a 256 "$dump" | awk '{print $1}')"
fi
printf '%s  %s\n' "$digest" "$(basename "$dump")" > "$tmp_checksum"
mv "$tmp_checksum" "$checksum"
chmod 600 "$dump" "$checksum"

echo "Backup created: $dump"
echo "Checksum:       $checksum"
echo "Run scripts/verify-postgres-backup.sh \"$dump\" to verify by restoring into a temporary database."
