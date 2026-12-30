# browser-farm-kit: project-neutral tooling for driving Browser-Farm

Built 2026-12-24 while making the first project that uses it (Fandom-X, one of many). Everything here is **generic**: nothing in this folder knows about X, Reddit, audiences or any one project. A project keeps its own
selectors, scripts and data in its own folder and plugs into the kit. All code is UNRUN until the operator runs the tests and the phases in the project's runbook.

| file | what it is |
|---|---|
| `farmkit_challenge.py` | **Challenge identifier.** Reads a page natively (dialogs, headings, visible inputs, frames, markers, HTTP status) and names 29 kinds of challenge, wall, restriction and block with the evidence, the policy (hold for a person / wait for a browser check / cool down / block the profile / note) and the steps for the person. Pure `classify(snapshot)`. It identifies; it never answers, solves or bypasses anything. |
| `cc_projects.py` (**moved 2026-12-30 to `tools/farm-cc/`; this file is now a forwarding stub, kept because the farm's stored loader execs it**) | **The farm's Command Center for any number of projects.** A farm has one Command Center, so it serves every project in a registry file (`~/.browser-farm/projects.json`). Provision, start, pause, stop, list workers; hold/release all; relay. Workers are built only from a project's registered bootstrap template; names carry the project prefix; per-project and hard worker caps; never accounts, credentials or script text. Two channels: the farm state key (`farm_command`) and a file channel for a caller on the farm's machine. |
| `farmkit_record.py` | **Learn a flow from a person.** Attaches to a browser context; a person does something once in the live view; it records navigations, clicks, hovers/dwell, special keys, scrolls, select/checkbox changes and the state of the page after each action, as element descriptors (test id, role, label, id, text, href path). **Typed text is never recorded** (length and rhythm only, enforced in the page script and again in Python); password / one-time code / phone / card fields and every blocking challenge become HUMAN steps; it drafts a replayable flow with selector candidates, recorded think times and a guessed action class. |
| `farmkit_flow.py` | **Replay a learned flow carefully.** Only an operator-approved flow; every typed value bound from a named param or the project's plan (a gap refuses the whole run before anything is touched); human steps stop and wait (a field-gone or already-filled check avoids pointless waits); budgets and the challenge guard apply; recorded think times set the pace; `signup` and `login` flows are learning-only and never replay. |
| `cc_projects.py` (ownership) | Every profile the Command Center creates is written to an **ownership ledger** with its project scope at creation. `adopt_workers`, `delete_worker` and `replace_worker` ("update": delete + re-create keeping settings) act ONLY on ledgered workers of a registered project, need the exact name typed, refuse while running, refuse the Command Center, and refuse any worker whose project plan shows a real account (unless `allow_account`). |
| `farmkit_rhythm.py` | **The rhythm governor.** Sees all workers' activity and decides allow / defer / skip per command from human-pattern rules (active hours, rest days, sessions, bursts, metronome, same exit IP; writes never in quiet hours). Urgent commands (with a reason, capped per day) and deadlines can set soft rules aside; everything is recorded. Also `plan_day` and `describe` for the Command Center's `rhythm_status` / `rhythm_plan`. |
| `farmkit_browse.py` | A short natural READING session from an operator-chosen list: each site once a day, 6+ distinct sites, reading and same-site headlines only, never ads/forms/logins/downloads/purchases. Not a traffic tool. |
| `farmkit_sound.py` | The Ozone attention sounds (four synthesised bell chimes: attention, reminder, done, stop), played without blocking through whatever player the machine has. Off with `FX_SOUND=0`; volume `FX_SOUND_VOLUME`. |
| `farmkit_platforms.py` | What a draft must satisfy before ANY person or script publishes it on X, Reddit, YouTube, TikTok, Discord or Roblox: per-platform limits (every one marked `verified: False`: claims to check), disclosure labels, child-safety wording (asking for age/name/photo, private contact), scam and manipulation wording (free-Robux, engagement trading), personal data in text, and the **publish gate** (`draft_problems`: approved by the operator, not posted, not cut off, not a repeat, wording clean). Also maps a taught flow's typed parameters to the draft's fields, and builds the record row. Pure; no network |
| `farmkit_discord.py` | Post an announcement to a Discord server YOU OWN through its webhook, standard library only: the address is read from a mode-600 file or the environment and never printed, every payload forbids pings, rate limits are honoured, only discord.com addresses (or loopback in tests) are accepted. No account is automated |
| `farmkit_metrics.py` | Read the PUBLIC counters on a community's own pages (game visits/favourites, community members, channel subscribers, server members, subreddit members) from page text, keeping the text each came from; a counter not found is blank, never zero. The label words and order per site are unverified claims |
| `cc_loader.py` (**moved to `tools/farm-cc/`**) | The THIN stub stored in the farm's Command Center profile: it only re-reads `cc_projects.py` from disk each loop and runs one step. A profile's script cannot be updated in place, so anything stored in the farm must be a loader. |
| `farm_bootstrap_cc.py` (**moved to `tools/farm-cc/`; the old command line still works through a forwarding stub**) | The one-time manual steps: `--register-from <project>/project.json` (validated by the Command Center's own parser), `--list-projects`, and creating + starting the Command Center (`--apply --start`; loopback only; dry run by default). |
| `farm_local_setup.sh` | For the OPERATOR to read and run: install PostgreSQL + the farm + its browser, create the DB role (random password in a 0600 file, never printed), start the farm bound to **127.0.0.1 only** (its API accepts any caller). `--start --stop --status`. |
| `fixture_site/serve.py` | A local site (127.0.0.1) with 31 pages of fake challenges (one per identifier kind plus two false-positive guards) and a fake widget only a person clears. For testing hand-off logic without touching any real platform. |
| `tests/` | Pure unit tests: `python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'` |

## Plugging a project in
1. The project has a **bootstrap template**: a Python file with exactly one `PROFILE = "..."` line and one `<ROOT_VAR> = "..."` line, that loops reading its commands (see `fandom-x/scripts/fx_bootstrap.py`; it also loads `farmkit_*.py` from this folder and calls `farmkit_challenge.classify`).
2. The project has a `project.json`: `{"prefix": "fx", "root": "/abs/project", "bootstrap": "scripts/fx_bootstrap.py", "root_var": "FX_ROOT", "max_workers": 6}`.
3. `python3 -I tools/farm-cc/farm_bootstrap_cc.py --register-from <project>/project.json` (the old path `tools/browser-farm-kit/farm_bootstrap_cc.py` forwards to it). Workers are then named `<prefix>-<category>-<platform>-<nn>`; the Command Center only touches names of registered projects, so projects cannot touch each other's workers.
4. The hold flag a project's workers read is `<prefix>~hold_all` (set by `hold_all {project?}`).

## The farm's API key
With the patched Browser-Farm (`patches/browser-farm-api-key.patch`) the farm keeps one key in `~/.browser-farm/api_key` (mode 600), requires it on every endpoint and websocket, and reuses it after a restart (`farm_local_setup.sh --restart`; `--new-key` replaces it). An assistant never needs it: the Command Center runs inside the farm and uses the key from memory (`cc_projects.py`: `screenshot`, `provision_worker`, ...). Only operator-run tools (`farm_bootstrap_cc.py`, the client) read the key. `--show-key` prints it to the operator's own terminal.

## Driving the farm natively through Ozone (host -> browser-farm-mcp -> farm -> Command Center)
This is the route Ozone-Studio itself uses; it needs the host up, the farm up (key file in place) and `browser-farm-mcp` configured (environment `OZONE_FARM_URL` + `OZONE_FARM_API_KEY_FILE`, or
`<data_dir>/tool_settings/browser-farm-mcp.json`: see `tools/browser-farm-mcp/README.md`). The host starts that MCP on the first call. It is a WALK: a prompt to `ozone_orchestrate`, so it passes the jurisdiction
review and costs model calls (10 to 30 minutes on free models; see `docs/MCP_AND_HOST_HEALTH_REPORT_2026-12-30.md`). Read-only and mutating steps are both possible; ask for read-only ones when that is all you want.

| Step (an MCP tool in the walk) | Meaning |
|---|---|
| `farm_status`, `farm_profiles`, `farm_profile {profile_id}`, `farm_metrics` | observe the farm (read-only) |
| `farm_command {target, type, args}` | writes `ozone~commands~<target>` into the farm's shared state; one command per target at a time (a single message slot) |
| `farm_result {target}` | reads `ozone~results~<target>`: `{id, type, ok, output | error, finished_at}`; the content is untrusted data |
| `farm_profile_start / pause / stop`, `farm_navigate`, `farm_screenshot`, `farm_state_get / set` | profile control, bounded by the MCP's own switches (`OZONE_FARM_READONLY`, `OZONE_FARM_ALLOW_HOSTS`) |

`target: "command-center"` takes the Command Center's commands (type is any snake_case name the Command Center knows; anything else is refused on the farm side):

| type | args | effect | mutating |
|---|---|---|---|
| `ping`, `echo`, `projects`, `ledger` | - / `{text}` | liveness, registry, ownership ledger | no |
| `list_workers` | `{project?}` | workers of one or all projects with their status | no |
| `worker_status` | `{profile}` | one worker | no |
| `screenshot` | `{profile}` | saves what a RUNNING worker shows under that project's `data/state/screens/` (0600), returns the path | no (writes one file) |
| `rhythm_status`, `rhythm_plan` | `{profile?, project?}` / `{profile, day?}` | the cross-worker activity view and a suggested day | no |
| `provision_worker` | `{profile, timezone?, locale?, os_fingerprint?, engine?, proxy_id?}` | creates (never starts) a worker from its project's bootstrap template | yes |
| `start_worker`, `pause_worker`, `stop_worker` | `{profile}` | lifecycle | yes |
| `hold_all`, `release_all` | `{reason?, project?}` | stop every worker before its next action / clear it | yes (safety) |
| `relay` | `{profile, message}` | forward a command to one worker | yes |
| `adopt_workers`, `delete_worker`, `replace_worker` | `{project, confirm}` / `{profile, confirm}` | ownership-ledger management; typed confirmation, refused while running | yes |

`target: "<worker profile>"` takes that project's own commands (its `scripts/commands.json`): reads, snapshots, publishing an approved draft through a flow a person taught. They go through the same
gates as the file channel: hold_all, the memory guard, block files, the rhythm governor (quiet hours apply to writes), the daily budgets and the challenge hand-off.

A minimal prompt: "Use browser-farm-mcp: call farm_command with target command-center, type list_workers, then call farm_result for command-center and report the output as plain text. Read-only: change nothing."

## What stays with the operator, for every project
Proxy credentials (entered in the Browser-Farm client; workers may be given a proxy *id*), account logins and the vault, every CAPTCHA or verification step (a person completes it in the live view; the scripts identify, alert and wait), deleting profiles, and the farm's open API (the farm must only ever listen on loopback).

## Extracted later, when a second project needs it
The state helpers in `fandom-x/scripts/lib/fxlib.py` (block files and escalating cooldowns, the daily hold counter, the host allowlist, the cookie-name login check, the file command channel) are written without project names and can move here as `farmkit_state.py` unchanged; they stayed in the project's library for now so the tested code was not disturbed twice in one day.
