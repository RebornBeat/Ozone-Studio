# Project Memory — Ozone-Studio

Last updated: 2026-12-05

## What this is
A graph-based AGI harness: models are clients of the harness, not its core. One Rust host (`src/`, binary
`ozone-studio`, HTTP on :50051) runs one independent Rust program per modality
(`assets/pipelines/{modalities,general,consciousness}/`, 60 crates) as subprocesses over JSON, one graph store
(ZSEI) with a single write door, a React/TypeScript UI (`ui/`), and MCP servers in `tools/`. Two coding agents
work in it in parallel — ZCode (GLM) and Claude Code (Sonnet) — coordinated through `tools/ozone-shared-context`
(file claims + handoff notes; state in `.ozone-context/`).

## Where state lives (read in this order)
1. `docs/handoff/00_START_HERE.md` and `01`–`08` — the generated newcomer handoff. Regenerate with
   `python3 -I tools/state_capture/gen_handoff.py`; do not hand-edit.
2. `docs/MASTER_OPEN_ITEMS_2026-12-01.md` — the LAST lettered section is the current "everything left" list.
3. `CHECKLIST.md` — Claude Code's additive living record (~8,100 lines). Append; never rewrite.
4. `git log` — commit subjects are descriptive. "EDITED, not compiled" is a normal state here.

## Decisions (standing)
- 2026-11-08 — Capture first: every edit is recorded and committed before any build or test. Never fake a deferred
  feature (an env flag pointing at nothing).
- 2026-11-08 — Literal honesty: no invented confidence or hotness. Hotness is observed (packed ÷ returned) and may
  rise; confidence literals are removed; an edge weight of 1.0 means "present".
- 2026-11-11 — All feature switches default ON in code; anything off locally is local config only.
- 2026-11-11 — Chunking is the only cap (fixed candidate, gap and term caps removed).
- 2026-11-11 — No skip: every failure is fixed or the task pauses; nothing is recorded-and-moved-on. For linked
  files, acceptance == readability.
- 2026-11-30 — One host Analyze graph per linked file; the graph tool must not build a second graph.
- 2026-12-01 — Judged sites are uncapped (one question per nomination); `OZONE_JUDGE_INJECT=0` switches judging
  off. Modality steps (`OZONE_MODALITY_STEPS=1`) stay OFF: blueprint steps are model-written.
- 2026-12-01 — A failed or unparseable vote is re-asked with backoff and never counted as "no"; provider down = pause.
- 2026-12-01 — Recorded in `016a562`: keywords by traversal is not a build (graph first, keyword second).
- 2026-12-05 — The reply is part of the chunk: a model call's batch must fit the reading window **including what it
  asks back**. A fixed reply budget beside a window-derived batch is a defect (it makes a larger model lose more).
- 2026-12-05 — A stand-in is made real, never turned into an honest refusal as an end state: build it from what the
  pipeline already has (the operator: "real hooks, not refusals").
- Standing — The owner pushes commits and syncs the EU server; agents do neither unless told. Algorithms are
  superseded, never removed. "Deploy" is ambiguous (workers or EU server): ask which.

## Environment
- Laptop, 7.6 GB RAM: build one job at a time. `CARGO_TARGET_DIR="$PWD/target/pipelines" tools/build_guarded.sh
  <crate> check|test`; unset that variable for the host (`tools/build_guarded.sh . check`). Release binaries:
  `scripts/build-pipelines.sh`. Never run `tools/gen_pipeline_crates.py --check-only` casually (compiles everything).
- Binaries: `target/release/ozone-studio`, `target/pipelines/release/<name>`. Before trusting any live run, compare
  their mtimes with the sources — stale binaries next to fresh source is a recurring hazard.
- Data: `target/release/zsei_data/` (graph store, `keyword_hits.jsonl`, `judgment_samples.jsonl`,
  `supplied_analyses/`, `models/`). Provider keys live in the vault (`src/vault.rs`), never in files.
- Do not run builds during long walks: on 4 cores a build stretched Stage 3 from 0.1 s to 450+ s and the test timed out.
- Shared-context MCP is configured in `.mcp.json` and `.zcode/config.json`. Its tools were missing from a ZCode
  session's tool list on 2026-12-05; the server can be driven over stdio
  (`node tools/ozone-shared-context/server.js`) because its state is file-based.
