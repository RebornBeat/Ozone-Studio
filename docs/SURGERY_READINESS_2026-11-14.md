# Surgery readiness — what is made, what was checked, what still blocks (2026-11-14, cc) — PARSE-ONLY, nothing built or run

## A. Made so far (all rows with files: docs/evidence/full-review/EDITS_APPLIED_PREP.md)
#503, #504, #506 (durable writes part), #509, #510, #511, #512 (status part), #313, #316, #111, #90, #94, #93 (Origin part), #110, #227, #415 (lock + no empty write), #129 (logs + meta-loop merge-on-write), #513 (/consciousness/ protected). Consciousness hooks/reads: untouched (an earlier removal was reverted).

## B. "Did I break anything?" — checked by READING (a compile + the suites are the only real proof)
| area | what I checked | result / residual risk |
|---|---|---|
| Blueprints and methodologies | none of my edits touch stage 3 blueprint assignment (`stages.rs` 688 searches Blueprint containers globally, no workspace filter) nor methodology ranking/cross-reference. The only methodology-adjacent edit is the gap/review LOG handling (global files under `OZONE_ZSEI_DATA_DIR`) | unchanged scoping. The one rule that restricts the walk is OLD code, not mine: `stages.rs` ~1972 rewrites a blueprint step that names pipeline 12 (methodology_create) or 14 (blueprint_create) to pipeline 9 — authoring pipelines cannot be a workspace-blueprint STEP. Reading/using global blueprints+methodologies is not restricted. DECISION for you: should the walk (meta-driven) be allowed to run 12/14 steps? I have not changed it |
| Meta loops modifying the logs | `meta_loop.rs` reads the whole gap/review log, mutates it across a long model-call pass, then blindly replaced the file — dropping every gap/review the walks recorded meanwhile (pre-existing). Fixed with merge-on-write (append-only logs: the loop's rows win for the indices it read, new tail rows kept; unreadable file = Err, retried) | residual: assumes rows are never removed/reordered by anyone else (true today) |
| Walk recorders (`record_methodology_gap_ex`, `record_methodology_review`) | a damaged log is no longer overwritten; entry goes to `*.pending.jsonl`. the meta loop folds them back in before each pass (#522, made) | until then a damaged log + new gaps = captured, not processed |
| Host ↔ serve-mode pipelines (token) | only `RemotePipelines` dispatch calls a registered `execute_url`; it now sends `x-oz-call` when the registrant supplied a token. Registrants without a token (engine bridge 200–203, zcode-connector, tests/mock servers) get no header and are unaffected | risk: any NEW serve-mode pipeline binary must be rebuilt with the new `ozone_serve.rs`, and the host with the new `remote.rs`; mixing old pipeline + new host works (no token → no header); new pipeline + OLD host is REFUSED (401) because an old host sends no header — swap host first or together |
| `/consciousness/` protection | meta loops/orchestrator call the store in-process (not over HTTP). Internal HTTP callers found: `tools/e2e/provider-step.mjs` and `tools/third-party-verify/09` (they use the shared `http` helper with the host token). UI reads go through `hostGet`/the bridge with the device session | residual: confirm in the live UI that the META pane (emotion orb, pending reviews chip) still loads under strict mode; if the `bridgeOrHttp` GET path does not attach the session it will 401 |
| CORS exact origin / `/ws` Origin | allowed: `null` (Electron file://), `http(s)://localhost|127.0.0.1|[::1]` + optional numeric port | residual: Node's built-in `WebSocket` (tools/browser-mcp) — verify it sends no `Origin`; if it does with a non-loopback value it is refused. Dev servers on another hostname/IP (e.g. a LAN address) are now refused |
| `context_aggregation` / `text_analysis` | `coverage_score` / `similarity_score` are `Option<f32>` and omitted when None; grep found no consumer in `src/` or `ui/` | low |
| math proof | `verify:true` is now an error; `AnalyzeProof` with `verify:false` unchanged except `is_valid:false`/`confidence:0.0`; the graph builder's `is_verified` therefore reads false | any e2e fixture that sends `verify:true` and expects success will now fail (none found in tools/e2e) |
| code modality | `create_graph` helper now returns write errors → create fails loudly instead of leaving a container with no graph file | an unwritable `graphs/` dir now fails the call (intended) |
| text-modality slice, slug, `raw[start..end]`, merge-back lock | read through; types/borrows consistent | MERGE_BACK lock is held across `retry_until_ok` — a permanently unreadable main AMT blocks all merge-backs behind it (no-skip behavior, but a stall) |

## C. Needed before wave 1 can run (my judgment; each is an edit, none made)
1. **#518 pipeline hot-swap procedure** (stop → rebuild → spawn → re-register, credential kept) — required by the "host never restarts, pipelines may" ruling.
2. **#69 checkpoint completeness** (rule_verdicts + gate results) — required to trust kill -9 / resume.
3. **#93 part 2 + #95** (`/ws` session ticket + UI ticket fetch; MCP guard fail-closed) — before an MCP client is driven against the host.
4. **#86 identity binding** (body user_id/device_id must not be trusted) and **#77** (DeleteContainer/Rollback refusal for scoped credentials: MADE; Consciousness-target refusal #514 still open).
5. **No-skip core: #108/#115/#413** (AMT phases pause+retry, no record-and-continue, no "converged" on failures) — required for the M4 test (agent absent ⇒ durable pause).
6. **#57/#59** (single task-store owner, ~60 direct writes → durable) — task_manager is only partly done.
7. (DONE, parse-only) #522 meta reconciles `*.pending.jsonl` side files back into the gap/review logs.
8. Optional for the first waves: #84 registry row v2 + #517 Finding credential (otherwise findings stay markdown; test T-G1).
Everything else in ALL_EDITS / FORK_*_EDITS / FINAL_PASS_EDITS can follow in waves B–E.

## D. Operator decisions still holding specific edits
12/14 steps for the walk (above) · optional-tool design (#27/#36) · feasibility→yes/no (#37) · P2P dialogue limit (#51) · AMT prune vote (#55) · queue cap removal (#58) · Electron bridge strictness incl. whether `null` origin stays (#64) · peer mute (#92) · activation point for HOST-binary waves given "host never restarts".

## E. Rule recorded (operator 2026-11-14)
Meta may call non-meta; non-meta may not call into meta/consciousness. A user seeing meta files in the UI is a separate display question from the walk/meta loops using them. I will not remove or re-scope consciousness, blueprint or methodology code on my own reading of a rule — ask first.


## F. Gates added 2026-11-15 (from live run 01)
- **G0 — pipeline binary freshness (BLOCKING):** 60 of 83 pipeline binaries on this box were older than their source and 16 had none; a stale `prompt` bypassed the jurisdiction hold. The host now refuses an un-cleared `prompt` (#524), and a full `scripts/build-pipelines.sh` rebuild is running (log in the session scratchpad). Surgery waves must not start until the rebuild reports built=N failed=0 and the freshness script (compare binary mtime with `git log -1` of its crate + assets/pipelines/shared) shows 0 stale. The same check must run on EU before any sync: EU's binaries are older still (build8, 2026-11-10).
- **G1 — live proof of the no-skip intent phase:** observe `intent_phase_waiting` in a walk while outbound is held, then accept the agreements (or use the MCP model) and watch the phase resume without dropping a chunk.
- **G2 — confetti catch observed:** force a confetti response and see a row in `model_calls/confetti_catch.jsonl`; then decide #523b (where pending-review items surface).
- **G3 — MCP guard default-ON run:** supervised tools still answer the host (token via OZONE_INTERNAL_TOKEN) while a direct, token-less or Origin-bearing request is refused.

### G0 status (2026-11-15): PASSED locally
`scripts/build-pipelines.sh` (nice, jobs=2): built=67 failed=0. `prompt` carries the outbound clearance; `methodology_create` carries `remove_decision_rules` (the apply tooling's fail-closed crate check is satisfied). The mtime-vs-commit freshness script flagged `text` and `uidocument` as stale; `cargo build --release` on both returns "Finished" in 0.1 s (nothing to rebuild) — a timestamp artifact (the binary is newer than the content, older than the commit time), not a stale binary. 16 pipelines have no binary and never had one (host-native paths: zsei_query, blueprint_search, methodology_fetch, …). EU is NOT yet checked (G0 must also pass there before any sync). Backup before touching the real local store: ~/ozone-backups/pre-surgery-2026-11-15 (zsei_data 782 files, data, config.toml 0600, git head).
