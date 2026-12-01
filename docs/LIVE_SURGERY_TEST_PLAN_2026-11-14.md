# Live-surgery test plan — Ozone-Studio updates its own codebase, through its own walk, with MCP as the model call (2026-11-14, cc)

STATUS: PLAN ONLY. Nothing here has been built, run or applied. Review phase is closed except the explicitly deferred areas (§9). Every row below starts NOT RUN. Operator authored the direction: (1) rebuild → test; (2) MCP testing with the MCP client (Claude Code / ZCode) AS the model call; (3) every review finding evidenced on the call graphs; (4) the code workspace is Ozone-Studio's own repo, updated by Ozone-Studio ("live open surgery"); (5) test modalities per stage — the current stage is the UPDATE stage; (6) goal: Ozone's code modality + graphs replicate (or supersede) what the manual review found, because the same review should have been faster by traversing graphs.

This plan is additive to `MASTER_TEST_GUIDE.md` (§28 points here), `MCP_TESTING_AND_COORDINATION_GUIDE.md`, `BUILD_AND_TEST_PLAN_2026-11-10.md` (the build gate), `WALK_COMPLETION_GUIDE.md`. It supersedes none of them.

## 0. Binding principles (inherited, restated so no test violates them)
- No mocks; the real host, the real MCP fleet, a real model (the MCP client counts as one). Docs-only where the operator says capture-first.
- No fabricated metrics: every number in a result is a captured value (call-graph run id, history version, file hash, grep count) or explicitly absent. A detector's recall is reported as `found / seeded`, never as a confidence.
- No skip: a failing step PAUSES and is retried/fixed; the test ledger records `blocked` with the cause, never "skipped".
- Local first, then EU: every wave is applied and proven on the local host, diffed against EU, reconciled into local, then pushed. Never edit EU first. Local is a DR box on the old binary — the first action of the build gate is to bring it to the current build (§1).
- Operator gates stay: no push, no EU apply, no TOFU approval, no deletion without the operator's go.
- Never `pkill -f` / `pgrep -f` own text. Never print the API key.
- Don't over-verify a working parameter: once a loop count/interval works live, move on.

## 1. Stage 0 — build gate (prerequisite for everything)
Order (from BUILD_AND_TEST_PLAN, restated): `cargo check` → build → lib tests → pipelines → `npm run typecheck` → deploy local → one real walk → suites. Everything since build8 is parse-only, so expect compile errors in Wave 0 code (docs/evidence/full-review/EDIT_WAVES.md "WAVE 0"). Fix by reading each diff like a compiler (feedback memory). Exit criterion: one real walk completes on local with the call graph populated. Record the exact commit and binary hash in the ledger.