- Claude Code hits its usage limit mid-work (Nov 7, Nov 8, Nov 19, Dec 4) and leaves uncommitted files plus stale
  claims. Its own safety net is `refs/snapshots/latest`, which can miss the newest untracked files.

## Freshness-sensitive facts
- 2026-12-05 — Claude Code v2.1.3xx on Sonnet (Claude Pro); the weekly limit resets Sunday 7pm America/Santo_Domingo.
- 2026-12-05 — Model calls go through the OpenRouter free pool (per-minute and per-day 429s), a BitNet local CLI
  path, and vaulted provider keys. Re-check before relying on any of these.

## Log
- 2026-11-08 — ZCode took over Claude Code's keyword-program arc (`d7127c1`): span-out leak closed; hashed n-gram
  encoder + ranker, hit and judgment logs, settlement pass.
- 2026-11-10 — EU deployed (lib 258/258, 60 pipelines); first real EU walk reached Stage 6. Last EU deploy on record.
- 2026-11-15 — Gate G0 local: 67 pipelines rebuilt, 0 failed.
- 2026-11-18 → 27 — Real-data forks, native readers, fake-success and silent-loss sweep, superseded general
  pipelines removed.
- 2026-11-30 — All 59 pipeline crates + host built in release; pipeline test pass 53/60 first time.
- 2026-12-01 — Live surgery: T-series live, host tests 395/0, release built 11:27 (the last build); host memory
  growth mitigated with `MALLOC_ARENA_MAX=2`.
- 2026-12-01 → 04 — Code pipeline (data flow, judged layer), relationship closure (671 = 601 emitted + 63 reserved
  + 7 derived), about 30 native readers, newcomer handoff docs. None of it compiled.
- 2026-12-04 — Claude Code hit its weekly limit mid-task; its SuppliedRecord work was left uncommitted.
- 2026-12-05 — ZCode review: 981 commits since Nov 8; 219 commits and 104 `.rs` files uncompiled; the stalled work
  captured as `01e4ca2`; one dated left list appended to CHECKLIST.
- 2026-12-05 (evening) — ZCode: relationship closure `75d1c5e` `ec6a566` `1a1f838` `44702d8` (671 = 602 + 62 + 7);
  BUILD 1 `0405552` (real text and code semantic hooks); the static-vs-call-sites review and the 86-row register of
  arms that report work they do not do, all in `docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md` with
  the build order (step 0 reply-fitting windows → BUILD 2 → 3 → 4 → the gate). Found: the Dec 1 E9 batching sizes
  batches from the model window but left reply budgets fixed (19 of 23 sites turn a cut reply into an empty success);
  not in any binary. None of the day's pipeline edits is compiled (pipeline binaries Nov 30 19:35).

**2026-12-06 (ZCode) — log.** Step 0 (a model call's reply fits the reading window) is closed in source: `cb345f2` `349c22e` `7bb2dbb` `7691354`. BUILD 2a `902bf17` and BUILD 2b `731f679` closed 17 register rows after a static review; BUILD 2c part 1 (the commit after `731f679`) closed 6 more WITHOUT one. Register: 86 rows, 26 closed in code, 18 left in step 1, 42 in step 2. Nothing is compiled or tested and no binary was built (host 2026-12-01 11:27, pipelines 2026-12-01 11:01 (text; an earlier reading took the dependency-info file text.d of 2026-12-01 11:01 for a binary)). The state write-up and what to do first are at the tail of CHECKLIST.md; the ledger is docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md §7.3. Freshness: these are source edits of 2026-12-06, unverified by a build.

**2026-12-12 (ZCode) — log.** BUILD 2c part 1 was reviewed after the fact and committed as `7f425bc` (compile errors and false statements found and fixed: the ledger §7.3 has both rows). The plan's five-hour usage limit then stopped BUILD 2c part 2 mid-batch: nine pipeline files are captured as WIP in the commit after it — unreviewed, possibly incomplete, no register row closed. Freshness: nothing is compiled or tested; host binary 2026-12-01 11:27, newest pipeline binary 2026-12-01 11:01.
