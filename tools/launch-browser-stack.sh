#!/usr/bin/env bash
# NOTE 2026-12-30 (claude-code): the host's MCP supervisor (src/mcp_supervisor.rs) now starts any registered tool server on its first call, so this launcher is
# only needed to pre-start servers or to give them environment the supervisor does not pass. farm-mcp (formerly browser-farm-mcp; the path below is its forwarding entry, which is what the host's supervisor starts) can take its farm from
# <data_dir>/tool_settings/farm-mcp.json instead (see tools/farm-mcp/README.md). It also starts android-mcp: read before running. Behaviour unchanged.
# Browser stack launcher (2026-10-29, zcode, operator greenlight).
# Starts browser-mcp + browser-farm-mcp DETACHED (setsid) so they survive
# agent sessions; logs live with the host's data dir. Idempotent: kills any
# previous instance first. Run from anywhere:
#   bash tools/launch-browser-stack.sh
# browser-mcp :3280 — allowlist localhost, eval ON (UI session injection),
#                     no-sandbox opt-in (AppArmor userns restriction on this box)
# browser-farm-mcp :3281 — LOCKED until a farm is configured (OZONE_FARM_URL +
#                     OZONE_FARM_API_KEY_FILE); on the EU VPS run it configured.
# After starting, register tools into the host registry (persisted):
#   node /home/rebornbeat/Projects/Ozone-Studio/tools/register-browser-tools.mjs all
set -u
R="$(cd "$(dirname "$0")/.." && pwd)"
L="$R/target/release/zsei_data/logs"
mkdir -p "$L"

pkill -f "tools/browser-mcp/server.mjs" 2>/dev/null
pkill -f "tools/browser-farm-mcp/server.mjs" 2>/dev/null
pkill -f "tools/agent-mcp/server.mjs" 2>/dev/null
sleep 1

cd "$R"
setsid nohup env OZONE_BROWSER_ALLOW_HOSTS=localhost \
  OZONE_BROWSER_ALLOW_GLOBALS=OZONE_HOST_URL \
  OZONE_BROWSER_ALLOW_EVAL=1 \
  OZONE_BROWSER_NO_SANDBOX=1 \
  OZONE_BROWSER_PORT=3280 \
  node "$R/tools/browser-mcp/server.mjs" >> "$L/browser-mcp.log" 2>&1 &

setsid nohup env OZONE_FARM_PORT=3281 \
  node "$R/tools/browser-farm-mcp/server.mjs" >> "$L/browser-farm-mcp.log" 2>&1 &

sleep 2
echo "browser-mcp:   $(curl -s -m3 localhost:3280/status | head -c 120)"
echo "farm-mcp:      $(curl -s -m3 localhost:3281/status | head -c 120)"

# android-mcp (adb at ~/Android/platform-tools). Shell is LOCKED unless OZONE_ANDROID_SHELL_ALLOW is set;
# emulator control needs OZONE_ANDROID_ALLOW_EMULATOR=1. Read-only allowlist below = safe inspection verbs.
R=/home/rebornbeat/Projects/Ozone-Studio
setsid nohup env ANDROID_HOME= OZONE_ADB=$HOME/Android/platform-tools/adb OZONE_ANDROID_PORT=3277 \
  OZONE_ANDROID_SHELL_ALLOW=getprop,ls,id,df,uname,ps,logcat,dumpsys,wm,ip \
  node $R/tools/android-mcp/server.mjs >> $R/target/release/zsei_data/logs/android-mcp.log 2>&1 &
