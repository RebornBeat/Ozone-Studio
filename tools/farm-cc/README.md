# farm-cc: the Command Center, as its own tool

Split out of `tools/browser-farm-kit/` on 2026-12-30 (operator: "the CC is a different tool: break the tools apart"). It is the part that **provisions, starts, pauses, stops and supervises workers** for any number of
projects, answers a fixed command set on two channels, keeps an ownership ledger, and reports the cross-worker rhythm. It knows nothing about any one project: projects are listed in a registry file.

| File | What it is |
|---|---|
| `cc_projects.py` | the Command Center's logic. One `step()` per loop: read a command, validate it, run it, write the result. Pure helpers are unit-tested without a farm |
| `cc_loader.py` | the THIN stub that is stored inside the environment's Command Center profile; every loop it re-reads `cc_projects.py` from disk (a profile's script cannot be updated in place) |
| `farm_bootstrap_cc.py` | the operator's one-time steps: register a project, create and start the Command Center (`--apply --start`), replace it (`--replace`) |
| `projects.example.json` | the registry format: `{"projects": {"<prefix>": {"root", "bootstrap", "root_var", "max_workers", "memory_threshold_mb"}}}` |
| `cc_run.py` | the Command Center as its own PROCESS (the loader's loop, without a farm profile): `python3 -I tools/farm-cc/cc_run.py --url http://127.0.0.1:8090 --home <environment home>` |
| `farm_scripts.py`, `farm_scripts_worker.py` | the second environment: a farm whose workers are plain SCRIPTS (pyautogui, xdotool, ...), same HTTP contract as Browser-Farm; see `docs/FARM_NATIVE_BREAKDOWN_2026-12-30.md` |
| `tests/` | 65 tests: `test_cc_projects.py` (28: registry, names, ledger, payloads), `test_farm_scripts.py` (27: real server, real worker processes), `test_cc_scripts_env.py` (8: the real Command Center driving the real environment), `test_chain_farm_mcp.py` (2: a real farm-mcp addressing the environment: command in, worker run, result out) (`python3 -B -I -m unittest discover -s tools/farm-cc/tests -p 'test_*.py'`) |

## Where it runs, and what it talks to
- **Today** it runs INSIDE the Browser-Farm server process as that farm's singleton Command Center profile, and drives the farm through the farm's own HTTP API on loopback (the key comes from the farm process, never from a file the
  assistant reads). Browser-Farm itself is external and standalone and stays that way.
- **Commands** (`ping`, `list_workers`, `provision_worker`, `start_worker`, `screenshot`, `rhythm_status`, `ledger`, `delete_worker`, ...) are listed at the top of `cc_projects.py` and in `tools/browser-farm-kit/README.md`
  ("Driving the farm natively through Ozone"). Channels: the environment's shared-state key `ozone~commands~command-center` (what `farm-mcp`'s `farm_command` writes) and a same-machine file channel for diagnostics.
- **Ozone reaches it** through `tools/farm-mcp/` (the commander MCP, port 3281): a walk calls `farm_command` then `farm_result`.

## Multi-environment (built 2026-12-30)
A "farm environment" is anything that speaks the farm's small HTTP contract (list / create / start / pause / stop / delete a worker, a shared-state key-value store, a screenshot). Two exist: Browser-Farm (browser profiles, external) and
`farm_scripts.py` (script workers). The Command Center never needed to know which: it only calls that contract, so `cc_run.py` points the SAME `cc_projects.py` at either (it uses the standard library when aiohttp is absent). Each
environment has its own Command Center, registry, ownership ledger and file channel. The contract, what the script environment refuses on purpose, and what was and was not verified are in `docs/FARM_NATIVE_BREAKDOWN_2026-12-30.md`.

## Compatibility (why the kit still has two small files with these names)
The farm already stores a loader written with `KIT_DIR = tools/browser-farm-kit`, and that loader executes `<KIT_DIR>/cc_projects.py` every loop. So `tools/browser-farm-kit/cc_projects.py` is now a forwarding stub that runs
`tools/farm-cc/cc_projects.py` in the loader's namespace (verified live on 2026-12-30: `ping` and `list_workers` answered through it), and `tools/browser-farm-kit/farm_bootstrap_cc.py` forwards the old command line. A Command Center
created with `python3 -I tools/farm-cc/farm_bootstrap_cc.py --apply --replace` points straight at this folder; after that the two stubs can be deleted.
