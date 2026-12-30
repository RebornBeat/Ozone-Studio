# Farm tools, broken apart for Ozone-Studio (2026-12-30)

Operator, 2026-12-30: Browser-Farm is external and stays standalone. Clone and break it down for Ozone-Studio native use: rename `browser-farm-mcp` to `farm-mcp` (or similar), make the Command Center
(CC) its own tool, and let the CC handle different farm environments (pyautogui and other scripts outside Browser-Farm) so they all work together.

This file says what each piece is, what changed, how the pieces connect, and, for each claim, **how it was checked and what was not**. Everything here is under `tools/` and `docs/`. No host source
(`src/`), no pipeline or modality, nothing ZCode owns was touched. Nothing here is Browser-Farm's source: Browser-Farm is still `~/Projects/Browser-Farm`, edited only by its own key-enforcement patch
(diff kept in `tools/browser-farm-kit/patches/`).

## 1. The pieces (what is what)

| Piece | Where | What it is | State |
|---|---|---|---|
| **Browser-Farm** | `~/Projects/Browser-Farm` (external) | FastAPI + Playwright + Xvfb + Postgres server that runs browser profiles; its Electron client. A *farm environment* of kind "browser". | external, untouched by this work |
| **farm-mcp** | `tools/farm-mcp/` | the commander MCP (port 3281): `farm_status`, `farm_profiles`, `farm_profile_start|pause|stop`, `farm_command`, `farm_result`, ... It speaks the farm HTTP contract (section 3), so it commands any environment that does. Renamed from `browser-farm-mcp`. | changed today (rename, settings file, multi-environment) |
| **farm-cc** | `tools/farm-cc/` | the Command Center as its own tool: provision, start, pause, stop, replace, delete workers for any number of projects; ownership ledger; cross-worker rhythm view. Runs inside Browser-Farm as before, or as its own process (`cc_run.py`) against any environment. | split out today; stdlib fallback added |
| **farm_scripts** | `tools/farm-cc/farm_scripts.py`, `farm_scripts_worker.py` | a second farm environment: workers are plain **scripts** (pyautogui, xdotool, anything) on this machine, each in its own process group, optionally on a private Xvfb display. Same HTTP contract as Browser-Farm. | new today |
| **browser-farm-kit** | `tools/browser-farm-kit/` | the worker-side library every worker script imports (record, flow, rhythm, browse, challenge, sound, platforms, metrics, discord). Environment-neutral. | unchanged except two forwarding stubs (section 6) |
| **browser-mcp** | `tools/browser-mcp/` (port 3280) | Ozone's OWN browser automation (Playwright inside the Ozone host's reach): a different tool from the farm. Not part of this change. | untouched |
| **roblox-mcp** | `tools/roblox-mcp/` (port 3284) | Roblox Player/Studio lifecycle. Not part of this change. | untouched |

The question "is the browser part a kit, and the others just kits?": **farm-mcp** commands, **farm-cc** orchestrates, **farm_scripts / Browser-Farm** are the environments that run workers, and
**browser-farm-kit** is the library a worker imports. Four roles, four places.

## 2. What changed today (ledger)

