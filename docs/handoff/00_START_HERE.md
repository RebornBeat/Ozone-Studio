# Start here: finishing Ozone-Studio's open work

Generated at commit `0405552` by `tools/state_capture/gen_handoff.py`. Re-run it after changes.

## The one fact that matters most
**Nothing written after commit `de7b906` (1 December 2026, 11:25) is known to compile, and none of it has been tested or run.**
(That commit is the last one covered by the release build: the host binary in `target/release` is dated 1 December 11:27, and commit `e5c42ab` of 1 December 11:07 records "T4 host tests 395/0; release building". The 68 commits `c34dee7..de7b906` are therefore covered by a build; everything after `de7b906` is not.)
Treat every "built" in these documents as "written and parsed". Start with the build.

## What this repository is
* `src/` — the **host** (Rust): HTTP/gRPC server, orchestration, graph store (ZSEI), policies. Binary `ozone-studio`.
* `assets/pipelines/modalities/<name>/` — one **independent Rust program per modality** (text, code, math, audio … 27 of them). The host runs them as processes and passes JSON.
* `assets/pipelines/{general,consciousness,shared}/` — other pipeline programs, and source files shared by `#[path = …]` includes.
* `ui/` — React / TypeScript interface. `tools/` — MCP servers (external tools the host can call) and maintenance scripts.
* A **graph** is nodes and typed edges. Each modality declares its edge types in an enum `<Name>EdgeType` in its `main.rs`.

## Read in this order
| file | what it holds |
|---|---|
| `01_BUILD_AND_TEST.md` | how to build and test safely; every crate and new file; tests still to write; live checks |
| `02_RULES_AND_HOWTO.md` | the project's rules, and step-by-step recipes for the kinds of change that are left |
| `03_NOT_BUILT_AND_ENGINES.md` | every feature, engine and database still missing, with a suggested way to do each, and every failure message in the code |
| `04_READERS_AND_FORMATS.md` | readers that exist, file formats with no reader and why |
| `05_PRODUCERS.md` | graph inputs that nothing fills (why many edge types never appear) |
| `06_RESERVED_RELATIONSHIPS.md` | every declared-but-deliberately-not-emitted relationship type and what would make it work |
| `07_OTHER_EDITS_DECISIONS_DATA.md` | remaining code / text / UI / host edits, open decisions, missing data, leftover cleanup |
| `08_SWITCHES.md` | every `OZONE_*` environment variable |

## Other records (do not delete; they hold history and older open lines)
`docs/MASTER_OPEN_ITEMS_2026-12-01.md` (§M is the current summary) · `docs/FULL_STATE_2026-12-02.md` (§13) · `docs/TO_EMIT_NEXT_ALL_2026-12-02.md` (relationships) ·
`docs/CARRIED_OPEN_ITEMS_ALL_PRIOR_STATES.md` (every open line of all earlier state documents, **not re-checked one by one**) · `CHECKLIST.md` (add to it, never rewrite) ·
`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md` (one row per edit; fill in results as you test) · `AGENTS.md` (rules for coding agents).

## Suggested order of work
1. Build and fix compile errors (`01`). Nothing else can be trusted before this.
2. Run unit tests; write the missing ones.
3. Run one real file per reader and one real model call per judged site.
4. Fill producers (`05`), which makes already-written edges actually appear.
5. Build missing features by priority (`03`), then reserved relationships you decide you want (`06`).

Do not push, and do not sync to the EU server, unless the owner says so.
