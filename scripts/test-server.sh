#!/usr/bin/env bash
# The server with the built web app on a fresh database, for the browser tests
# (`apps/web/playwright.config.ts`). Needs PostgreSQL and `psql`.
set -euo pipefail
cd "$(dirname "$0")/.."

export DB_HOST="${DB_HOST:-localhost}" DB_PORT="${DB_PORT:-5432}" DB_USER="${DB_USER:-postgres}"
export DB_PASSWORD="${DB_PASSWORD:-postgres}" DB_NAME=rolodex_browser_test
export PGPASSWORD="$DB_PASSWORD"
psql -q -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d postgres \
  -c "DROP DATABASE IF EXISTS $DB_NAME WITH (FORCE)" -c "CREATE DATABASE $DB_NAME" >/dev/null

cargo build --locked -p rolodex-api
server="${CARGO_TARGET_DIR:-target}/debug/server"
while IFS='=' read -r name value; do
  export "$name=$value"
done < <("$server" secrets)
export ENVIRONMENT=local LOG_LEVEL=warn WEB_DIR=apps/web/dist
export AUTH_REGISTRATION=open AUTH_RATE_LIMIT_PER_MINUTE=6000
exec "$server"
