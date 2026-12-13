# Per-edit test rows (mechanically generated 2026-11-14 from ALL_EDITS + fork + final-pass edit tables — one row per edit, none omitted)

Columns: edit id, source file, priority, surface (RS = host/pipeline Rust → L1 unit + live walk; MCP/JS = node contract via ozone-mcp; UI = browser-mcp drive + screenshot; ? = classify at surgery time), edit text (truncated 110 chars). Result columns empty until run: `RESULT` (pass/fail/blocked), `EVIDENCE` (call-graph run id / history version / file hash). No row is pre-filled as passing.

| edit | table | pri | surface | edit text | RESULT | EVIDENCE |
|---|---|---|---|---|---|---|
| #1 | ALL | P1 | RS+MCP/JS+UI | Marketplace LISTINGS: jurisdiction classification (declared + classified + requires) on tool/methodology/pipel |  |  |
| #2 | ALL | P1 | RS | Rename "offer" → "listing" (UI strings, docs, routes with compat aliases, file names read under both) |  |  |
| #3 | ALL | P1 | RS+MCP/JS | Provider-step argument derivation: store `input_schema` per tool from MCP `tools/list`; one registered zero-sh |  |  |
| #4 | ALL | P1 | RS | Record link-time rejections (unsupported extension/modality) as capability gaps kind `modality`; then remove ` |  |  |
| #5 | ALL | P2 | RS | Meta duplicate detector (proposal + awaiting item, never auto-merge); then remove `run_deduplication` citing i |  |  |
| #6 | ALL | P2 | RS | Relationship constructors: Supersedes (AMT versions, methodology update/merge, blueprint bumps), SourcedFrom ( |  |  |
| #7 | ALL | ? | RS | `order_for_search`: do not hold MODEL_CACHE across ranking; cache the registry stamp; read OZONE_KEYWORD_BACKE |  |  |
| #8 | ALL | P2 | UI | Show awaiting jurisdiction RequireConfirmation reviews in the work-order tree/held-calls view with an explicit |  |  |
| #9 | ALL | P2 | RS+MCP/JS | Ozone Vault per spec (encrypted store, lease-only access, no HTTP reveal, audit, UI, farm-vault migration, met |  |  |
| #10 | ALL | ? | MCP/JS | Document-extraction real run (document-mcp registered on the EU? pdf/docx E2E) + a per-modality tool aggregati |  |  |
| #11 | ALL | P1 | MCP/JS | Regenerate `system_call_graph.json` after the gate; add the drift check to the suite |  |  |
| #12 | ALL | P3 | RS | Marketplace: coalescing many publishes into one push |  |  |
| #13 | ALL | P3 | UI | UI designs: Fan-out Lens, AMT growth, blueprint forge finale, step wave, run_state/span_out frames, Farm lens, |  |  |
| #14 | ALL | ? | RS | Docs: LATENCY_AUDIT.md candidate statuses (C3/C4/C6/C7 built; C5 superseded), GRAPH_RELATIONSHIP_REGISTRY rewr |  |  |
| #15 | ALL | P1 | DOC | Re-run the seven area reviews (A1–A7) for the unreviewed code; each returns FINDINGS + EDITS_NEEDED |  |  |
| #16 | ALL | ? | RS | Training readiness verification at the first real run: dataset groups > 0, held-out evaluation, promotion yes/ |  |  |
| #17 | ALL | P1 | RS+UI | Jurisdiction requirements over METHODOLOGIES / BLUEPRINTS / MODALITIES / PIPELINES / LISTINGS: `applies.items` |  |  |
| #18 | ALL | P1 | RS | Assistant operator-action findings (awaiting items by kind, unaccepted requirements, pending keys, parked link |  |  |
| #19 | ALL | P2 | RS | Degraded tool → capability gap/proposal bridge |  |  |
| #20 | ALL | P1 | DOC | Register new call sites in ZERO_SHOT_CALL_REGISTRY (provider-step args, duplicate vote, optional listing-juris |  |  |
| #21 | ALL | P3 | DOC | Stale doc notes: EDIT_MANIFEST "still open: store_local sync write" (now queued with backpressure) |  |  |
| #22 | ALL | P1 | RS | UI: Retry button for failed/interrupted/parked tasks and work-order children (`/task/retry`); Revoke beside Ap |  |  |
| #23 | ALL | P2 | RS | Modality node-event posts: stop swallowing failures silently (count per run, one warning, capture-row note); b |  |  |
| #24 | ALL | P2 | RS | Re-read dna and kinematics (and any modality with many synthetic markers) for fabricated-output regressions |  |  |
| #25 | ALL | P2 | RS+UI | UI `useRuns`/`useRunEvents`: set runs only when changed, stable `watched`, incremental sorted insert instead o |  |  |
| #26 | ALL | P3 | RS | `zsei/storage.rs`: treat a short/truncated mmap (shorter than the header/record slice) as a load error, not an |  |  |
| #27 | ALL | P1 | RS | `optional` (KEEP the flag; it means 'absence is not a gap'): an attempted optional provider that fails PAUSES/ |  |  |
| #28 | ALL | P1 | RS | Check walk_expansion + cancellation between ready steps inside the `for` |  |  |
| #29 | ALL | P1 | RS | Validate/repair `depends_on` at blueprint population (dangling/cyclic), topological order; deadlock branch → p |  |  |
| #30 | ALL | P1 | RS | Step bookkeeping: `update_step`/`update_progress` errors → log + durable retry or pause |  |  |
| #31 | ALL | P3 | RS | `complete_step` helper (dedupe the two branches); drop the non-binding `max_iterations` guard |  |  |
| #32 | ALL | ? | RS | OPTIONAL design: concurrent independent steps under the gate's Lane tier (needs positional-context ruling) |  |  |
| #33 | ALL | P1 | RS | Context-flow capture: `sources`/`excluded` object ids on `ContextSection`/`ContextRecord`, filled at every `as |  |  |
| #34 | ALL | P2 | RS | Consumers of context records (served_window_exceeded repeats; per-call-site context quality → context-selectio |  |  |
| #35 | ALL | P2 | RS | Stage 3 reuse: record methodology versions on stored blueprints and re-plan when a cited rule was retired/spli |  |  |
| #36 | ALL | P1 | RS | Optional-tool decision site: extend `rule_gate_rounds` with one batched asymmetric yes/no per optional+registe |  |  |
| #37 | ALL | P2 | RS+UI | Replace the model-self-reported `overall_feasibility` (high/medium/low, default "medium") control signal with  |  |  |
| #38 | ALL | P3 | RS | Stage 4 'Skipped (no AMT)' → error/pause |  |  |
| #39 | ALL | P1 | RS | After stage 4/E15: if the simulation raised clarifications (and a yes/no strength-N says no reasonable default |  |  |
| #39b | ALL | P1 | RS | Stage 5 gate: accept exactly `Approve`/`Decline`; any other decision string = not judged (await); fix the FAIL |  |  |
| #40 | ALL | P1 | RS | Re-plan prompt must carry the previous plan + simulated risks/needs/availability facts + clarifications; recor |  |  |
| #41 | ALL | P3 | RS+UI | One stage numbering across code/log markers/UI/docs (+ mapping table) |  |  |
| #42 | ALL | P2 | RS | Close the prediction↔execution loop: record per step predicted needs present? produces observed? (facts) for m |  |  |
| #43 | ALL | P1 | RS | Replace attempt caps (meta gap draft 10, amt re-expansion 10) with escalating backoff + visible stuck state/ri |  |  |
| #44 | ALL | P1 | RS | Methodology compliance check: pause/hold+retry instead of continuing without a verdict |  |  |
| #45 | ALL | P1 | RS | File-role classification: retry/pause until every attached graph is classified (no empty/partial proceed) |  |  |
| #46 | ALL | P1 | RS | `complete_or_park` failure: durable retry + OperatorActionNeeded |  |  |
| #47 | ALL | P2 | RS | Post-execution (stage 12) failures: durable retry item |  |  |
| #48 | ALL | ? | RS | Ignored results → durable retry/pause: work_order.rs:59 graft_item (P1: completion semantics), persist_chat_tu |  |  |
| #49 | ALL | P2 | RS+MCP/JS | MCP graph unknown relations: map to RelatedTo + original name instead of skipping |  |  |
| #50 | ALL | P3 | RS | review.rs: traversal failure → warn + ripple |  |  |
| #51 | ALL | P2 | RS | P2P dialogue: replace the daily turn cap/hop cap/size cap with an operator-established `usage_limits` key (`p2 |  |  |
| #52 | ALL | ? | RS | `new_thread_id`: blake3 of the normalized topic instead of `DefaultHasher` (not stable across Rust builds → pe |  |  |
| #53 | ALL | ? | RS | Inverted keyword index maintained at the write choke point, rebuilt at boot; all search strategies use it for  |  |  |
| #54 | ALL | P2 | RS+MCP/JS | Flip `OZONE_SEARCH_DEFAULT` to `token` after the first evaluation run (keyword-measure); keep scan/exact as ba |  |  |
| #55 | ALL | P2 | RS | AMT branch prune: replace the weighted-score removal with a unanimous yes/no strength-N vote over the facts; k |  |  |
| #56 | ALL | P2 | RS | `rank_methodologies` → shared token ranker (`keyword_program::order_for_search`), no JSON serialization on the |  |  |
| #57 | ALL | P1 | RS | TASK STORE durability/perf: atomic durable write (replace) at minimum; per-task files or append-only journal + |  |  |
| #57b | ALL | P1 | RS | Blueprint persistence: durable write + retry; a failed persist pauses stage 3 (no 'proceeds, nothing reusable' |  |  |
| #58 | ALL | P2 | RS | `enqueue_task`: never refuse (hold/queue); wire or remove `max_queued_tasks`; show queue depth in UI |  |  |
| #59 | ALL | ? | ? | Route all state/content writes through `durable_write` (AMT files, blueprint body, index files, config.toml, t |  |  |
| #60 | ALL | P1 | RS | `/config/set`: atomic durable write of config.toml (+ `.prev`), mode 0600 on write and at boot |  |  |
| #61 | ALL | ? | ? | config.toml permissions: local 664→600 now; EU 644→600 is an OPERATOR action (`chmod 600 /opt/ozone-studio/con |  |  |
| #62 | ALL | P2 | RS | Replace runtime `std::env::set_var` (28 sites) with a process-global config cell + `Command::env`; keep set_va |  |  |
| #63 | ALL | P3 | RS | `/config/set`: validate numeric ranges (no `as u16/u32` truncation), error names the bad field |  |  |
| #64 | ALL | P2 | MCP/JS+UI | Electron hardening: will-navigate block, setWindowOpenHandler deny + openExternal(https), IPC sender-origin ch |  |  |
| #65 | ALL | P2 | MCP/JS | MCP tool servers: chunk instead of refusing/truncating (document-mcp 200 MB refusal + 500-row cut, farm 32 KB, |  |  |
| #66 | ALL | P1 | RS+MCP/JS | Path guard for file-reading tools: `tools/shared/pathguard.mjs` (link roots + data dir, realpath) in every ser |  |  |
| #67 | ALL | P2 | RS+MCP/JS | Auth hygiene: purge expired challenges per insert + bind to connection; domain-separated signed message (coord |  |  |
| #68 | ALL | P3 | RS | Custom `Debug` for ModelConfig/AvailableModel/VoiceConfig that never prints `api_key` + a test |  |  |
| #69 | ALL | ? | RS | Checkpoint completeness: add rule_verdicts, gate_result, jurisdiction_gate_result, simulation_result, classifi |  |  |
| #70 | ALL | P2 | RS | Consciousness store: append-only journals for experiences/gate decisions/emotional history/reflections (no rem |  |  |
| #71 | ALL | ? | RS | Remove the unbounded in-memory `version_history` (full container clone per update); serve `GetVersionHistory`  |  |  |
| #72 | ALL | ? | RS | Shared journal+compaction primitive in `durable_write` and migration of the hot whole-document rewrites (graph |  |  |
| #73 | ALL | P2 | RS | run_spans: per-run small files + time-bounded in-memory working set instead of one growing map |  |  |
| #74 | ALL | P2 | RS+MCP/JS | MCP registry: replacing/changing an existing tool's endpoint/transport/capabilities needs operator confirmatio |  |  |
| #75 | ALL | P3 | UI | UI: one shared poll/subscribe scheduler (dedupe, visibility pause, prefer WS events) |  |  |
| #76 | ALL | P3 | RS | Modalities: one shared `prompt_call.rs` replacing ≈22 copies of the prompt-pipeline spawn code |  |  |
| #77 | ALL | ? | RS+MCP/JS | Variant-scoped (and project-scoped) pipeline credentials on `/zsei/query`: no Delete/Rollback/Unlink for `x-oz |  |  |
| #78 | ALL | P3 | RS+MCP/JS | ZSEIQuery surface: remove 12 superseded unimplemented variants (cite superseders), implement `Rollback` via `r |  |  |
| #79 | ALL | P3 | RS | Schema-only enums: ledger the 198 unused variants by group (designed-not-built: consciousness taxonomy, integr |  |  |
| #80 | ALL | P3 | RS | Dead code: (a) remove orphan `src/zsei/hooks.rs` (superseders: graph_fanout, modality semantic inference, cros |  |  |
| #81 | ALL | ? | RS | `build_amt`: derive `validation_streak`/`amt_validated` from the builder's real convergence (not the literal 5 |  |  |
| #82 | ALL | P3 | RS | entry_gate: record `entered` not a constant `allowed` verdict; refresh header comment |  |  |
| #83 | ALL | P2 | RS | Remove the keyword-heuristic `pre_task_gate` (pattern tables, literal confidence 0.85, ethical_score); record  |  |  |
| #84 | ALL | ? | RS+MCP/JS | REGISTRY ROW v2 (enabling #1, #3, #6, #17, #66): each MCP server declares per tool `modality`, `input_schema`, |  |  |
| #85 | ALL | P2 | RS | Incremental training dataset: persist builder offset + running counters/labels, append only new groups, TrainM |  |  |
| #86 | ALL | P2 | RS+MCP/JS | Bind identity: derive user_id/device_id from the validated session on /orchestrate, /zsei/query, /mcp/call, ch |  |  |
| #87 | ALL | ? | RS | Jurisdiction vote Undetermined ⇒ HOLD (never 'shapes only') when `detection.vote` is on; decision row `held_vo |  |  |
| #88 | ALL | ? | RS | Tri-state vote primitive (`Tri::{Confirmed, Rejected, Undetermined}`), migrate decision sites (Undetermined re |  |  |
| #89 | ALL | P2 | RS | `parse_yes_no`: accept the tolerated definite shapes (bare YES/NO, `Yes.`, `{"answer":"yes"}`); keep None for  |  |  |
| #90 | ALL | ? | RS | Fix unguarded `[start..end]` slicing of model text (mod.rs:5242–5245 on_step_complete, amt.rs:3960–3962): use  |  |  |
| #91 | ALL | P2 | RS | on_step_complete: record + retry a failed/unparseable alignment review; (operator question) also review once o |  |  |
| #92 | ALL | ? | RS+UI | P2P hygiene: log peer id + length + hash only (not bodies); per-peer backoff/mute for stranger marketplace spa |  |  |
| #93 | ALL | ? | RS+MCP/JS+UI | WebSocket auth: single-use ticket + exact Origin allow-list on `/ws`, per-session scope filtering of the strea |  |  |
| #94 | ALL | ? | RS+MCP/JS+UI | CORS: exact Origin parsing (no substring, no blanket `null`), Electron on `app://` or a loopback origin, read  |  |  |
| #95 | ALL | ? | RS+MCP/JS | MCP server guard fail-closed by default; supervisor exports token env to children; reject any Origin header an |  |  |
| #96 | ALL | P2 | MCP/JS | terminal-mcp: argv parsing + `shell:false`; confine cwd/path args; full output to a file with chunk handle (no |  |  |
| #97 | ALL | P3 | MCP/JS | Remove hard-coded `/home/rebornbeat` defaults (web-mcp, git-mcp, visual-mcp, code-mcp, SetupWizard); derive fr |  |  |
| #98 | ALL | ? | RS | Reasoning salvage: never for yes/no or closed-schema calls; schema-validate and prefer the LAST JSON elsewhere |  |  |
| #99 | ALL | ? | RS | Confetti: without a definite judge choice treat as FAILED attempt (next candidate); keep rescue only for ident |  |  |
| #100 | ALL | P2 | RS | `prompt_normalization`: use the real primary/configured model identity for the processing-path decision (no ha |  |  |
| #101 | ALL | ? | RS | Count/surface `ProcessedChunk` deserialize failures (pause/retry, shape in the event) + contract test with rea |  |  |
| #102 | ALL | ? | RS | Stable ids: blake3 for awaiting ids, proposal review ids, P2P thread ids (+ legacy-id compatibility lookup for |  |  |
| #103 | ALL | ? | RS | Awaiting store on the journal primitive: durable ordered appends, in-memory index, coalesced attempts, archive |  |  |
| #104 | ALL | P2 | RS | durable_write: fsync file + temp + parent dir for `replace`; policy-based `sync_data` for appends (strict for  |  |  |
| #105 | ALL | P2 | RS | durable_write: async variants / spawn_blocking for large replaces and async call sites; first-attempt stall me |  |  |
| #106 | ALL | P2 | RS | Visible stuck retries: registry of active `retry_until_ok` operations in stats()/`/durable_writes`/UI + Operat |  |  |
| #107 | ALL | P2 | RS | context_needs: per_kind_limit literal 5 → budget-driven fill; context_mirror truncate(max) budget-derived + re |  |  |
| #108 | ALL | P1 | RS | AMT intent phase: failed/unparseable chunk call → pause+retry, never counts toward convergence; request_fallba |  |  |
| #109 | ALL | P3 | ? | (CORRECTED → P3, superseded by #113) literal max_tokens are hints only, not sent unless OZONE_API_FORCE_MAX_TO |  |  |
| #110 | ALL | P1 | RS | context_mirror slug(): truncate by chars, not bytes (panic on multibyte) |  |  |
| #111 | ALL | P2 | MCP/JS | gcal/zoom order sync: hostPost try/catch, per-item map save, retire-failure handling, atomic map/token writes; |  |  |
| #112 | ALL | P2 | RS+UI | Remove literal 0.9 confidence on jurisdiction scope edges (lib.rs:234/249) and its UI display; speaking wavefo |  |  |
| #113 | FORK_A | P3 | RS | Rename literal `max_tokens` hints to a non-cap field (supersedes #109: they are NOT sent by default) |  |  |
| #114 | FORK_A | P1 | RS | AMT intent/pair/lane dispatch: replace flat `tokio::time::timeout` with `progress_bounded` stall budget |  |  |
| #115 | FORK_A | P1 | RS | Lane failure → pause + full-chain retry; return LaneOutcome and gate AMT completion on it |  |  |
| #116 | FORK_A | P2 | RS | Methodology attribution: only the named methodology; unresolved = unattributed, no methodology score |  |  |
| #117 | FORK_A | P2 | RS | get_container Err in member/rank/enrich loops → retry, not silent drop |  |  |
| #118 | FORK_A | P1 | RS | Domain search: retry on Err; prefer exact-name match over first() |  |  |
| #119 | FORK_A | P1 | RS | Synthesized methodologies enter as drafts via refinement meta loop, not live store/state; create failure retri |  |  |
| #120 | FORK_A | P2 | RS | Record methodology gap when synthesis fails |  |  |
| #121 | FORK_A | P2 | RS | Remove `min(3)` layer cap; explicit branch→intent link; unattributed layer |  |  |
| #122 | FORK_A | P3 | RS | Record non-convergence; use id_to_idx in cross-ref loop |  |  |
| #123 | FORK_A | P1 | RS | Verify model `source_sentence` against chunk text before setting verified/chunk evidence |  |  |
| #124 | FORK_A | P1 | RS | Unresolved detail parent → re-ask/pause or explicit unattributed node; key by node_id not name |  |  |
| #125 | FORK_A | P2 | RS | Window-guard branches_summary/known_details in detail prompt |  |  |
| #126 | FORK_A | P2 | RS | Cross-ref pair selection by relevance, record pairs considered/judged, retry failures, de-dup, drop duplicate  |  |  |
| #127 | FORK_A | P2 | RS | Deterministic tie-break in `dominant()` |  |  |
| #128 | FORK_A | P2 | RS | Enrich hop: window-budgeted, retry traverse/search/get on Err, remove 12/6/5000 caps |  |  |
| #129 | FORK_A | P1 | RS | Gap/review logs: never replace on failed read/parse; JSONL append under lock |  |  |
| #130 | FORK_A | P1 | RS | Typed WalkFailure instead of substring `is_pausable_failure` |  |  |
| #131 | FORK_A | P1 | RS | I-loop wait indefinite/pausing; voice failure pauses with audio checkpointed |  |  |
| #132 | FORK_A | P3 | RS | `validation_status` from configured strength; retry/surface load_pipeline_index and set_* failures |  |  |
| #133 | FORK_A | P3 | RS | K-registry knob for User-tier batch width; poisoned-mutex handling; single-pass JSON candidate scan |  |  |
| #213 | FORK_B | P1 | RS | Unparseable consciousness store file ⇒ rename aside + OperatorActionNeeded; never overwrite with empty |  |  |
| #214 | FORK_B | P2 | RS+MCP/JS | Same for assistant_followups.json (dup follow-ups) and i_loop_state.json (unreadable ⇒ busy/unknown) |  |  |
| #215 | FORK_B | P2 | RS | Remove 1000/100 caps (archive instead), incremental persistence, per-update trigger list |  |  |
| #216 | FORK_B | P3 | RS | Drop literal significance/intensity/valence constants; stop writing as ml_prediction_weight |  |  |
| #217 | FORK_B | P3 | RS | Migration: missing experience_type ⇒ unknown; no default significance; keep unparsable rows |  |  |
| #218 | FORK_B | P2 | RS | Durable retry queue for experience→graph mirror failures; sort+dedup keywords |  |  |
| #219 | FORK_B | P2 | RS | Assistant digest: drop max_tokens 350; no dedup-hash on failed digest; hold when no meta model |  |  |
| #220 | FORK_B | P3 | RS | Assistant policy thresholds into config |  |  |
| #221 | FORK_B | P2 | RS | keyword_settle: omit max_tokens 1500, drop 200-item cap, halve-and-retry failed chunks |  |  |
| #222 | FORK_B | P2 | RS | Replace modality take(N)/MAX_KEYFRAMES with chunked passes over all items; note "N of M" where cut |  |  |
| #223 | FORK_B | P2 | RS | Fold modality llm_zero_shot max_tokens into #109 removal |  |  |
| #224 | FORK_B | P1 | RS | Network resilience metrics: real algorithms or omit |  |  |
| #225 | FORK_B | P1 | RS | Haptic KNN: real ranked distances, no literal 0.8/0.7 |  |  |
| #226 | FORK_B | P2 | RS | IMU harmonics: rank by power |  |  |
| #227 | FORK_B | P1 | RS | Text modality: char-boundary-safe slices at 8093 and 5533; wire/remove overlap skip |  |  |
| #228 | FORK_B | P3 | RS | Delete unreachable fabricated EEG channels block |  |  |
| #229 | FORK_B | P1 | RS+UI | UI: no invented 1/1 or 0/0 identity; ids only from session |  |  |
| #230 | FORK_B | P2 | UI | UI chat: host is source of truth, merge by turn id, server ids as keys |  |  |
| #231 | FORK_B | P1 | RS+UI | Gate /pipeline/ui-component by session, hash-verify, sandbox iframe instead of new Function |  |  |
| #313 | FORK_C | P1 | RS | Proof analysis: is_valid/confidence absent unless a verifier ran; populate gaps or report not performed; FAIL  |  |  |
| #314 | FORK_C | P2 | ? | Option<f32>/remove confidence for "0.0 = not computed" fields |  |  |
| #315 | FORK_C | P2 | RS | Audio Transcribe/Diarize → Err (route to ASR tool) instead of Ok-empty |  |  |
| #316 | FORK_C | P1 | RS | Code modality: propagate graph write errors; file before container; UpdateGraph success:false on failed write; |  |  |
| #317 | FORK_C | P2 | ? | control + geospatial: windows_for instead of take(25)/80 chars; propagate llm label failures (6 sites) |  |  |
| #318 | FORK_C | P3 | ? | Delete 54 dead fabricated bodies behind early returns; guard test on allow(unreachable_code |  |  |
| #319 | FORK_C | P2 | RS | Shared durable (temp+fsync+rename) graph writer for 16 save_graph copies |  |  |
| #320 | FORK_C | P2 | RS | One shared async llm_zero_shot (tokio::process, watchdog, typed retry) replacing 18 blocking copies |  |  |
| #321 | FORK_C | P2 | ? | Remove graph-construction take(N) caps (hyperspectral 200, EM 50, CAD 50, PNG tEXt); honor joint_ids; "N of M  |  |  |
| #322 | FORK_C | P3 | MCP/JS | Per-modality capability table (implemented / provider-only / not implemented) in docs and a surface; verify ch |  |  |
| #413 | FORK_D | P1 | RS | AMT container persist failure → retry_until_ok (no continue with amt_container_id None); tree serialize failur |  |  |
| #414 | FORK_D | P2 | RS | Real blake3 content_hash (or absent) and drop literal integrity_score 1.0 for AMT container |  |  |
| #415 | FORK_D | P1 | RS | merge_back_to_main: target container's current object_store_path (not earliest file); no unwrap_or_default ove |  |  |
| #416 | FORK_D | P2 | RS | Prior-generation lookup propagates errors; reverse ContinuedBy edge retried; tree files via durable_write |  |  |
| #417 | FORK_D | P2 | RS | Step retries: no literal cap of 1, retry/pause for every pipeline (confirm run_checkpoint behaviour first) |  |  |
| #418 | FORK_D | P2 | RS | resolve_context_limit: unknown window for unregistered id (recorded/hold), checked cast |  |  |
| #419 | FORK_D | P3 | RS | ResponseVoiceSpec fields Option<f32>; no fabricated 0.5 |  |  |
| #420 | FORK_D | P1 | RS | ORDERING: add #[serde(default)] to AMTNode/AMTRelation confidence BEFORE removing mirror-confidence writers; r |  |  |
| #421 | FORK_D | P2 | RS | render_within_budget: split into extra calls instead of dropping user-derived text |  |  |
| #422 | FORK_D | P2 | UI | TaskDetailPanel awaiting fetch error: keep last item + "could not refresh" |  |  |
| #423 | FORK_D | P2 | UI | UnifiedSearch: per-source error note; server-side capture search |  |  |
| #424 | FORK_D | P3 | UI | StatusBar unknown≠0; App web-mode config-failure banner/retry; shared usePolled in-flight guard |  |  |
| #425 | FORK_D | P3 | UI | Replace literal display caps (20/20/8/50) with paging |  |  |
| #501 | FINAL_PASS | P2 | RS | Pipeline 39 Evaluate refuses un-wrapped execution (ReviewFailed), no simulation |  |  |
| #502 | FINAL_PASS | P2 | RS | Remove literal importance/confidence/quality in consciousness pipelines; serde default first |  |  |
| #503 | FINAL_PASS | P2 | ? | text_analysis similarity / context_aggregation coverage computed or removed |  |  |
| #504 | FINAL_PASS | P1 | RS | zsei_write snapshot: propagate write errors, durable writes |  |  |
| #505 | FINAL_PASS | P2 | ? | Host passes data root in envelope; no relative ./ defaults |  |  |
| #506 | FINAL_PASS | P1 | RS+MCP/JS | task_manager: single tasks.json owner, no `let _ =` writes |  |  |
| #507 | FINAL_PASS | P3 | UI | Shared visibility-aware in-flight-guarded poller |  |  |
| #508 | FINAL_PASS | P3 | UI | UI shows host-unreachable after consecutive poll failures |  |  |
| #509 | FINAL_PASS | P1 | RS | Pipeline /execute requires host-issued credential; reject browser-origin requests |  |  |
| #510 | FINAL_PASS | P2 | RS | Malformed envelope → 400, not empty-action |  |  |
| #511 | FINAL_PASS | P1 | RS | Credential file created with mode 0600 (no write-then-chmod window) |  |  |
| #512 | FINAL_PASS | P3 | RS | Durable capture append + monotonic span id; honest HTTP status |  |  |
| #524 | LIVE-RUN | P1 | RS | Stale-binary gate (prompt without clearance refused) | PASS (unit) + live: 36 calls after rebuild, 0 successful, all held | docs/evidence/live-surgery/LIVE_RUN_01_2026-11-14.md addendum |
| #108(part) | LIVE-RUN | P1 | RS | AMT intent retry on held/failed chunks | PENDING live (compiled, lib tests 334/334) | G1 |
| #523(part) | LIVE-RUN | P1 | RS | confetti catch at 7 text sites | PENDING live | G2 |
| #95 | LIVE-RUN | P1 | MCP/JS | MCP guard default ON + Origin/Host refusal | PENDING live | G3 |

