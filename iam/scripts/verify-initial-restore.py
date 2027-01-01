"""Exercise pre-initialization recovery in the disposable test container only.

Requires scripts/test-db.sh, DATABASE_URL for that container, sqlx-cli and the
freshly built iam-api:initialization-verify image. Never starts an issuer.
"""
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time
from urllib.parse import urlsplit, urlunsplit


def run(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


container = "iam-phase01-test-db"
base = urlsplit(os.environ["DATABASE_URL"])
if (base.hostname, base.port, base.username, base.path) != (
    "127.0.0.1", 55439, "iam_test", "/iam_test"
):
    raise SystemExit("requires the disposable project test database URL")
label = subprocess.check_output([
    "docker", "inspect", "--format", '{{ index .Config.Labels "iam.phase01" }}', container
], text=True).strip()
if label != "test":
    raise SystemExit("test container label required")
prefix = "iam_initial_restore_" + str(time.time_ns())
source, restored = prefix + "_source", prefix + "_restored"
created = []


def sql(database, statement):
    return subprocess.check_output([
        "docker", "exec", container, "psql", "-X", "-v", "ON_ERROR_STOP=1",
        "-U", "iam_test", "-d", database, "-Atc", statement
    ], text=True).strip()


def image_migrate(database, *command, success=True):
    host_url = urlunsplit(base._replace(path="/" + database))
    # The one-shot image shares only the disposable database network namespace.
    image_url = host_url.replace("127.0.0.1:55439", "127.0.0.1:5432")
    env = dict(os.environ, APP_DATABASE__URL=image_url)
    env.pop("APP_SNOWFLAKE__WORKER_ID", None)
    env.pop("APP_AUTH__JWT_SECRET", None)
    result = subprocess.run([
        "docker", "run", "--rm", "--network", "container:" + container,
        "--env", "APP_DATABASE__URL", "iam-api:initialization-verify", "migrate", *command
    ], env=env, capture_output=True)
    if (result.returncode == 0) != success:
        raise RuntimeError("restore migration outcome did not match expected result")
    return result


try:
    for database in (source, restored):
        run(["docker", "exec", container, "createdb", "-U", "iam_test", database])
        created.append(database)
    env = dict(os.environ, DATABASE_URL=urlunsplit(base._replace(path="/" + source)))
    with tempfile.TemporaryDirectory() as historical_dir:
        for path in sorted(Path("migrations").glob("*.sql")):
            match = re.match(r"^(\d+)_", path.name)
            if match and int(match.group(1)) <= 202612290001:
                (Path(historical_dir) / path.name).symlink_to(path.resolve())
        run([
            "cargo", "sqlx", "migrate", "run", "--source", historical_dir,
            "--no-dotenv", "--target-version", "202612290001"
        ], env=env, stdout=subprocess.DEVNULL)
        sql(source, "INSERT INTO audit_events(id,request_id,actor_type,action,resource_type,result) VALUES(9001,'0190f5b2-3c4d-7e5f-8a6b-7c8d9e0f1a2b','system','fixture.pre_initial','fixture','success')")
        metadata_sql = "SELECT version || ':' || encode(checksum,'hex') || ':' || success::text FROM _sqlx_migrations ORDER BY version"
        metadata = sql(source, metadata_sql)
        owners_sql = "SELECT tablename || ':' || tableowner FROM pg_tables WHERE schemaname='public' ORDER BY tablename"
        owners = sql(source, owners_sql)
        with tempfile.TemporaryFile() as backup:
            run(["docker", "exec", container, "pg_dump", "-U", "iam_test", "-d", source, "-Fc"], stdout=backup)
            backup.seek(0)
            run(["docker", "exec", "-i", container, "pg_restore", "-U", "iam_test", "-d", restored, "--exit-on-error"], stdin=backup)
        assert sql(restored, metadata_sql) == metadata
        assert sql(restored, owners_sql) == owners
        assert sql(restored, "SELECT count(*) FROM audit_events WHERE action='fixture.pre_initial'") == "1"
        assert sql(restored, "SELECT count(*) FROM _sqlx_migrations WHERE success") == "6"
        image_migrate(restored, "up")
        assert sql(restored, "SELECT count(*) FROM _sqlx_migrations WHERE success") == "8"
        assert sql(restored, "SELECT count(*) FROM audit_events") == "75"
        assert sql(restored, "SELECT count(*) FROM user_credentials") == "0"
        latest = sql(restored, metadata_sql)
        image_migrate(restored, "down", "--steps", "1", success=False)
        image_migrate(restored, "up")
        assert sql(restored, metadata_sql) == latest
        assert sql(restored, "SELECT count(*) FROM audit_events") == "75"
        assert sql(source, metadata_sql) == metadata
        print("Pre-initialization backup/restore passed: historical metadata/owners/audit preserved; matching image applied data once, retained no credentials and rejected irreversible down.")
finally:
    for database in reversed(created):
        run(["docker", "exec", container, "dropdb", "-U", "iam_test", database])
