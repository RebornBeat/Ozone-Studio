#!/usr/bin/env bash
# The check a release must pass BEFORE it is published (2026-12-15): unpack the tarball into an EMPTY folder, run `doctor` with a fresh config whose data folder is
# absolute, start the host from that folder, reach /health, count the pipelines and the tools it found, stop it. Used by CI and locally:
#   scripts/release-check.sh dist/ozone-studio-<ver>-linux-x64.tar.gz
set -euo pipefail
TARBALL="${1:?usage: release-check.sh <tarball>}"
WORK="$(mktemp -d)"; trap 'kill "${PID:-0}" 2>/dev/null || true; rm -rf "$WORK"' EXIT
tar -xzf "$TARBALL" -C "$WORK"
DIR="$(echo "$WORK"/ozone-studio-*)"
[ -x "$DIR/ozone-studio" ] || { echo "FAIL no host binary in the tarball" >&2; exit 1; }
for need in assets pipelines tools config.example.toml VERSION ozone-studio.service DEPLOY.md; do [ -e "$DIR/$need" ] || { echo "FAIL the tarball lacks $need" >&2; exit 1; }; done
[ -z "$(find "$DIR" -name config.toml -o -name zsei_data | head -1)" ] || { echo "FAIL the tarball holds a config.toml or a data folder" >&2; exit 1; }
PORT="${OZONE_CHECK_PORT:-50951}"
sed -e "s|^data_dir = .*|data_dir = \"$WORK/data\"|" "$DIR/config.example.toml" > "$DIR/config.toml"
# a check never reaches other machines: no peer traffic, no bootstrap
sed -i -e 's|^enable_p2p = .*|enable_p2p = false|' -e 's|^enable_mdns = .*|enable_mdns = false|' "$DIR/config.toml"
cd "$DIR"
./ozone-studio doctor --config "$DIR/config.toml"
./ozone-studio serve --config "$DIR/config.toml" --port "$PORT" --data-dir "$WORK/data" > "$WORK/host.log" 2>&1 & PID=$!
for i in $(seq 1 60); do curl -fsS "http://127.0.0.1:$PORT/health" >/dev/null 2>&1 && break; sleep 1; done
curl -fsS "http://127.0.0.1:$PORT/health" || { echo "FAIL /health unreachable; host log:" >&2; tail -30 "$WORK/host.log" >&2; exit 1; }
echo; echo "OK: $(ls "$DIR/pipelines" | wc -l) pipelines, $(find "$DIR/tools" -name '*.mjs' | wc -l) tool scripts, host answers /health from an empty folder"
