# Decisions 2026-11-12 (operator delegated "decisions are yours")

| Item | Decision | Why |
|---|---|---|
| Lost link pass on process death | Journal (`link_pass_pending.jsonl`, durable_write, open/done rows) + boot resume (`resume_link_passes`) re-runs opened-but-not-done passes and ticks the `wo_link` item; operator cancel unaffected (`complete_item` is idempotent) | no-skip: a restart must not park a walk forever; edge writes are idempotent so a re-run is safe |
| Prompt-text graph failure rebuild path (`wo_graph_retry`) | SUPERSEDED, nothing to build: `wo_graph_retry` no longer exists (grep: no references in `src/`); a stage-4b modality-graph failure returns `Err`, the walk PAUSES and the retry re-runs `create_initial_modality_graphs` from the prompt text — that IS the rebuild path (L132) | pause+retry replaced record-and-continue |
| Remaining swallowed writes | Converted to `durable_write` (see no-skip-sweep/SWEEP_2026-11-12.md); `create_dir_all` before a reporting write and test cleanup justified | no-skip |
| G10 erasure | History store: scan + tombstone + reference-aware chunk sweep, ERASE-gated; plain-file walk skips `history/`; see ERASURE_PHASE4.md | personal-data erasure must reach append-only history |
| G8 retention | No automatic rotation. `retention_days` stays a stored value; retention is an operator-triggered `older_than_days` filter on plan/apply | logs/history never rotated (doctrine) |
| Held-call test tolerance | `held_backoff` returns the hold error after a 250 ms..30 s pause (per hold key, doubling). Harness `http()` timeout is 120 s, so no third-party/e2e check needs changing; documented in the test plan §18 | no test asserts instant latency (grep) |
| `dry_run_first` | WIRED as `dry_run:true` on `POST /history/restore` (nothing written; names target + version it would overwrite). The struct field stays (spec §25.4); `IntegrityMonitor::rollback` only reads | a real reader now exists; no removal needed |
| H9 / quota gating | The opt-in `OZONE_MCP_DAILY_LIMIT` enforcement in `UsageLedger` REMOVED (default was 0 = unlimited): ledger is metering only, `allowed` always true, snapshot drops `daily_limit`/`remaining`; T-U2 rewritten as "never refuses"; shared-context server no longer blocks | operator: against quota gating |
| `tools/bridges` | `git rm --cached` (index only; files stay), `.gitignore` entry pointing to `tools/engine-bridge` | gitlink with no `.gitmodules` entry; engine bridge is vendored |
