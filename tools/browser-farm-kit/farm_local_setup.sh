#!/usr/bin/env bash
# farm_local_setup.sh: install and start a LOCAL Browser-Farm on this machine, for any project that uses tools/browser-farm-kit. FOR THE OPERATOR TO READ AND RUN. An agent does not run it (it needs sudo and downloads packages).
#   bash tools/browser-farm-kit/farm_local_setup.sh            shows the plan, asks, then does it
#   bash tools/browser-farm-kit/farm_local_setup.sh --start    only start the farm (after a reboot)
#   bash tools/browser-farm-kit/farm_local_setup.sh --stop
#   bash tools/browser-farm-kit/farm_local_setup.sh --restart [--new-key]   stop and start again; the farm KEEPS its key (default) or makes a new one with --new-key (clients then need the new key)     only stop it
#   bash tools/browser-farm-kit/farm_local_setup.sh --status
#   bash tools/browser-farm-kit/farm_local_setup.sh --save-key   (only for an OLD farm that prints its key in the log) copy it into ~/.browser-farm/api_key (mode 600). A patched farm keeps its own key file there.
#   bash tools/browser-farm-kit/farm_local_setup.sh --show-key   print that key to YOUR terminal (to paste into the client); nothing else ever prints it
# KEY: the patched farm (Browser-Farm server/src/api_key.py) keeps ONE key in ~/.browser-farm/api_key (mode 600), checks it on every endpoint and websocket, and reuses it on restart (--key-mode keep, the default; --new-key replaces it).
# The old farm made a new random key every start and never checked it. The farm is run from the source tree (no rebuild, no download) when that source has api_key.py; set FARM_FROM_SOURCE=0 to use the installed wheel.
# What it touches: apt packages (postgresql, libpq-dev, x11-utils, ffmpeg, fonts), one PostgreSQL role+database, a Python venv and the farm's own wheel, Playwright's Chromium (a download of about 150 MB)
# if the cached one does not match, and the folder ~/.browser-farm (mode 700). Nothing is written inside the Ozone-Studio repo. The database password is generated here, kept in ~/.browser-farm/.env (mode 600) and never printed.
# SECURITY: the farm's HTTP API accepts unauthenticated calls (the farm teardown), so it is ALWAYS started bound to 127.0.0.1, never 0.0.0.0. Do not change that without fixing the farm's auth first.
# Written 2026-12-24, UNRUN.
set -euo pipefail

HOME_DIR="$HOME/.browser-farm"
VENV="$HOME_DIR/venv"
ENVF="$HOME_DIR/.env"
LOG="$HOME_DIR/farm.log"
PIDF="$HOME_DIR/farm.pid"
PORT="${PORT:-8080}"
FARM_SRC="${FARM_SRC:-$HOME/Projects/Browser-Farm/server}"
DB="browser_farm_db"; DBUSER="browser_farm_user"

say() { printf '\n== %s\n' "$*"; }
need_cmd() { command -v "$1" >/dev/null 2>&1; }

save_key() {
  if [ -f "$FARM_SRC/src/api_key.py" ] && [ "${FARM_FROM_SOURCE:-1}" = "1" ]; then
    [ -f "$HOME_DIR/api_key" ] && echo "the patched farm keeps its own key in $HOME_DIR/api_key (mode 600)" || echo "no key file yet: start the farm first"
    return 0
  fi
  # the farm prints "API Key: bf_..." when it starts; keep the LATEST one in a private file, never echoed
  [ -f "$LOG" ] || { echo "no farm log yet"; return 1; }
  local k; k="$(grep -a "API Key:" "$LOG" | tail -1 | sed -E 's/.*API Key: *//' | tr -d '[:space:]')"
  [ -n "$k" ] || { echo "the farm log has no API key line yet"; return 1; }
  ( umask 077; printf '%s\n' "$k" > "$HOME_DIR/api_key" )
  chmod 600 "$HOME_DIR/api_key"
  echo "saved the farm's current key to $HOME_DIR/api_key (mode 600; not printed)"
}

farm_up() { curl -s -m2 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/health" 2>/dev/null || true; }

KEY_MODE="keep"
run_farm() {
  if [ "${FARM_FROM_SOURCE:-1}" = "1" ] && [ -f "$FARM_SRC/src/api_key.py" ]; then
    mkdir -p "$HOME_DIR/src_shim"; ln -sfn "$FARM_SRC/src" "$HOME_DIR/src_shim/browser_farm"
    ( cd "$HOME_DIR" && PYTHONPATH="$HOME_DIR/src_shim" setsid nohup "$VENV/bin/python" -m browser_farm.server --host 127.0.0.1 --port "$PORT" --key-mode "$KEY_MODE" >> "$LOG" 2>&1 & echo $! > "$PIDF" )
  else
    ( cd "$HOME_DIR" && setsid nohup "$VENV/bin/browser-farm" --host 127.0.0.1 --port "$PORT" >> "$LOG" 2>&1 & echo $! > "$PIDF" )
  fi
}

start_farm() {
  [ -f "$ENVF" ] || { echo "no $ENVF: run the full setup first"; exit 1; }
  if [ "$(farm_up)" = "200" ]; then echo "farm already answering on 127.0.0.1:$PORT"; return; fi
  mkdir -p "$HOME_DIR"
  set -a; . "$ENVF"; set +a
  run_farm
  for i in $(seq 1 40); do sleep 2; [ "$(farm_up)" = "200" ] && { farm_pid > "$PIDF"; echo "farm up on 127.0.0.1:$PORT (pid $(cat "$PIDF"))"; save_key || true; return; }; done
  echo "the farm did not answer within 80 s; last log lines:"; tail -15 "$LOG" | sed -E 's/(postgresql[^ ]*:\/\/)[^ ]*/\1<hidden>/'; exit 1
}

# The farm's real pid is the process LISTENING on its port: the pid recorded at launch is the wrapper's (setsid forks), and signalling that left the farm running (found 2026-12-25).
farm_pid() {
  ss -ltnp "sport = :$PORT" 2>/dev/null | grep -o 'pid=[0-9]*' | head -1 | cut -d= -f2
}

stop_farm() {
  local pid; pid="$(farm_pid)"
  if [ -z "$pid" ]; then echo "nothing is listening on 127.0.0.1:$PORT"; rm -f "$PIDF"; return 0; fi
  local name; name="$(cat /proc/$pid/comm 2>/dev/null)"
  case "$name" in browser-farm|python*|python3*) ;; *) echo "the process on port $PORT is '$name', not a farm: not touching it"; return 1 ;; esac
  kill "$pid" && echo "stopping farm pid $pid (it closes its browsers first; this can take a minute or two)"
  for i in $(seq 1 60); do kill -0 "$pid" 2>/dev/null || { echo "farm stopped after ~$((i*3))s"; rm -f "$PIDF"; return 0; }; sleep 3; done
  echo "the farm is still shutting down after 3 minutes (pid $pid): not forcing it; check again with --status"; return 1
}

