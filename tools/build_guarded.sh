#!/usr/bin/env bash
# K21 (written 2026-11-25, EDITED — not run): GUARDED cargo — the OOM finding (a -j3 host check killed the session on this 7.6 GB laptop). Refuses to start when memory is short, then runs ONE job under a hard memory cap.
# Usage: build_guarded.sh <crate dir> <cargo args…>        e.g. build_guarded.sh assets/pipelines/modalities/eeg check
# Env: OZONE_BUILD_NEED_MB (default 4096: free memory required to start), OZONE_BUILD_MAX_MB (default 3500: hard cap for the build, swap disabled so it is killed instead of thrashing the session).
set -euo pipefail
dir="${1:?crate dir}"; shift; here="$(cd "$(dirname "$0")" && pwd)"; need="${OZONE_BUILD_NEED_MB:-4096}"; cap="${OZONE_BUILD_MAX_MB:-3500}"
verdict="$(node -e "import('$here/security-mcp/hardware_health.mjs').then(async m=>{const o=await m.handle('build_guard',{need_mb:$need});console.log(JSON.stringify(o));process.exit(o.ok?0:3)})" )" || { echo "BUILD REFUSED: $verdict" >&2; exit 3; }
echo "build_guard: $verdict"
cd "$dir"; sub="$1"; shift
if command -v systemd-run >/dev/null 2>&1; then exec systemd-run --user --scope -q -p MemoryMax="${cap}M" -p MemorySwapMax=0 cargo "$sub" -j1 "$@"; else echo "systemd-run unavailable: running cargo -j1 WITHOUT a memory cap" >&2; exec cargo "$sub" -j1 "$@"; fi
