#!/usr/bin/env bash
# Optional Linux integration test. Do not use a personal login collection.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
test_binary=$(cargo test --locked --test generation --no-run --message-format json |
  python3 -c 'import json,sys
for line in sys.stdin:
    event=json.loads(line)
    if event.get("executable") and event["target"]["name"]=="generation":
        print(event["executable"])')
test -x "$test_binary"
# TemporaryDirectory removes only the directory created for this invocation.
python3 - "$test_binary" <<'PY'
import os, subprocess, sys, tempfile
with tempfile.TemporaryDirectory(prefix="studio-keyring-") as home:
    env = {k:os.environ[k] for k in ("PATH", "LANG", "LD_LIBRARY_PATH") if k in os.environ}
    env.update(HOME=home, XDG_RUNTIME_DIR=home, XDG_DATA_HOME=home+"/data",
               XDG_CONFIG_HOME=home+"/config", XDG_CACHE_HOME=home+"/cache",
               GNOME_KEYRING_CONTROL=home+"/keyring", STUDIO_TEST_ISOLATED_VAULT="1")
    subprocess.run(["dbus-run-session","--","bash","-ec", """
        printf '%s' 'fixture-only' | gnome-keyring-daemon --unlock --components=secrets
        gnome-keyring-daemon --start --components=secrets
        "$1" isolated_secret_service_round_trip --exact --ignored
    ""","studio",sys.argv[1]], env=env, check=True)
PY