## Rows for edits numbered after the table was generated (2026-11-15) — surface | state | RESULT (level reached) | EVIDENCE
| #513 | SURGERY_PREREQUISITES §7 | P1 | RS | /consciousness/* protected | made | LIVE-VERIFIED (scratch host, strict): 401 without credential, 200 with internal token, 401 with pipeline credential | LIVE_RUN_01 |
| #514 | same | P1 | RS | /zsei/query,/write refuse /Consciousness/* for scoped credentials and non-meta | NOT made | — | — |
| #515 | same | P1 | RS | /mcp/call and MCP dispatch refuse consciousness targets; agents are non-meta | NOT made | — | — |
| #516 | same | P1 | RS | caller-role field (meta/core vs external) in the executor path | NOT made | — | — |
| #517 | same | P2 | RS | Finding/evidence writer credential | NOT made | — | — |
| #518 | same | P2 | RS/CLI | pipeline hot-swap procedure | NOT made (manual stop/rebuild/respawn works) | — | — |
| #519 | same | P3 | admin | release stale R2/R3/R4 claims | NOT done | — | — |
| #520/#521 | same | — | — | (withdrawn: consciousness hooks stay) | withdrawn | — | — |
| #522 | EDITS_APPLIED_PREP | P1 | RS | meta reconciles *.pending.jsonl into gap/review logs | made | COMPILED, lib tests pass; NOT live | — |
| #523/#523b | EDITS_APPLIED_PREP | P1 | RS | confetti never dropped: catch at 7 text sites made; pending-review marking not made (meta log, #528) | part | COMPILED; NOT live | — |
| #525 | EDITS_APPLIED_PREP | P1 | RS/UI | auto-created meta-owned Ozone-Studio workspace | NOT built (design; user permissions decision pending) | — | — |
| #526 | same | P1 | RS | meta edits land on a clone via history store, promoted after rows pass | NOT built | — | — |
| #527 | same | P1 | design | clone mechanism (git worktree vs directory copy) | decision needed | — | — |
| #528 | same | P1 | RS | confetti catch → ripple + shared-context mirror → meta loop acts | NOT built | — | — |
| #529 | same | docs | docs | methodology #58 (meta self-surgery) drafted | made (draft only) | docs | docs/evidence/methodology-final/drafts/58_* |
| #530 | SUBSCRIPTION | P1 | RS/UI | subscription model class: allow_subscription_models (default ON), MCP/agent as model not paid | made | COMPILED, UI typecheck, lib tests 334/334; NOT live | commit 777a8dd |
| #531 | GATE G0 | P1 | ops | pipeline freshness: 67 rebuilt, 0 failed; prompt/methodology_create carry required markers | made | PASS locally; EU NOT checked | SURGERY_READINESS §G0 |