| Change | Files | How it was checked |
|---|---|---|
| `browser-farm-mcp` renamed to `farm-mcp`; the server identifies itself as `farm-mcp` (field `formerly` keeps the old name) | `tools/farm-mcp/*` (git rename), `tools/browser-farm-mcp/server.mjs` (new 1-line forwarding entry) | `node --check` both; restarted my own instance THROUGH the old path: it came up (`[farm-mcp] /call on 127.0.0.1:3281`), the guard still refuses direct calls |
| Why a forwarding entry stays | the host's MCP supervisor starts `tools/<dir>/server.mjs` with `<dir>` fixed in `src/mcp_supervisor.rs:153` (`3281 => browser-farm-mcp`), a host file this work does not edit | read the source; the shim is what the supervisor will start |
| settings file `farm-mcp.json` (old name `browser-farm-mcp.json` still read when the new one is absent) | `farm_config.mjs` | `node --test tools/farm-mcp/test_farm_config.mjs`: **13/13** |
| settings file can name more farm environments: `{"farms": {"scripts": {"url", "api_key_file"}}}`; chosen per call with `server` | `farm_config.mjs` | the same 13 tests (2 new: the new entries, bad entries reported and skipped, inline key ignored and never echoed) |
| contract test repaired: the loopback guard became default-on after the test was written, so every call failed with 401. The test now starts its servers with a RANDOM TEST token and sends it; the host's token is never read; the guard is never switched off; two new checks prove a call without / with a wrong token is refused | `tools/farm-mcp/selftest.mjs` | `node tools/farm-mcp/selftest.mjs`: **22 passed, 0 failed** (against a MOCK farm; it says so) |
| Command Center moved out of the kit into `tools/farm-cc/` (`cc_projects.py`, `cc_loader.py`, `farm_bootstrap_cc.py`, `projects.example.json`, its tests) with `git mv` | `tools/farm-cc/*` | 28 CC unit tests pass from the new place |
| two forwarding stubs left in the kit so the LIVE Command Center keeps working (section 6) | `tools/browser-farm-kit/cc_projects.py`, `farm_bootstrap_cc.py` | live: `ping` and `list_workers` answered through the stub on the running farm (file channel), both workers listed |
| CC no longer needs aiohttp: standard-library fallback; an environment's refusal reason is shown, not a bare status code | `tools/farm-cc/cc_projects.py` (`_urllib_call`, `_detail`) | used by all 8 end-to-end tests below (this Python has no aiohttp) |
| `cc_run.py`: the Command Center as its own process | `tools/farm-cc/cc_run.py` | runner tests + the end-to-end tests |
| `farm_scripts.py`, `farm_scripts_worker.py`: the script environment | `tools/farm-cc/` | **27 tests**, real HTTP server, real worker processes (section 5); **2 chain tests** (`test_chain_farm_mcp.py`): a real `node farm-mcp` addressing it as a second farm (`server: "scripts"`), `farm_command` -> the real Command Center -> a real worker -> `farm_result`, and the guard still refusing a call without the token |
| name maps: `farm-mcp`, `farm-cc` accepted beside the old name | `tools/security-mcp/hardware_health.mjs` (port map), `tools/container-coherence/build_audit.py` (providers) | `node --check`, `py_compile` |
| docs: this file, `tools/farm-cc/README.md`, `tools/farm-mcp/README.md`, the kit README | docs | read back |

Counts, run together at the end: `tools/farm-cc/tests` **65 OK** (28 CC unit + 27 environment + 8 Command Center over the environment + 2 whole-chain through a real farm-mcp), `tools/browser-farm-kit/tests` **165 OK**,
`test_farm_config.mjs` **13 OK**, `selftest.mjs` **22 PASS**.

## 3. The farm contract (what an environment must speak)

Taken from the code that uses it, not from a description: `farm-mcp/server.mjs`, `farm-cc/cc_projects.py`, and Browser-Farm's `server.py` / `script_runner.py`. Every request carries `X-API-Key`.

| Endpoint | Used by | Meaning |
|---|---|---|
| `GET /health` | farm-mcp `farm_status` | reachable? |
| `GET /profiles` | farm-mcp, CC | list workers `{id, name, mode, status, ...}` |
| `POST /profiles` | CC `provision_worker`, `replace_worker` | create; answers `{id, status:"created"}` |
| `GET /profiles/{id}` | farm-mcp, CC `worker_status`, `replace_worker` | one worker (settings the CC re-uses on replace) |
| `POST /profiles/{id}/start|pause|stop` | farm-mcp, CC | lifecycle |
| `DELETE /profiles/{id}` | CC `delete_worker`, `replace_worker` | remove |
| `GET /profiles/{id}/screen` | CC `screenshot` | PNG bytes |
| `POST /profiles/{id}/navigate|screenshot`, `GET .../metrics` | farm-mcp | browser-only calls (Browser-Farm); `metrics` is answered by both |
| `GET|POST|DELETE /state/{key}` | CC, farm-mcp `farm_state_*`, `farm_command`, `farm_result`, and every worker's `get_state`/`set_state` | shared state: values are JSON **objects**, a missing key reads `{}` |

