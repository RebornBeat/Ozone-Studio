#!/usr/bin/env bash
# Package a deployable Ozone Studio release for Linux x64 (2026-12-15: one staged layout feeds BOTH the tarball and the desktop shell).
#   dist/stage/                               the installed layout (what /opt/ozone-studio holds; what the desktop app carries in its resources)
#   dist/ozone-studio-<version>-linux-x64.tar.gz   the same layout, versioned folder, for the headless / VPS install
#   dist/SHA256SUMS                           checksums of every release file (the AppImage / .deb are added by the CI after the desktop build)
# Contents: the host binary (host + full CLI), config.example.toml, assets/, pipelines/ (target/pipelines/release: build them first, a fresh clone needs
# OZONE_BUILD_ALL=1 scripts/build-pipelines.sh), tools/ (the git-TRACKED tool sources only: virtual environments, model weights and data are never
# packaged, they are set up on the machine), the systemd unit, the deploy notes, VERSION.
# NEVER packaged: config.toml (holds keys), zsei_data (live data), anything a secret scan flags.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VER="$(grep -m1 '^version' "$ROOT/Cargo.toml" | cut -d'"' -f2)"
OUT="$ROOT/dist"
NAME="ozone-studio-${VER}-linux-x64"
STAGE="$OUT/stage"
VERDIR="$OUT/$NAME"

[ -x "$ROOT/target/release/ozone-studio" ] || { echo "build the host first: cargo build --release" >&2; exit 1; }
n_pipes="$(find "$ROOT/target/pipelines/release" -maxdepth 1 -type f -executable 2>/dev/null | wc -l)"
[ "$n_pipes" -gt 0 ] || { echo "no pipeline binaries in target/pipelines/release: OZONE_BUILD_ALL=1 scripts/build-pipelines.sh" >&2; exit 1; }

rm -rf "$STAGE" "$VERDIR"
mkdir -p "$STAGE/pipelines"
cp "$ROOT/target/release/ozone-studio" "$STAGE/"
cp "$ROOT/config.example.toml" "$STAGE/"
# assets (beside the binary = the installed layout the host resolves), without build folders and without any live data
tar -C "$ROOT" --exclude=target --exclude=node_modules --exclude=zsei_data --exclude=config.toml -cf - assets | tar -C "$STAGE" -xf -
# the pipeline executables the host spawns (<binary dir>/pipelines/<name>)
find "$ROOT/target/pipelines/release" -maxdepth 1 -type f -executable -exec cp {} "$STAGE/pipelines/" \;
# the tool servers: tracked sources only (git knows what is source: 4.9 MB of the 14 GB that sit in tools/ on a developer machine)
if git -C "$ROOT" rev-parse --git-dir >/dev/null 2>&1; then
  git -C "$ROOT" ls-files -z tools | tar -C "$ROOT" --null -T - -cf - | tar -C "$STAGE" -xf -
else
  tar -C "$ROOT" --exclude=.venv --exclude=node_modules --exclude=__pycache__ --exclude='*.pyc' -cf - tools | tar -C "$STAGE" -xf -
fi
cp "$ROOT/deploy/ozone-studio.service" "$ROOT/deploy/DEPLOY.md" "$STAGE/"
cp "$ROOT/LICENSE" "$STAGE/" 2>/dev/null || true
echo "$VER" > "$STAGE/VERSION"

# refuse to ship a key or a live config
if find "$STAGE" -name config.toml -o -name '*.key' -o -name 'device_key*' -o -name zsei_data | grep -q .; then
  echo "refused: the stage holds a config.toml / key / data folder:" >&2; find "$STAGE" -name config.toml -o -name '*.key' -o -name 'device_key*' -o -name zsei_data >&2; exit 1
fi
# every tracked file as it is now (the stage is made only of tracked sources plus build output; a flagged key stops the release)
if [ -f "$ROOT/tools/secret-scan/scan.mjs" ] && command -v node >/dev/null; then (cd "$ROOT" && node tools/secret-scan/scan.mjs --tree) || { echo "refused: the secret scan flagged a tracked file" >&2; exit 1; }; fi

cp -a "$STAGE" "$VERDIR"
tar -czf "$OUT/$NAME.tar.gz" -C "$OUT" "$NAME"
rm -rf "$VERDIR"
( cd "$OUT" && sha256sum "$NAME.tar.gz" > SHA256SUMS )
echo "packaged: $OUT/$NAME.tar.gz ($(du -h "$OUT/$NAME.tar.gz" | cut -f1)), $n_pipes pipelines, stage at $STAGE"
