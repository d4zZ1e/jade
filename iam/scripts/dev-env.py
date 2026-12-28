"""Generate local Compose credentials without displaying them. Never overwrites."""
import os
from pathlib import Path
import secrets
import sys
if len(sys.argv) != 2 or not sys.argv[1].isascii() or not sys.argv[1].isdigit() or not 0 <= int(sys.argv[1]) <= 1023:
    raise SystemExit("usage: python3 scripts/dev-env.py <unique-worker-id-0..1023>")
values = {
    key: secrets.token_urlsafe(32)
    for key in (
        "IAM_ADMIN_PASSWORD",
        "IAM_MIGRATOR_PASSWORD",
        "IAM_RUNTIME_PASSWORD",
        "APP_AUTH__JWT_SECRET",
    )
}
values["APP_SNOWFLAKE__WORKER_ID"] = str(int(sys.argv[1]))
fd = os.open(Path(".env"), os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
with os.fdopen(fd, "w") as stream:
    stream.write("".join(f"{key}={value}\n" for key, value in values.items()))
print("Created local .env with mode 0600; secrets were not printed.")