Command Center channels: the shared-state key `ozone~commands~command-center` (what `farm_command` writes; the answer is `ozone~results~command-center`, read by `farm_result`) and a same-machine file
channel `<home>/state/command-center_command.json` -> `command-center_result.json`.

## 4. How it connects

```
operator prompt ──> Ozone host (/orchestrate, jurisdiction gate, review, metering)
                      └─ MCP call ──> farm-mcp :3281  ── server:"default" ──> Browser-Farm :8080 (browser workers)
                                                      └─ server:"scripts" ──> farm_scripts :8090 (script workers)
                      farm_command {server, target:"command-center", type, args}
                           └─ writes state key ozone~commands~command-center on THAT environment
                      the Command Center of THAT environment (inside Browser-Farm, or cc_run.py beside farm_scripts)
                           reads it, validates it against its project registry, calls the environment's API, writes the result key
                      farm_result {server} reads ozone~results~command-center
shared-context: every decision and finding is a note; the AMT loop ingests the notes for the meta loops
```

Each environment has its **own** Command Center, registry (`projects.json`), ownership ledger (`state/owned_profiles.json`) and file channel; two environments never share a ledger. A worker's name is
`<prefix>-<category>-<platform>-<nn>`; its prefix picks the project, its bootstrap template and its cap, in either environment.

## 5. The second environment, `farm_scripts`, and what it refuses on purpose

Start (loopback only; `--home` or `FARM_SCRIPTS_HOME` or `<OZONE_ZSEI_DATA_DIR>/farm_scripts`; the key is created in `<home>/api_key`, mode 0600, never printed):

```
python3 -I tools/farm-cc/farm_scripts.py --home <dir> --port 8090
python3 -I tools/farm-cc/cc_run.py --url http://127.0.0.1:8090 --home <dir>          # its Command Center
```
and give farm-mcp the address: `<data_dir>/tool_settings/farm-mcp.json` -> `"farms": {"scripts": {"url": "http://127.0.0.1:8090", "api_key_file": "<dir>/api_key"}}`.

How a worker runs: its `scripts` are Python sources, run as `python3 -I -u farm_scripts_worker.py` in the worker's folder, **own process group**, minimal environment (PATH, HOME, LANG, FARM_URL, FARM_KEY_FILE,
PROFILE_ID, PROFILE_NAME, DISPLAY if it has one): the server's own environment (any token it was started with) never reaches a worker. The script sees the same names Browser-Farm's script runner
injects, minus the browser: `get_state`/`set_state`, `asyncio`, `os`, `random`, `pyautogui` (the module if installed, else `None`), `context` (no browser), and `main(context)` is awaited.

| Refused | Why |
|---|---|
| `mode` other than `automated` | a script worker has no manual mode; the Command Center is its own process, not a profile |
| `requirements` | nothing is installed here |
| `proxy_id` | workers use this machine's network; there is no proxy vault |
| accounts on start | workers start with no accounts, in every environment |
| a script that does not parse | rejected at creation with the line number |
| a worker handed the real display | there is no such option: `display` is `none` or `xvfb` (a private Xvfb, no TCP). pyautogui/xdotool then drive THAT screen, never this machine's real mouse and keyboard. Handing a worker the real display would be a decision for a person |
| delete while running or paused | stop it first (the Command Center says so too) |
| a non-loopback listen address | it starts processes on this machine |

Browser-only fields (`timezone`, `locale`, `os_fingerprint`, `browser_engine`) are accepted so the Command Center's payload is unchanged, recorded, **not used**, and listed in the response's `ignored`.

Memory: a worker whose process-group resident memory passes `memory_threshold_mb` is paused (SIGSTOP) with `paused_reason` naming the figure and the limit; `start` resumes it. (Browser-Farm's own monitor
pauses and never says why.) If the server dies, a worker notices (its parent changed) and exits within about two seconds; a paused one is stopped by the next server at startup, and only if the process still
carries ITS marker (a recycled pid is never signalled; tested).

