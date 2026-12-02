#!/usr/bin/env bash
# Migrates one fresh database with the TypeScript migrator and another with the Rust one, then
# diffs `pg_dump --schema-only` of the module schemas. Exits non-zero on any difference.
# `pg_attver` is a per-creation column stamp this Postgres build writes on every table, not DDL.
set -euo pipefail

ADMIN_URL="${PARITY_ADMIN_URL:-postgres://postgres:postgres@localhost:5432/postgres}"
TS_DATABASE="${PARITY_TS_DATABASE:-rust_database_ts_parity_test}"
RS_DATABASE="${PARITY_RS_DATABASE:-rust_database_rs_parity_test}"
SCHEMAS=(user todos wallet auth platform organization billing)

repo_root="$(cd "$(dirname "$0")/../../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

database_url() {
  echo "${ADMIN_URL%/*}/$1"
}

recreate() {
  psql "$ADMIN_URL" -v ON_ERROR_STOP=1 -q -c "DROP DATABASE IF EXISTS \"$1\" WITH (FORCE)" -c "CREATE DATABASE \"$1\""
}

dump() {
  local args=()
  for schema in "${SCHEMAS[@]}"; do args+=(--schema="$schema"); done
  pg_dump --schema-only --no-owner --no-privileges "${args[@]}" "$(database_url "$1")" \
    | grep -v -E '^-- Dumped (from|by)|SET \(pg_attver=[0-9]+\);$' > "$2"
}

recreate "$TS_DATABASE"
recreate "$RS_DATABASE"

(cd "$repo_root" && DATABASE_URL_TEST="$(database_url "$TS_DATABASE")" pnpm -s -F @org/database db:migrate:test)
(cd "$repo_root" && DATABASE_URL="$(database_url "$RS_DATABASE")" cargo run -q -p database --bin migrate -- migrate)

dump "$TS_DATABASE" "$work/ts.sql"
dump "$RS_DATABASE" "$work/rs.sql"

if diff -u "$work/ts.sql" "$work/rs.sql"; then
  echo "schema parity: identical ($(grep -c -E '^CREATE (TABLE|INDEX)' "$work/rs.sql") tables and indexes)"
else
  echo "schema parity: the Rust migrations differ from the TypeScript ones" >&2
  exit 1
fi
