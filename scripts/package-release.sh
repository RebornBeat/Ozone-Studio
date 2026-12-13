#!/usr/bin/env bash
# Package a deployable Ozone Studio release for Ubuntu x64:
#   dist/ozone-studio-<version>-linux-x64.tar.gz
# Contains: the host binary (host + full CLI), config.example.toml, assets/,
# pipelines/ (the release executables of target/pipelines/release: build them
# first with scripts/build-pipelines.sh), the systemd unit and the deploy README.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VER="$(grep -m1 '^version' "$ROOT/Cargo.toml" | cut -d'"' -f2)"
OUT="$ROOT/dist"
NAME="ozone-studio-${VER}-linux-x64"
STAGE="$OUT/$NAME"

mkdir -p "$STAGE"
cp "$ROOT/target/release/ozone-studio" "$STAGE/"
# NEVER fall back to config.toml: it holds API keys, and a package is made to be copied elsewhere.
cp "$ROOT/config.example.toml" "$STAGE/"
# assets (beside the binary = the installed layout the host resolves), without build folders
tar -C "$ROOT" --exclude=target --exclude=node_modules -cf - assets | tar -C "$STAGE" -xf -
# the pipeline executables the host spawns (<binary dir>/pipelines/<name>)
mkdir -p "$STAGE/pipelines"
find "$ROOT/target/pipelines/release" -maxdepth 1 -type f -executable -exec cp {} "$STAGE/pipelines/" \;
cp "$ROOT/deploy/ozone-studio.service" "$STAGE/"
cp "$ROOT/deploy/DEPLOY.md" "$STAGE/"
tar -czf "$OUT/$NAME.tar.gz" -C "$OUT" "$NAME"
echo "packaged: $OUT/$NAME.tar.gz ($(du -h "$OUT/$NAME.tar.gz" | cut -f1))"