## 6. Compatibility, and when the shims can go

* `tools/browser-farm-mcp/server.mjs` forwards to `tools/farm-mcp/server.mjs`. Needed until the host's `src/mcp_supervisor.rs` names `farm-mcp` (a host edit; not made here).
* `tools/browser-farm-kit/cc_projects.py` forwards to `tools/farm-cc/cc_projects.py`. The farm stores a thin loader inside its Command Center profile, written with `KIT_DIR = tools/browser-farm-kit`, and
  that loader executes `<KIT_DIR>/cc_projects.py` every loop; a profile's script cannot be updated in place. The stub runs the real file in the loader's own namespace, so the live Command Center keeps working
  with no re-creation. Removing it needs the Command Center re-created once: `python3 -I tools/farm-cc/farm_bootstrap_cc.py --apply --replace`. **Not run** (it stops and deletes the live Command Center: the operator's call).
* `tools/browser-farm-kit/farm_bootstrap_cc.py` forwards the old command line.

## 7. What was checked, and what was not

Checked on real things, no mocks: the HTTP server on a loopback port with real worker processes (start, pause = the heartbeat really stops, resume, stop, SIGKILL after the grace period, children die with the
worker, crash and finish states, the memory guard with a 150 MB hog, an Xvfb display and a PNG screenshot of it, restart cleanup, a recycled-pid run file ignored); the real `cc_projects.py` driving it through
both command channels (provision, idempotent provision, start, pause, resume, delete refused while running, replace, delete, ledger, cap, hold/release, the refusal reasons); the live Browser-Farm Command
Center answering `ping` and `list_workers` through the forwarding stub; farm-mcp's config and contract tests.

**Not checked, and said so:**
* **pyautogui itself**: it is not installed on this machine and nothing was installed. The display plumbing is tested with ImageMagick's `import` as the stand-in; a script that imports pyautogui will
  get `pyautogui = None` until the operator installs it.
* **A walk through the HOST to the script environment**: the chain farm-mcp -> environment -> Command Center -> worker -> `farm_result` runs in `test_chain_farm_mcp.py` against a real farm-mcp, with the test standing in for the
  host. A real walk also needs the `farms.scripts` entry in the host-started farm-mcp's settings, `farm_scripts` + `cc_run` running, and the host's own gates and review on the way in. My own farm-mcp instance serves the Browser-Farm only.
* **The two native walks** (farm status; roblox status) were still in their model-call stages when this was written; their results are in the health report, not here.
* `farm_bootstrap_cc.py --apply --replace` on the live farm (section 6).
* Behaviour when `farm_scripts` runs under the host's MCP supervisor: the supervisor knows no port for it; it is started by the operator or a service, not by the host.

## 8. Decisions that are the operator's

1. Re-create the live Command Center once (`--replace`) so it points at `tools/farm-cc` and the kit stubs can be deleted.
2. Name `farm-mcp` in `src/mcp_supervisor.rs` (host edit, ZCode/operator) so the forwarding entry can go; and give `farm_scripts` a supervisor port if the host should start it.
3. Whether to install pyautogui (and `python3-xlib`) for script workers, and whether `farm_scripts` should ever offer the real display (currently: no).
4. Where `farm_scripts`'s home lives (the data dir by default).

## 9. Findings met on the way (also in shared-context notes)

* `tools/farm-mcp/selftest.mjs` had been failing since the loopback guard became default-on (it sent no token); repaired as described. It only works when the servers it starts run from its own folder
  (it used a cwd-relative path); it now resolves its own path.
* The host's own message for an unapproved device names a command (`ozone-cli`) that did not exist; launchers were added under `tools/ozone-cli/` (see the health report).
* The host build and the pipeline staging build fail in committed code (resolve/type errors from the edit-only phase): `docs/MCP_AND_HOST_HEALTH_REPORT_2026-12-30.md`, section "Rebuild".
