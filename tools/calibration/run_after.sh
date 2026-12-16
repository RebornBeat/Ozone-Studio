#!/usr/bin/env bash
# QUEUE A STEP BEHIND ANOTHER (2026-12-15): long builds, sweeps and tests are run as background steps that write ONE result file, so they never compete for memory (this laptop has 7.6 GB; a -j3
# host check once killed the session) and a session can read the result once. usage:
#   tools/calibration/run_after.sh <wait_file> <wait_marker> <result_file> <command...>
# Waits until <wait_file> contains <wait_marker> (use `-` for no wait), runs <command> from the repo root with the guarded-build memory settings, writes its output to <result_file> and ends the file
# with the line `QUEUE DONE`. Start it with nohup ... &; read the result file once. Never kills anything and has no time limit (a slow local model is waited for).
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"; cd "$ROOT"
wait_file="$1"; marker="$2"; result="$3"; shift 3
if [ "$wait_file" != "-" ]; then until grep -q "$marker" "$wait_file" 2>/dev/null; do sleep 30; done; fi
export OZONE_BUILD_NEED_MB="${OZONE_BUILD_NEED_MB:-2000}" OZONE_BUILD_MAX_MB="${OZONE_BUILD_MAX_MB:-3200}"
{ echo "== started $(date +%T): $*"; "$@" 2>&1 | cut -c1-240; echo "== exit ${PIPESTATUS[0]} $(date +%T)"; echo "QUEUE DONE"; } > "$result"
