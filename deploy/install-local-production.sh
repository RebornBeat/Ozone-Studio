#!/usr/bin/env bash
# Install Ozone Studio on this machine at the established production path, /opt/ozone-studio (the same layout as the server, DEPLOY.md).
#   sudo deploy/install-local-production.sh <base data folder> <config.toml> [other data folder]
# [other data folder]: its tools are added by name to the installed copy (tools/sync/merge_tool_registry.py). Records are never file-copied.
# Copies only: the originals are never changed or removed. Refuses to run over an existing install or while a host is running.
# Build first:  tools/build_guarded.sh . build --release   and the pipelines (target/pipelines/release).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PREFIX="${PREFIX:-/opt/ozone-studio}"
BASE_DATA="${1:?the data folder that becomes the production store, e.g. $ROOT/zsei_data}"
CONFIG="${2:?the config.toml to install, e.g. $ROOT/target/release/config.toml}"
OWNER="${SUDO_USER:-$USER}"
[ -e "$PREFIX/zsei_data" ] && { echo "refused: $PREFIX/zsei_data exists; this never writes over a store" >&2; exit 1; }
pgrep -x ozone-studio >/dev/null && { echo "refused: a host is running; stop it so the store is copied at rest" >&2; exit 1; }
[ -x "$ROOT/target/release/ozone-studio" ] || { echo "refused: build the host first (target/release/ozone-studio)" >&2; exit 1; }
[ -d "$BASE_DATA/local" ] && [ -f "$CONFIG" ] || { echo "refused: '$BASE_DATA' is not a data folder, or '$CONFIG' is missing" >&2; exit 1; }
need=$(( $(du -sk "$BASE_DATA" | cut -f1) + 4*1024*1024 ))
have=$(df -Pk "$(dirname "$PREFIX")" | awk 'NR==2{print $4}')
[ "$have" -gt "$need" ] || { echo "refused: needs about $((need/1024/1024)) GB free, has $((have/1024/1024)) GB" >&2; exit 1; }
install -d -o "$OWNER" -g "$(id -gn "$OWNER")" -m 750 "$PREFIX" "$PREFIX/pipelines"
install -m 755 "$ROOT/target/release/ozone-studio" "$PREFIX/ozone-studio"
tar -C "$ROOT" --exclude=target --exclude=node_modules -cf - assets | tar -C "$PREFIX" -xf -
find "$ROOT/target/pipelines/release" -maxdepth 1 -type f -executable -exec cp {} "$PREFIX/pipelines/" \;
cp -a "$BASE_DATA" "$PREFIX/zsei_data"
install -m 600 "$CONFIG" "$PREFIX/config.toml"
if [ -n "${3:-}" ]; then python3 -I "$ROOT/tools/sync/merge_tool_registry.py" "$PREFIX/zsei_data" "$3" --write; fi
chown -R "$OWNER": "$PREFIX"
echo "installed at $PREFIX (owner $OWNER). Start it:  cd $PREFIX && ./ozone-studio"
echo "The originals are untouched. config.toml: check [general] data_dir = \"zsei_data\"."
