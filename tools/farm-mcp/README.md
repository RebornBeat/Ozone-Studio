# farm-mcp — Ozone as commander of a worker farm (Pattern B bridge)

**Renamed 2026-12-30** from `browser-farm-mcp`. It commands any *farm environment*, i.e. anything that speaks the farm's small HTTP contract (profiles, start/pause/stop, shared state), not only Browser-Farm.
Port (3281), tool names (`farm_*`) and registry rows are unchanged. `tools/browser-farm-mcp/server.mjs` is now a one-line forwarding entry because the host's MCP supervisor starts the server by that
directory name (`src/mcp_supervisor.rs`, a host file this work does not edit). Design and the second environment: `docs/FARM_NATIVE_BREAKDOWN_2026-12-30.md`.

Browser-Farm (`~/Projects/Browser-Farm`, FastAPI + Playwright + PostgreSQL + Xvfb; external and standalone, never edited here) runs many isolated
browser profiles and has a singleton **COMMAND_CENTER** profile that coordinates the others through a
shared-state API. This MCP is the hook that lets Ozone-Studio sit above it. The Command Center itself is its own tool now: `tools/farm-cc/`. Doctrine, protocol and
assessment: `docs/BROWSER_AUTOMATION_GUIDE.md`.

Tools: `farm_status farm_profiles farm_profile farm_profile_start|pause|stop farm_navigate
farm_screenshot farm_metrics farm_state_get farm_state_set farm_command farm_result`.

**Deliberately not exposed:** script create/run (= arbitrary code on the farm), the account vault, proxy
registration/credentials, profile delete. Do those in the Browser-Farm client.

## Config (LOCKED until a farm + key are configured)
**Host-started servers (2026-12-30):** the Ozone host starts this server itself on the first call (`src/mcp_supervisor.rs`), and it passes no `OZONE_FARM_*` variables.
So the server also reads `<data_dir>/tool_settings/farm-mcp.json` (the old name `browser-farm-mcp.json` is still read when the new file is absent): `{ "url": "http://127.0.0.1:8080", "api_key_file": "/home/<you>/.browser-farm/api_key" }`
(a URL and the key FILE'S path; an inline key there is ignored). The environment wins field by field. A server that came up locked unlocks on the next call once the
file exists. After a 401 it re-reads the key file once (the farm may have been restarted with a new key). Logic and tests: `farm_config.mjs`, `test_farm_config.mjs`
(`node --test tools/farm-mcp/test_farm_config.mjs`).

`OZONE_FARM_URL` + `OZONE_FARM_API_KEY_FILE` (preferred; the key never leaves this process) — or
`OZONE_FARM_SERVERS_FILE={"name":{"url":..,"api_key_file":..}}` for several farms or several ENVIRONMENTS (`server` in each call; e.g. `default` = Browser-Farm, `scripts` = the script environment of `tools/farm-cc/farm_scripts.py`).
`OZONE_FARM_ALLOW_HOSTS` bounds `farm_navigate` (unset = refused). `OZONE_FARM_READONLY=1` disables every
mutating tool. Plain http is allowed only for loopback/private hosts unless `OZONE_FARM_ALLOW_INSECURE=1`.

## Command Center channel
`farm_command {target?, type, args}` writes `ozone~commands~<target>` into the farm's shared state;
`cc_script_ozone_bridge.py` (run it as a Script on the CC profile) consumes it and writes
`ozone~results~<target>`; `farm_result` reads it back. Handled types: `ping`, `echo`, `relay` (to a worker's
`farm~<id>~inbox`). Everything else is refused on the CC side too.

## Launch / tests
`node tools/farm-mcp/server.mjs` (:3281) from the operator shell/supervisor (the supervisor itself uses the forwarding entry `tools/browser-farm-mcp/server.mjs`), then
`node tools/register-browser-tools.mjs farm`.
`node tools/farm-mcp/selftest.mjs` — 20 checks against a **mock** farm built from the real API
shapes. A live Browser-Farm run still needs PostgreSQL, Playwright, Xvfb on the farm machine.

### Auto-ingest hook auth (strict hosts)

`OZONE_BROWSER_INGEST_URL` (browser-mcp) / `OZONE_FARM_INGEST_URL` (farm-mcp) point at
`<host>/capture/ingest_image`. Strict-session hosts reject a Bearer session with a 401 and an
empty body, so the hook now sends `x-oz-internal` from `OZONE_BROWSER_INGEST_TOKEN` /
`OZONE_FARM_INGEST_TOKEN` (the host's internal token). **No token = hook stays OFF** (one
stderr line says so; the token is never logged). A failed ingest never fails the screenshot —
the honest reason rides in `ingested.error`. The farm MCP's shot dir must sit under the host
data dir or working dir. EU systemd unit (placeholder — put the real token in an
`EnvironmentFile` with mode 0600, never in the unit text or the repo):

```
[Service]
Environment=OZONE_FARM_INGEST_URL=http://127.0.0.1:50051/capture/ingest_image
EnvironmentFile=/etc/ozone/farm-mcp.env     # contains: OZONE_FARM_INGEST_TOKEN=<internal token>
```
