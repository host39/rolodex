#!/usr/bin/env bash
# Follows docs/deployment-container.md with throwaway data: builds the image, starts deploy/compose.yml, then
# restores a backup into an empty database.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../deploy"
export COMPOSE_PROJECT_NAME=rolodex-test SERVER_PORT=3999
work="$(mktemp -d)"
[[ ! -e .env ]] || { echo "deploy/.env exists, so this is not a machine for tests" >&2; exit 1; }
trap 'docker compose logs server || true; docker compose down --volumes || true; rm -rf .env "$work"' EXIT

wait_until_ready() {
  curl --silent --show-error --fail --retry 30 --retry-delay 1 --retry-all-errors \
    "http://127.0.0.1:$SERVER_PORT/ready"
}
query() {
  docker compose exec -T postgres psql --username rolodex --dbname rolodex \
    --set ON_ERROR_STOP=1 --tuples-only --no-align "$@"
}

echo "DB_PASSWORD=$(openssl rand -hex 24)" > .env
echo "AUTH_SETUP_TOKEN=$(openssl rand -hex 24)" >> .env
echo "AUTH_PUBLIC_URL=http://127.0.0.1:$SERVER_PORT" >> .env
docker compose build server
docker compose run --rm --no-deps -T server secrets >> .env
docker compose up --detach
wait_until_ready
page="$(curl --silent --show-error --fail "http://127.0.0.1:$SERVER_PORT/")"
[[ "$page" == *"<title>Rolodex</title>"* ]]

query --command "
  INSERT INTO auth.users (created_at, updated_at, id, username, display_name, role)
  VALUES (now(), now(), gen_random_uuid(), 'ada', 'sealed name', 'user');
  INSERT INTO histories (user_id, revision) SELECT id, 1 FROM auth.users;
  INSERT INTO records (user_id, id, revision, kid, sealed)
  SELECT id, gen_random_uuid(), 1, 'key', 'sealed contact' FROM auth.users;
  INSERT INTO files (user_id, id, kid, content)
  SELECT id, gen_random_uuid(), 'key', '\\x00ff' FROM auth.users;
  INSERT INTO record_files (user_id, record_id, file_id)
  SELECT records.user_id, records.id, files.id FROM records JOIN files USING (user_id);"
rows="SELECT id, user_id, sealed FROM records; SELECT * FROM files; SELECT * FROM record_files; SELECT id FROM auth.users"
query --command "$rows" > "$work/before"
docker compose exec -T postgres pg_dump --username rolodex --format custom rolodex > "$work/backup"

docker compose down --volumes
docker compose up --detach --wait postgres
docker compose exec -T postgres pg_restore --username rolodex --dbname rolodex \
  --exit-on-error < "$work/backup"
query --command "UPDATE histories SET id = gen_random_uuid()"
docker compose up --detach
wait_until_ready
query --command "$rows" > "$work/after"
diff "$work/before" "$work/after"
[[ -s "$work/after" ]]
echo "The restored server has the same contacts."
