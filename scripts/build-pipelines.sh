#!/usr/bin/env bash
# Build every pipeline that already has a release binary into one shared target
# dir. One job at a time caps peak RAM; shared deps (tokio, serde, ...) compile once.
# Without OZONE_BUILD_ALL=1 only pipelines that already have a shared release binary are rebuilt (see the gate below).
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CARGO_TARGET_DIR="$ROOT/target/pipelines"
# One job at a time by default (a 7.6 GB machine was OOM-killed at -j3); CI with more memory sets OZONE_BUILD_JOBS.
export CARGO_BUILD_JOBS="${OZONE_BUILD_JOBS:-1}"
ok=0
fail=0
for dir in "$ROOT"/assets/pipelines/*/*/; do
  dir="${dir%/}"
  name="$(basename "$dir")"
  [ -f "$dir/Cargo.toml" ] || continue
  # SHARED-BINARY GATE (2026-10-14): previously gated on the per-pipeline
  # LOCAL target binary — which the storage cleanup deleted (15GB of
  # duplicated local targets), making this script skip every pipeline. The
  # canonical artifact location is the shared target dir (the executor's
  # first search candidate); gate on that.
  # NEW pipelines (no shared binary yet) are opt-in by name so they get their
  # FIRST build: OZONE_BUILD_NEW="uidocument" scripts/build-pipelines.sh
  # (2026-10-31: pipeline 127). Space-separated; exact names only.
  # A FRESH CHECKOUT (CI, a downloader building from source) has no shared binary yet, so the gate above would skip EVERY pipeline ("built=0"): the host build
  # (cargo build --release) does not build pipelines either, they are separate workspace roots. OZONE_BUILD_ALL=1 builds every pipeline crate (2026-12-15).
  if [ "${OZONE_BUILD_ALL:-}" != "1" ]; then
  case " ${OZONE_BUILD_NEW:-} " in
    *" $name "*) ;;
    *) [ -f "$CARGO_TARGET_DIR/release/$name" ] || continue ;;
  esac
  fi
  if cargo build --release --manifest-path "$dir/Cargo.toml"; then
    ok=$((ok + 1))
    echo "OK   $name"
  else
    fail=$((fail + 1))
    echo "FAIL $name"
  fi
done
echo "built=$ok failed=$fail"
[ "$fail" -eq 0 ] || exit 1
[ "$ok" -gt 0 ] || { echo "built=0: nothing was built (a fresh checkout needs OZONE_BUILD_ALL=1)"; exit 1; }
