#!/usr/bin/env bash
# One pipeline crate: build under the memory guard (retrying while it refuses for lack of memory, never overriding it), insist that cargo REALLY compiled the crate
# (a build that compiled nothing verifies nothing), install the binary into the LIVE folder at once (temp name + atomic rename) and compare hashes.
# usage: tools/build_install_pipeline.sh <crate path under assets/pipelines, e.g. modalities/depth>
# (2026-12-30: replaces the separate staging/promotion step; target/pipelines_stage is only the warm dependency cache.)
set -u
P="$(cd "$(dirname "$0")/.." && pwd)"
cd "$P"
export CARGO_TARGET_DIR="$P/target/pipelines_stage"
c="$1"; n=$(basename "$c")
mkdir -p "$P/target/build_logs"
LOG="$P/target/build_logs/pipeline_${n}_$(date -u +%Y%m%dT%H%M%S).log"
t0=$(date +%s); rc=1
for try in $(seq 1 80); do
  t0=$(date +%s)
  tools/build_guarded.sh "assets/pipelines/$c" build --release --offline --locked -v > "$LOG" 2>&1; rc=$?
  if head -c 80 "$LOG" | grep -q "BUILD REFUSED"; then sleep 30; continue; fi
  break
done
secs=$(( $(date +%s) - t0 ))
if [ "$rc" != 0 ]; then echo "FAIL $n rc=$rc ${secs}s (log $LOG)"; exit 1; fi
if ! grep -q -E "Compiling .*assets/pipelines/$c\)" "$LOG"; then echo "NOT-COMPILED $n: cargo compiled nothing for this crate (log $LOG)"; exit 2; fi
src="$CARGO_TARGET_DIR/release/$n"
[ -x "$src" ] || { echo "NO-BINARY $n at $src"; exit 3; }
live="$P/target/pipelines/release/$n"
install -m 755 "$src" "$live.tmp-install" && mv -f "$live.tmp-install" "$live" || { echo "INSTALL-FAILED $n"; exit 4; }
a=$(sha256sum "$src" | cut -d' ' -f1); b=$(sha256sum "$live" | cut -d' ' -f1)
if [ "$a" = "$b" ]; then echo "OK $n built ${secs}s, installed into live, hash identical (${a:0:12})"; else echo "MISMATCH $n"; exit 5; fi