## Results ledger for rows in the generated table that have since been exercised (the generated rows above keep empty RESULT cells on purpose; this is the capture)
| edit | level reached | evidence |
|---|---|---|
| #93 (Origin), #94 | LIVE-VERIFIED | /ws 403 evil.example & localhost.evil.example, 101 for localhost:5173, null, [::1]:8767, no Origin; CORS only localhost:5173 |
| #77 (part) | LIVE-VERIFIED | scoped credential refused DeleteContainer/Rollback (nonexistent id, scratch), read allowed |
| #509 | LIVE-VERIFIED (+ integration test) | task_manager --serve: 401/401/401/400/200; remote_dispatch test sends x-oz-call only when registered with a token |
| #510, #511 | LIVE-VERIFIED | 400 on bad JSON; secret file mode 600 under umask 022 |
| #313, #316, #504, #506(part), #503, #111, #110, #90, #227, #415(part), #129 | COMPILED + lib/pipeline tests where they exist; NOT individually live-observed | commits 3e9c92a, 1e81462, 1d79c4e |
| #108(part) | COMPILED, lib tests; live wait event not yet observed | gate G1 |
| #95 (guard default ON) | node --check only; NOT run live | gate G3 |

2026-11-26 note (additive):
- **#504:** zsei_write is removed. The durability is ported into the host store writer (`src/zsei/storage.rs::apply_local_op`); the test is T-S2(a/b).
- **#503:** the text_analysis half is moot (crate removed); the context_aggregation half stands.
- **#505:** now traversal_ml + any remaining `./` default.

## Rows 2026-11-27 → 11-30 (surface | state | RESULT | EVIDENCE)
| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| G-EDIT single registered copy (276b15a) | 17 crates load / save | compiled | UNIT-TESTED (crate tests 11-30) | c34dee7 test pass |
| /graph/file + graph_for_path (a27ec04) | host route, graph-mcp hostGraph | compiled, release built | NOT LIVE-CALLED yet (the tool path is guarded; the link path is live) | — |
| text call site mandatory (7831064) | text Analyze | unit-tested | UNIT-TESTED (asserts the designed failure); LIVE: a failure observed, not yet a success with a served model | host_run_2026-11-30.log |
| analysis_failure (11-30) | graph_on_link, graphs.rs text arm | host check | PENDING release + live re-link | — |
| KiCad 10 net list (11-30) | kicad.rs | release built | REAL-DATA (LoRa 43 = file) + LIVE (container 53273) | c34dee7, ledger row 53272 |
| control repeated roots + DC gain | control | unit-tested | UNIT-TESTED (25 / 25); fallback removed after: RE-TEST pending | — |
| geospatial line through polygon vertices | geometry.rs | unit-tested | UNIT-TESTED (28 / 28) | — |
| radar / video / chemistry test fixes | tests | unit-tested | OK (chemistry key-chain removal: RE-TEST pending) | — |
| EEG confidence / quality removed + band powers on channels (c1ffb93) | eeg | unit-tested (3) | REAL-DATA only via the dropped npz path; native formats NOT RUN | — |
| BiologyGraphs tests restored (eefd88f) | graph-mcp | run | 4 / 4 | — |
| graph-tool extractors on native readers | pcb, phylogeny, signal | run | REAL-DATA (3 boards, otl_primates = study, KaraOne 1433 r) | divergence review §14 |