## 2. How findings are evidenced on the call graphs
Goal: every finding is a graph fact, not just a line in a markdown file.
1. Ingest the repo as a CODE workspace (workspace = Ozone-Studio repo, project-scoped graphs — scoping is real and tested). Use the existing code modality + `code-graph-mcp`; the call graph is read via `ozone_callgraph_files|events|runs|live|system` and the engine 3D call-graph layer.
2. Findings become container nodes of a `Finding` type with relations to the code nodes they cite (file/fn nodes), fields: `finding_id` (e.g. `FINDINGS_INLINE §59`, `FORK_A §66`), `edit_id` (#n), `priority`, `status` (open/edited/verified), `evidence_ref`. Relations are present/absent — no confidence. Created through the normal write path (`/zsei/write` via a pipeline credential scoped to Finding containers, never raw store edits), so they carry provenance and appear in history.
3. Each finding gets an evidence record at verification time: `{finding_id, edit_id, test_row, call_graph_run_id, history_version_before/after, command, captured_output_hash}`. Stored beside the finding container and in `TEST_ROWS_PER_EDIT.md` (EVIDENCE column).
4. UNKNOWN to resolve at the gate (not assumed): whether a `Finding` container type + cite-relations exist today. If not, that is itself edit #84-class work (registry row v2) and the findings stay in `docs/evidence/full-review/` until it lands. Test T-G1 below checks this first.

## 3. Replication benchmark — can Ozone's own code modality find what the manual review found?
Seeded-finding method: the review produced concrete, mechanically checkable defect classes with known counts (captured by grep/reading this session). The benchmark asks Ozone (via `ozone_orchestrate` over the code workspace, and via direct graph queries) to find the same sites. Recall is `reproduced sites / known sites`; precision is reported as `confirmed by reading / reported`, both as raw counts.

| id | defect class | known sites (this review; re-capture by grep at test time) | detector surface |
|---|---|---|---|
| R1 | non-atomic/ignored state writes (`fs::write`, `let _ = …write`) | ~60 host sites (#59); 65 `fs::write` in general/consciousness pipelines; 7 in task_manager (#506) | code modality pattern query |
| R2 | `.ok()` / `let _ =` discarding a write that is then reported as success | zsei_write snapshot (#504), code modality graph writes (#316), history gap/review logs (#129) | call-graph: writer → caller that ignores Result |
| R3 | literal confidence/score/importance fabricated in production code | decision_gate, 9 consciousness pipelines (#502), text_analysis 0.8, context_aggregation 0.9, lib.rs 0.9 scope edges (#112), math 0.90/0.60 (#313) | literal-in-struct-field query |
| R4 | record-and-continue on failed model call (no-skip violation) | 6 sites in amt.rs (#108/#115), fork-A list | control-flow: `Err`/parse-fail branch that does not return/await |
| R5 | unguarded `[..n]`/`truncate(n)` on Strings (multibyte panic) | context_mirror slug (#110), text/main.rs:8093 (#227), mod.rs:5242, amt.rs:3960 (#90) | slice-on-str query; the known-safe `prefix_chars_safe` helpers are the negative control |
| R6 | `DefaultHasher` for persisted ids | awaiting, proposals, thread (#102) | symbol-use query |
| R7 | literal `max_tokens` hints | 23 call sites (#113, not provider caps) | literal-argument query |
| R8 | flat `tokio::time::timeout` where the progress-aware watchdog is required | amt.rs 1495/2193/3074 (#114) | call-graph: timeout wrapper around model walk |
| R9 | relative-path data defaults in pipelines | 6 pipelines (#505) | env-default-literal query |
| R10 | UI pollers without in-flight guard | 43 `setInterval`, 3 guarded (#507) | TS modality |
| R11 | two writers of one file | tasks.json (#57/#506) | graph: two writer nodes → one path node |
| R12 | `unwrap_or_default()` on serialization feeding a write | amt.rs:619 merge-back (#415) | pattern query |
| R13 | unauthenticated surfaces / substring CORS | /ws (#93), CORS (#94), MCP guard (#95) | route table + guard-presence query |

Negative controls: for each class include at least two known-GOOD sites (e.g. `durable_write` callers, `prefix_chars_safe`, `proposals.rs` execution path) and verify they are NOT reported. A detector that reports controls is recorded as failing precision.
Superseding goal: anything Ozone reports that the manual review MISSED is captured as a new finding (`FINDINGS_FINAL_PASS`-style) with its own edit row; the manual review then counts as a baseline, not the ceiling. Timing is recorded as wall-clock captured values for both (manual review sessions vs graph-walk run) — no estimates.

## 4. MCP testing with the MCP client as the model call
Roles: Ozone-Studio host = orchestrator; Claude Code and ZCode = agent providers through `ozone-mcp` (identity/setup: `docs/AGENT_INTEGRATION_ZCODE_CC.md`). Agents have their own terms; only global (UN-level) jurisdiction applies to them; no quota gating (limits are operator-established, default none).

| id | test | pass criterion (captured, not judged by me alone) |
|---|---|---|
| M1 | `ozone_whoami` / `ozone_link` / `ozone_health` from CC | identity bound to the paired device (D-86: body ids must not be trusted — verify the binding, don't assume it) |
| M2 | `ozone_orchestrate` with a code-workspace prompt: "list non-atomic state writes in this repo" | walk completes; call graph run exists (`ozone_run_status`); result cites real file:line present in the repo; R1 recall recorded |
| M3 | MCP-as-model chain: a pipeline-9 step whose model is the MCP client (`ozone_agent_offer` → `ozone_agent_requests` → `ozone_agent_report`) | the request appears with full context; the reported answer re-enters the walk; the step is NOT a silent skip when the agent is absent (it awaits, then resumes) |
| M4 | agent absence/slow: stop answering for > watchdog | walk PAUSES durably (awaiting item visible), resumes when the agent returns; no fail-open, no fabricated vote |
| M5 | `ozone_walk_feed` / `ozone_walk_mine` while M2 runs | feed shows live steps in order; `mine` returns only this agent's work |
| M6 | held calls (`ozone_held_calls`) when jurisdiction/limits hold a call | held visible, released on operator action, nothing dropped |
| M7 | route protection / key approval: new key = PENDING_APPROVAL | first use of an unapproved key is refused; operator approval (TOFU, operator-only) then allows |
| M8 | pipeline-scoped credentials | a pipeline credential cannot call DeleteContainer/Rollback on `/zsei/query` (#77 — expected FAIL before the edit; record as the regression row) |
| M9 | shared-context protocol | `context_summary` first, `file_claim` before every edit, refusal honored, `note_add` handoff at wave end |
| M10 | per-MCP contract for every server in the fleet (`tools/e2e/mcp-contract.mjs`) | contract clean per MCP; tool-server failure honesty (FINDINGS §64) rows included |

Cross-MCP scenarios go through the graph, never MCP→MCP (MCP_TESTING §4).

## 5. Live-surgery protocol (per edit wave, one wave at a time)
Preconditions: build gate green (§1); the wave's `TEST_ROWS_PER_EDIT.md` rows exist; ledger open; operator's go for THIS wave.
1. `context_summary`; `file_claim` every file the wave touches (and nothing else); abort the wave on any refusal.
2. Baseline: capture the history version (`ozone_history`), the call-graph snapshot, and run the wave's RED tests — the regression rows must FAIL first where the finding is real (this proves the test detects the defect). A row that passes before the edit is recorded and the edit re-examined, not skipped.
3. Propose: `ozone_orchestrate` over the code workspace produces the patch proposal (the walk is the author, reviewed like any proposal); CC may author the diff as an agent-provider step. Every proposal passes the normal gates (jurisdiction, consciousness gate, awaiting-on-failure). Nothing writes files outside the history store.
4. Apply on LOCAL via the native history store (every write = a version; `/history/diff` before, `/history/restore` as the rollback). Operator approves the apply (outward-facing = confirm).
5. Rebuild the affected crate/pipeline/UI (`cargo check` → build → targeted lib tests → pipelines → `npm run typecheck`). Compile errors are fixed through the same loop, not by hand-patching around the walk.
6. GREEN: re-run the wave's rows; capture the evidence record (§2.3). Then the surrounding suites for that surface (L3 routes, L4 gates, modality fixtures).
7. Hot-reload caveat (open item): decide at the gate whether the host can swap a rebuilt pipeline in place (the "open surgery" ideal) or needs a restart between waves; record which. A restart mid-wave must resume from the kill-9 checkpoint (#69 gaps: rule_verdicts/gate results are not in the checkpoint yet — test W-A kill-9 BEFORE relying on it).
8. Release claims; `note_add` handoff with the evidence index. If any row fails → the wave PAUSES; fix or restore the history version; retry. No wave advances over a failed row.
9. After a wave is green locally for its soak period: diff EU vs local (EU may have pipelines local lacks), reconcile into local, then (operator go) push to EU and re-run the rows there.

## 6. Wave order and what each wave must prove (from EDIT_WAVES.md; order traps included)
- Wave 0 — compile the existing uncompiled code (R2/R3/R4 deep halves). Exit: build gate green.
- Wave A (state safety + security, P1): browser-reachable exposure FIRST — #93 /ws auth+Origin, #94 CORS exact-origin, #95 MCP guard fail-closed; then durable writes (#57, #59, #504, #506, #129, #415), config.toml atomic + 0600 (EU is 644: operator `chmod 600`, local first), identity binding (#86), pipeline credential scoping (#77). Tests: unauthenticated /ws refused, `Origin: null` refused, kill -9 mid-write leaves old-or-new never partial, two concurrent walks do not lose a graft, snapshot failure returns failure.
- Wave B (doctrine, P1): tri-state votes (#87–89, #98) BEFORE the first long training run; no-skip fixes (#108/#115/#413); flat-timeout → progress-aware (#114); order trap: `serde(default)` on AMT confidence fields (#420) BEFORE removing any confidence writer (#112/#414/#502). Tests: induced model failure pauses and retries (no zero-intent AMT, no fail-open), spurious vote impossible.
- Wave C (features, P1/P2): registry row v2 (#84) first, then listings/jurisdiction classification (#1/#2/#17), provider-step args (#3), Finding container type + evidence relations (§2).
- Wave D (P2) and E (P3): as EDIT_WAVES; includes UI poller layer (#507), context caps → budget-derived (#107), modality P1s (#313 math proof, #316 code graph writes).
Operator decisions still gating specific edits (do NOT proceed on these without the decision): optional-tool design (#27/#36), feasibility→yes/no (#37), P2P dialogue limit (#51), AMT prune vote (#55), queue cap removal (#58), Electron bridge strictness (#64), peer mute (#92), consciousness pipelines in/out of scope (#502).

## 7. Stage-per-modality test schedule (current stage = UPDATE)
Stage U (now): the modalities that carry the update itself — CODE (repo workspace, call graph, patch proposals), TEXT (findings/docs), DOCUMENT (document-mcp: PDF/DOCX is text with tools aggregated under the modality), GIT/HISTORY (native history store), UI (browser-mcp drive + screenshot of each tab, evidence to the run), MCP (§4). Fixtures: the repo itself; docs/evidence/full-review/*.md; the PDF/DOCX fixtures already in `tools/e2e/fixtures.mjs`.
Per-modality stage template (applies when a modality's stage comes up): S1 ingest fixture → graph has expected node/edge types; S2 analysis honest-failure (NOT-IMPLEMENTED is `success:false`, never fabricated output — math proof #313, ASR #315 are the known violators); S3 cross-modal edges; S4 context retrieval budget-derived (no per-kind cap); S5 UI viewer renders the real graph; S6 failure injection → pause/resume. Existing rows: MASTER_TEST_GUIDE §9 (fixture matrix), `tools/e2e/modalities.mjs`.
Later stages (order proposed, operator decides): image, audio, video, math, geospatial, then the deferred set in §9. Sensor-modality RAW input stays DEFERRED (operator ruling): only the honest-NOT-IMPLEMENTED behavior is tested.

## 8. The ledger
- `docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`: one row for EVERY one of the 185 distinct edit ids across ALL_EDITS, FORK_A–D and FINAL_PASS (mechanically generated; #109 appears once, as the corrected row). RESULT and EVIDENCE columns are empty until run.
- Wave ledger: for each wave — commit, binary hash, history versions before/after, rows run, rows failed/blocked with cause, call-graph run ids. Appended to CHECKLIST.md additively (never rewritten).
- Defect regression: every failure found during surgery becomes a permanent row in MASTER_TEST_GUIDE §15-style catalog.

## 9. Still NOT reviewed (deferred by the operator — "leave for later")
Modality bodies only grepped (radar, sonar, thermal, depth, hyperspectral, EM, BCI, proteomics, biology, CAD, 3D, kinematics, control; chemistry/dna beyond stubs), audio DSP maths, image decoders, geospatial geometry; UI: graphkit internals, views/engines/*, most views/capture/* bodies, Marketplace/WorkOrderTree bodies; These are planned to be reviewed BY Ozone's own graph traversal in a later stage (§3 benchmark), not by another manual pass.

## 10. Test rows added by the final pass (not RUN)
| row | test | expected before edits |
|---|---|---|
| T-G1 | `Finding` container type + cite-relations exist and can be written through `/zsei/write` | unknown — resolve first |
| T-G2 | ingest repo as code workspace; `ozone_callgraph_files` lists src/, assets/pipelines, ui/src, tools | capture counts |
| T-R1…R13 | §3 detectors, recall + controls | capture |
| T-M1…M10 | §4 | M8 expected FAIL pre-#77; M4 expected PASS only if await-on-absence works |
| T-S1 | kill -9 mid-walk, resume, compare rule_verdicts/gate results | expected GAP (#69) |
| T-S2 | induced snapshot write failure (read-only data dir) → returns failure | expected FAIL pre-#504 (phantom id) |
| T-S3 | two concurrent walks on one project, merge-back both | expected lost graft pre-#415 |
| T-S4 | unicode (CJK/accents) task title through context_mirror slug | expected panic pre-#110 |
| T-S5 | induced model failure in AMT intent phase | expected zero-intent AMT + request_fallback pre-#108 |
| T-S6 | pipeline 39 invoked without the wrapper | expected "Proceed 0.9" pre-#501 |
| T-S7 | gcal/zoom order sync with host down mid-loop, then up | expected duplicate tasks pre-#111 |
| T-S8 | `/ws` without session; `Origin: null` | expected accepted pre-#93/#94 |

| T-S9 | POST to a pipeline's 127.0.0.1:<port>/execute with no credential, and with `Origin: http://evil` | expected EXECUTES pre-#509 (FP-6) |
| T-S10 | register a pipeline; stat its `.cred` file during creation (strace/inotify or umask 022) | expected 0644 window pre-#511 |
| T-S11 | POST invalid JSON to /execute | expected handler runs on `{}` pre-#510 |

Correction (2026-11-14): `assets/pipelines/shared` is not empty and WAS reviewed (FINDINGS_FINAL_PASS FP-6); it is removed from the deferred list. R13 now includes pipeline-layer /execute.

## 11. Updates from 2026-11-26 (additive; source `docs/SUPERSESSION_SURGERY_AND_CONTEXT_REVIEW_2026-11-26.md` §5)
- **T-S2 retargeted:** ZSEIWrite (4) was removed. #504's durability (fsync tmp → rename → fsync dir) is now in the host store writer `src/zsei/storage.rs::apply_local_op`.
  - Test (a): a read-only data dir → the write is retried / reported, never a phantom success.
  - Test (b): `strace -e trace=fsync,rename` shows fsync → rename → fsync(dir) for a container write.
- **T-G1:** writes go through `/zsei/query` write variants (there is no `/zsei/write` route).
- **Wave A** durable writes: #504 lives at its new location (host). #505 now covers traversal_ml and any remaining `./` default.
- **Wave 0:** 24 general crates were removed this day (15, 19, 22, 23, 37, 1, 2, 3, 4, 11, 13, 16, 18, 20, 24–29, 33, 34, 38, 55). They are not in the compile set; each is recoverable from git (review §2).
- **New rows (not RUN):** T-CTX1–4, T-ZQ1–3, T-AUTH1, T-DEV1, T-JUR1, T-PKG1, T-TXT1, T-CODE1, T-VOICE1, T-STORE1 (definitions in the review §5).

## 12. Live surgery 2026-11-30 → 12-01 (additive; the run log)
- **Windows:**
  - d (OOM risk), A / B (memory experiments), W1 / W2 (guarded), W3 (stable with MALLOC_ARENA_MAX=2, 3 h+).
  - Each window: start → guard + sampler → offer claude-code → link real files → serve requests → record in the register.
- **Found live and fixed:**
  - O1 arena fragmentation;
  - S1 vault label;
  - S5 missing containers;
  - S11 / S11b / S11c BitNet format + stop.
- **Found live, fix built (restart pending):** S15 / T1 the 1800 s kill; S7 / T5 the exclusion labels; S10 / T6 vote capture; S6 / T7 the self-feeding AMT walks; T2 rejected candidates; T3 .gml route.
- **Found live, open:** S2 / T4 3-way votes; T1b resume from progress; S8 text cost on line transcripts; S12 / S13 / T8 privacy + P2P indicators.
- **Protocol additions (kept for every future wave):**
  - (1) a request watcher that reports everything created after the host's start (no hidden backlog);
  - (2) the scratchpad is wiped by a PC restart: keep watchers / probes under `target/build_logs/`;
  - (3) never `pgrep -f` / `pkill -f` a pattern that is in your own command line (it matched the shell, 2026-12-01);
  - (4) answer votes only after computing the exact offsets (`target/build_logs/para.py` for line-paragraph transcripts);
  - (5) after any rebuild of a crate the host compiles, never edit a host-compiled file while the host build runs (restart the build instead).
- **Test matrix for the next waves:** MASTER_TEST_GUIDE §29 (all pipelines + all flows + monitoring).