for a in "$@"; do case "$a" in --new-key) KEY_MODE="new" ;; --keep-key) KEY_MODE="keep" ;; esac; done
case "${1:-}" in
  --start)  start_farm; exit 0 ;;
  --restart) stop_farm || exit 1; sleep 2; start_farm; exit 0 ;;
  --stop)   stop_farm; exit 0 ;;
  --save-key) save_key; exit $? ;;
  --show-key) [ -f "$HOME_DIR/api_key" ] && cat "$HOME_DIR/api_key" || { echo "no saved key: run --save-key first"; exit 1; }; exit 0 ;;
  --status) echo "health http=$(farm_up) on 127.0.0.1:$PORT"; ss -ltn 2>/dev/null | grep ":$PORT " || echo "nothing listening on $PORT"; exit 0 ;;
esac

say "PLAN"
cat <<EOF
 1. apt install (only what is missing): postgresql postgresql-contrib libpq-dev x11-utils ffmpeg fonts-liberation fonts-noto-color-emoji   [sudo]
 2. PostgreSQL: create role $DBUSER and database $DB with a random password kept in $ENVF (mode 600)                                   [sudo -u postgres]
 3. Python venv in $VENV and the farm's own wheel from $FARM_SRC/dist (its dependencies come from PyPI)
 4. Playwright Chromium: 'playwright install chromium' only if the cached browser does not match
 5. start the farm bound to 127.0.0.1:$PORT, log in $LOG
Disk free on /home: $(df -h "$HOME" | awk 'NR==2{print $4}')   (about 1.5 GB needed; the disk was 99% full on 2026-12-24)
EOF
read -r -p "Proceed? [y/N] " ans; [ "$ans" = "y" ] || { echo "nothing done"; exit 0; }

say "1/5 system packages"
missing=()
for p in postgresql postgresql-contrib libpq-dev x11-utils ffmpeg fonts-liberation fonts-noto-color-emoji; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
need_cmd Xvfb || missing+=("xvfb")
if [ ${#missing[@]} -gt 0 ]; then sudo apt-get install -y "${missing[@]}"; else echo "all present"; fi
sudo systemctl enable --now postgresql >/dev/null 2>&1 || sudo service postgresql start

say "2/5 database"
mkdir -p "$HOME_DIR"; chmod 700 "$HOME_DIR"
if [ ! -f "$ENVF" ]; then
  PW="$(python3 -c 'import secrets; print(secrets.token_urlsafe(24))')"
  ( umask 077; printf 'DATABASE_URL="postgresql+asyncpg://%s:%s@127.0.0.1/%s"\nPORT=%s\n' "$DBUSER" "$PW" "$DB" "$PORT" > "$ENVF" )
  sudo -u postgres psql -v ON_ERROR_STOP=1 -c "CREATE ROLE $DBUSER LOGIN PASSWORD '$PW';" -c "CREATE DATABASE $DB OWNER $DBUSER;" >/dev/null
  unset PW
  echo "created role and database; credentials are in $ENVF (not printed)"
else
  echo "$ENVF already exists: keeping it (role and database assumed to exist)"
fi
chmod 600 "$ENVF"

say "3/5 python venv and the farm wheel"
[ -d "$VENV" ] || python3 -m venv "$VENV"
WHEEL="$(ls -1 "$FARM_SRC"/dist/browser_farm-*-py3-none-any.whl | sort -V | tail -1)"
echo "wheel: $WHEEL"
"$VENV/bin/pip" install --upgrade pip >/dev/null
"$VENV/bin/pip" install "$WHEEL"

say "4/5 playwright browser"
if "$VENV/bin/python" - <<'PYEOF'
import sys
from playwright.sync_api import sync_playwright
try:
    with sync_playwright() as p:
        b = p.chromium.launch(args=["--no-sandbox"]); b.close()
    sys.exit(0)
except Exception as e:
    print("bundled chromium not usable yet:", str(e)[:120]); sys.exit(1)
PYEOF
then echo "chromium works"; else "$VENV/bin/playwright" install chromium; fi

say "5/5 start"
start_farm
echo
echo "Done. Next: register your project(s) and create the Command Center:"
echo "  python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py --register-from <project>/project.json"
echo "  python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py            (dry run)   then   --apply --start"
echo "Stop later with:  bash tools/browser-farm-kit/farm_local_setup.sh --stop"
