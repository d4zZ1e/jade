#!/bin/sh
# Operates only on the isolated project created for Phase 01 verification.
set -eu
project=${1:-iam-phase01-verify}
test "$project" = iam-phase01-verify || { echo 'only iam-phase01-verify is allowed' >&2; exit 2; }
database="iam_restore_verify_$(date +%Y%m%d%H%M%S)"
backup=$(mktemp "${TMPDIR:-/tmp}/iam-backup.XXXXXX")
created=false
cleanup() {
  if [ "$created" = true ]; then docker compose -p "$project" exec -T postgres dropdb -U iam_admin "$database"; fi
  rm -f "$backup"
  docker compose -p "$project" start api >/dev/null
}
trap cleanup EXIT
# Freeze the issuing process; the restored copy is never started as a server.
docker compose -p "$project" stop api
expected=$(docker compose -p "$project" exec -T postgres psql -U iam_admin -d iam -Atc 'SELECT count(*) FROM audit_events')
versions=$(docker compose -p "$project" exec -T postgres psql -U iam_admin -d iam -Atc 'SELECT count(*) FROM _sqlx_migrations WHERE success')
docker compose -p "$project" exec -T postgres pg_dump -U iam_admin -d iam -Fc > "$backup"
docker compose -p "$project" exec -T postgres createdb -U iam_admin "$database"
created=true
docker compose -p "$project" exec -T postgres pg_restore -U iam_admin -d "$database" --exit-on-error < "$backup"
actual=$(docker compose -p "$project" exec -T postgres psql -U iam_admin -d "$database" -Atc 'SELECT count(*) FROM audit_events')
test "$actual" = "$expected"
test "$(docker compose -p "$project" exec -T postgres psql -U iam_admin -d "$database" -Atc 'SELECT count(*) FROM _sqlx_migrations WHERE success')" = "$versions"
# Preserve owners/privileges: runtime must still lack DDL on restored tables.
test "$(docker compose -p "$project" exec -T postgres psql -U iam_admin -d "$database" -Atc "SELECT has_schema_privilege('iam_runtime','public','CREATE')")" = f
# Re-run the same embedded migrator on the restored copy, without exposing its secret.
docker compose -p "$project" run --rm --no-deps --entrypoint /bin/sh migrate -c 'export APP_DATABASE__URL="${APP_DATABASE__URL%/iam}/$1"; exec /usr/local/bin/api-server migrate up' restore "$database"
echo 'Backup/restore verified: schema, migration record, audit record count and runtime privileges preserved; no issuer started on restored copy.'