## Rows 2026-12-01 (surface | state | RESULT | EVIDENCE) — every edit of the day; levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA
| Edit | Surface | State | RESULT | EVIDENCE |
|---|---|---|---|---|
| S1 vault label guard (label == secret refused; ApiKey label must be an env-var name; refused label never audited) | src/vault.rs | unit-tested | vault:: 5 / 5 (new: a_secret_typed_as_the_label_is_refused…) | 5edf43b |
| S1 `vault delete-id` | src/vault.rs, src/cli.rs | LIVE (operator ran it) | audit: `delete id:22ebdff41a2ab301 ok` | 5edf43b |
| S4 VaultChip (status-bar unlock) + Electron never logs a /vault/ body | ui/src/components/VaultChip.tsx, StatusBar.tsx, ozoneClient.ts, ui/electron/main.js | built | tsc 0 errors, node --check, vite OK; NOT tried live (operator: no test needed) | 1f1dea0 |
| O1 MALLOC_ARENA_MAX=2 launch default | ui/electron/main.js, deploy/ozone-studio.service | LIVE (manual launch) | W3: ~0.74 → ~1.0 GB over 3 h+ (was 4.7 GB @ 8 min) | e7d0967, host_rss tsv |
| S11 BitNet CLI prompt in the model's own chat template | prompt/main.rs `build_bitnet_chat_prompt` | LIVE | probe: 13 tokens / 21–30 s, `{"answer":"YES"}` (was ~2k tokens / 4.5 min) | 5809403, bitnet_probe/out2.json |
| S11 fix 2 vote parser reads every answer object | shared/contracts/k_validation.rs | unit-tested | k_validation 7 / 7 (real BitNet replies); live after the host restart | 6a9d378 |
| S11b BitNet CLI stops at `<\|im_sep\|>` + end-marker trim | prompt/main.rs | LIVE | real vote: 11 tokens / 11 s, exact `{"answer": "YES"}`; voice spoken 13:04 UTC | 8a7c12d, out4.json |
| S11c keep-warm server route: same stop + trim | prompt/main.rs `execute_bitnet_server` | run (temporary 127.0.0.1 server) | 7 tokens / 9 s, finish stop, YES | da00273, out_srv.json |
| S5 file_link coarse container modality + loud CreateContainer failure + re-link repairs a missing container | file_link/main.rs | LIVE | 6 real files got containers 54227–54232 | e588e42 |
| T1 no time-based kill (executor ceiling, progress_bounded, adapter backstop, I-Loop wait) | executor.rs, orchestrator/mod.rs, adapters.rs | EDITED (host build running) | — | 7e0f863 |
| T2 rejected text candidates kept for review | text/main.rs `catch_rejected_candidate` (5 sites) | LIVE-OK | text 44 / 0 / 1; live 14:45:12 UTC: line 1 caught_for_review (its votes had FAILED: S21 + S2) | 7e0f863 |
| T3 `.gml` → graph tool `network` | shared/modality_ext.rs | built (file_link, text); host build running | native ReadEdgeList on karate.gml: 34 nodes / 78 edges / max degree 17 (REAL-DATA, read only) | 7e0f863 |
| T5 /model/call exclusion matches reported model labels | src/grpc/mod.rs `excluded_chain_id` | EDITED + test written (host build running) | — | 0c9fa02 |
| T6 voice confirmation votes captured | src/consciousness/voice_loop.rs | EDITED (host build running) | — | caf3be5 |
| T7 task executor never walks amt-loop records | src/lib.rs | EDITED (host build running) | — | caf3be5 |
| T5b PromptInput carries exclude_models (S19 root cause: serde dropped it) | prompt/main.rs | LIVE-OK | prompt tests 3 / 3; live 14:29 UTC: votes carry the exclusion, none reached the proposer (BitNet / openrouter answered) | 3ce62c3 + tests |
| S11 / S11b unit tests | prompt/main.rs `tests_2026_12_01` | unit-tested | 3 / 3 (closes the PIPELINE_TESTS_NEEDED prompt gap) | this commit |
| T6 voice votes captured | voice_loop.rs | LIVE-OK | `voice_profile_confirm` rows from 14:15:34 UTC (BitNet, clean YES) | 0435dc8 |
| host build W4 (T1 / T5 / T6 / T7 + S11 fix 2) | host | unit-tested + LIVE | host lib 394 / 0; restarted 14:10 UTC | 0435dc8 |
| call-graph asset regenerated | tools/call-graph, assets/call_graphs | run (--check then write) | + site voice_profile_confirm; otherwise unchanged since 11-17 | 0753f1f |
| S17 keyword_validate on the missing env key | (finding) | — | 28,636 failed calls today, no pause; fix OPEN | 23fbc3c |
| S18 card_number holds on keyword_validate | (finding) | — | 493 held; likely utterance-ID false positive, UNVERIFIED | 23fbc3c |
| S16 doctrines vs methodologies | (review) | — | 7 present; checkpoint methodology created live 13:54 UTC; 3 missing | 5b7f95e |
| T4 failed vote re-asked with backoff, never counted as no | shared/contracts/k_validation.rs | unit-tested (text crate) | text 45 / 0 / 1 incl. a_failed_vote_is_asked_again_never_counted_as_no; host build running | d8b2e61 |
| T4 host tests | host lib | unit-tested | 395 / 0 (incl. T4 test via shared_contracts); host release building | d8b2e61 |
| S20 BitNet concurrent votes 219–334 s each (finding) | k_validation concurrent route + local voter | — | measured live 14:29 UTC (latency_ms 219550 / 225287 / 333888); operator decision | 22421f4 |
| E1 Path 1 gap coverage | text/main.rs process_chunk_path1 | EDITED | — | this commit |
| E2 T1b per-chunk checkpoint resume | text/main.rs analyze_text + TextChunkCheckpoint | EDITED | — | this commit |
| E5 keyword calls on the meta chain + pause on missing key | src/orchestrator/keyword_settle.rs | EDITED | — | this commit |
| E7 card detector: card layout + network prefix | src/orchestrator/jurisdiction/policy.rs | EDITED + test written | — | this commit |
| E6 tool-only model in the router | (no edit: router-side, unnamed) | DESIGN RESULT | T4 covers the failed attempt | this commit |
| E8 privacy + P2P indicators | src/privacy.rs, lib.rs, jurisdiction/policy.rs, grpc/mod.rs, ui PrivacyChip + StatusBar + ozoneClient | EDITED (tests written in privacy.rs) | — | this commit |
| E12 graft provenance + UI | amt.rs, grpc/mod.rs, ui amtLineage.ts + ForkLineageView.tsx | EDITED | — | this commit |
| E11 vault keys for chain calls | (existing: execute_api env fallback + provider_env_for_pipelines) | SATISFIED, no edit | — | this commit |
| E14 review store route + Capture tab | grpc/mod.rs, ui ReviewStoreView.tsx + CapturePanel.tsx | EDITED | — | this commit |
| E9 windows per site (review + 23 sites + OZONE_READING_WINDOW + window_batch.rs) | config/mod.rs, shared/{semantic_relations,window_batch}.rs, modalities BCI EM hyperspectral IMU network proteomics sound thermal depth haptic geospatial 3D control biology | EDITED (window_batch tests written) | — | this commit |
| E9 pass 2 (B′ plan, time-series carry, sound join, enrichment chunks, field cuts, doctrine fixes, native absorption) | shared/window_batch.rs; modalities geospatial CAD IMU BCI sound biology control 3D network kinematics proteomics hyperspectral depth | EDITED (tests: all_pairs_plan, absorption gaussian) | — | this commit |
| E9 5.2 gate in spans | src/orchestrator/stages.rs | EDITED | — | this commit |
| E9 §8 batch 1 (compliance/simulation/rule-gate spans, request whole) | src/orchestrator/{stages,amt}.rs | EDITED | — | this commit |
| E9 §8 batch 2 (previous outputs, blueprint spans, rechunk) | src/orchestrator/{stages,amt}.rs | EDITED | — | this commit |
| E14 stalls + vote retries capture | orchestrator/{mod,adapters}.rs, shared/contracts/k_validation.rs, grpc/mod.rs, ui ReviewStoreView.tsx | EDITED | — | this commit |
| E10 §Q 18 call sites (judge.rs, model_call.rs, 15 crates + file_reader wiring) | shared/{judge,model_call,modality_ext}.rs; modalities CAD eeg audio thermal biology chemistry hyperspectral haptic IMU BCI; general/file_link; tools/graph-mcp/extractors/{text,pcb,sigseries,grid}.py; src/orchestrator/{graph_on_link,file_reader}.rs | EDITED | — | commits 5fe2643..this |
| D1 S20 local CLI lock; D5 compliance T4 backoff | prompt/main.rs, src/orchestrator/stages.rs | EDITED | — | this commit |
| E3/E4 text Path 3 default + host routing | text/main.rs (Path3, paragraphs_by_layout, process_chunk_path1 flag), src/orchestrator/mod.rs | EDITED | — | this commit |
| E15 doctrine methodology gaps seed | src/orchestrator/amt.rs, src/lib.rs | EDITED | — | this commit |
| E3 corrected: process_chunk_path3 (verified listing, correction vote, boundary call site + vote), assemble_chunk_result split | text/main.rs | EDITED | — | this commit |
| Tool selection judge (tool_routing.rs) + ensure_branch_coverage (stages.rs) | src/orchestrator/{tool_routing,stages}.rs | EDITED | — | this commit |
| tool_search_proposal call site | src/orchestrator/tool_routing.rs | EDITED | — | this commit |
| Text graph: paragraphs + hierarchy, Follows/Precedes, Coreferences, ModalityReference, validated cross-sentence relations | text/main.rs create_graph + extract_grammar_from_graphs | EDITED | — | this commit |
| Graph-first methodology gather; step-time capability identification; text grammar structure + UI renderers | src/orchestrator/{mod,stages}.rs; text/main.rs; ui graphRenderers | EDITED | — | commits f42af34, 641620e, de297e6, bf47aea |
| Per-modality relationship gap capture (177 types; spec §8/§26; J-ledger re-verified) | docs only | CAPTURED | — | this commit |
| No-caps pass: span-out floor, pipeline hits, geometry/video/IMU/chem uncapped, network resilience measured | span_out.rs, k_validation.rs, judge.rs, text, geospatial/geometry.rs, video, IMU, chemistry/molparse.rs, network | EDITED | — | this commit |
| Full capture pass (manifest, 177-gap decisions, per-modality windows + call sites + thresholds, master open index) | docs only | CAPTURED | — | this commit |
| Gap completion: graph_derive engine + rules + route (2 tests), reserved/to_emit_next entries, code DependsOn/Tests/metrics, sentiment whole text, paragraph order edges | src/graph_derive.rs, lib.rs, grpc/mod.rs, assets/graph_derivation_rules.json, reserved_edge_types.json, code/text/image/chemistry | EDITED | — | this commit |
| host CreateGraph payloads judge:true; 3D derived size bound | src/orchestrator/file_reader.rs, 3D/glue.rs | EDITED | — | this commit |
| relationship ledger ratchet (--check-buckets + Rust test) + baseline refresh | tools/relationship_audit/*, tests/relationship_emission_ratchet.rs | EDITED (script RUN: 0 silent / 0 duplicate / 0 unreasoned) | — | this commit |
| cross-modal link payloads per pipeline (link_action_for) + typed container relations in the text handler | src/orchestrator/graphs.rs, text/main.rs | EDITED | — | this commit |
| grammar-edge strength-N vote; far cross-sentence pairs by shared entity | text/main.rs | EDITED | — | this commit |
| judgment rollup route + UI | src/grpc/mod.rs, ui ReviewStoreView.tsx | EDITED | — | this commit |
| ContainedBy inverse for every Contains edge (text) | text/main.rs | EDITED | — | this commit |
| cross-chunk coreference merge (nominate by canonical form, strength-N vote) | text/main.rs | EDITED | — | this commit |
| Phase 4 paragraph confirmation (merge graph-tied adjacent paragraphs by vote) | text/main.rs | EDITED | — | this commit |
| radar LocatedAt (target → GeographicLocation node from measured geo position) | radar/main.rs, reserved_edge_types.json | EDITED | — | this commit |
| code documentation_coverage + per-function has_doc (measured) | code/main.rs | EDITED | — | this commit |
| code: architectural_layer + design_pattern judged sites (CreateGraph.judge) | code/main.rs | EDITED | — | this commit |
| code DependsOn dependency_kind from the nearest manifest | code/main.rs | EDITED | — | this commit |

Test: a Rust file importing serde_json under a crate whose Cargo.toml lists it in [dev-dependencies] → DependsOn dependency_kind=dev; a package absent from the manifest → null; package.json peerDependencies → peer.
| code DependsOn imported_items + call_count | code/main.rs | EDITED | — | this commit |
| code test_coverage (structural) + tested_by | code/main.rs | EDITED | — | this commit |
| code TypeDependency: function → type References (parameter/return) | code/main.rs | EDITED | — | this commit |
| text ModalityReference linked_graph_candidates written by link_to_modality | text/main.rs | EDITED | — | this commit |
| code JudgeRelations action (SimilarTo / AlternativeTo / Refactors / RelatesTo judge) | code/main.rs | EDITED | — | this commit |
| code NominateAndJudge (nominate by shingle Jaccard, judge each pair, oversize listed) | code/main.rs | EDITED | — | this commit |
| code NominateAndJudge chunked comparison of oversize pairs (piece_edges) | code/main.rs | EDITED | — | this commit |
| code pysyn.rs + ParsePython (native tokenizer Python parse; 1 unit test) | code/pysyn.rs, main.rs | EDITED | — | this commit |

- **Python parity run (needs build):** run `ParsePython` and `tools/code-graph-mcp/code_worker.py` over every .py in the repo; compare function / class / import sets; record each difference and who is right.
| code Analyze: python via pysyn behind OZONE_CODE_PYTHON_NATIVE=1 (exact docstring has_doc) | code/main.rs | EDITED | — | this commit |
| code cross-file TYPE references (external Type nodes, xfile types / type_externals, resolution kind) + test extended | code/main.rs | EDITED | — | this commit |
| code judged design-pattern evidence uses functions inside the class range (ClassDef.methods is never filled) | code/main.rs | EDITED | — | this commit |
| code transitive dependency_kind from Cargo.lock / package-lock.json (read_lock) | code/main.rs | EDITED | — | this commit |
Test: a crate whose Cargo.toml lists only serde, with Cargo.lock containing serde_derive, importing serde_derive → transitive + lockfile path; a name in neither → null.
| code DataFlow (pysyn scan_flow, data_flow property; test data_flow_kinds) | code/pysyn.rs, main.rs | EDITED | — | this commit |
| code rustsyn data flow (RFlow; test rust_data_flow_kinds) | code/rustsyn.rs | EDITED | — | this commit |
| code Analyze: rust functions via rustsyn behind OZONE_CODE_RUST_NATIVE=1 (+ quote dependency) | code/rustsyn.rs, main.rs, Cargo.toml | EDITED | — | this commit |
| code JudgeProjectRelations + shared nominate_and_judge + code_semantic sidecar | code/main.rs | EDITED | — | this commit |
Test: a project with two near-identical functions in two files → SimilarTo edge in graphs/code_semantic_<project>__<relation>.json with both ids, line ranges and the verdict records; an unreadable file is listed under unreadable; running AlternativeTo afterwards keeps the SimilarTo section.
| /capture/code-relations route + Review store Judged code relations | src/grpc/mod.rs, ReviewStoreView.tsx | EDITED (ui tsc exit 0) | — | this commit |
| host seam injects judge:true for judged modality actions (OZONE_JUDGE_INJECT) | src/orchestrator/adapters.rs | EDITED | — | this commit |
| geospatial: ExtractPlaceReferences action; Geocode / ReverseGeocode via geospatial-mcp (no model coordinates) | geospatial/main.rs | EDITED | — | this commit |
| voice_loop all uses (no take(60)); context_aggregation all experiences newest-first (no take(3)) | consciousness/voice_loop.rs, general/context_aggregation/main.rs | EDITED | — | this commit |
| text entities by traversal (second nominator + vote + taxonomy type) | text/main.rs | EDITED | — | this commit |
| text topics by traversal (recurring subject nominates, vote decides) | text/main.rs | EDITED | — | this commit |
| ui code renderers: DependsOn / References / Tests / Exports / TypeOf edges + Variable / Type nodes real | ui graphRenderers/codeEdges.ts, codeNodes.ts | EDITED (tsc exit 0) | — | this commit |
| ui image + math edge renderers: newly emitted types real | ui graphRenderers/imageEdges.ts, mathEdges.ts | EDITED (tsc exit 0) | — | this commit |
| ui generic edge renderer from generated emittedEdgeTypes.json (+ generator --check) | ui graphRenderers/index.ts, emittedEdgeTypes.json, tools/relationship_audit/gen_ui_emitted_edges.py | EDITED (tsc exit 0) | — | this commit |
| /zsei/stats (ZSEIQuery::GetStats) + status bar ZSEI item | src/types/zsei.rs, zsei/query.rs, grpc/mod.rs, StatusBar.tsx | EDITED (ui tsc exit 0) | — | this commit |
| code OZONE_CODE_PARITY log (regex vs native names → code_parity.jsonl) | code/main.rs | EDITED | — | this commit |
| code JudgeRefactors action + host note_code_file (history diff → replacement pairs) + replacement_pairs test | code/main.rs, orchestrator/code_relations.rs, adapters.rs | EDITED | — | this commit |
| biology ReadKgml: native KGML reader (kgml.rs + 1 test) → typed pathway graph; 6 ledger types now emitted; GeneNode type | biology/main.rs, biology/kgml.rs, reserved_edge_types.json, emittedEdgeTypes.json | EDITED (ui tsc exit 0) | — | this commit |
Test: a real KEGG KGML file → gene / compound / reaction nodes, CatalyzedBy from the reaction attribute, SubstrateOf / ProductOf from rows, unmapped relation subtypes listed in query_result.
| network ReadNetworkConfig: native ip route / iptables-save / lldp readers (netconf.rs + 1 test) → graph | network/main.rs, network/netconf.rs, ledger | EDITED | — | this commit |
| dna ReadGff: native GFF3 reader (gff.rs + 1 test) → annotation graph, TranscribesTo from Parent links | dna/main.rs, dna/gff.rs, ledger | EDITED | — | this commit |
| kinematics URDF <transmission> → actuator node —DrivesJoint→ joint (+ 1 test) | kinematics/main.rs, urdf.rs, ledger | EDITED | — | this commit |
| proteomics ReadInteractions: native SIF / 3-column interaction list (sif.rs + 1 test) → protein graph | proteomics/main.rs, sif.rs, ledger | EDITED | — | this commit |
| 3D glTF skins → BoundTo, animation channels → Action —Animates→ target | 3D/readers.rs, glue.rs, main.rs, ledger | EDITED | — | this commit |
Test: a skinned animated glTF (e.g. Khronos CesiumMan) → BoundTo mesh→joints and one Action animating the channel targets.
| network resolv.conf → ResolvedBy, ip tunnel → TunneledThrough (+ 1 test) | network/main.rs, netconf.rs, ledger | EDITED | — | this commit |
| specialist readers routed additively (shared table + host module + ledger carry-over + transition) + detection test; shared xml numeric entities + test | shared/modality_ext.rs, shared/xml.rs, orchestrator/{specialist_readers,graph_on_link,graphs,mod,file_reader}.rs | EDITED | — | this commit |
Test: link a .gff3 (text graph + dna graph, linked both ways); link a .kgml; re-boot with a previously processed .gff → dna graph added, text graph id unchanged.
| text: OZONE_SOURCE_PATH set from Analyze file_path so review rows name their file | text/main.rs | EDITED | — | this commit |
| biology ReadSbml (sbml.rs + test); dna GTF reader behind ReadGff (parse_gtf + test); routed additively | biology/{main,sbml}.rs, dna/{main,gff}.rs, shared/modality_ext.rs, file_reader.rs | EDITED | — | this commit |
| biology ReadGmt (gmt.rs + test): gene PartOf set; .gmt routed | biology/{main,gmt}.rs, shared/modality_ext.rs | EDITED | — | this commit |
| ui: speaking waveform no longer random (uniform pulse) | ui/src/components/MetaPortion.tsx | EDITED (tsc exit 0) | — | this commit |
| code: lockfiles yarn / pnpm / poetry / Pipfile / go.sum, manifests go.mod / pyproject (+ 2 tests) | code/main.rs | EDITED | — | this commit |
| code: import aliases counted + kept (regex + native python) | code/main.rs | EDITED | — | this commit |
| code DependsOn version_constraint + depends_on_features from the manifest (+ 1 test) | code/main.rs | EDITED | — | this commit |
| code imported_items type_use_count + inheritance_count | code/main.rs | EDITED | — | this commit |
| biology ReadBioPax (biopax.rs + test): conversions / catalysis / control / components; .biopax and BioPAX .owl routed additively | biology/{main,biopax}.rs, shared/modality_ext.rs, file_reader.rs | EDITED | — | this commit |
| math Requires from labelled statement citations (+ test) + UI renderer | math/main.rs, ledger, ui mathEdges.ts | EDITED (tsc exit 0) | — | this commit |
| sound PropagatesVia (path source_id → vocalization / event) | sound/main.rs, ledger | EDITED | — | this commit |
| code: JS / TS data flow (jsflow.rs, 2 tests) attached to extracted functions' data_flow | code/{jsflow,main}.rs | EDITED | — | 2026-12-02 |
| threshold review: haptic compliance fit or absent; EM antenna absent values + pattern_basis; BCI unit-type / SSVEP judged sites, Unclassified, no phase_lag; audio severity absent | audio, haptic, electromagnetic, BCI, 3D, adapters.rs | EDITED | — | 2026-12-02 |
| test to write: linear compliance fit with a flat displacement gives stiffness and R² as None | haptic/main.rs | TO WRITE | — | 2026-12-02 |
| IMU impact force only with a given body_mass_kg (was assumed 70 kg); events state detection_basis; MotionStop magnitude measured | IMU/main.rs | EDITED | — | 2026-12-02 |
| haptic surface_texture_basis, poissons_ratio_basis; audio diarization_review_not_run on short speakers | haptic, audio main.rs | EDITED | — | 2026-12-02 |
| biology declared facts (6 edge types) and CAD ConstrainsComponent / GDTAppliesTo | biology, CAD main.rs, ledger | EDITED | — | 2026-12-02 |
| kinematics gear / cam / from-CAD mechanisms fail honestly (returned empty success) | kinematics/main.rs | EDITED | — | 2026-12-02 |
| relationships: 21 more types from stated analysis data (3D, CAD, biology, control, electromagnetic, geospatial, haptic, hyperspectral, kinematics, math, network, radar, sonar); math forward-reference test; math UI References | modality main.rs, ledger, ui mathEdges.ts | EDITED (tsc exit 0) | — | 2026-12-03 |
| six judged relationship sites (3D CollidesWith, geo OnRoute / LocatedAt, hyperspectral SimilarSpectralCurve, proteomics CoexpressedWith, radar InterferesWith + clutter nodes); host sets judge on CreateGraph for 109/112/117/124/126 | 3D, geospatial, hyperspectral, proteomics, radar, adapters.rs | EDITED | — | 2026-12-03 |
| reader: FreeCAD .FCStd expression engine → parametric_relations (ParametricDrivesFeature); XML scan split out + test | CAD/{fcstd,main}.rs | EDITED | — | 2026-12-03 |
| reader: haproxy.cfg → LoadBalancedBy (frontend / listen, use_backend conditional, unread rows) + test; content-routed .cfg | network/{netconf,main}.rs, shared/modality_ext.rs | EDITED | — | 2026-12-03 |
| fake successes now fail: proteomics AnalyzeMassSpec (non-MaxQuant), MapPathways, ComputePPINetwork; network AnalyzeRoutingTopology | proteomics, network main.rs | EDITED | — | 2026-12-03 |
| reader: MaxQuant proteinGroups.txt → proteins + per-sample expression (ReadProteinGroups, AnalyzeMassSpec MaxQuant_TXT; excluded rows listed, zeros counted) + test; content-routed | proteomics/{maxquant,main}.rs, modality_ext.rs, adapters.rs | EDITED | — | 2026-12-03 |
| depth ExtractPlanes removes each plane's inliers (could repeat a plane), no cap of 10, plane area absent (was not an area) | depth/main.rs | EDITED | — | 2026-12-03 |
| reader: `bgpdump -m` BGP tables → AdvertisesPrefix (last state per peer and prefix, later withdrawal marked, other rows listed) + test; content-routed | network/{netconf,main}.rs, modality_ext.rs | EDITED | — | 2026-12-03 |
| code: transitive dependency names the listed dependencies that pull it in (`via`; Cargo.lock, package-lock.json); scoped npm package names kept whole; test | code/main.rs | EDITED | — | 2026-12-03 |
| geospatial: GeocodeReferences — text place references → real geocoder → GeocodedPlace nodes (every result kept, unplaced names noted) | geospatial/main.rs | EDITED | — | 2026-12-03 |
| code: data-flow graph — Parameter / Variable nodes and FlowsTo edges from measured flows; UI renderer; ledger 671 | code/main.rs, ui codeEdges.ts, ledger | EDITED (tsc exit 0) | — | 2026-12-03 |
| text: entities without a position get their first exact occurrence (character offsets) + test | text/main.rs | EDITED | — | 2026-12-03 |
| no-cap: jurisdiction ruleset traversal (was 50) and methodology neighbour hop (default 100) return everything | jurisdiction.rs, zsei/query.rs | EDITED | — | 2026-12-03 |
| invented literals absent: sonar bathymetry resolution / area, hyperspectral abundance 1.0, video keyframe score 1.0, audio overall quality 0.0, depth change point count 1 (now the node's own) | sonar, hyperspectral, video, audio, depth main.rs | EDITED | — | 2026-12-03 |
| code: JS / TS arrow functions, bound function expressions and class methods become functions (with data flows) + test | code/{jsflow,main}.rs | EDITED | — | 2026-12-03 |
| code: Go doc comments (any comment directly above a func) count in documentation coverage | code/main.rs | EDITED | — | 2026-12-03 |
| reader: ENVI spectral library .hdr (+ .sli) → named signatures with classification_label (was read as a one-band cube) + test | hyperspectral/{real,main}.rs | EDITED | — | 2026-12-03 |
| relationships: stated_links fields + edges for sonar, radar, depth, EM, haptic, sound, thermal; sonar bathymetry ping ids and sound recording filled natively; EM / haptic judged sites; own node kinds for velocity, ping, clutter echo, boundary | 7 modality main.rs, adapters.rs | EDITED | — | 2026-12-03 |
| STEP PMI: datums and geometric tolerances → gdt_frames, DatumOf, GDTAppliesTo + test | CAD/{step,main}.rs | EDITED | — | 2026-12-03 |
| glTF UV sets, morph targets, key times → UVLayerOf, shape keys, KeyframeAt (tests to write) | 3D/{readers,glue,main}.rs | EDITED | — | 2026-12-03 |
| OrthoXML reader → HomologousTo + test; routed (.orthoxml, <orthoXML> .xml) | dna/{orthoxml,main}.rs, modality_ext.rs | EDITED | — | 2026-12-03 |
| stated fields: tolerance chains, feature material, width mate, correlations, bio-mech mappings, simulated plant | CAD, biology, kinematics, control | EDITED | — | 2026-12-03 |
| UI: generic node renderer dims node types no code constructs (generator writes nodes_emitted / nodes_never_emitted) | gen_ui_emitted_edges.py, graphRenderers/index.ts, emittedEdgeTypes.json | EDITED (tsc exit 0; not viewed) | — | 2026-12-03 |
| code: JS destructuring declarations give each bound name its flow + test (earlier 'not guessed' assertion updated) | code/jsflow.rs | EDITED | — | 2026-12-03 |
| producers: depth Segment → cluster voxel volumes (FillsVolume); regulatory-network read → regulators + targets (Transcribes); 2 tests | depth/{main,pointcloud}.rs, biology/{main,grn}.rs | EDITED | — | 2026-12-03 |
| code: design patterns also nominated by structure (constructs several classes, builder shape, constructs itself, register + notify pair, subclassed, wraps its base, implements one and takes another) + test; judgement unchanged | code/main.rs | EDITED | — | 2026-12-03 |
| kinematics: gear train (stated meshes), cam follower, from-CAD / ImportFromCAD / ImportFrom3D / ExportToControl; mechanism links and joints graphed; linkage joints tied to links + tests (action-level tests to write) | kinematics/{main,mechanism,import}.rs | EDITED | — | 2026-12-03 |
| network: native pcap / pcapng; show ip bgp / bgpdump / ip route analysis; RoutedThrough from routing entries; blank BGP metric absent (RoutingEntry.metric optional) + tests | network/{main,netconf,pcap}.rs | EDITED | — | 2026-12-03 |
| proteomics: MGF spectra measured + test (no identification) | proteomics/{main,mgf}.rs | EDITED | — | 2026-12-03 |
| text: section headings over several paragraphs are topic candidates (judged like recurring subjects) + test | text/main.rs | EDITED | — | 2026-12-03 |
| radar: unmeasured target fields optional; CFAR → analysis (targets, per-chirp range profiles) + test | radar/{main,real}.rs | EDITED | — | 2026-12-03 |
| depth: planes from the raw cloud (source_path), seeded RANSAC + test | depth/{main,pointcloud}.rs | EDITED | — | 2026-12-03 |
| control Analyze: inline plant / state-space files, pole stability + test | control/main.rs | EDITED | — | 2026-12-03 |
| haptic Analyze: force/torque CSV → samples, profiles + test | haptic/main.rs | EDITED | — | 2026-12-03 |
| EM DetectSignals: FFT periodogram replaces time-sample power; median noise floor + test | electromagnetic/main.rs | EDITED | — | 2026-12-03 |
| host wiring: analysis-returning specialist readers go on to CreateGraph; .pcap/.pcapng → AnalyzeCapture, show ip bgp → AnalyzeRoutingTopology; routing tests | specialist_readers.rs, modality_ext.rs, file_reader.rs | EDITED | — | 2026-12-03 |
| walk: a failed ordinary build still runs the file's specialist reader when the ledger can record it against this content; the build error is returned unchanged (test to write) | graphs.rs, graph_on_link.rs | EDITED | — | 2026-12-03 |
| dna: native pairwise global / local alignment, affine gaps + 2 tests | dna/{align,main}.rs | EDITED | — | 2026-12-03 |
| geospatial: ESRI ASCII grid reader; slope / aspect / hillshade / TRI / TPI / roughness + test (action-level test to write) | geospatial/{dem,main}.rs | EDITED | — | 2026-12-03 |
| proteomics: mzML declared spectra + test; SIF / TSV interaction export | proteomics/{mzml,main}.rs | EDITED | — | 2026-12-03 |
| exports: biology GraphML / Cytoscape / TSV + test; IMU JSON (action-level tests to write) | biology/{export,main}.rs, IMU/main.rs | EDITED | — | 2026-12-03 |
| relationship nominators for math logic, DNA regulation and cross-modal names (judge_relationships.py decides; review graph) + --selftest | tools/voicebox-presentation/nominate_relations.py | EDITED (python selftest passed on synthetic graphs; not run on real graphs or a model) | — | 2026-12-03 |
| UI J16 (two of its panels): graph query console over POST /graph/query, relationship coverage panel; generator adds reserved reasons | ui views/capture/{GraphQueryConsole,RelationshipCoverageView}.tsx, CapturePanel.tsx, gen_ui_emitted_edges.py | EDITED (tsc exit 0; not viewed) | — | 2026-12-03 |
| reserved types made emittable in 11 spatial / sensing crates (stated fields, exact tests, judged sites); edge emitters have no tests yet (to write) | 11 modality main.rs | EDITED | — | 2026-12-03 |
| terrain curvature, depression fill, watershed, viewshed + test | geospatial/{dem,main}.rs | EDITED | — | 2026-12-03 |
| MJCF reader + test; SigMF reader + AnalyzeSigMF + test | kinematics/{mjcf,main}.rs, electromagnetic/{sigmf,main}.rs | EDITED | — | 2026-12-03 |
| reserved types in media / science crates (21), UniProt and VCF readers, envelope modulation, Cisco monitor, NAT, encapsulation; judged sites and edges have no tests yet (to write) | network, proteomics, eeg, hyperspectral, sound, math, dna | EDITED | — | 2026-12-03 |
| host: judged ids 105/107/110/114/115/120/125 + ReadUniProt; routes .vcf, UniProt, Cisco monitor (+ routing assertions); cross-link DescribedBy rule for audio / EEG | adapters.rs, modality_ext.rs, file_reader.rs, crosslink.mjs | EDITED (node --check ok) | — | 2026-12-03 |
| kinematics: native SDF and OpenSim readers (v3 / v4) + tests | kinematics/{models,main}.rs | EDITED | — | 2026-12-03 |
| network: native MRT (RFC 6396) TABLE_DUMP / TABLE_DUMP_V2 reader + test; .mrt routed | network/{mrt,main}.rs, modality_ext.rs | EDITED | — | 2026-12-03 |
| eeg: ConnectedTo from 10-20 / 10-10 channel names + test; thermal: CausesContraction model-proposal row | eeg, thermal main.rs | EDITED | — | 2026-12-03 |
| code: imported names carry reference_count (python / js / ts identifier uses) + 2 tests | code/{main,jsflow,pysyn}.rs | EDITED | — | 2026-12-03 |
| geospatial: native GeoTIFF elevation reader (uncompressed single-band strips, projected only) + test; TerrainAnalysis takes .tif | geospatial/{dem,main}.rs | EDITED | — | 2026-12-03 |
| code: JS / TS member writes carry data flow (dotted target) + assertion | code/jsflow.rs | EDITED | — | 2026-12-03 |
| analysis action results also placed in `analysis` (82 results, 19 crates: execute wraps execute_action) + 1 test per crate | modality main.rs ×19 | EDITED | — | 2026-12-03 |
| audio / image / video: lone action results carried inside an analysis measured from the same media + 3 tests | audio, image, video main.rs | EDITED | — | 2026-12-03 |
| host: returned analyses are graphed (file links; /pipeline/execute with data.create_graph; modality steps behind OZONE_MODALITY_STEPS=1) + test; CreateGraph payload prefers `analysis` | orchestrator/{specialist_readers,file_reader,stages}.rs, grpc/mod.rs | EDITED | — | 2026-12-03 |
| network: top talkers + protocol shares counted from captures and written onto host / scene nodes + test | network/main.rs | EDITED | — | 2026-12-03 |
| host: the analysis given to a modality CreateGraph is kept whole in supplied_analyses/ + test | pipeline/{supplied,executor,mod}.rs | EDITED | — | 2026-12-03 |

## Rows 2026-12-05 (surface | state | RESULT | EVIDENCE) — relationship closure + readers + exports, ZCode, commits `75d1c5e` `ec6a566` `1a1f838` `44702d8`. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run (the build gate is closed): rustfmt parse = 0 errors on every touched Rust file is the only mechanical check on the Rust. The two ledger checks were run and passed.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| geospatial: `Adjacent` emitted for real — the builder's exact-topology block reads the ONE contact rule `geometry::contact_relation` (a boundary shared above zero = `Borders`, a single-point contact = `Adjacent`, none = no relation); + test `contact_rule_borders_for_a_shared_boundary_and_adjacent_for_a_point` (geospatial crate unit test) | geospatial/{geometry,main}.rs | EDITED | not run | 2026-12-05 |
| host: graph derivation (the 7 derived-by-rule relationship types) runs after every modality `CreateGraph` (pipelines 100..=140; `OZONE_GRAPH_DERIVE=0` switches it off); + test `derive_graph_id_touches_only_that_graph_each_under_its_own_modality` (temp dir with thermal_7 / radar_7 / thermal_8: 2 touched for graph 7, none for 99) | src/graph_derive.rs, src/pipeline/executor.rs | EDITED | not run | 2026-12-05 |
| host: the derivation rules file is found from the checkout when the relative path is absent (env `OZONE_GRAPH_DERIVE_RULES` → relative path → `CARGO_MANIFEST_DIR`); `graph_id_of(output)` shared by the kept-analysis writer and the derivation hook | src/graph_derive.rs, src/pipeline/supplied.rs | EDITED | — | 2026-12-05 |
| host: `.grn` (a regulatory-network list) is accepted as text and ALSO read by biology `ReadRegulatoryNetwork` (additive specialist → regulator/target analysis → CreateGraph → `Transcribes` edges); assertions added to `specialist_readers_are_additive_and_signature_based` (specialist chosen; ordinary route kept = `Host("text")`) and `grn` added to `every_accepted_extension_has_a_reader` | shared/modality_ext.rs, orchestrator/file_reader.rs | EDITED | not run | 2026-12-05 |
| pipelines: one shared writer for a PLAIN VIEW of a stored graph — GraphML / Cytoscape JSON / TSV edge list (the biology writers) + 2 tests (`three_views_escape_and_keep_every_edge`, `a_view_is_written_where_said_and_a_failed_write_is_an_error`; compiled into each crate that includes the module) | shared/graph_export.rs | EDITED | not run | 2026-12-05 |
| 8 pipelines whose export refused EVERY format now write those three views of the stored graph under `<data>/exports/` (BCI, depth, electromagnetic, hyperspectral, sonar, haptic, radar, thermal); haptic `JSON` = the stored graph whole (as IMU); domain formats still refused, naming the format and what IS written (action-level tests to write) | 8 × main.rs | EDITED | — | 2026-12-05 |
| relationship ledger: `geospatial.Adjacent` moved from reserved to emitted — 671 declared = 602 emitted + 62 reserved with a reason + 7 derived by rule; UI edge data regenerated | reserved_edge_types.json, ui/src/graphRenderers/emittedEdgeTypes.json | CHECKED | audit `--check-buckets` exit 0 (SILENT / IN TWO BUCKETS / RESERVED WITHOUT A REASON all empty); `gen_ui_emitted_edges.py --check` → "is current" | 2026-12-05 |

## Rows 2026-12-05, evening (surface | state | RESULT | EVIDENCE) — BUILD 1 and the register, ZCode, commits `0405552` and the capture commit. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. rustfmt parse = 0 errors on both hook files is the only mechanical check on the Rust.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| text: `TriggerSemanticHook` is real — every node is offered to the model in windows sized to the reading model (`semantic_relations::windows_for`); an edge is added only when the proposal names two shown nodes, a type this graph has, and evidence verbatim in those nodes; every rejected proposal and every failed call is kept in `graph.metadata["semantic_hook"]`; dangling edges removed on `OnEdgeCompletion`; durable write to `graphs/text_<id>.json`. Tests to write: a proposal whose evidence is not verbatim is rejected and kept; every node is covered by the windows; the reply budget equals the window's reservation | modalities/text/main.rs | EDITED | not run | 2026-12-05 |
| code: `TriggerSemanticHook` is real — the pipeline's `nominate_and_judge` (k = 1, the host's own judge's value) runs over the graph's functions and methods for `SimilarTo` / `AlternativeTo` (`OZONE_CODE_SEMANTIC_RELATIONS`); accepted pairs become edges; verdicts stay on the graph for reuse; the graph FILE is edited as it lies (`analysis` kept). Tests to write: a prior verdict for unchanged sources is not asked again; the file keeps `analysis` | modalities/code/main.rs | EDITED | not run | 2026-12-05 |
| haptic: `AnalyzeVibration` returns the RMS / peak / sample-rate block it computed (`query_result`) and refuses an empty series instead of answering over one | modalities/haptic/main.rs | EDITED | not run | 2026-12-05 |
| handoff generator: build stamp `de7b906` (was `c34dee7`, 68 commits low); the refusal scan also matches named constants and the "no writer" messages; two engine rows corrected | tools/state_capture/gen_handoff.py → docs/handoff/00–08 | CHECKED | regenerated; the eight documents list the EEG refusals and the `.grn` reader | 2026-12-05 |
| review + register: 499 actions against call sites; an 86-row register of arms that report work they do not do; totals counted by script; build order, supersede map, finalized state, the four programs, budgets against the uncapped ruling | docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md | CHECKED | the counts come from the session's scripts (method in §0); no count is hand-made | 2026-12-05 |

## Rows 2026-12-05, night (surface | state | RESULT | EVIDENCE) — BUILD W1: the reply is derived from the reading window, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. rustfmt parse = 0 errors on all 20 touched Rust files is the only mechanical check.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| shared: a relation window call's reserve is derived from the reading window — `call_reserve_tokens` (a quarter of the window, never under 2,500), `reply_budget_tokens` (the reserve less the host's overhead and a margin), and `windows_for` keeps that reserve out of the input. + test `the_reply_grows_with_the_window_and_the_call_still_fits` (for 8k / 32k / 131k: the reserve is the house rule, every packed window plus its reply fits the window, the unknown window keeps the floor) | shared/semantic_relations.rs (compiled into every crate that includes it) | EDITED | not run | 2026-12-05 |
| shared: the reply-aware packer — `batches_with_reply`, `first_batch_len_with_reply`, `reply_budget_tokens`: every item is charged its prompt size and the reply it asks for, so the batch fits the window including its answers, and the call sends the budget derived from its own batch. + test `a_batch_fits_the_window_including_its_reply` (every call fits the window; every batch is full; every item lands in one batch) | shared/window_batch.rs | EDITED | not run | 2026-12-05 |
| 18 pipelines + text: the 21 relation-window calls send `reply_budget_tokens()` instead of a literal (600–800) — one call site each, mapped to its window function by script and checked by hand where a file holds several (3D, biology, sound) or is indented differently (hyperspectral) | 3D, BCI, CAD, IMU, biology, control, depth, electromagnetic, haptic, hyperspectral, kinematics, network, proteomics, radar, sonar, sound, text, thermal (main.rs) | EDITED | not run | 2026-12-05 |

## Rows 2026-12-05, night — BUILD W2: every batch fits the reading window including its replies, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. rustfmt parse = 0 errors on all 13 touched Rust files is the only mechanical check. Tests to write for the behaviour are named in each row.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| 17 recursive classification sites: the batch is packed with `first_batch_len_with_reply` — each item charged its prompt size and one answer of the shape its prompt requests (the answer measured on a representative row by the shared estimator, plus half as much again: 24–128 tokens by site), the real scaffold charged through a `render` closure that also renders each batch; the call sends `window_batch::reply_budget_tokens(batch, reply_item)`. Test to write: at an 8k window the depth site packs what its 600-token reply used to lose (118 clusters against 19 rows) into batches whose answers all fit | BCI ×2, biology, depth, electromagnetic ×2, geospatial, haptic, hyperspectral, network, proteomics ×2, sound ×2, thermal ×3 (main.rs) | EDITED | not run | 2026-12-05 |
| the same 17 sites: a reply that does not parse, or names nothing, for more than one item is split at the midpoint and asked again, down to one item (the attempt is captured under the site's name at every try). Test to write: an unparsable reply for 3 items yields two calls (1 + 2), never an empty list | the same 17 sites | EDITED | not run | 2026-12-05 |
| 3 loop sites: IMU `classify_motion_llm` / `classify_motion_batch`, hyperspectral `infer_absorption_features` / `attribute_absorption_features`, BCI's unwired legacy `estimate_cognitive_states_llm` — `batches_with_reply`, the real scaffold (with one context window), the batch's own reply budget, split-and-retry on an unusable reply (the IMU halves keep the preceding window as context; BCI's answers carry the global index). Prompts moved into named functions (`motion_classification_prompt`, `absorption_attribution_prompt`, `cognitive_state_prompt`) | IMU, hyperspectral, BCI (main.rs) | EDITED | not run | 2026-12-05 |
| 2 all-pairs relation plans (CAD `infer_feature_relationships`, geospatial `infer_geographic_relationships_validated`): the plan keeps `semantic_relations::call_reserve_tokens()` free and charges the real scaffold; each prompt sends `reply_budget_tokens()`; an unusable reply is asked once more, and if still unusable the prompt is said to be unjudged (geospatial: kept as a `RejectedRelation`), never "no relations". Prompts moved into named functions | CAD, geospatial (main.rs) | EDITED | not run | 2026-12-05 |
| geospatial `extract_place_references_from_text_llm`: each span of whole lines keeps the derived relation reserve free; the call sends `reply_budget_tokens()`; a reply that does not parse for several lines splits the span and asks again, down to one line (an empty list stays a real answer — a span may hold no reference) | geospatial (main.rs) | EDITED | not run | 2026-12-05 |

## Rows 2026-12-05 → 12-06, night — BUILD W3: the sites the packers never covered, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. rustfmt parse = 0 errors on every touched Rust file is the only mechanical check.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| depth `infer_plane_types_llm` and biology `classify_cell_types_llm`: window-sized batches with one answer per item (24 tokens) and the real scaffold; the batch's own reply budget; an unusable reply for several items is split and asked again. biology shows every marker gene of a cluster (it was the first 5). Tests to write: the packer's fit with the real scaffold; the marker list is whole | depth, biology (main.rs) | EDITED | not run | 2026-12-06 |
| text cross-sentence relationships (`text_sentence_relationships`): the reply is the derived relation budget (was 900); the source sentence is fitted to the window less that reserve and the tokens of the sentences already listed (the three parts of the prompt share one window). Test to write: scaffold + source + listed + reply ≤ window for a full reach | modalities/text/main.rs | EDITED | not run | 2026-12-06 |
| six single-answer sites send `reply_budget_tokens()` instead of a literal: control `infer_system_description` (80), the controller-design arm (300), the LLM-stability arm (150), haptic `classify_texture_llm` (300), the hyperspectral material-name arm (50), the sound species arm (200). Test to write: a long species reply is not cut into "Unknown" | control, haptic, hyperspectral, sound (main.rs) | EDITED | not run | 2026-12-06 |
| 3D `classify_scene_function`: every object name is sent (it was the first 5), in window-sized batches with the derived relation reserve; one label per batch; one merge call when there is more than one batch; a failed or empty call stays absent. The crate now includes `shared/window_batch.rs`. Test to write: 10,000 names give several batches and one final label | modalities/3D/main.rs | EDITED | not run | 2026-12-06 |
| CAD graph: a feature node carries every parameter (it was the first 3) | modalities/CAD/main.rs | EDITED | not run | 2026-12-06 |

## Rows 2026-12-06 — BUILD W4: the text pipeline, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. rustfmt parse = 0 errors on the three touched files is the only mechanical check.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| text: the 12 literal reply budgets above 20 tokens (`text_next_sentence` 600, `text_section_event` 400, `text_paragraph` 300, `text_embedded_modality` 250, `text_grammar_relationships` 800, keywords 300, `text_keywords` 500, `text_topics` 200, `text_sentence_list` 2000, paragraph boundaries 400, `text/main.rs:6604` 800, `text_sentiment` 100) are `semantic_relations::reply_budget_tokens()`; the 6 sites that fit their own chunk fit it behind `call_reserve_tokens()`; the 4 yes/no validators keep 20. Test to write: with a 32k-token chunk and a 131k window, scaffold + chunk + reply ≤ window | modalities/text/main.rs | EDITED | not run | 2026-12-06 |
| text: `active_window_tokens` is the READING window (`OZONE_READING_WINDOW`, the smallest in the chain, then `OZONE_CONTEXT_LENGTH`) — it read the base model's window alone, so a prompt fitted to it did not fit when a smaller fallback read it. Test to write: base 131k with an 8k chain entry → 8192 | modalities/text/main.rs | EDITED | not run | 2026-12-06 |
| host: `ModelConfig::reading_window_tokens()` (the E9 computation, now a function `to_pipeline_env` also uses); the prompt analysis's `max_chunk_tokens` is a quarter of the READING window, not of the base model's alone. Test to write: a chain with a smaller window shrinks the chunk | src/config/mod.rs, src/orchestrator/mod.rs | EDITED | not run | 2026-12-06 |

## Rows 2026-12-06 — BUILD 2a: dropped values returned and ignored inputs read, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. The mechanical checks are: rustfmt parse = 0 errors on the nine touched files, and three independent read-only static reviews of the whole diff (types, borrows, field and method names against their definitions) that found no compile error and one runtime risk, fixed before this commit (a discharge earlier than an assumption's stated start could underflow a range width in the scope tree). The antenna arm's beamwidth measure was exercised through a line-for-line Python port of the Rust function (`bw_port.py`, nine cases) — that tests the algorithm, not the Rust.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| depth: `ClassifyClusters` applies the model's labels (`c.label`, `label_confidence_note`) and returns `{clusters, classified, unclassified}`. Test to write: 3 clusters, the model answers 2 → 3 returned, 2 classified, 1 unclassified | modalities/depth/main.rs | EDITED | not run | 2026-12-06 |
| depth: `DetectChanges` computes both directions (a centroid of one scan with none of the other scan within the threshold: present now and not before is Added, the reverse is Removed) and returns every change with counts; a scan with no centroids is an error. Test to write: scan A {a, b, c}, scan B {b, d} → added 1 (d), removed 2 (a, c), 3 changes returned | modalities/depth/main.rs | EDITED | not run | 2026-12-06 |
| BCI: `ExtractP300` returns every measured epoch's response in `p300_responses` (the last one only before; `p300_detection` keeps the last), reads the channel labelled Pz when the epoch names one else the channel average (`p300_basis`), decides a detection against the median P300 amplitude of the supplied epochs (`detection_threshold_uv`), reports an epoch whose 250–500 ms window lies outside its samples as not measured. Test to write: 3 epochs with P300 amplitudes 1, 5, 9 µV → 3 responses, threshold 5, 1 detection; an epoch too short for the window → 1 not measured and no 0.0 response | modalities/BCI/main.rs | EDITED | not run | 2026-12-06 |
| CAD: `AnalyzeToleranceChain` resolves `dimension_ids` to DimensionNodes (node id, or the dimension id in a `/Dim/{id}` path), takes the tolerances linked to them by `ToleratesFeature`, leaves out and names a tolerance without both deviations, and sums through the pipeline's own `compute_tolerance_stack`. Test to write: two named dimensions each toleranced +0.1/−0.1 → worst case 0.4 mm and RSS 0.283 mm (the stack function's formulas: the spans summed, and their root sum of squares), 2 contributing ids; naming one of them → 0.2 / 0.2; a tolerance node without deviations → named in `tolerances_left_out` | modalities/CAD/main.rs | EDITED | not run | 2026-12-06 |
| haptic: `ComputeContactGeometry` — a taxel is in contact above 1 % of the map's peak; no contact is an error (`success: false`); the ellipse comes from the pressure-weighted second moments (no floor); the polygon is the convex hull of the contact taxels; the edge contacts are the contact taxels on the array's border; the force is the map's own or the Pa pressures over the taxel area; with Pa and a stated `object_compliance`, indentation = mean contact pressure × compliance and the object's contact radius a² / 2δ, each with its basis. Test to write: a 4×4 map with a 2×2 block of 1000 Pa in a corner, compliance 1e-6 → 4-vertex polygon, 2 edge contacts, FullFace, indentation 1e-3 m; an all-zero map → `success: false`; a normalized map with a compliance → indentation absent with its reason | modalities/haptic/main.rs | EDITED | not run | 2026-12-06 |
| radar: `create_graph` keeps `pixel_x` / `pixel_y` / `extent_pixels` on SAR feature nodes and `reflectivity_dbz` / `precipitation_type` on weather cells; `WeatherCellsAbove` keeps a cell whose stated reflectivity is at or above the threshold, `SARFeaturesInRegion` a feature whose stated pixel lies inside the bounds; a node without the value is counted, never taken as in or out. Test to write: cells at 35 and 55 dBZ, threshold 40 → 1 returned, 0 unstated; a graph built before this batch → 0 returned and every cell counted as unstated | modalities/radar/main.rs | EDITED | not run | 2026-12-06 |
| biology: `BiologyGraphNode` keeps `tissue` (the cell type's tissues of origin) and `habitat` (the species' recorded habitat); `CellTypesByTissue` / `SpeciesByHabitat` filter by them. Test to write: three cell types with tissues "liver; kidney", "heart", none → query "liver" → 1 returned, 1 counted without a stated tissue | modalities/biology/main.rs | EDITED | not run | 2026-12-06 |
| biology: `ClassifyCellTypes` shows the model every marker gene of a cluster (the first 10 before). Test to write: a cluster with 14 marker genes → its prompt names 14 | modalities/biology/main.rs | EDITED | not run | 2026-12-06 |
| biology: `PathwayEnrichment` returns every judged pathway (yes and no), names the unjudged ones, and says the threshold is not applied (a p-value / FDR level; none is computed here). Test to write: 3 pathways, the model answers 2 → 3 returned, 1 in the unjudged list | modalities/biology/main.rs | EDITED | not run | 2026-12-06 |
| biology: `AnalyzeCommunity` with `network_analysis` computes the co-occurrence network into `ecological_interactions` (one `Custom("CoOccursWith")` interaction per species pair sharing a place, strength = shared places / their union). Test to write: two species sharing 1 of a union of 4 cells → 1 interaction, strength 0.25 | modalities/biology/main.rs | EDITED | not run | 2026-12-06 |
| math: `BuildScopeTree` — one scope per stated assumption over its stated range (open to the end of the proof, closed at the step that discharges it), typed by the stating step and nested by containment; a variable in the scope it names when that is one of the tree's, else the innermost scope covering its step, else global; with `track_quantifiers` every quantified binding is a scope of its own (ForAllIntro, ExistsElim). Test to write: steps 1–6; assumption 1 open from step 1; assumption 2 stated at step 3 over steps 3–4 by a CaseIntro, discharged at step 4; a ∀ variable at step 3 with the flag on → 2 assumption scopes (assumption 2 a CaseBlock under assumption 1), 1 binding scope under assumption 2, `active_assumptions` of assumption 2 = [2, 1]; a discharge earlier than a stated start → the range never ends before it opens | modalities/math/main.rs | EDITED | not run | 2026-12-06 |
| code: `CheckConflicts` reads the project's code graphs (`find_project_code_graphs`, then `read_code_graph` each), reports a proposed function or type whose name exists in the project (a function, method, class or type; external names left out) with its file and line, and warns on a name placed in a file outside the proposal and on an export that names no proposed name; a graph that cannot be read is named in the warnings. Test to write: a project graph holding `parse` at `src/lib.rs:10`; a proposal of `parse` in `src/new.rs`, a type `Config` in `src/x.rs`, one file `src/new.rs` exporting `load` → 1 conflict against the project, 1 `FileNotProposed`, 1 `ExportNotProposed`; `project_id` 0 → the proposal compared with itself only, said in `query_result.basis` | modalities/code/main.rs | EDITED | not run | 2026-12-06 |
| electromagnetic: `AnalyzeAntennaPattern` — a synthesised pattern is the cosine^n pattern with the exponent the declared 3 dB beamwidth implies (a declared beamwidth of 180° or more has none: the plain cosine, said in the basis); the 3 dB beamwidth of a plane is the run around the peak between the interpolated crossings, read around the circle when the samples cover it (else the declared beamwidth, with the reason); sidelobe level and front-to-back are absent for a synthesised pattern; `query_result` carries the exponent, the sources and the reasons. Test to write: declared 60° → exponent 2.401, beamwidth 60.0°; measured 5° samples of a plain cosine with the lobe at 0° → 90.0° (the old measure gave the whole circle); a 0–90° sector → the declared beamwidth with "runs off the start" as the reason; a −2 dB sidelobe at 120° does not widen a 60° main lobe | modalities/electromagnetic/main.rs | EDITED | not run (algorithm only, through the Python port: 9 cases as intended) | 2026-12-06 |

## Rows 2026-12-06 — BUILD 2b: `UpdateGraph` real in five pipelines, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run. The mechanical checks are: rustfmt parse = 0 errors on the five files, and three independent read-only static reviews of the whole diff that found three compile errors (edge types compared with `==` where the enum derives no `PartialEq`, in 3D; a borrowed temporary, in CAD; a method a JSON value does not have, in geospatial), one byte scan that could split a multi-byte character and one dead function — all fixed before the commit.

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| kinematics: `UpdateGraph` — every update checked against the stored graph first; a batch is applied whole or not at all; `SetJointVelocity` applied (never handled before); the end-effector pose stored on the node; `RemoveJoint` removes only what exists; `AppendToChain` wires the pair as a built chain is wired (under the chain, after its last joint, the link connecting to its joint); an angle outside the limits applied and said. `KinematicsGraphNode` gains `joint_velocity_rad_s` and `end_effector_pose`. Test to write: a graph with joint 3 and end effector 4 — updates [SetJointVelocity(3, 0.5), UpdateEndEffectorPose(4, pose), SetJointAngle(3, 9.9)] → 3 applied, the velocity and pose read back from the saved graph, the angle flagged outside the limits; the same batch with SetJointAngle(99, …) → `success: false`, 1 error naming node 99, the file on disk unchanged | modalities/kinematics/main.rs | EDITED | not run | 2026-12-06 |
| CAD: `UpdateGraph` — as above for all eight kinds of update. `CADGraphNode` gains `parameters: HashMap<String, f64>` and `constraint: Option<AssemblyConstraint>`; the builder fills both; an older node's parameters are read from its text at two decimals; a node's text is rewritten to agree with its data where it has the shape the pipeline writes; a constraint is found by node id, by its own id or by the id in its path; a width mate joins its components. Test to write: a feature node whose text is `Feature Extrude: boss [depth=10.00,radius=2.00] suppressed=false` with no parameters data — ModifyFeatureParameter(depth → 12.5) → `parameters["depth"] == 12.5`, the text reads `depth=12.5`, the detail says the parameters were read from the text; AddConstraint between two parts → a node under the root with `ConstrainedBy` and `ConstrainsComponent` edges to both; RemoveConstraint(its own id) → the node and its edges gone; UpdateTolerance with upper below lower → refused, nothing saved | modalities/CAD/main.rs | EDITED | not run | 2026-12-06 |
| 3D: `UpdateGraph` — as above for all eight kinds of update; `MoveObject` carries the location (from the transform's translation), the world box (the dimensions about the location) and the text along; `UpdateMaterial` links to the material node of the material's id or name and adds it when the graph holds none; a bone is found by name under its armature, a shape key by name on its object; `SetShapeKey` stores the value and rewrites `value=` in the text; `AddConstraint` adds the constraint node with a `Constrains` edge to its bone. `ThreeDGraphNode` gains `value`, `pose_transform`, `velocity`, `angular_velocity`; the builder stores a shape key's value. Test to write: an object at the origin with dimensions [2, 4, 6] — MoveObject with a translation of (10, 0, 0) → location (10, 0, 0), box min (9, −2, −3) and max (11, 2, 3); SetBonePose on an armature holding "Arm" → the bone node's `pose_transform` equals the transform; SetBonePose("Leg") → refused, the error lists "Arm"; SetShapeKey("Smile", 0.4) on an object whose shape key node has `value=0.000` in its text → the node's value 0.4 and the text reads `value=0.4000` | modalities/3D/main.rs | EDITED | not run | 2026-12-06 |
| proteomics: `UpdateGraph` — all six kinds of update build the node, its path and the edge to its protein as the builder does; the protein is found by the id in its path or by its accession; an item the graph already holds is refused (a modification, an interaction, a structure, an identification) or replaced where it is (an expression measurement, a pathway role); the item a node was made from is kept on it. `ProteomicsGraphNode` gains `properties: HashMap<String, Value>`. Test to write: a graph holding proteins P1 (node 2, path ending `/Protein/101`) and P2 (node 3) — AddPTM(protein 101) → a `PTMNode` with a `ModifiedBy` edge from node 2; AddPTM(protein 999) → refused; AddMSResult with a quantification → the node's `abundance` equals the quantification's intensity and its `properties` hold both items | modalities/proteomics/main.rs | EDITED | not run | 2026-12-06 |
| geospatial: `UpdateGraph` — all five kinds of update applied; a feature is added with its geometry as the node's `geometry` attribute (GeoJSON shape) and its properties as node data, its box, and its length or area; a feature that states a geometry it does not carry, or that the graph already holds, is refused; a point move carries the geometry attribute and the text along; properties are set on the node; trajectory points are added to the track the node keeps with its length, box and text following. `GeoGraphNode` gains `properties: HashMap<String, Value>`. Test to write: AddFeature of a Point with properties {name: "well", class: "A"} → a LocationNode with `properties` of 2 keys and a `geometry` of type Point; AddTrajectoryPoints of 2 points on a trajectory node whose track has 1 point → the track holds 3, the length grows by the two new legs, the text reads the new `pts=`; MoveLocation on a node with no point → refused | modalities/geospatial/main.rs | EDITED | not run | 2026-12-06 |

## Rows 2026-12-06 — BUILD 2c part 1: six echo arms made real, ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.
Nothing below is compiled or run, and — unlike BUILD 2a and 2b — this diff had NO static review: the session's permission budget ran out before it. rustfmt parse = 0 errors on the three files is the only mechanical check. Read the diff (`git show` the commit after `731f679`) before trusting it. What to read first: every `image` 0.24 call (`open`, `thumbnail`, `to_rgb8`, `to_rgba8`, `get_pixel`, `get_pixel_mut`, `pixels`, `ImageRgb8`, `save_with_format`, `ImageFormat::Png`) against the registry source; four borrow patterns — thermal `lift_edges` (a luminance buffer collected through a closure that borrows the canvas, then the canvas mutated), the texture-set `load` closure (borrows `maps` and `unreadable` mutably, both read after its last call), CAD `EvaluateFeature` (`part` and `dimensions` hold borrows of the graph while `checks` is built), `pbr_analysis` (the `range` closure borrows `out_of_range` mutably, the vector is read after).

| edit | surface | state | RESULT | EVIDENCE |
|---|---|---|---|---|
| CAD: `EvaluateFeature` — eight checks from the stored graph with outcomes and reasons; refuses a node that is not a feature; `feature_parameters` is a free function now (used here and by `UpdateGraph`). Test to write: an Extrude node with parameters depth=10, radius=2, an unsuppressed parent and a dimension → `evaluation: builds`, 0 failed; the same node suppressed → `does not build`; an Extrude with depth=−1 → one failed check naming depth; a LinearPattern with count=2.5 → failed; a feature requiring steel on a part stating aluminium → failed | modalities/CAD/main.rs | EDITED | not run | 2026-12-06 |
| CAD: `SolveConstraints` — degrees of freedom per component instance of the named assembly (6 less the live constraints' stated removals). Test to write: an assembly with three instances — one with a Fixed constraint (6 removed), one with a constraint stating 2, one with constraints stating 8 → fully constrained, under-constrained with 4 remaining, over-constrained by 2; a suppressed constraint changes nothing; a constraint stating no number → not decidable; an assembly with no instance → `no components` | modalities/CAD/main.rs | EDITED | not run | 2026-12-06 |
| 3D: `FusePointCloud` — the points kept on the node (new field `points`), box, centroid, dimensions and location from the finite points, an `Intersects` edge per object whose world box holds a point (weight = the share of the cloud inside), the source by its own edge type or the new `FusedFromSensor` with the source in properties. Test to write: 3 points, one inside an object's box → 1 intersected object with `points_inside` 1 and weight 0.333; an empty cloud and a cloud with no finite point → refused; source lidar → a `FusedFromSensor` edge with `source: lidar` | modalities/3D/main.rs | EDITED | not run | 2026-12-06 |
| 3D: `AnalyzeMaterials` — GLTF_PBR by the model's arithmetic; FromGraph from the node's text; TextureSet by decoding the maps (thumbnail at most 256 px a side, glTF channel convention). Test to write: metallic 1, base colour (0.9, 0.6, 0.3, 1) → reflectance 0.9/0.6/0.3, diffuse 0, class a metal; metallic 0 → reflectance 0.04 and the base colour as diffuse; roughness 0.5 → GGX alpha 0.25; a node whose text reads `metal=1.00 rough=0.25 alpha=1.00` → the same three; a 2×2 grey PNG of value 128 as albedo → mean albedo about 0.50; a missing map → named in `unreadable` | modalities/3D/main.rs | EDITED | not run | 2026-12-06 |
| thermal: `fuse_with_visible` (used by `FuseWithVisible` and by the headless `CrossLinkWithVisible`) — the image read, the registration by one field of view, every spatial node carried and the visible light sampled onto it (three node fields), the overlay per method, Bilateral_Fusion refused with the reason. Test to write: a 320×240 thermal graph with a hotspot at (160, 120) and a 640×480 grey PNG → the hotspot's visible pixel (320, 240), luminance about the grey's value; the overlay file exists next to the image with {method}; a node at the thermal image's corner lands inside; a missing image → refused and the graph unchanged; Bilateral_Fusion → refused, the graph unchanged | modalities/thermal/main.rs | EDITED | not run | 2026-12-06 |
| thermal: the headless arm returns what it did (`query_result.done`, one row per operation with its result); an operation that did nothing stays in the error. Test to write: operations [CrossLinkWithVisible, ExportHotspotReport] → `success: false`, one row in `done`, ExportHotspotReport in the error | modalities/thermal/main.rs | EDITED | not run | 2026-12-06 |
| crates: the 3D and thermal manifests gain `image` 0.24 in the generator's own line (verified: the generator would write both manifests unchanged); the two `Cargo.lock` files are not refreshed. Test to write: none — the first online build writes the lockfiles; the build scripts do not use `--locked` | modalities/3D/Cargo.toml, modalities/thermal/Cargo.toml | EDITED | not run | 2026-12-06 |

## Rows 2026-12-12 — the static review of BUILD 2c part 1 (`94a5c74`), ZCode. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

The section above says this diff had no static review. It has one now: one read-through by the coordinating agent and three independent read-only passes (CAD, 3D, thermal). Every finding is fixed at this commit. Nothing below is compiled or run.

| what | the edit | level | test to write (the answer derived by hand) |
|---|---|---|---|
| CAD `SolveConstraints` — the route to a constraint | instance → the component it instantiates (`InstanceOf` / `ChildOf`) → the constraints joined to that component; a constraint joined to the instance itself preferred | EDITED | a graph built as the builder builds it (an assembly, two instances of two parts, one mate joined to both parts): each instance names the mate, 6 removed, fully constrained — the first version found none here |
| CAD `SolveConstraints` — a component instantiated twice | the figures are the component's; `instance_split` says so | EDITED | two instances of one part and a mate naming the part: both rows carry `instances_of_the_component: 2` and a non-null `instance_split` |
| CAD `SolveConstraints` — the assembly's own statement | `assembly_states`, `statement_against_constraints` | EDITED | an assembly node stating dof=0 and fully=true with no constraint node: status `no constraint in the graph touches this assembly`, and the statement named as one nothing accounts for |
| CAD `SolveConstraints` — an instance without its component | not decidable | EDITED | an instance with no `InstanceOf` edge and no constraint: state `not decidable`, `degrees_remaining` null |
| CAD `EvaluateFeature` — parameter kind by whole words | `words`, `kind_of` | EDITED | `countersink_diameter = 6.5` is a size and passes; `filletRadius = -1` fails as a size; `numInstances = 2.5` fails as a count; `n = 3` passes as a count |
| CAD `EvaluateFeature` — the material against every part | the parts list | EDITED | two containing parts, one stating a required material and one stating another: fail, both named; one stating none: warn |
| CAD `EvaluateFeature` — a non-dimension on a dimension edge | named | EDITED | a feature node at the source of a `DimensionsFeature` edge: fail with `not a dimension` |
| 3D `AnalyzeMaterials` — means over every texel | `MapStats`, `read_map` | EDITED | a 300×300 map: `texels` 90000; a map half white and half black: stored mean 0.5 |
| 3D `AnalyzeMaterials` — the mean in linear light | `to_linear`, `mean_linear` | EDITED | a map of 128 everywhere: stored mean 128/255 ≈ 0.502, linear mean ((128/255 + 0.055)/1.055)^2.4 ≈ 0.216 |
| 3D `AnalyzeMaterials` — no invented reflectance | `f0` absent without a base colour | EDITED | `pbr_analysis(None, Some(1.0), Some(0.5), None, None)`: `reflectance_at_normal_incidence_rgb` null, `class` a metal |
| 3D `AnalyzeMaterials` — a value that is not a finite number | filtered and named | EDITED | `pbr_analysis(None, Some(f32::NAN), None, None, None)`: `class` null, `out_of_range` holds `metallic NaN is not a finite number` |
| 3D `AnalyzeMaterials` — the glTF 2.0 default | `MaterialInfo` | EDITED | a set with an albedo map only: metallic 1, roughness 1, and the statistics carry nulls for both |
| 3D `AnalyzeMaterials` — a texel encoding no direction | `len < 0.5` | EDITED | a map of 128 everywhere given as the normal map: every texel counted without a direction, `flat_share` 0 |
| 3D `FusePointCloud` — the box in f64 | | EDITED | points at ±3e38 on one axis: a finite box |
| thermal `fuse_with_visible` — nothing written before success | the plan first | EDITED | a pair that does not overlap: Err, and the graph's nodes byte-identical before and after |
| thermal `fuse_with_visible` — transparency | coverage-weighted light | EDITED | an RGBA image transparent at the node's pixel: `visible_rgb` null, `visible_coverage` 0; an opaque image: the values of the first version by hand |
| thermal `fuse_with_visible` — the bilateral method first | | EDITED | a non-overlapping pair with `Bilateral_Fusion`: the reason is the method's own |
| thermal `fuse_with_visible` — a temperature that is not finite | a rim | EDITED | a node at 300 K and a node at NaN: one coloured disk, one rim; the range 300..300 |
| thermal `lift_edges` — the borrows | plain loops | EDITED | compile only; a 3×3 black canvas with one white centre pixel: the centre's neighbours lighten, the corners stay black |
| thermal headless `CrossLinkWithVisible` — saved only when something was done | | EDITED | a fusion that fails: the stored file is not rewritten (compare its modification time) |

## Rows 2026-12-12 — BUILD 2c part 2, the first arms reviewed (IMU, depth). Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had. The tests exist in the files (written by the implementing agents) and none has been run; their expected values are the agents' own unless a line says otherwise. Nothing is compiled.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| IMU `EstimateJointAngle` | a complementary filter per segment, the tilt about the flexion axis, the joint angle as their difference, eight optional inputs | EDITED | `v3_helpers_and_tilt_match_hand_derived_angles`; `static_pair_thirty_degrees_measures_thirty`; `moving_joint_zero_fortyfive_zero_peaks_once` (its expected series corrected by hand 2026-12-12: 22.5, 33.75, 39.375, 42.1875, 43.59375); `flexion_sign_and_initial_angle_zero_reference_apply_as_stated`; `zero_norm_and_nonfinite_gyro_follow_the_stated_rules`; `an_empty_distal_stream_reports_the_proximal_series_and_states_the_absence`; `a_joint_fix_beyond_the_paired_window_is_absent_with_reason` |
| depth `ExtractPlanes` | RANSAC on raw points with a least-squares refit; an optional `points` input; no centroid is fitted as a plane | EDITED | `lcg_first_outputs_are_the_stated_ones` (the four states re-derived by hand 2026-12-12: 1227757051, 1889875781, 1859112137, 210622709); `jacobi_eig3_on_a_diagonal_matrix_is_exact`; `hundred_points_on_z0_give_one_plane_with_all_inliers`; `two_perpendicular_planes_are_found_with_their_normals`; `three_collinear_points_are_reported_degenerate` |
| real data to try both on | — | REAL-DATA | a dual-IMU walk recording, with the input naming its own joint and segments; a `.pcd` of a room, with `max_distance_m` taken from the sensor's noise |

## Rows 2026-12-12 — BUILD 2c part 2, eeg and network reviewed. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had. The tests exist in the files and none has been run; their expected values are the implementing agents' own unless a line says otherwise. Nothing is compiled.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| eeg `ExtractEpochs` — the recording is read | `load_epoch_recordings` (Raw, .edf, .bdf, .gdf, .vhdr, .set; a URL is an error) | EDITED | `extract_epochs_cuts_the_recordings_own_samples` |
| eeg `ExtractEpochs` — a window partly outside the recording | rejected, or kept clipped when `allow_partial` | EDITED | `extract_epochs_rejects_a_window_partly_outside_or_keeps_it_clipped` |
| eeg `ExtractEpochs` — the baseline | the mean of the baseline span removed per channel | EDITED | `extract_epochs_baseline_removes_a_known_offset` |
| eeg `ExtractEpochs` — channel selection | only the named channels are cut; the ones not found are named | EDITED | `extract_epochs_cuts_only_the_selected_channels` |
| eeg `ExtractEpochs` — the amplitude threshold | peak to peak after the baseline correction, the measured value in the rejection | EDITED | `extract_epochs_threshold_rejects_with_the_measured_value` |
| network `PathAnalysis` — the paths | `dijkstra_shortest_path`, `yen_k_shortest_loopless` | EDITED | `diamond_two_link_disjoint_paths_are_redundant_and_no_link_is_critical` (re-derived by hand 2026-12-12: two cost-2 paths, the alternative disjoint, no critical link); `bridge_link_is_critical_and_there_is_no_disjoint_alternative`; `alternatives_sharing_one_link_are_not_disjoint_and_that_link_is_a_single_point` (re-derived: stretch 3/2 = 1.5, the detour 1-2-3-4 at cost 3); `yen_keeps_earlier_candidates_so_no_shorter_path_is_skipped` (the reviewer's: four paths on a graph where the first form of the search returned three — expected order 1-2-5, 1-3-5, 1-2-6-5, 1-3-7-5, derived by hand); `all_paths_with_no_count_enumerates_every_loopless_path` (the reviewer's) |
| network `PathAnalysis` — the metric | `link_cost`, `sum_link_cost` | EDITED | `latency_metric_uses_stated_values_and_reports_links_without_one` (re-derived: best 20 ms, the alternative 30 ms, one unusable link reported ONCE — this assertion fails without the `.dedup()` added 2026-12-12) |
| network `PathAnalysis` — a request that cannot be answered | success false with what was found | EDITED | `unknown_node_id_unreachable_target_fail_with_what_was_found` |
| network `PathAnalysis` — more paths than one run enumerates | `EVERY_PATH_ENUMERATION_LIMIT` | EDITED | none written: it needs a graph with more than 10 000 loopless paths between two nodes, which was not built for a unit test — this path is UNTESTED |
| real data to try both on | — | REAL-DATA | a `.set` or `.edf` recording with its events; a stored network graph with `avg_latency_ms` on its service edges |

## Rows 2026-12-12 — BUILD 2c part 2, biology reviewed. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had. The tests exist in the file and none has been run. Nothing is compiled.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| biology `AnalyzeSpatialTranscriptomics` — Moran's I, its variance, z and p | `gene_moran`, `morans_i_value`, `erfc_nonneg` | EDITED | `four_spots_in_a_row_clustered_vs_checkerboarded` (every figure re-derived by hand 2026-12-12: I = +1/3 and −1, E[I] = −1/3, variance 88/216, z = ±1.04447, p ≈ 0.2963) |
| biology — the permutation p-value | `permutation_p_value`, `next_random` | EDITED | the same test, corrected 2026-12-12: BOTH genes ≈ 2/3 (four of the six arrangements stand 2/3 from E[I]), band 0.60–0.73; the five-spot chain case `x = [0,1,0,1,0]`: I = −1 and p ≈ 0.101, band ±0.04. The first version of this test asserted 1/3 for the clustered gene and would have failed |
| biology — Getis–Ord Gi* per spot | `getis_ord_star` | EDITED | the same test: +√3, +1, −1, −√3 for the clustered gene (hand-derived by the implementer, re-derived 2026-12-12) |
| biology — the neighbourhood rule | `resolve_neighbourhood`, `neighbourhood_pairs_knn`, `neighbourhood_pairs_radius` | EDITED | `tiny_grid_knn_and_default_clamp` (a 2×2 grid, k = 2 gives the square's four edges; no rule stated gives k = 3, the method's 6 clamped); `single_spot_has_no_statistics_and_says_why` |
| biology — a spot or a count that is not finite | dropped and counted | EDITED | `single_spot_has_no_statistics_and_says_why` (one NaN coordinate, one NaN count entry: 1 kept, 1 and 1 dropped) |
| biology — the measurement as optional input | `#[serde(default)]` on `SpatialTxMeasurement` | EDITED | none written: deserialization is not unit-tested here; check at the gate that `{"data": {…}, "project_id": 1}` and a measurement naming only `spots` both parse |
| biology — spatial domains by k-means | `spatial_domain_clusters`, `domain_info` | EDITED | none written: the clustering has no test of its own — UNTESTED; try four spots in two pairs of identical profiles: two domains of two |
| biology — the graph the measurement builds | `spatial_tx_graph` | EDITED | none written (it saves and persists); check at the gate on a real measurement |
| real data to try it on | — | REAL-DATA | a Visium or Slide-seq count table with spot coordinates, read into `measurement.spots`; a neighbourhood radius from the spot pitch |

## Rows 2026-12-12 — BUILD 2c part 2, dna reviewed. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had. The tests exist in the file and none has been run. Nothing is compiled. The melting-temperature constants were read in Biopython's `Bio/SeqUtils/MeltingTemp.py` on 2026-12-12, not recalled.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| dna `AnalyzeSequence` — the nearest-neighbour melting temperature | `nn_step_params`, the Tm block of `analyze_sequence` | EDITED | `analyze_sequence_acgt_statistics_by_hand`: ACGT (self-complementary, k = 25 nM) gives −48.94 °C — corrected 2026-12-12 from −17.95 °C (the concentration had been entered as 50 µM, not 50 nM) |
| dna — a sequence longer than 60 nt | the GC-content rule for a long duplex (Biopython `Tm_GC`) | EDITED | `codon_usage_counts_every_codon_of_every_found_orf`: 96 nt, %GC 63.5417, [Na+] 0.05 M → 79.70 °C (hand-derived 2026-12-12; the test first expected the value absent) |
| dna — a stated salt that is not positive | absent with the reason | EDITED | none written: call with `salt_molar = Some(0.0)` and expect `melting_temp` None and a note |
| dna — molecular weights | `dna_residue_mw`, `rna_residue_mw`, `protein_residue_mw` | EDITED | `analyze_sequence_acgt_statistics_by_hand` (1235.8, 2471.6, 617.9 Da); `rna_and_protein_molecular_weights_from_published_residue_masses` (1285.8; 243.2624 with X left out and named) |
| dna — letters outside the alphabet, entropy | `alphabet_for`, `ambiguity_codes_for` | EDITED | `unknown_letters_are_named_and_entropy_includes_them` (acgtN: N named, entropy log2 5) |
| dna — codon usage and the six-frame scan | `scan_orfs` (pre-existing), the codon-usage block | EDITED | `six_frame_orf_scan_on_a_single_start_stop_pair` (read through 2026-12-12: ATGTAA, min 1 aa, one ORF 1..6); the 96-nt ORF test above |
| dna — GC-skew windows and k-mers | the optional inputs `gc_skew_window_bp`, `kmer_k` | EDITED | in `analyze_sequence_acgt_statistics_by_hand` (windows of 2: −1 and +1; 2-mers AC, CG, GT) |
| dna `FindMotifs` — the database is consulted | `parse_motif_db`, `scan_consensus`, `iupac_bases` | EDITED | `iupac_consensus_searched_on_both_strands_with_positions` (coordinates corrected 2026-12-12 to the file's 1-based inclusive: 2..4 reverse, 1..3 forward); `mismatch_allowance_reports_each_matchs_mismatch_count`; `empty_database_or_empty_sequence_fails_instead_of_zero_matches`; the pre-existing assertion (CGT at 2..4 in ACGTACGT) restored |
| dna `FindMotifs` — matrices | `build_pwm`, `parse_background`, `number_row` | EDITED | `pwm_log_odds_scored_by_hand_and_threshold_rules_stated` (log2 3.2 ≈ 1.6781 bit; a count matrix normalized) |
| dna `FindMotifs` — a letter outside the nucleocode | named; its windows skipped | EDITED | `unknown_sequence_letters_are_named_and_their_windows_skipped` (corrected 2026-12-12: 6 skipped windows, three on each strand) |
| dna — the superseded algorithms | `molecular_weight_length_rule`, `exact_pattern_search` | EDITED | none: kept, not called. A check to write if they are ever called again — `exact_pattern_search("ACGTACGT", rc, "CGT")` gives (2, 4) and (6, 8) on the forward strand |
| real data to try both on | — | REAL-DATA | a primer pair with its supplier's Tm (nearest-neighbour, 50 nM salt stated); a JASPAR PFM as `motif_db` against a promoter sequence |

## Rows 2026-12-12 — BUILD 2c part 2, control reviewed. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had. The tests exist in the file and none has been run. Nothing is compiled.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| control `AnalyzeStability` — closure and poles | `poly_mul`, `poly_add`, `durand_kerner` | EDITED | `unity_feedback_closure_moves_the_pole` (pole −2); `feedback_sign_flips_the_closure` (positive feedback, pole at 0, marginal); `imaginary_axis_pair_is_marginal_not_stable`; `discrete_pole_outside_the_unit_circle_is_unstable`; `durand_kerner_reports_ceiling_and_residual` |
| control — a state-space model | `faddeev_leverrier`, `ss_siso_to_tf` (both pre-existing) | EDITED | `state_space_closure_faddeev_then_durand_kerner` (poles −1.5 ± j0.866, ωn √3, ζ 0.866, re-derived 2026-12-12); with the cross-check gated on an open loop, this test now carries no spurious disagreement note |
| control — margins and error constants | `open_loop_margins`, `bisect_scalar`, `steady_state_constants` | EDITED | `margins_of_twelve_over_cubic_and_error_constants` (re-derived 2026-12-12: GM 14.54 dB at ω 2√3, ωgc 1.114, PM 92.7°, Kp 1.5); `type_one_velocity_constant` (Kv 2.5) |
| control — Routh–Hurwitz with the special rows named | `routh_report` | EDITED | `routh_reports_which_special_case` — corrected 2026-12-12: s³+s²+s+1 carries the all-zero label (its s¹ row is zero throughout); the ε case is s⁴+2s³+2s²+4s+1 |
| control — the Nyquist count and its sign | `nyquist_encirclements` | EDITED | `nyquist_sign_is_clockwise_so_an_unstable_plant_counts_right` (the reviewer's: winding +1 for K = 8, −1 for K = 20, 0 for K = 4, and Z = 0 for the stable loop through the full analysis); `nyquist_counts_zero_encirclements_for_a_stable_loop` |
| control — a loop that is not strictly proper | refused with the reason | EDITED | none written: call `nyquist_encirclements(&[1.0, 1.0], &[1.0, 2.0], false, None)` and expect an Err naming the arc at infinity — UNTESTED |
| control — the Lyapunov certificate | `lyapunov_p` | EDITED | `lyapunov_direct_solves_for_p` (P re-derived by hand 2026-12-12) |
| control — no model anywhere | a failure, not a verdict | EDITED | `no_model_anywhere_is_a_failure_not_a_verdict` |
| control — zeros, poles and gain | `zp_to_tf`, `complex_poly_from_factors` | EDITED | `zeros_poles_gain_expand_into_polynomials` |
| control — the caller's tolerance | read and named | EDITED | `caller_tolerance_is_reported_not_dropped` |
| control — loops read from a stored graph | `loops_from_graph` | EDITED | `graph_loop_closure_with_controller_gain` — the reader's edge direction was corrected 2026-12-12 to the builder's (loop → plant); this test is in the builder's direction and would have failed before |
| control — a controller with kd but no ki | numerator of degree 1, no integrator | EDITED | none written: a ControllerNode with kp 2 and kd 0.5 should give the polynomial (0.5·s + 2) — UNTESTED |
| real data to try it on | — | REAL-DATA | a plant transfer function with a measured gain margin, stated in the supplier's datasheet; a stored control graph from `create_graph` whose PlantNode holds model JSON |

## Rows 2026-12-12 — BUILD 2c part 2, text reviewed. Levels: EDITED / BUILT / UNIT-TESTED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had. The tests exist in the file and none has been run. Nothing is compiled.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| text `ExtractKeywords` — count, term frequency, spread, position | `keyword_tokens`, `locate_token_sequence`, `measured_keywords` | EDITED | `word_occurs_three_times_count_tf_spread_and_rank_are_measured` (corrected 2026-12-12: the candidate is `Spam`, as the text writes it; tf 3/7, spread 3/5, relevance 0.2571 — re-derived by hand); `frequent_early_term_outranks_rare_late_term_by_stated_formula` (0.36 against 0.032); `phrase_twice_with_different_capitalisation_counts_both` |
| text — phrases | adjacent word pairs as candidates | EDITED | `phrase_twice_with_different_capitalisation_counts_both` |
| text — df and idf over a document set | `token_sequence_occurs_ci` | EDITED | `document_set_gives_df_and_natural_log_idf` (df 2, idf ln 1.5) |
| text — a supplied term that does not occur | measured to 0 with its reasons | EDITED | `supplied_absent_term_is_measured_to_zero_with_reasons` |
| text — the cap | `max_keywords: Option<usize>` | EDITED | `no_cap_returns_every_ranked_candidate` (7 of 7); `explicit_max_keywords_cap_is_honored_and_stated` (2, the cap recorded) |
| text — the JSON shape callers send | additive fields | EDITED | `action_json_stays_backward_compatible` |
| text `ExtractEntities` — location | `build_entity_outputs`, `context_snippet_chars` | EDITED | `absent_entity_is_located_false_with_reason_never_offset_zero`; `entity_twice_second_after_multibyte_char_char_offsets` (0..4 and 30..34 — characters, not bytes); `case_insensitive_fallback_is_located_and_stated` |
| text — an empty text | a failure for both arms | EDITED | `empty_text_is_an_honest_failure_for_both_arms` |
| text — the `Analyze` action's entities | the same location report | EDITED | none written through `Analyze` itself (it runs the processing paths first); the report builder is covered by the three entity tests above |
| text — the superseded list | `rank_by_list_position` | EDITED | none: kept, not called |
| real data to try both on | — | REAL-DATA | a news article with its own supplied candidate terms and a small document set; a contract with party names to locate |

## Rows 2026-12-12 — BUILD 2c part 2, hyperspectral reviewed. Levels: EDITED / BUILT / UNIT-TESTED / ORACLE-CHECKED / LIVE / REAL-DATA.

Reviewed by ONE read-through of the coordinating agent and checked against a float64 Python replica of the same formulas (`scripts/hyperspectral_replica/`) — a second arithmetic, not an independent reference. The 25 tests exist in the file and none has been compiled or run. The three rows are at EDITED and read as READ. `ORACLE-CHECKED` enters this file's ladder on 2026-12-12, at Claude Code's asking: the level at which a test's expected number comes from an independent implementation (SPy, pysptools, NumPy for these arms), not from the code under test and not from hand arithmetic.

| what | the edit | level | tests written in the file — run these first |
|---|---|---|---|
| hyperspectral — the linear solver | `matrix_scale`, `gauss_jordan_inverse`, `solve_linear_system` (the pivot tolerance 1e-12 × the matrix's own scale), `determinant` | EDITED | `inverts_a_2x2_matrix_and_refuses_a_singular_one` (the same two matrices scaled by 1e-20 and 1e20 keep their verdicts); `determinant_of_known_matrices` (−2 and 5); `independent_columns_finds_the_dependent_column` |
| hyperspectral `DetectAnomalies` — RX | `fit_mahalanobis_background`, `detect_anomalies_on_cube_within` | EDITED | `rx_flags_the_pixel_that_differs_and_thresholds_by_sigma_of_the_scores` (scores 25/11, 31/11, 1/11, 31/11; threshold 2 + 0.5·√(153/121); count 2); `rx_scores_do_not_depend_on_the_scale_of_the_cube` (the same four scores at 1e-18); `singular_covariance_falls_to_the_independent_band_subspace` (bands used [0], scores 1.8, 0.2, 0.2, 1.8) |
| — the kernel RX | `kernel_rx_scores` (the centred Gram matrix, ridge 1e-6·trace/N) | EDITED | `kernel_rx_centres_the_gram_matrix_and_ranks_the_outlier_highest` (0.651161, 0.476379, 0.651161, 0.844259 on [0], [1], [2], [50] at γ = 1); `kernel_rx_refuses_a_non_positive_gamma_and_an_oversized_scene` |
| — the local RX | `local_neighbourhood_scores` | EDITED | `local_rx_leaves_an_unscorable_pixel_null_not_zero` (1×5 [5, 1, 1, 1, 1]: pixels 0, 3, 4 unscored; pixel 1 = 0.5; pixel 2 = 1/3; the operation bound reached through the test seam) |
| — CBAD | `kmeans_farthest_first`, `cbad_scores` | EDITED | `cbad_tests_each_pixel_against_its_own_cluster` (the 3×3 scene at k = 2: clusters of 4 and 5 pixels, 2 iterations, the outlier 5.184/1.336, count 1 at 1σ); `cbad_needs_a_stated_cluster_count` |
| hyperspectral `UnmixPixel` — the extraction | `top_eigenvectors_symmetric`, `vca_extract`, `nfindr_extract`, `check_endmember_count` | EDITED | `vca_finds_the_pure_pixels_in_both_projection_branches` (pixels {0, 1} in both branches and for an undefined SNR estimate); `vca_and_nfindr_refuse_a_count_the_scene_cannot_hold`; `nfindr_finds_the_largest_simplex` (pixels {0, 1, 2}, volume √3/2, one sweep) |
| — the five solvers | `ucls_abundances`, `nnls`, `fcls_augmented`, `nmf_abundances`, `sparse_bayesian_abundances`, `unmix_pixel_by_method` | EDITED | `nnls_clips_the_negative_component_the_unconstrained_solve_leaves`; `fcls_abundances_stay_non_negative_and_sum_to_one`; `minimum_norm_solution_is_reported_for_a_rank_deficient_endmember_matrix`; `every_solver_states_a_rank_deficient_endmember_matrix` |
| hyperspectral `AtmosphericCorrection` — DOS | `per_band_minima`, `dos_fits` | EDITED | `dos_subtracts_the_known_dark_object_per_band` |
| — the empirical line | `empirical_line_fits` (centred sums) | EDITED | `empirical_line_recovers_the_known_gain_and_offset`; `empirical_line_is_scale_free_and_names_a_band_without_spread` |
| — QUAC | `solar_black_body`, `quac_fits` | EDITED | `quac_gain_is_the_library_average_over_the_scene_endmembers_above_the_offset`; `solar_black_body_peaks_at_wiens_wavelength` |
| — the refusals | FLAASH, ACORN and SCS refused by name; the request and the version note recorded on every refusal | EDITED | none: the three refusals and the recorded request have no test yet |
| — the spectral angle, the robust z | `spectral_angle_degrees`, `robust_modified_z` | EDITED | `spectral_angle_is_not_lost_on_tiny_spectra`; `robust_modified_z_flags_only_the_outlier` |
| — the superseded algorithms | `local_cosine_scores`, `simplified_in_scene_line_2026_12_11`, `spectral_angle_similarity_fractions` | EDITED | none: kept, not called |
| ORACLE-CHECKED, to write | — | not reached | RX and the local RX against SPy's `rx`; the Mahalanobis fit against NumPy `cov` and `inv`; NCLS and FCLS against pysptools; VCA on a synthetic cube with pure pixels, against pysptools or the authors' code; a planted anomaly scoring first under RX and CBAD. None of these libraries is installed and none may be installed without the operator's approval (Claude Code's install was stopped on 2026-12-12) |
| real data to try all three on | — | REAL-DATA, not reached | the AVIRIS Indian Pines files already on disk, read only (`~/ozone-data/real/hyper`: `Indian_pines_corrected.mat`, 5.95 MB; `Indian_pines_gt.mat`; `indian_pines.npz`, 33.7 MB; the manifest states 16 ground-truth classes; the cube's shape was not measured — the read was declined): anomalies, an unmixing against its pure pixels, a dark-object subtraction |
