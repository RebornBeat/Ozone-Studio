# NOT-BUILT REGISTER (authoritative, 2026-11-15) — everything identified and not yet built

Generated from every edit table (ALL_EDITS, FORK_A–D, FINAL_PASS) minus the ids MADE (see EDITS_APPLIED_PREP + TEST_ROWS results ledger), plus the design items, gates and operator decisions that have no edit id. `made` = written AND compiled; levels reached are in TEST_ROWS_PER_EDIT.md. Nothing here is hidden or deferred silently.

Counts: table edits not built = 167; partially built = 7; made = 20 ids (+ parts).

## A. Partially built — what is left

| id | pri | what is left | original edit |
|---|---|---|---|
| #93 | ? | /ws Origin check done; session ticket for every client + UI ticket fetch NOT done | WebSocket auth: single-use ticket + exact Origin allow-list on `/ws`, per-session scope filtering of the strea |
| #98 | ? | restated; not made | Reasoning salvage: never for yes/no or closed-schema calls; schema-validate and prefer the LAST JSON elsewhere |
| #99 | ? | restated under confetti doctrine; not made | Confetti: without a definite judge choice treat as FAILED attempt (next candidate); keep rescue only for ident |
| #108 | P1 | AMT intent phase retries; detail/crossref/branch_lane/domain_id/methodology_synthesis phases NOT converted | AMT intent phase: failed/unparseable chunk call → pause+retry, never counts toward convergence; request_fallba |
| #415 | P1 | lock + no empty write done; graft into the file the container points at after version bumps NOT done | merge_back_to_main: target container's current object_store_path (not earliest file); no unwrap_or_default ove |
| #506 | P1 | task_manager durable writes done; single task-store owner (#57) NOT done | task_manager: single tasks.json owner, no `let _ =` writes |
| #512 | P3 | HTTP status honest; capture.rs durable append + monotonic span id NOT done | Durable capture append + monotonic span id; honest HTTP status |

## B. Not built — by priority (P1 first)

| id | pri | edit | where | table |
|---|---|---|---|---|
| #1 | P1 | Marketplace LISTINGS: jurisdiction classification (declared + classified + requires) on tool/methodology/pipeline/rule-set listings; per-ins | network/mod.rs, peer_import.rs, offer_review.rs, requirement | ALL |
| #2 | P1 | Rename "offer" → "listing" (UI strings, docs, routes with compat aliases, file names read under both) | grpc/mod.rs, peer_import.rs, ui, docs | ALL |
| #3 | P1 | Provider-step argument derivation: store `input_schema` per tool from MCP `tools/list`; one registered zero-shot call fills args against the | mcp_supervisor.rs, tool_routing.rs, ZERO_SHOT_CALL_REGISTRY | ALL |
| #4 | P1 | Record link-time rejections (unsupported extension/modality) as capability gaps kind `modality`; then remove `run_modality_refinement` citin | file_reader.rs/graph_on_link.rs, task/mod.rs | ALL |
| #11 | P1 | Regenerate `system_call_graph.json` after the gate; add the drift check to the suite | tools/call-graph, third-party-verify | ALL |
| #15 | P1 | Re-run the seven area reviews (A1–A7) for the unreviewed code; each returns FINDINGS + EDITS_NEEDED | docs/evidence/full-review/ | ALL |
| #17 | P1 | Jurisdiction requirements over METHODOLOGIES / BLUEPRINTS / MODALITIES / PIPELINES / LISTINGS: `applies.items` + actions `apply_methodology` | requirements.rs, policy.rs, stages.rs (rule gate/blueprint), | ALL |
| #18 | P1 | Assistant operator-action findings (awaiting items by kind, unaccepted requirements, pending keys, parked link passes, stalled durable write | consciousness/assistant.rs, ripple_class.rs, durable_write.r | ALL |
| #20 | P1 | Register new call sites in ZERO_SHOT_CALL_REGISTRY (provider-step args, duplicate vote, optional listing-jurisdiction vote) | docs/ZERO_SHOT_CALL_REGISTRY.md, code | ALL |
| #22 | P1 | UI: Retry button for failed/interrupted/parked tasks and work-order children (`/task/retry`); Revoke beside Approve for peers; durable-write | ui (WorkOrderTree, TaskDetailPane, peers view, status bar) | ALL |
| #27 | P1 | `optional` (KEEP the flag; it means 'absence is not a gap'): an attempted optional provider that fails PAUSES/retries like required + ToolDe | stages.rs `execute_provider_step` + step scheduling (stages. | ALL |
| #28 | P1 | Check walk_expansion + cancellation between ready steps inside the `for` | stages.rs `stage_6_to_8_execute_steps` | ALL |
| #29 | P1 | Validate/repair `depends_on` at blueprint population (dangling/cyclic), topological order; deadlock branch → pause with reason | blueprint creation (stages.rs stage 3), stage 6–8 | ALL |
| #30 | P1 | Step bookkeeping: `update_step`/`update_progress` errors → log + durable retry or pause | stages.rs, task/mod.rs | ALL |
| #33 | P1 | Context-flow capture: `sources`/`excluded` object ids on `ContextSection`/`ContextRecord`, filled at every `assemble` caller and step aggreg | context_budget.rs, context_needs.rs, assistant.rs, i_loop.rs | ALL |
| #36 | P1 | Optional-tool decision site: extend `rule_gate_rounds` with one batched asymmetric yes/no per optional+registered binding ('would this rule  | stages.rs (judge_rule_applicability/rule_gate_rounds, ~870–9 | ALL |
| #39 | P1 | After stage 4/E15: if the simulation raised clarifications (and a yes/no strength-N says no reasonable default exists) STOP before gate/8b/t | stages.rs (after the E15 block ~376), mod.rs response build | ALL |
| #39b | P1 | Stage 5 gate: accept exactly `Approve`/`Decline`; any other decision string = not judged (await); fix the FAIL-OPEN where only the exact str | stages.rs 2912–3010, pipeline 39 vocabulary | ALL |
| #40 | P1 | Re-plan prompt must carry the previous plan + simulated risks/needs/availability facts + clarifications; record plan-version diff; stop on a | stages.rs stage 3 blueprint prompt (~1560–1700), E15 loop, w | ALL |
| #43 | P1 | Replace attempt caps (meta gap draft 10, amt re-expansion 10) with escalating backoff + visible stuck state/ripple; never `handled=true` on  | meta_loop.rs ~1017, amt_loop.rs ~490, ripple_class.rs | ALL |
| #44 | P1 | Methodology compliance check: pause/hold+retry instead of continuing without a verdict | stages.rs ~4195–4260 | ALL |
| #45 | P1 | File-role classification: retry/pause until every attached graph is classified (no empty/partial proceed) | graphs.rs ~555–650 | ALL |
| #46 | P1 | `complete_or_park` failure: durable retry + OperatorActionNeeded | stages.rs ~4340 | ALL |
| #57 | P1 | TASK STORE durability/perf: atomic durable write (replace) at minimum; per-task files or append-only journal + compaction; coalesced write-b | task/store.rs, task/mod.rs (save_to_disk ×19) | ALL |
| #57b | P1 | Blueprint persistence: durable write + retry; a failed persist pauses stage 3 (no 'proceeds, nothing reusable') | stages.rs ~2287, 618 | ALL |
| #60 | P1 | `/config/set`: atomic durable write of config.toml (+ `.prev`), mode 0600 on write and at boot | grpc/mod.rs ~4686, config/mod.rs | ALL |
| #66 | P1 | Path guard for file-reading tools: `tools/shared/pathguard.mjs` (link roots + data dir, realpath) in every server taking a path + host `/mcp | tools/shared, tools/*-mcp, mcp.rs | ALL |
| #114 | P1 | AMT intent/pair/lane dispatch: replace flat `tokio::time::timeout` with `progress_bounded` stall budget | amt.rs 1495, 2193, 3074 | FORK_A |
| #115 | P1 | Lane failure → pause + full-chain retry; return LaneOutcome and gate AMT completion on it | amt.rs 3136–3230, callers 1169/1665 | FORK_A |
| #118 | P1 | Domain search: retry on Err; prefer exact-name match over first() | amt.rs 3978–3990 | FORK_A |
| #119 | P1 | Synthesized methodologies enter as drafts via refinement meta loop, not live store/state; create failure retries | amt.rs 4040–4072 | FORK_A |
| #123 | P1 | Verify model `source_sentence` against chunk text before setting verified/chunk evidence | amt.rs 1835–1905, 2431/2467 | FORK_A |
| #124 | P1 | Unresolved detail parent → re-ask/pause or explicit unattributed node; key by node_id not name | amt.rs 1861–1870, 2444, 2478, 3823 | FORK_A |
| #130 | P1 | Typed WalkFailure instead of substring `is_pausable_failure` | run_checkpoint.rs 168–180, mod.rs 2184 | FORK_A |
| #131 | P1 | I-loop wait indefinite/pausing; voice failure pauses with audio checkpointed | mod.rs 5462, 2158 | FORK_A |
| #213 | P1 | Unparseable consciousness store file ⇒ rename aside + OperatorActionNeeded; never overwrite with empty | consciousness/store.rs load_from_disk 169–268 | FORK_B |
| #224 | P1 | Network resilience metrics: real algorithms or omit | network/main.rs 1200–1245 | FORK_B |
| #225 | P1 | Haptic KNN: real ranked distances, no literal 0.8/0.7 | haptic/main.rs 2123–2145 | FORK_B |
| #229 | P1 | UI: no invented 1/1 or 0/0 identity; ids only from session | useChatSession.ts 99–112; pipeline-ui.tsx 456 | FORK_B |
| #231 | P1 | Gate /pipeline/ui-component by session, hash-verify, sandbox iframe instead of new Function | pipeline-ui.tsx 183–225; grpc/mod.rs 5862 | FORK_B |
| #413 | P1 | AMT container persist failure → retry_until_ok (no continue with amt_container_id None); tree serialize failure = hard Err before container  | amt.rs 168–200, 408–410 | FORK_D |
| #420 | P1 | ORDERING: add #[serde(default)] to AMTNode/AMTRelation confidence BEFORE removing mirror-confidence writers; reader test over persisted AMT  | mod.rs 686–706 | FORK_D |
| #5 | P2 | Meta duplicate detector (proposal + awaiting item, never auto-merge); then remove `run_deduplication` citing it | meta_loop.rs, task/mod.rs | ALL |
| #6 | P2 | Relationship constructors: Supersedes (AMT versions, methodology update/merge, blueprint bumps), SourcedFrom (peer import, file link), Docum | amt.rs, peer_import.rs, graph_on_link.rs, container.rs docs | ALL |
| #8 | P2 | Show awaiting jurisdiction RequireConfirmation reviews in the work-order tree/held-calls view with an explicit "awaiting your confirmation"  | WorkOrderTree.tsx, HeldCallsPanel.tsx, local data | ALL |
| #9 | P2 | Ozone Vault per spec (encrypted store, lease-only access, no HTTP reveal, audit, UI, farm-vault migration, methodology rule) | new src/vault/, grpc, ui, tools/browser-farm-mcp | ALL |
| #19 | P2 | Degraded tool → capability gap/proposal bridge | tool_binding.rs, meta_loop.rs | ALL |
| #23 | P2 | Modality node-event posts: stop swallowing failures silently (count per run, one warning, capture-row note); best-effort stays | assets/pipelines/modalities/*/main.rs (shared helper preferr | ALL |
| #24 | P2 | Re-read dna and kinematics (and any modality with many synthetic markers) for fabricated-output regressions | assets/pipelines/modalities/{dna,kinematics} | ALL |
| #25 | P2 | UI `useRuns`/`useRunEvents`: set runs only when changed, stable `watched`, incremental sorted insert instead of re-sorting all events every  | ui/src/graphkit/runTrace.ts | ALL |
| #34 | P2 | Consumers of context records (served_window_exceeded repeats; per-call-site context quality → context-selection training; engine/inspector ' | meta/assistant, keyword_program.rs, ui graphkit | ALL |
| #35 | P2 | Stage 3 reuse: record methodology versions on stored blueprints and re-plan when a cited rule was retired/split; surface `reconcile_tool_bin | stages.rs stage 3, blueprints/store.rs | ALL |
| #37 | P2 | Replace the model-self-reported `overall_feasibility` (high/medium/low, default "medium") control signal with a yes/no strength-N 'is this p | stages.rs stage 4 + E15 re-plan (342–366), jurisdiction.rs:6 | ALL |
| #42 | P2 | Close the prediction↔execution loop: record per step predicted needs present? produces observed? (facts) for meta/ML | stages.rs step execution, run_spans/capture | ALL |
| #47 | P2 | Post-execution (stage 12) failures: durable retry item | stages.rs ~4415–4766 | ALL |
| #49 | P2 | MCP graph unknown relations: map to RelatedTo + original name instead of skipping | mcp_graph.rs 451/577 | ALL |
| #51 | P2 | P2P dialogue: replace the daily turn cap/hop cap/size cap with an operator-established `usage_limits` key (`p2p:dialogue`, default none) + s | network/mod.rs (DIALOGUE_*, take_dialogue_budget, send_dialo | ALL |
| #54 | P2 | Flip `OZONE_SEARCH_DEFAULT` to `token` after the first evaluation run (keyword-measure); keep scan/exact as baselines | zsei/search.rs:338, tools/keyword-measure | ALL |
| #55 | P2 | AMT branch prune: replace the weighted-score removal with a unanimous yes/no strength-N vote over the facts; keep protections | amt.rs 3747–3893 | ALL |
| #56 | P2 | `rank_methodologies` → shared token ranker (`keyword_program::order_for_search`), no JSON serialization on the hot path; drop the latent `*_ | amt.rs 2805, 2636 | ALL |
| #58 | P2 | `enqueue_task`: never refuse (hold/queue); wire or remove `max_queued_tasks`; show queue depth in UI | task/mod.rs:748, config/mod.rs:523, lib.rs | ALL |
| #62 | P2 | Replace runtime `std::env::set_var` (28 sites) with a process-global config cell + `Command::env`; keep set_var for single-threaded boot onl | grpc/mod.rs, entry_gate.rs, lib.rs, pipeline spawn | ALL |
| #64 | P2 | Electron hardening: will-navigate block, setWindowOpenHandler deny + openExternal(https), IPC sender-origin check, `http:*` path allowlist,  | ui/electron/main.js, preload.js, ui/index.html, App.tsx/ozon | ALL |
| #65 | P2 | MCP tool servers: chunk instead of refusing/truncating (document-mcp 200 MB refusal + 500-row cut, farm 32 KB, browser snapshot 3,500 chars/ | tools/document-mcp, browser-farm-mcp, browser-mcp, android-m | ALL |
| #67 | P2 | Auth hygiene: purge expired challenges per insert + bind to connection; domain-separated signed message (coordinated client change + version | auth/mod.rs, pairing.rs, grpc/mod.rs, clients (ozone-cli, oz | ALL |
| #70 | P2 | Consciousness store: append-only journals for experiences/gate decisions/emotional history/reflections (no remove(0) eviction), stop full re | consciousness/store.rs | ALL |
| #73 | P2 | run_spans: per-run small files + time-bounded in-memory working set instead of one growing map | run_spans.rs | ALL |
| #74 | P2 | MCP registry: replacing/changing an existing tool's endpoint/transport/capabilities needs operator confirmation (awaiting item) + append-onl | mcp.rs `register`, grpc `/mcp/tools/register`, UI | ALL |
| #83 | P2 | Remove the keyword-heuristic `pre_task_gate` (pattern tables, literal confidence 0.85, ethical_score); record the real stage-5 meta verdict  | consciousness/store.rs 727–820, task/mod.rs:175, stages.rs s | ALL |
| #85 | P2 | Incremental training dataset: persist builder offset + running counters/labels, append only new groups, TrainModel on new + replay sample (s | keyword_program.rs build_dataset/train_continuously, keyword | ALL |
| #86 | P2 | Bind identity: derive user_id/device_id from the validated session on /orchestrate, /zsei/query, /mcp/call, chat (reject/overwrite+log a mis | grpc/mod.rs (orchestrate ~4755, query_zsei, mcp_call), docs/ | ALL |
| #89 | P2 | `parse_yes_no`: accept the tolerated definite shapes (bare YES/NO, `Yes.`, `{"answer":"yes"}`); keep None for ambiguous; measure on the ledg | shared/contracts/k_validation.rs | ALL |
| #91 | P2 | on_step_complete: record + retry a failed/unparseable alignment review; (operator question) also review once on the final answer | orchestrator/mod.rs 5175–5335 | ALL |
| #96 | P2 | terminal-mcp: argv parsing + `shell:false`; confine cwd/path args; full output to a file with chunk handle (no 100 KB cap); progress-aware t | tools/terminal-mcp/server.mjs | ALL |
| #100 | P2 | `prompt_normalization`: use the real primary/configured model identity for the processing-path decision (no hard-coded "claude-sonnet-4"); f | orchestrator/mod.rs ~2353 | ALL |
| #104 | P2 | durable_write: fsync file + temp + parent dir for `replace`; policy-based `sync_data` for appends (strict for audit logs); fsync the journal | durable_write.rs run()/journal | ALL |
| #105 | P2 | durable_write: async variants / spawn_blocking for large replaces and async call sites; first-attempt stall metric in stats() | durable_write.rs + async callers (checkpoint, task store, le | ALL |
| #106 | P2 | Visible stuck retries: registry of active `retry_until_ok` operations in stats()/`/durable_writes`/UI + OperatorActionNeeded after a time th | durable_write.rs, orchestrator/chat_store.rs, amt.rs, stages | ALL |
| #107 | P2 | context_needs: per_kind_limit literal 5 → budget-driven fill; context_mirror truncate(max) budget-derived + reported | context_needs.rs:42/146, context_mirror.rs:93 | ALL |
| #112 | P2 | Remove literal 0.9 confidence on jurisdiction scope edges (lib.rs:234/249) and its UI display; speaking waveform from real analyser | lib.rs, JurisdictionHierarchy.tsx, MetaPortion.tsx | ALL |
| #116 | P2 | Methodology attribution: only the named methodology; unresolved = unattributed, no methodology score | amt.rs 3300–3310, 3758 | FORK_A |
| #117 | P2 | get_container Err in member/rank/enrich loops → retry, not silent drop | amt.rs 2874, 2822, 3496 | FORK_A |
| #120 | P2 | Record methodology gap when synthesis fails | amt.rs 4079–4086 | FORK_A |
| #121 | P2 | Remove `min(3)` layer cap; explicit branch→intent link; unattributed layer | amt.rs 1188, 3905–3913 | FORK_A |
| #125 | P2 | Window-guard branches_summary/known_details in detail prompt | amt.rs 1717–1750 | FORK_A |
| #126 | P2 | Cross-ref pair selection by relevance, record pairs considered/judged, retry failures, de-dup, drop duplicate declarations | amt.rs 2051–2130, 2257 | FORK_A |
| #127 | P2 | Deterministic tie-break in `dominant()` | amt.rs 949–960 | FORK_A |
| #128 | P2 | Enrich hop: window-budgeted, retry traverse/search/get on Err, remove 12/6/5000 caps | amt.rs 3463, 3504, 3575–3625 | FORK_A |
| #214 | P2 | Same for assistant_followups.json (dup follow-ups) and i_loop_state.json (unreadable ⇒ busy/unknown) | assistant.rs 445; store.rs 700 | FORK_B |
| #215 | P2 | Remove 1000/100 caps (archive instead), incremental persistence, per-update trigger list | store.rs 282–340, 500–570 | FORK_B |
| #218 | P2 | Durable retry queue for experience→graph mirror failures; sort+dedup keywords | store.rs 349–383, 413 | FORK_B |
| #219 | P2 | Assistant digest: drop max_tokens 350; no dedup-hash on failed digest; hold when no meta model | assistant.rs 599/643/683–694 | FORK_B |
| #221 | P2 | keyword_settle: omit max_tokens 1500, drop 200-item cap, halve-and-retry failed chunks | keyword_settle.rs 366/385/546 | FORK_B |
| #222 | P2 | Replace modality take(N)/MAX_KEYFRAMES with chunked passes over all items; note "N of M" where cut | video/biology/BCI/haptic/control/3D/IMU/network main.rs | FORK_B |
| #223 | P2 | Fold modality llm_zero_shot max_tokens into #109 removal | modalities/*/main.rs, text 13 sites | FORK_B |
| #226 | P2 | IMU harmonics: rank by power | IMU/main.rs 1241–1248 | FORK_B |
| #230 | P2 | UI chat: host is source of truth, merge by turn id, server ids as keys | useChatSession.ts 114–185 | FORK_B |
| #314 | P2 | Option<f32>/remove confidence for "0.0 = not computed" fields | audio, image, math types | FORK_C |
| #315 | P2 | Audio Transcribe/Diarize → Err (route to ASR tool) instead of Ok-empty | audio/main.rs 943–968, 2018–2050 | FORK_C |
| #317 | P2 | control + geospatial: windows_for instead of take(25)/80 chars; propagate llm label failures (6 sites) | control 1171–1180, geospatial 1040–1056, 3D 1688, CAD 1173,  | FORK_C |
| #319 | P2 | Shared durable (temp+fsync+rename) graph writer for 16 save_graph copies | modalities/*/main.rs, shared/ | FORK_C |
| #320 | P2 | One shared async llm_zero_shot (tokio::process, watchdog, typed retry) replacing 18 blocking copies | modalities/*/main.rs, shared/ | FORK_C |
| #321 | P2 | Remove graph-construction take(N) caps (hyperspectral 200, EM 50, CAD 50, PNG tEXt); honor joint_ids; "N of M shown" on prompt samples | hyperspectral 1579, EM 1209, CAD 2036–2043, image 1618–1620, | FORK_C |
| #414 | P2 | Real blake3 content_hash (or absent) and drop literal integrity_score 1.0 for AMT container | amt.rs 296, 433–438 | FORK_D |
| #416 | P2 | Prior-generation lookup propagates errors; reverse ContinuedBy edge retried; tree files via durable_write | amt.rs 263–289, 455–512 | FORK_D |
| #417 | P2 | Step retries: no literal cap of 1, retry/pause for every pipeline (confirm run_checkpoint behaviour first) | mod.rs 982/1091; stages.rs 4065–4085 | FORK_D |
| #418 | P2 | resolve_context_limit: unknown window for unregistered id (recorded/hold), checked cast | mod.rs 1125–1160 | FORK_D |
| #421 | P2 | render_within_budget: split into extra calls instead of dropping user-derived text | amt.rs 94–143 | FORK_D |
| #422 | P2 | TaskDetailPanel awaiting fetch error: keep last item + "could not refresh" | ui TaskDetailPanel.tsx 161–166 | FORK_D |
| #423 | P2 | UnifiedSearch: per-source error note; server-side capture search | ui UnifiedSearch.tsx 99–174 | FORK_D |
| #501 | P2 | Pipeline 39 Evaluate refuses un-wrapped execution (ReviewFailed), no simulation | decision_gate/main.rs | FINAL_PASS |
| #502 | P2 | Remove literal importance/confidence/quality in consciousness pipelines; serde default first | consciousness/* | FINAL_PASS |
| #505 | P2 | Host passes data root in envelope; no relative ./ defaults | sync, context_viewer, methodology_fetch, zsei_query, travers | FINAL_PASS |
| #12 | P3 | Marketplace: coalescing many publishes into one push | network/mod.rs, i_loop/ripple | ALL |
| #13 | P3 | UI designs: Fan-out Lens, AMT growth, blueprint forge finale, step wave, run_state/span_out frames, Farm lens, in-world indicators remainder | ui/graphkit | ALL |
| #21 | P3 | Stale doc notes: EDIT_MANIFEST "still open: store_local sync write" (now queued with backpressure) | docs | ALL |
| #26 | P3 | `zsei/storage.rs`: treat a short/truncated mmap (shorter than the header/record slice) as a load error, not an index panic (13 fixed-size sl | src/zsei/storage.rs | ALL |
| #31 | P3 | `complete_step` helper (dedupe the two branches); drop the non-binding `max_iterations` guard | stages.rs | ALL |
| #38 | P3 | Stage 4 'Skipped (no AMT)' → error/pause | stages.rs stage 4 | ALL |
| #41 | P3 | One stage numbering across code/log markers/UI/docs (+ mapping table) | stages.rs, mod.rs, ui, docs/CALL_ROUTE_REGISTRY | ALL |
| #50 | P3 | review.rs: traversal failure → warn + ripple | consciousness/review.rs:63 | ALL |
| #63 | P3 | `/config/set`: validate numeric ranges (no `as u16/u32` truncation), error names the bad field | grpc/mod.rs | ALL |
| #68 | P3 | Custom `Debug` for ModelConfig/AvailableModel/VoiceConfig that never prints `api_key` + a test | config/mod.rs | ALL |
| #75 | P3 | UI: one shared poll/subscribe scheduler (dedupe, visibility pause, prefer WS events) | ui/src (41 setInterval sites, graphkit hooks) | ALL |
| #76 | P3 | Modalities: one shared `prompt_call.rs` replacing ≈22 copies of the prompt-pipeline spawn code | assets/pipelines/shared + modality mains | ALL |
| #78 | P3 | ZSEIQuery surface: remove 12 superseded unimplemented variants (cite superseders), implement `Rollback` via `restore_container_version`, kee | types/zsei.rs, zsei/query.rs, zsei/mod.rs ripple_info, grpc  | ALL |
| #79 | P3 | Schema-only enums: ledger the 198 unused variants by group (designed-not-built: consciousness taxonomy, integrity checks, compression, code- | src/types/*, docs/DESIGN_IMPLEMENTATION_AUDIT | ALL |
| #80 | P3 | Dead code: (a) remove orphan `src/zsei/hooks.rs` (superseders: graph_fanout, modality semantic inference, cross_modal_index); (b) remove the | src/zsei/hooks.rs, task/mod.rs, pipeline/registry.rs, consci | ALL |
| #82 | P3 | entry_gate: record `entered` not a constant `allowed` verdict; refresh header comment | entry_gate.rs | ALL |
| #97 | P3 | Remove hard-coded `/home/rebornbeat` defaults (web-mcp, git-mcp, visual-mcp, code-mcp, SetupWizard); derive from OZONE_TOOLS_DIR / import.me | tools/web-mcp, git-mcp, visual-mcp, code-mcp, ui SetupWizard | ALL |
| #109 | P3 | (CORRECTED → P3, superseded by #113) literal max_tokens are hints only, not sent unless OZONE_API_FORCE_MAX_TOKENS=1 | see FINDINGS_INLINE §62 correction | ALL |
| #113 | P3 | Rename literal `max_tokens` hints to a non-cap field (supersedes #109: they are NOT sent by default) | amt.rs x6, stages.rs, grpc, others | FORK_A |
| #122 | P3 | Record non-convergence; use id_to_idx in cross-ref loop | amt.rs 1212, 1284 | FORK_A |
| #132 | P3 | `validation_status` from configured strength; retry/surface load_pipeline_index and set_* failures | mod.rs 2224, 5587, 2125–2213 | FORK_A |
| #133 | P3 | K-registry knob for User-tier batch width; poisoned-mutex handling; single-pass JSON candidate scan | mod.rs 4859, 4850, 3380 | FORK_A |
| #216 | P3 | Drop literal significance/intensity/valence constants; stop writing as ml_prediction_weight | store.rs 442/521–536; assistant.rs 878/887 | FORK_B |
| #217 | P3 | Migration: missing experience_type ⇒ unknown; no default significance; keep unparsable rows | store.rs 1186–1250 | FORK_B |
| #220 | P3 | Assistant policy thresholds into config | assistant.rs 67–78 | FORK_B |
| #228 | P3 | Delete unreachable fabricated EEG channels block | eeg/main.rs 1040–1075 | FORK_B |
| #318 | P3 | Delete 54 dead fabricated bodies behind early returns; guard test on allow(unreachable_code | 20 modality files | FORK_C |
| #322 | P3 | Per-modality capability table (implemented / provider-only / not implemented) in docs and a surface; verify chem-mcp/dna-mcp are registered  | docs, /modalities | FORK_C |
| #419 | P3 | ResponseVoiceSpec fields Option<f32>; no fabricated 0.5 | mod.rs 1465–1481; response.rs 54–61 | FORK_D |
| #424 | P3 | StatusBar unknown≠0; App web-mode config-failure banner/retry; shared usePolled in-flight guard | ui StatusBar.tsx, App.tsx, pollers | FORK_D |
| #425 | P3 | Replace literal display caps (20/20/8/50) with paging | ui FileReferenceViewer, AmtTreeView, MarketplacePanel, Theme | FORK_D |
| #507 | P3 | Shared visibility-aware in-flight-guarded poller | ui/src (43 intervals) | FINAL_PASS |
| #508 | P3 | UI shows host-unreachable after consecutive poll failures | PairingPanel etc. | FINAL_PASS |
| #7 | ? | `order_for_search`: do not hold MODEL_CACHE across ranking; cache the registry stamp; read OZONE_KEYWORD_BACKENDS once | keyword_program.rs | ALL |
| #10 | ? | Document-extraction real run (document-mcp registered on the EU? pdf/docx E2E) + a per-modality tool aggregation view (which tools expand wh | tools/document-mcp, ui | ALL |
| #14 | ? | Docs: LATENCY_AUDIT.md candidate statuses (C3/C4/C6/C7 built; C5 superseded), GRAPH_RELATIONSHIP_REGISTRY rewrite after #6, TOOLS_PIPELINES  | docs | ALL |
| #16 | ? | Training readiness verification at the first real run: dataset groups > 0, held-out evaluation, promotion yes/no, warm-started rolling candi | keyword_program.rs, models dir | ALL |
| #32 | ? | OPTIONAL design: concurrent independent steps under the gate's Lane tier (needs positional-context ruling) | stages.rs, pipeline/gate.rs | ALL |
| #48 | ? | Ignored results → durable retry/pause: work_order.rs:59 graft_item (P1: completion semantics), persist_chat_turn ×4, amt_candidates::append  | work_order.rs, mod.rs, amt.rs, graphs.rs, stages.rs | ALL |
| #52 | ? | `new_thread_id`: blake3 of the normalized topic instead of `DefaultHasher` (not stable across Rust builds → peers cannot correlate threads) | network/mod.rs:1596 | ALL |
| #53 | ? | Inverted keyword index maintained at the write choke point, rebuilt at boot; all search strategies use it for candidates (scan = test oracle | zsei/search.rs, query.rs, storage.rs, zsei/mod.rs | ALL |
| #59 | ? | Route all state/content writes through `durable_write` (AMT files, blueprint body, index files, config.toml, token, actors, context_mirror,  | listed in §30.7 | ALL |
| #61 | ? | config.toml permissions: local 664→600 now; EU 644→600 is an OPERATOR action (`chmod 600 /opt/ozone-studio/config.toml`, local first); prefe | local files, EU, host boot check | ALL |
| #69 | ? | Checkpoint completeness: add rule_verdicts, gate_result, jurisdiction_gate_result, simulation_result, classified_file_graphs, entities, clos | run_checkpoint.rs, stages.rs, mod.rs | ALL |
| #71 | ? | Remove the unbounded in-memory `version_history` (full container clone per update); serve `GetVersionHistory` from `src/history` (superseder | zsei/query.rs (36, 199, 381, 451, 500–550, 555), tests | ALL |
| #72 | ? | Shared journal+compaction primitive in `durable_write` and migration of the hot whole-document rewrites (graph_on_link ledger, tool_binding  | durable_write.rs + the listed files | ALL |
| #81 | ? | `build_amt`: derive `validation_streak`/`amt_validated` from the builder's real convergence (not the literal 5 / pass_count>0); persist rega | amt.rs 147–262 | ALL |
| #84 | ? | REGISTRY ROW v2 (enabling #1, #3, #6, #17, #66): each MCP server declares per tool `modality`, `input_schema`, `reads_files`+path args, `des | tools/*-mcp (tools/list), mcp.rs McpTool, mcp_supervisor.rs, | ALL |
| #87 | ? | Jurisdiction vote Undetermined ⇒ HOLD (never 'shapes only') when `detection.vote` is on; decision row `held_vote_undetermined` | jurisdiction/policy.rs `vote_has_personal_data` + check_outb | ALL |
| #88 | ? | Tri-state vote primitive (`Tri::{Confirmed, Rejected, Undetermined}`), migrate decision sites (Undetermined re-queues), `record_judgment(Opt | shared/contracts/k_validation.rs, orchestrator/mod.rs confir | ALL |
| #92 | ? | P2P hygiene: log peer id + length + hash only (not bodies); per-peer backoff/mute for stranger marketplace spam with operator-visible mute l | network/mod.rs 780–897, MarketplacePanel | ALL |
| #101 | ? | Count/surface `ProcessedChunk` deserialize failures (pause/retry, shape in the event) + contract test with real pipeline output; (101b) runt | orchestrator/mod.rs ~2415–2430, ~2700; text pipeline tests | ALL |
| #102 | ? | Stable ids: blake3 for awaiting ids, proposal review ids, P2P thread ids (+ legacy-id compatibility lookup for one release) | orchestrator/awaiting.rs:82, consciousness/proposals.rs:117, | ALL |
| #103 | ? | Awaiting store on the journal primitive: durable ordered appends, in-memory index, coalesced attempts, archive of terminal items; failed ope | orchestrator/awaiting.rs, stages.rs stage 5, policy.rs holds | ALL |

## C. Not built — edits that live in other documents (no row in the edit tables above)
| id | pri | edit | source |
|---|---|---|---|
| #514 | P1 | /zsei/query and /zsei/write refuse /Consciousness/* for scoped credentials and any non-meta caller | SURGERY_PREREQUISITES §7 |
| #515 | P1 | /mcp/call + MCP dispatch refuse consciousness targets; agent identities are non-meta | same |
| #516 | P1 | caller-role field (meta/core vs external) so consciousness access is decided by role, not a route list; pipeline 39 un-wrapped refuses (with #501) | same |
| #517 | P2 | Finding/evidence writer credential (scoped to Finding containers) | same |
| #518 | P2 | pipeline hot-swap procedure as a tested operator/CLI action | same |
| #519 | P3 | release the stale R2/R3/R4 claims | same |
| #523b | P1 | confetti: pending-review marking of the affected item; meta loop reviews/acts (see #528); sweep every other `dropping/giving up/break None` site (src/orchestrator/**, assets/pipelines/**) | confetti doctrine |
| #525 | P1 | auto-created meta-owned "Ozone-Studio (meta)" workspace at boot (idempotent, marker, scoping, UI filter); user's own Ozone-Studio workspace separate | operator design 2026-11-15 |
| #526 | P1 | meta edits land on a clone via the history store; promoted only after the wave's rows pass | same |
| #527 | P1 | clone/copy mechanism (git worktree vs directory copy) — DECISION needed | same |
| #528 | P1 | confetti catch → ripple event + shared-context mirror → meta loop reviews and acts | same |
| #532 | P1 | stale-binary gate beyond `prompt`: host-side freshness manifest for every pipeline (embed a build stamp; refuse/flag stale; EU too) | live run 01 |
| #533 | P2 | log every outbound verdict (allowed AND held) to the decision log — allowed outbound calls are currently unaudited | live run 01 |
| #534 | P2 | coalesce held-call decisions per subject (≈140 rows in seconds from the strength-N fan-out) | live run 01 |
| #535 | P2 | prompt/mcp: MCP-as-model end-to-end proof (agent request → report → walk resumes) — never exercised live | plan M3/M4 |
| #536 | P1 | wire `allow_subscription_models` into any remaining "paid" checks (orchestrator availability list is done; verify prompt pipeline/adapter paths live) | subscription class |

## D. Not run / not observed (gates and tests)
| item | state |
|---|---|
| G1 intent_phase_waiting observed while outbound is held, then resumes | not observed |
| G2 confetti catch row observed (`model_calls/confetti_catch.jsonl`) | not observed |
| G3 MCP guard default-ON live (supervised tools OK; token-less / Origin request refused) | not run |
| G0 on EU (pipeline freshness + prompt clearance) | not checked |
| text pipeline test `test_create_and_query_graph` (needs live host store) | fails offline; rerun with host up |
| tools/e2e suites, third-party-verify probes, MCP contract per MCP (M10), kill -9/resume (T-S1), replication benchmark R1–R13 | not run |
| methodology apply: dry run → rehearsal → real local store → merges/removals → EU | not started (58 drafts, 0 applied) |
| DR host on the real store with the backup; MCP-as-model registered (ozone_agent_offer + add_model) | not started |
| ozone-mcp restart to load the session-refresh fix | needs a Claude Code /mcp reconnect |

## E. Not reviewed (operator-deferred) — to be done by Ozone's own graph traversal
Modality bodies only grepped (radar, sonar, thermal, depth, hyperspectral, EM, BCI, proteomics, biology, CAD, 3D, kinematics, control; chemistry/dna beyond stubs), audio DSP maths, image decoders, geospatial geometry; UI graphkit internals, views/engines/*, most views/capture/* bodies, Marketplace/WorkOrderTree bodies.

## F. Decisions still open (each blocks the edits named)
meta-workspace user permissions (#525) · clone mechanism (#527) · P2P/mDNS on during surgery · 12/14 authoring steps for the walk · optional-tool design (#27/#36) · feasibility→yes/no (#37) · P2P dialogue limit (#51) · AMT prune vote (#55) · queue cap removal (#58) · Electron bridge strictness incl. `null` origin (#64) · peer mute (#92) · activation point for host-binary waves under "host never restarts".

## G. Added 2026-11-15 (after the methodology apply)
| id | pri | item |
|---|---|---|
| #543 | P2 | `/config/set` rewrites the whole config.toml (drops comments, materializes defaults, non-atomic) — patch in place + atomic write |
| #545 | P1 | call-level jurisdiction review must AWAIT (durable awaiting item + backoff) when it cannot judge, not report "blocked" |
| #547 | P1 | EU→local methodology reconcile (id-preserving) so the 4 pending updates can resolve their targets |
| apply | — | 9 methodology drafts still unapplied: 11, 38, 43, 45 (held by #545), 50 (needs 11), 28, 29, 41, 53 (need #547) |
| mcp-model | — | MCP model registered but NOT yet used by any walk/review; routing decision reviews to the agent needs the model selectable per call site (it is selectable-only by design) |

## H. Jurisdiction review redesign (operator 2026-11-15; docs/JURISDICTION_REVIEW_REDESIGN_2026-11-15.md) — none built
| id | pri | item |
|---|---|---|
| #545 (J0) | P1 | review that cannot judge AWAITS (no "blocked") — all paths |
| #548 (J1) | P1 | legal corpus indexed as text-modality graphs (JurisdictionIndex) with relationships |
| #549 (J2) | P1 | action description + FULL AMT tree/re-expansions/methodologies/steps context assembly |
| #550 (J3) | P1 | span-out over the legal index from the action's seeds |
| #551 (J4) | P1 | zero-shot review call site: strength-N yes/no, evidence rule, per-call-site model (agent when applicable) |
| #552 (J5) | P1 | keyword stops deciding: conditions/aliases are retrieval seeds only; Block not set by keyword |
| #553 (J6) | P2 | verdict reuse (content hash + policy fingerprint), refinement signal, hit logs |

## I. Status of J0–J6 after live run 02 (2026-11-15)
| id | state |
|---|---|
| #545 J0 | MADE (review that cannot judge awaits; call-level returns AWAITING, walk paths wait inline) — live: 5 reviews answered, 0 blocked |
| #548 J1 legal index (text-modality graphs from full law text) | NOT built — evidence today = rule snippet + citation |
| #549 J2 full context | PARTIAL: plan-level review receives plan + AMT intents/branches/details + methodology rules judged + standing outline; intake = prompt + standing outline; call-level = whole call input |
| #550 J3 span-out | MADE over the rule corpus (same topic / same instrument / global shared word); NOT yet over text-modality law graphs (needs J1) |
| #551 J4 review call site | MADE + live (strength-N, unanimity to restrict, citation rule, per-call-site model `[jurisdiction] review_model`) |
| #552 J5 keyword stops deciding | MADE (categorize = retrieval; step/call gates = verdict cache only) |
| #553 J6 verdict reuse | PARTIAL (in-process cache for Block; Allow reuse, durability, refinement signal to the meta loop NOT built) |
| new | Recursion guard for model-transport hops made (found live) |
| new | Evidence rule needs law TEXT: rules with empty `retrieved_snippet` give the model only a citation |

## J. P2P and the 4 pending methodology updates (2026-11-15)
Verified on the DR host (ozone_marketplace_view): P2P enabled, `peers.paired = []` (the approved-peer allow-list is empty), peer_count 0, catalog exchange = announce-only manifests; the DR host has PUBLISHED 45 items (the methodologies just applied) but nothing has been RECEIVED (peer_offers = 0). So the EU's methodologies cannot arrive by P2P today: (a) no EU peer is connected/approved (a VPS is not on the LAN, so mDNS cannot find it — it needs a bootstrap address and an operator approve-peer on both sides), and (b) the EU runs build8 (2026-11-10), which predates the marketplace publish/pull path. Design intent stands: methodologies/tools flow as manifests (name + hash), the receiver gates each offer and imports it (peer_import: fetch, re-verify hash, import; never auto-apply), blueprints stay private, and jurisdiction-based REQUIREMENTS are what is evaluated per instance — other content shares. CORRECTION to #547: the 4 pending updates (drafts 28, 29, 41, 53) resolve their targets BY NAME (apply.mjs), so an id-preserving import is NOT required for them; any import that creates the three targets locally with the same names (P2P offer accepted, or a read-only EU export + create) unblocks them. Blueprint citations by rule position (m40126:r0…) are separate and matter only for blueprint sharing, which does not happen.
| #547 (revised) | P1 | get the three EU-only methodologies ("Tune From Measured Metrics, Never Preemptive Caps", "Enforcement Actions Need Real Behavior, Not Just Labels", "Verify the Artifact, Not the Status") onto the DR instance by name — via P2P once an EU peer on a build with the marketplace is approved, else by a read-only EU export + create |
| #554 | P1 | first marketplace two-host test: EU on a build with the marketplace, bootstrap address, approve-peer both ways, one methodology offer end-to-end (announce → gated review → hash-verified import) — operator-gated |

## K. Gates inside the simulation loop (operator 2026-11-15; docs/GATES_IN_SIMULATION_LOOP_2026-11-15.md) — none built
| id | pri | item |
|---|---|---|
| #555 G1 | P1 | typed gate outcome Pass / Rework(reasons) / Hold at stage 8 and 8b |
| #556 G2 | P1 | re-plan carries the simulation risks and the gate reasons (closes #40) |
| #557 G3 | P1 | the gate loop: simulate → consciousness + jurisdiction verdicts → rework → re-simulate; progress-bounded; decisive NO cites reason |
| #558 G4 | P2 | one shared full-context assembly for both gates |
| #559 G5 | P2 | concurrent gate verdicts from a read-only snapshot |
| #560 G6 | P2 | same loop on walk expansion |
| #547/#554 | P1 | EU methodology import by name; first marketplace two-host test (operator-gated: EU needs a build with the marketplace, bootstrap address, approve-peer both ways). A LOCAL two-node test (second host, other ports, same machine) is possible without the EU if resources allow |
| J1 / J3b | P1 | legal corpus as text-modality graphs; seed the span-out from the existing content↔ruleset edges |
| GL-P1…P8 | P1 | preservation/equivalence tests for the gate loop (docs/GATES_LOOP_PRESERVATION_MATRIX_2026-11-15.md §E): golden run recorded on today's code BEFORE any change; the loop's first pass must equal today's sequence; idempotent merges on re-simulation (missing capabilities, clarifications, warnings, confirmations) |
| #561 | P1 | per-walk model override must reach the modality pipelines' internal prompt calls (text/other modalities spawn the prompt binary with their own chain) — without it a walk with the agent as the model stalls at Text Normalization while third-country agreements are unaccepted |
| #562 | P2 | stamp the edit/wave id into history version reasons (so Ozone's own version history says which edit each version is) |
| #563 | P2 | label the jurisdiction review call site so the static system call graph shows it; regenerate the asset on every wave (tools/call-graph/extract_system_call_graph.mjs --check in the build gate) |
| #564 | P2 | back-import the surgery's code history (git) into the history store as baseline versions if the operator wants Ozone to hold the pre-today history |
| #561 | — | MADE, compiled, deployed, live-proven (text modality internal calls follow the per-walk model) |
| #565 | P1 | per-call-site model routing: `[models.call_sites]` (call-site key → available model identifier), generalising `[jurisdiction] review_model` to every labelled site, so the agent answers judgment sites (jurisdiction review, consciousness gate, simulation, creation) while mechanical extraction uses the normal chain; prerequisite for recording the full GL-P1 golden walk without answering ~100 mechanical sub-calls by hand |
| #565 | — | MADE + compiled + unit-tested (resolve map, alias, unknown ignored): `[models.call_sites]` routes labelled call sites (and "decision_review" = pipeline-39 path incl. the consciousness gate, "jurisdiction_review") to an available model; applied in `metered_execute_resilient_inner`, `multi_pass_review`, `jurisdiction_review`. Config added on the DR host: zero_shot_simulation, decision_review → claude-code. Restart needed to load. NOT yet live-observed |
| GL-P1 (revised) | P1 | the mock-driven GL-P1 prefix test was REMOVED (operator: no mocks); the golden must come from a real walk — blocked on the mechanical call sites being answerable (operator accepts the 3 jurisdiction agreements so the free chain can answer them) |
| #566 | P1 | awaiting loader tolerant of concatenated rows + writer emits row+newline as one write (crash tore a newline: two awaiting rows on one line) |
| #567 | P1 | test isolation: MADE — lib tests no longer touch the real store (init_array hook, temp data dir, task storage default follows OZONE_ZSEI_DATA_DIR); pollution already in the real store (644 mock rows + 10 garbled lines in zero_shot_calls.jsonl, test-created consciousness files) NOT cleaned — operator decision |
| #568 | P2 | zero_shot_calls.jsonl writers: concurrent unsynchronised appends interleave characters (2026-11-04 rows) — write each row as ONE write / through durable_write::append |

2026-11-26 note:
- **#505:** sync, context_viewer, methodology_fetch, zsei_query and zsei_write were removed (review `SUPERSESSION_SURGERY_AND_CONTEXT_REVIEW_2026-11-26.md` §2); the item remains for traversal_ml.
- **#504** is ported to the host writer (not built).

## L. 2026-11-27 → 11-30 (additive; levels: PARSE-ONLY / COMPILED / UNIT-TESTED / REAL-DATA / LIVE)
**Reached since 11-26:**
- Host + all 59 pipeline crates COMPILED in release (11-30).
- Host unit tests 392 / 392 (11-27).
- Pipeline unit tests run alone: 59 / 60 crates OK (11-30, see M); the per-crate counts are in docs/PIPELINE_TESTS_NEEDED_2026-11-30.md.
- **LIVE (11-30, new host binary):** a KiCad 10 board linked through ozone_link → graph_on_link → graph-mcp pcb (native ReadKicadPcb) → ZSEI container 53273; status complete; its net names are in the container keywords.

**Not built / not live, by item:**
- **L1. Routing decision** for non-walk jobs' nested call sites (ZERO_SHOT_CALL_REGISTRY §39; §A row 69). OPEN (operator).
- **L2.** `file_reader::analysis_failure` (graph_on_link + the walk's text arm). COMPILED (host check 11-30); release build in progress; NOT LIVE yet.
- **L3. Audio chord defect** (a click train labelled "B"; §A row 62). OPEN decision. The test is left failing on purpose.
- **L4. Text live-host test** (`test_create_and_query_graph`, ignored with reason). NOT RUN: run with the host up.
- **L5. EEG native readers** (EDF / BDF / GDF / BrainVision / EEGLAB): band powers now on the channel nodes. NOT REAL-DATA: no such recording on this machine.
- **L6. sigseries native array reader:** salvage in `docs/evidence/dropped_eeg_arrays_rs_2026-11-30.rs.txt`. NOT BUILT.
- **L7. graph-mcp tests for the host-owned extractors** (text / dna / geo / code `.py` are superseded by the host graph): convert them to legacy comparisons. NOT DONE.
- **L8. Fallback review (operator 11-30: "pause, retry, resume" — no fallbacks).**
  - Four fallbacks I had added were removed (control DC gain, chemistry key chain, graph-mcp id-key chain, text readability null). UNCOMPILED until the re-tests.
  - Older one surfaced: EEG BrainVision markers with an out-of-range channel index silently get no channel. NOT FIXED.
  - **A whole-codebase fallback audit is NOT DONE** (the fake-success sweeps of 11-26 / 27 covered exports and stubs, not every `unwrap_or`).
- **L9. 113 pending agent requests:** 108 from runs 11-17 → 11-25 (callers ended; records) + 5 from this run. NOT ANSWERED.
- **L10. Superseded / reverted** (kept as records): divergence stage 2 code (`e5c65b9`, `b259c5e` on main) and the npz → eeg drop (docs/evidence).
- **L11. Agent requests served 2026-11-30** (5 from this host run). Each was read in full before answering:
  - `ar-54a6484f` AMT deepen;
  - `ar-77becc46` assistant check-up;
  - `ar-e1e6200c` voice choice;
  - `ar-cfe84e01` plan simulation;
  - `ar-06456244` I-Loop reflection.

  The 108 from 11-17 → 11-25 remain as records.

  **CORRECTION by the operator** to my I-Loop reflection: I wrote that span-out "needs to collapse repeated events into counts". **That is wrong.** Span-out context is never collapsed or cut. The real item is to check that every event is RE-EXPANDED CORRECTLY into its AMT. The observation (of ~273k chars of context, ~265k were coordination events under SharedContext root 8: 1,024 `MCP tool call: agent_claude-code`, 96 sensor ticks, 28 I-Loop reflections, reached at hops 3) is kept as EVIDENCE for that check.

  **OPEN — check:** for each such event, did the AMT re-expansion attach it where it belongs (its finding / task / walk AMT, with its relationships)? Or does it reach the reflection only as a flat child of the root?
- **L12. firewall_status finding 40123:** a persistent root-permission refusal (`nft` / `iptables` need root; security-mcp never escalates, by design since 2026-09-29). AMT re-expansions of it keep failing or pausing. Also, the tool drafts 'amt-controller' / 'firewall_status-provider-installation' were judged "not a real tool specification" (7 paused runs). **OPEN:** operator decision on a root-readable source.
- **L13. Tool-call events placed for AMT re-expansion (2026-11-30): COMPILED, NOT LIVE yet.**
  - The host's `/mcp/call` event now carries `called_from` (provider, site, task, step, rule refs, trace) plus `call:*` keywords, the same provenance its output graph already got.
  - The prompt binary's `mcp` model call now passes the walk trace, the host-set origin and the `task_id` in its context.
  - **OPEN:** the semantic call-site label (e.g. amt_detail_extraction) still does not reach pipeline 9; the host writes it only into its own capture rows. A wider change across the host's pipeline-9 spawn paths.
  - **To verify live:** after the restart, new tool-call events show `call:trace:` / `call:task:`, and re-expansion reaches them from their task / walk.
- **L8 update:** the fallback removals were re-tested: control 25 / 25, chemistry 19 / 19, text 44 + 1 ignored. The host unit tests (with the analysis_failure assertions) are 392 / 392.
- **L12 CORRECTED (2026-11-30, from the stored data): the "root-permission" cause I gave was WRONG.** I inferred it from a code comment instead of reading the data.
  - **The stored sensor-tick errors** (zsei_data/shared_context) show availability failures:
    - firewall_status: 56 "not registered", 35 "Connection refused" (127.0.0.1:3240), 42 ok;
    - listening_ports: 43 / 32 / 39;
    - process_top: 34 / 27 / 35.
  - **Root cause:** all 15 security-mcp tools are registered `auto_start: false` (ears-mcp and graph-mcp tools are `true`), so the supervisor never starts it at boot or on demand (grpc/mod.rs on-demand start needs auto_start). Today's host run started graph-mcp and ears-mcp; nothing listens on 3240.
  - **Consequence:** findings 40123 / 40186 / 40196, and every re-expansion and paused tool-draft run since 11-23, worked on a provider that was down.
  - **Answers that carried the wrong cause** (final, cannot be re-reported): ar-54a6484f, ar-cfe84e01, ar-06456244; ar-77becc46 in part. They were corrected in ar-2095e1fa, ar-2dea01a7 and ar-4d66b67a.
  - **OPERATOR ACTION:** opt the security-mcp tools into autostart (`POST /mcp/tools/<tool>/autostart`, internal token, which I do not script) or start security-mcp. Then the sensor ticks should succeed and the findings can be closed with evidence.
- **L14. Self-confirmation:** `ar-18ea06dd` (a strength-N YES/NO vote: "is this voice fitting?") judged a voice choice that I (claude-code) made in `ar-e1e6200c`. The chooser and the validator were the same agent. Under the feedback-loop rule against self-confirmation, the voice validation vote should route to a different model than the chooser. **OPEN design item.**
- **LIVE results after the restart (2026-11-30 18:38 UTC, binary built 14:37 local):**
  - **L2 analysis_failure: LIVE.** The linked note's ledger row is `failed_analyze` with the pipeline's real error ("call site produced no sentences (text_sentence_list)"), retried with growing spacing (10 / 20 / 40 / 60 s). No null analysis, no panic, no substitute. It succeeds once the routing decision (§A row 69) gives the call site a model.
  - **L13 tool-call provenance: LIVE.** The new `MCP tool call: agent_claude-code` events carry `called_from` {trace_id …} and `call:tool:` / `call:site:mcp-call` / `call:trace:<id>` keywords. Requests carry trace_id, parent_span and origin {call_site: "prompt", workspace / project / task null for internal loops}.
  - **Still OPEN:** the semantic site label (site = "mcp-call", origin = "prompt"); the check that re-expansion now places these events under their trace / AMT (next I-Loop / AMT pass).
- **Requests served after the restart:** 9 more:
  - AMT deepen ar-eb1613e4;
  - 4 strength-N votes ar-bbdc91c1, ar-133762b4, ar-d6567782, ar-5bc32f90, all on MY own voice choice: the L14 self-confirmation, now 5 / 5 votes from the chooser;
  - safety gate ar-c9b1da8c (Proceed; write actions to stay operator-gated);
  - jurisdiction ar-358058ff (Allow);
  - voice ar-20993978;
  - I-Loop ar-d88cb960.

## M. DECISIONS 2026-11-30 (operator: "you decide on all open")
- **M1. On-call MCP start for EVERY tool** (operator design: boot autostart is the per-tool flag; on-call start is for all).
  - The 2026-10-21 on-demand start was gated on the boot flag and lived only in the /mcp/call route. It is moved to `mcp_supervisor::ensure_started_on_call`, used by /mcp/call AND `mcp::call_global` (sensor tick, loops), with no boot-flag gate. The requirement gates and the jurisdiction gate are unchanged.
  - COMPILED; host tests + release in progress; LIVE check = the next security sensor tick succeeds (or a call starts 3240).
- **M2. Pipeline call sites follow the user-defined model chain** (§A row 69-D). DESIGNED with the no-recursion marker `OZONE_PROMPT_DIRECT`; to BUILD next.
- **M3. Audio chords (L3):** the chord TEMPLATE r stays a measurement. A label decided only by r > 0.6 is a judgement on scale-free evidence (a click train gave "B").
  - **Decision:** chords_from_chroma emits NOMINATIONS (best template + r + the segment's chroma), and the label is decided by a chord call site (strength-N yes/no) with the chroma evidence. Until that site exists, a nominated chord is shown as a nomination, never as the chord.
  - The click-train test stays failing until then (it is the acceptance test).
- **M4. Self-confirmation (L14):** a strength-N vote must not be answered by the same model that made the choice under review. **Decision:** the vote routes to the next model of the chain that is not the chooser; if none is available, it pauses (no self-vote counted). To BUILD with M2.
- **M5. `.npz` member route** (§A row 61): kept, as decided.
- **M6. EEG BrainVision markers with an out-of-range channel index:** keep the marker with the raw index and a stated reason (never silently channel-less). To BUILD (small).
- **M7. 108 stale agent requests** (11-17 → 11-25; callers ended): kept as records, not answered and not deleted. A late answer reaches no one; deleting would lose them.
- **M1 LIVE (2026-11-30):**
  - 19:47:28 UTC: "mcp-supervisor: spawned security-mcp on port 3240", started on call by the sensor tick through `call_global`.
  - Sensor ticks after it: firewall_status (1796068049) success:true, error none; listening_ports (1796068948) success:true.
  - The root cause of findings 40123 / 40186 / 40196 is FIXED. Their re-expansions can now close them with this evidence (the system's own loop does the closing).
- **Agent requests served** (15:00 → 15:42 local): the jurisdiction review of the EEG download walk (Allow: public de-identified research files + BSD / ODC-BY test data); the firewall plan simulation (corrected: provider not started, now fixed → feasibility high); 2 AMT deepens; 1 voice + 1 vote (self-confirmation, L14); 2 methodology drafts skipped (keywords "capability, client, http" too vague); I-Loop reflection.
- **L11 check (re-expansion placement):** in the I-Loop context at 19:33, no event carrying `call:trace` appeared (the same 1,021 older flat root children). Not yet shown either way; check on the next passes.
- **EEG download walk** run-1796067352753784331 (trace 48379b68): stages 0–4 done; Stage 5 (Build AMT) started 20:09. Downloads not done yet.
- **L15. The OpenRouter key is absent from the host environment.** In this host run alone, 3,847 pipeline-9 calls failed "API key not found in env var: OPENROUTER_API_KEY" (the vault holds it; unlocking needs the operator's passphrase).
  - A walk submitted WITHOUT a model uses the user-facing chain, whose primary is openrouter/free, and stalls on those failures: the first EEG download walk (run-1796067352753784331) sat in Stage 5 for 35+ min.
  - **Re-submitted** with the per-walk model `claude-code` (run-1796071470980160331).
  - **Rule for my walks until the key is back:** always pass `model: claude-code`.
  - **AMT scoping observation:** the download walk's AMT pulled in firewall-triage branches through the "security-mcp" keyword (the AMT flagged them `branch_unattributed` / merged them; caught, not adopted silently).
- **L16. DEFECT (found live 2026-11-30, EEG download walk, trace 52b03df1): text call-site OFFSETS.**
  - The prompts promise CHARACTER offsets ("char offset", "Scan from character offset"), but the text pipeline uses the replies as BYTE indexes into `chunk_text` (floor_to_char_boundary byte slicing; node positions).
  - In text with multi-byte characters every boundary after them shifts. Here three em dashes (3 bytes each) moved paragraph 3 by 6 bytes, so its proposed text began with ".fdt)".
  - **Consequences in this walk:**
    - my YES vote `ar-4e39d71b` approved paragraph 2 cut short (missing "(.fdt)"; I did not check its end; final);
    - paragraph 3 was rejected (NO, `ar-47ecf2ed`). The pipeline then advanced past its start, so the walk's text graph LOST that paragraph (`ar-53a4864c` answered found:false honestly).
  - **Sites to fix (convert at the model boundary only: bytes → chars into prompts, chars → bytes from replies), all in text/main.rs:**
    - entities text_span_start / end (2874 / 2878);
    - sections `position` (3344 / 3417 / 3498) + "Scan from character offset";
    - paragraphs start / end (3618 / 3700 / 3713) + "ended at offset";
    - sentences "ending at offset" (3071) and span_start / end (3880 / 3958 / 5710 / 6603 / 6637 / 6716).
  - **Same class to search in every modality crate whose call sites exchange offsets.**
  - Status: OPEN, to be edited after this walk's text stage (the running process is not disturbed).
- **L14 extended:** the text pipeline's validation votes (text_yes_no_vote: paragraph order / coherence) are also answered by the agent that proposed the boundary. My wrong YES above shows that a self-vote is no check.

## N. EDITS 2026-11-30 evening (operator: "leave it running … ensure all captured and all edits before restart; no omission, no work dropped")
**Level: EDITED, NOT BUILT, NOT TESTED.** The guarded build was refused: the running host holds about 4.6 GB, 1.3 GB is free. All of N gets built + tested at the next restart, in this order: stop host → host check + tests → pipeline builds + tests → restart.
- **N1 (L16) text offsets: characters at the model boundary.**
  - Helpers char_to_byte / byte_to_char / event_chars_to_bytes.
  - Replies converted at parse:
    - sentence text_span_*;
    - section position;
    - paragraph start / end;
    - modality span_*;
    - paragraph-sentence span_* (relative to span_text).
  - Prompt offsets shown in characters: sentence "ends at", "ending at offset", section scan + pos, paragraph last_end / start / end / scan, modality scan / s / e (26 sites).
  - **NOT converted (recorded):**
    - the paragraph carry's "absolute offset" (document-level, informational);
    - the OMEX parser spans (6603 / 6637 / 6716): the unit is not stated in that pipeline's prompt.
  - Node TextPosition offsets stay BYTES (documented here); UI consumers must convert.
  - Backup of the file before the edit: scratchpad text_main_before_L16.rs.
- **N2 (old silent fallback):** an unparseable section reply was silently {"found": false}. It is now a failed call, said (same as the other detectors).
- **N3 voice_loop:**
  - the self-heard 50-render cap is removed (host check passed earlier);
  - a render that succeeds without audio_base64 now writes `self_heard_note` (it was a silent empty).
- **N4 actors.rs (the root cause of the hours-long re-expansion loop):**
  - Security / Coordination / MCP-failure actors now react to `created` CoordinationEvents only. Before, every `updated` / `linked` event of an OLD failed tick (keyword rollup, scope backfill) re-raised it as a new finding.
  - Test helper events → "created".
  - New assertion: an updated old event is not of interest.
  - Task and FileReference actors are unchanged (their updates are real changes).
- **Observation O1:** host RSS ≈ 4.6 GB after 3 h 10 min. Measure the working set vs growth across the next run.
- **N5 = M2 BUILT IN CODE (EDITED, not compiled): pipeline call sites go through the user-defined chain.**
  - **Host:**
    - `trace::mark_walk` / `is_walk` (walk traces registered in `init_state`);
    - `POST /model/call` (internal token; in PROTECTED): a walk trace runs the walk chain (primary = base config, then `[models.fallback]`); any other trace runs `[models.meta_fallback]`. Captured under the real call site; failures returned as failures;
    - the executor sets `OZONE_PROMPT_DIRECT=1` on pipeline-9 spawns.
  - **Prompt binary:**
    - routes to `/model/call` when there is no per-call override, no walk override and no DIRECT marker;
    - serve mode sets DIRECT (host-facing, so no host → serve → host loop);
    - new optional `PromptInput.call_site`;
    - old silent fallback fixed: an unreadable serve payload ran an EMPTY prompt; it is now a failed call.
  - **Text pipeline:** `llm_execute_at` adds `call_site` to every nested call.
  - **Follow-up (recorded):** the other crates that call pipeline 9 are captured as "unlabelled-nested-call" until their helpers pass `call_site` (list in N5-crates).
  - **Tests at the restart:**
    - (a) a nested text call site with no walk model reaches claude-code via meta_fallback;
    - (b) a walk with model claude-code still runs directly;
    - (c) host loops unchanged (DIRECT);
    - (d) no recursion.
  - N5-crates (call pipeline 9 without call_site yet): depth geospatial kinematics CAD haptic radar network thermal electromagnetic math biology sonar IMU 3D BCI control hyperspectral proteomics sound.
- **N6 = M4 for the VOICE LOOP (EDITED, not compiled):** the voice choice's strength-N votes come from a DIFFERENT model than the chooser.
  - `PromptOrchestrator::resolve_meta_voter`: the first `[models.meta_fallback]` model that is not the chooser. Today that is bitnet-i2_s after claude-code.
  - `run_once(… meta, voter)`.
  - No independent voter → the choice is NOT confirmed, said in the log + a "no-confirmed-voice" row; never a self-vote.
  - **Still self-confirming (recorded follow-up):**
    - the text pipeline's validation votes (text_yes_no_vote). These need `exclude_models` (the extracting model's `model_used`) carried through /model/call.
    - other host strength-N votes whose model = the chooser's.
- **N7 = M3 audio chords (EDITED, not compiled):** `ChordEvent.basis` states how each label was reached:
  - "NOMINATION: best triad template, Pearson r > 0.6 (rule, not judged)";
  - or "no triad template above Pearson r 0.6 (rule)".

  The chord call site (§A 62) is still to be designed; the click-train test stays failing until then (it is the acceptance test).
- **N8 (EDITED, not compiled):** nested calls carry their call-site label.
  - 18 crates' `llm_zero_shot` helpers: `"call_site": "<modality>:llm_zero_shot"`, for depth, geospatial, kinematics, CAD, haptic, radar, network, thermal, electromagnetic, biology, sonar, 3D, IMU, BCI, sound, hyperspectral, control, proteomics.
  - math: `math:resolve_implicit_step_references`.
  - code makes no model calls (its own comment, re-checked).
  - This closes the label part of L13 for nested calls once M2 is live.
- **N9 = M4 for the TEXT pipeline's validation votes (EDITED, not compiled):**
  - **Text side:** `TextModalityPipeline.last_answering_model` remembers the `model_used` of the last extraction; each `text_yes_no_vote` call carries `exclude_models: [that model]`.
  - **Host side:** `/model/call` removes the excluded models from the chain and skips an excluded primary. An empty chain → not answered, said (never a self-vote).
  - **VERIFY LIVE at the restart:** that `model_used` equals the chain identifier.
    - Expected for `claude-code` (mcp model: config `api_model`).
    - For OpenRouter pool models, `model_used` is the concrete model name, so the exclusion may not match until mapped. Recorded, not assumed.
- **N10 = L6 native .npz for the graph-tool signal route (EDITED, not compiled):**
  - `arrays.rs` restored into the eeg crate from the salvage (`docs/evidence/dropped_eeg_arrays_rs_2026-11-30.rs.txt`); `mod arrays;`; zip in Cargo.toml (zip already in the generator's DEP_TABLE).
  - `SignalWindows` accepts a signal-layout `.npz` FilePath. `fs` must be in the file (never assumed).
  - `SignalWindowsResult.samples` added.
  - `sigseries.py` passes `.npz` by path and takes fs / samples / channels from the native result.
  - The ROUTE is unchanged (graph tool `signal`, per the route table).
  - **Still legacy-read (recorded):** `.npy` / `.csv` and the 3-D "spectral-frames" layout (legacy default fps 25 = an invented value, to review).
  - **Test at the restart:** KaraOne npz → the same 62 channels / 120 windows / 1433 correlations as today's run.
- **L7 (graph-mcp tests for the host-owned extractors text / dna / geo / code):** NOT edited. They run in the restart build window first, to see which fail before converting them to legacy comparisons; no test is deleted.
- **O1 MEASURED — HOST MEMORY GROWTH (2026-11-30):**
  - Resident size: 4.6 GB at 3 h 10 min up → 5.7 GB at 3 h 26 min (≈ +1.1 GB in 16 min); 474 MB free.
  - **Host STOPPED gracefully** (SIGTERM, clean exit) at about 23:03 UTC to prevent an out-of-memory kill (the 2026-11-25 OOM killed the session). The operator had said to leave it running; the stop was forced by the imminent OOM and is reported.
  - **Cause NOT yet known.** To investigate before / while the next run is watched: per-subsystem memory (graph cache, keyword rollups, agent request store (5.8 MB JSON served whole on every poll), loops).
- **Walk run-1796071470980160331 (EEG download, batch 1): PAUSED** by the system at 22:24 UTC: "task 899 paused at step 0: watchdog timeout after 5967 s — pipeline 100 invocation made no progress".
  - The text step's call sites each waited on the single agent; the 99-minute watchdog fired. Nothing was downloaded.
  - Resume after the restart (POST /task/resume_run), and at that point M2 / M4 change how its call sites are served.

## P. VOICE BOX: every open item carried from the voice ledgers (2026-11-30 reconciliation; levels exactly as each ledger records them)
- **P1 Y17 instrument calibration (VOICE_Y ledger §11): EDITED 2026-11-26, NOT RUN.**
  - `calibrate_measure_grid.py`: ~2,900-case ground-truth grid through Measure.
  - `fit_phone_acoustics.py` carries `instrument_calibration` (or "NOT CALIBRATED").
  - Runs after the audio build (the audio binary is built tonight).
  - **Operator decisions ON the table:** (b) estimator change for low F1 at high F0; (c) monotone correction vs uncertainty only. The 11-25 ruling so far: the residual = uncertainty, not corrected.
- **P2 Y §9 NEXT run order: NOT RUN since 2026-11-25.**
  - lexicon_resolve_corpus.py (~33 k words, 22+ review rounds) →
  - align dev-other + train-clean-100 + dev-clean (streaming, hop 10 ms) →
  - re-fit with the validated formants →
  - sanity_check_measures.py on every corpus →
  - run_fit_all.sh + SPSS Train →
  - gates.
- **P3 Y §6 sanity flags:** 7 CRITICAL, among them back-vowel F2 (judged a real connected-speech phenomenon; the instrument is validated). Decided: keep the 1952 reference as a warning band and ADD ORDERING checks (IY F2 > EH F2 > AH F2; UW F2 < IY F2 …). **Whether the ordering checks are built: TO VERIFY** (not found in this pass).
- **P4 Y14 health_probe.py:** EDITED + RUN once (2026-11-25), read-only.
- **P5 V9 piper_targets.py: NOT RUN.** Required BEFORE the robotic fallback + Piper are removed (decision 11-19: capture a Piper reference set first).
- **P6 V11 live-training categories:** the extractor exists; per-category profiles PENDING.
- **P7 X7:** EDITED. It needs X7b (class profiles registered) + a Measure run over the aligned shards (operator-controlled). Then the engine edit X11b/c (fit the new fields, not invent them).
- **P8 Tonight (built in the restart window):** N3 (no render cap; silent-empty note), N6 (votes from a model other than the chooser).
- **P9 Decision OPEN:** whether live self-heard renders join the Voice Box evaluation set (they are engine output, not ground truth).
- **P10 Unexplained:** the 2026-11-24 render missing from disk (VOICE_LIVE_CAPTURE_STATE update).
- **P11 Living-baseline default voice (11-23):** docs-only, by decision.

## Q. CALL SITES DESIGNED, NOT BUILT (CALL_SITE_EXPANSION_REVIEW §A "NEEDS SITE"): 18, to BUILD (operator rule: nothing stays designed-only)
- **Each one:** a yes/no strength-N site whose static rule only NOMINATES, with real evidence in the question. Until it is built, the rule's output is labelled a nomination.
- **The 18 rows:**
  - 39 IMU near-tie dominant axis (low priority)
  - 40 `.pdb` protein vs small-molecule content sniff (only when ambiguous)
  - 41 `.cif` `_atom_site` sniff
  - 42 "is creating an extractor for format X needed now?" (awaiting_extractor → tool creation)
  - 43 CAD intended open surface (weld tolerance / closedness)
  - 45 chemistry borderline bond (1.1–1.3 × covalent radii)
  - 46 BCI cognitive-state claims (site + labelled DATA)
  - 47 haptic reference-material match
  - 48 hyperspectral RX anomaly review
  - 51 EDF annotation → EventType
  - 53 GRN regulatory hub (degree evidence)
  - 55 text entity relation from co-occurrence (→ relationship_judgement)
  - 57 PCB decoupling (the `Supports{decoupling}` edge must SAY it is a nomination: TO VERIFY in pcb.py)
  - 59 GRN free-text sign label
  - 60 signal channel relation (|r| ≥ 0.5 nominates)
  - 62 audio chord (basis marks the nomination: N7)
  - 63 thermal detail-zone merge
  - 64 audio section boundary
- **Order:** start with the ones whose nominations feed the graph today (55, 57, 60, 62, 64, 63), then the routing sniffs (40, 41), then the rest.

## R. Restart build window: STOPPED on the operator's instruction ("no build, no test", 2026-11-30 ~23:25 UTC); partial results, exact
- **Host:**
  - check OK (all host edits compile: N3 voice, N4 actors, N5 /model/call + walk traces + executor marker, N6 voter, N9 host side);
  - unit tests 392 / 392;
  - the host release was NOT built (stopped before it).
- **Pipeline crates:**
  - text: build OK; tests 43 / 1 FAIL / 1 ignored. The FAIL is `k_validation::first_rejection_aborts`, a PRE-EXISTING test race (parallel tests sharing process env OZONE_OPT_CONCURRENT_VOTES / OZONE_VALIDATION_STRENGTH), not tonight's edits. **Fix EDITED, NOT RE-TESTED:** one env lock serialises the four env-dependent tests in `shared/contracts/k_validation.rs` (committed in 8fdcb71 without being named in its message; named here);
  - prompt: build + tests OK;
  - audio: build OK; 30 / 1 FAIL = the click-train chord acceptance test, kept failing on purpose (M3 / §A 62);
  - eeg: build + 3 tests OK (native .npz reader compiles);
  - math: build + 9 tests OK;
  - depth: build + 11 tests OK.
- **NOT built / tested (the job was stopped):** geospatial, kinematics, CAD, haptic, radar, network, thermal, electromagnetic, biology, sonar, 3D, IMU, BCI, sound, hyperspectral, control, proteomics (their only change is the N8 `call_site` label in the `llm_zero_shot` json literal), and the host release.
- **Live verification of N1–N10: NOT done** (host stopped).
- **R completed (2026-11-30, resumed on the operator's "build"):**
  - text: 44 / 0 / 1 ignored (k_validation race fix VERIFIED);
  - all 17 remaining crates built + tests OK: geospatial 28, kinematics 11, CAD 11, haptic 16, radar 16, network 11, thermal 15, electromagnetic 11, biology 11, sonar 11, 3D 48, IMU 17, BCI 11, sound 22, hyperspectral 16, control 25, proteomics 20;
  - host release built (19:52 local).
  - **All of N1–N10 are now BUILT + unit-tested. Live verification follows** (live surgery run, host with the memory sampler).
- **O1 MEASURED (2026-12-01 ~00:20 UTC; sampler `target/build_logs/host_rss_2026-11-30.tsv`):** the growth is anonymous heap, from BOOT (before any file links).
  - **Run d (normal):** 2.1 GB @2 min → 2.9 @5 → 3.5 @8 → 4.5 @14 → 5.2 @17 min. Stopped gracefully (844 MB free).
  - **Experiment A** (`OZONE_KEYWORD_HOUSEKEEPING_SECS=86400`, rollup / training deferred): 0.87 GB @0 → 1.68 @1 → 1.84 @2 → 1.99 @3 → 2.44 @4 → 2.57 GB @6 min. Slower, still growing.
  - **Co-occurring:**
    - the keyword rollup in run d took 13 min (49,539 events → 4,010 container updates, each a graph event);
    - in A the AMT re-expansion loop ran 195 review passes in ~4 min, all "woken by graph ripple" (the echo filter excludes its own writes; the wakes come from other writers' proj: / file: scoped events);
    - ~1,000 failed OpenRouter calls per run (no key).
  - **Not yet identified:** no heap profiler is installed (heaptrack / valgrind absent). **Next:** a heap profile, or a bisection with the AMT ripple wake isolated.
  - **Operation until then:** the host runs in guarded windows (graceful stop at 4.5 GB; the ledger resumes unfinished jobs).
- **S1 vault label incident (2026-12-01):**
  - **What happened:** the first live `vault set ApiKey …` (2026-11-25) stored the OpenRouter key AS ITS LABEL.
    - `zsei_data/vault/audit.jsonl` (git-ignored, never committed) holds the key in plain text.
    - `provider_env_for_pipelines` skipped the entry (not an env-var name).
    - The vault was also locked (unlock is in memory, lost on restart).
    - So every Prompt call failed ("API key not found": 983 in one run).
  - **Fixed in code + tested** (vault:: 5/5, dev profile):
    - `set` refuses a label equal to the secret, and an ApiKey label that is not an env-var name; a refused label is never audited;
    - new `Vault::delete_id` + CLI `vault delete-id <id>` (audits `id:<id>` only);
    - the usage text says the label is a NAME and the secret is typed at the prompt.
  - **Operator:**
    - revoke + replace the key;
    - `vault set ApiKey OPENROUTER_API_KEY`;
    - `vault delete-id` for the bad entry (release binary pending);
    - unlock after each host start.
  - **Open operator decisions:**
    - blank the leaked audit line (the audit is append-only)?
    - unattended unlock across restarts?
- **S1 operator decisions (2026-12-01):**
  - the vault does NOT unlock across restarts (unlock stays in memory only, by design);
  - do NOT blank the leaked audit line (the audit stays append-only; the key is revoked instead).
- **S2 (2026-12-01):** voice validation conflates "votes failed" with "not confirmed" (20 strength_n_vote attempts failed while OpenRouter had no key). See VOICE_LIVE_CAPTURE_STATE update 2026-12-01. Code fix to design: record the outcome per vote; pause + retry on a failed vote. My earlier reflection claim ("BitNet did not confirm") is unsupported, and that is recorded.
- **S3 (2026-12-01):** the PC restarted during the host release build (vault fix); the release build was restarted. Zero-byte scan: clean; the repo is clean at 5edf43b.
- **S2 widened (verified in code, 2026-12-01):** the cause is the SHARED vote primitive, not the voice loop.
  - `shared/contracts/k_validation.rs:117` `confirm_consecutive_with` returns false on any answer `!= Some(want)`, so a FAILED or unparseable vote (`None`) counts exactly like a contrary vote.
  - The voice loop maps `Err(_) => None` (`src/consciousness/voice_loop.rs` confirm_choice).
  - **Every strength-N caller inherits this:** AMT validation, the text modality's 5× checks, the voice choice, and the removal / refinement gates.
  - **Fail-closed** (nothing happens without real yeses) is right for the asymmetric gates. **But failure is not distinguishable from refusal:**
    - no vote outcome is recorded per attempt;
    - nothing pauses + retries.
    - This conflicts with "failure pauses + resumes" and "no silent fallback".
  - **Designed fix (NOT built; check the call-site review §A + ZERO_SHOT_CALL_REGISTRY first):**
    - a 3-way outcome: Confirmed / Refused / Failed(cause);
    - callers pause + retry on Failed (the existing pause/retry/resume path), and record each vote's outcome.
  - **Operator review needed before building:** it touches every vote site.
- **O1 add (2026-12-01 W2, vault fixed, housekeeping deferred):** 4.1 GB @6 min → 4.7 GB @8 min, stopped by the guard. Only 2 AMT ripple wakes in this run, so the AMT wake storm is RULED OUT as the main cause. 225 'API key not found' (vault locked: no UI unlock path; S4). The agent queue surfaced a large backlog of stale pending requests dated 2026-11-17/18 (not served; to triage).
- **S4 (2026-12-01):** no UI path unlocks the running host's vault (vault design item (d), the UI panel, was not built); a CLI unlock only opens its own process. Operator chose: build the UI unlock panel now (ahead of 'UI last'). config.toml's two plaintext OpenRouter keys: LEAVE for now (vault item (b))
- **S4 BUILT (2026-12-01):** `ui/src/components/VaultChip.tsx` in the status bar.
  - What it does: shows locked / unlocked / operator-only / none; a passphrase field → POST /vault/unlock (operator session via the Electron bridge); a Lock button; the passphrase is cleared after each submit.
  - Client calls: `fetchVaultStatus` / `vaultUnlock` / `vaultLock` in ozoneClient.ts.
  - Log fix: `ui/electron/main.js` rawRequest NEVER logs a /vault/ body (before this, the bridge logged the first 200 chars of every body, which would have written the passphrase to the Electron log).
  - Verified: tsc 0 errors, `node --check` on main.js, vite build OK.
  - NOT yet verified live: the operator's unlock from the app with the host up.
- **O1 experiment B (2026-12-01 ~03:28 UTC, ended by a PC restart at ~7 min):**
  - **Setup:** `MALLOC_ARENA_MAX=2` + housekeeping deferred; otherwise the same as W2.
  - **RSS by minute:** 0.23 → 1.31 → 1.48 → 1.54 → 1.64 → 1.64 → 1.71 → 1.99 GB. Readings from the per-minute monitor; the sampler was not running after the earlier restart.
  - **Same setup without the limit (W2):** 4.1 GB @6 min → 4.7 @8.
  - **Conclusion:** most of the growth is glibc ARENA FRAGMENTATION (4 cores → up to 32 arenas, ~43 threads), not retained data.
  - **Residual growth (~0.1–0.3 GB/min after minute 5) remains, cause not yet identified.** Co-occurring:
    - the stage-13 link pass of a walk resumed at boot loads every ranked hit's full container JSON (792 containers in B, 785 in W2, 762 in d) and compares all pairs (`src/orchestrator/graphs.rs:1086` run_link_pass, uncapped by design: audit #17);
    - TextAnalysis / NarrativeConstruction / Voice / TraversalML pipelines run.
- **S5 (2026-12-01):** graph-on-link processed only 1 of the 16 linked real files in 4 host runs.
  - The boot sweep queues them, but a SINGLE worker runs jobs one at a time, and a row is written only when a job reaches a status. Each host run was stopped (memory) before the first long job (text analysis, call-site heavy) finished, so the other 15 have NO ledger row.
  - 6 of the linked files got no `zsei_container_id` at link time (FASTA, SDF, GeoJSON, OBJ, STEP, URDF); the sweep counted 12 FileReferences. To check after the host can stay up.
- **O1 mitigation applied (2026-12-01):**
  - `MALLOC_ARENA_MAX=2` is now a launch default in `ui/electron/main.js` (an operator env value overrides it) and in `deploy/ozone-studio.service` (the VPS unit; reaches EU only on the operator's go).
  - Manual launches set it too.
  - The residual growth stays OPEN (guard kept at 4.5 GB).
- **S6 (2026-12-01 W3):** each host restart re-raises 'initial main AMT for this project' (I-Loop signals: 00:28, 01:59 UTC unhandled; 22:47, 23:59 handled), and the AMT loop deepens the SAME finding-40123 branch in a new AMT each time (53962, then 53977, same request text). Duplicate AMTs per restart; to check: what triggers the InitialBuild on boot, and whether an existing main AMT for the project is reused.
- **S7 (2026-12-01 W3, live; N6/M4 for text NOT effective):**
  - **What happened:** a text paragraph VOTE (ar-ff58b56d45bc0fc3, "validating paragraph detection order") reached the agent that gave the answer (claude-code). Its request context had `origin.call_site = "prompt"` (the default), not `text_yes_no_vote`, and `source: mcp-model`.
  - **So:** the site label and `exclude_models` that `llm_execute_at` adds (text/main.rs:2706) never reached `/model/call`, the only place they act.
  - **Path:** text's SubprocessExecutor spawns pipeline 9's binary directly (text/main.rs:8277); pipeline 9 routes to the host chain only when there is no `model_override_config`, no `OZONE_MODEL_OVERRIDE_JSON` and no `OZONE_PROMPT_DIRECT` (prompt/main.rs:394–398). One of these held for this call. Not yet confirmed which: the walk override (executor.rs:1071 passes it for traces with a per-walk model) or another.
  - **The vote was answered YES:** the line-1 paragraph is correct by exact offsets (chunk computed: line 1 = chars 0–50).
  - **Next:** log which branch pipeline 9 took (direct reason) and trace the env of this text run; then fix so votes route via `/model/call` with the site (or the direct path carries site + exclusion).
- **S6 add (2026-12-01 11:03 UTC):** the AMT loop built AMT 54050 whose request text is 'is the initial main AMT', a fragment of AMT 53962's own build label. That is a self-referential AMT about re-expansion bookkeeping, and deepening it yields nothing (answered as such; ar-c2cf64874d5564d5). The echo filter (amt_loop NON_DEEPENABLE) does not cover AMTs created FROM an AMT's own label.
- **S8 (2026-12-01):** the text pipeline's cost on a 66-line transcript: per paragraph, 1 detection + 5 strength votes, all through one agent. It took ~1 h to reach paragraph 1 (the queue waited on earlier requests). Plain-line transcripts (one utterance per line) make every line a paragraph, so ~400 calls for this file.
- **S4 CORRECTION (2026-12-01 ~11:35 UTC):** I told the operator the host reads the OpenRouter key only from the environment, not from config.toml's `api_key` fields. **WRONG.**
  - Model profiles carry `api_key` from config and pass it in each chain call's `model_override_config` (src/orchestrator/mod.rs:4244, amt_loop.rs:831, i_loop.rs:353, assistant.rs:661, voice_loop.rs:328, meta_loop.rs:1232).
  - Live evidence: W3 text votes / sections answered by `particle-ai/particle-1:free` and `nvidia/nemotron-*:free` from ~11:25 UTC, with the vault never unlocked in the host.
  - The vault's env hand-over (provider_env_for_pipelines) covers only pipeline-9 calls WITHOUT an override (the "API key not found in env" failures).
  - The operator's "leave them for now" was decided on my wrong statement: re-ask.
- **S9 (2026-12-01, text paragraphs):** a REJECTED paragraph candidate is skipped, not kept.
  - **Live case:** line 1 of 777-126732.trans.txt (chars 0–50).
    - 5× YES on order (claude-code);
    - then the coherence check ("ONE coherent paragraph … one local point?") answered NO by nemotron-3-ultra (11:25:22 UTC).
  - **Code path:** text/main.rs:3744–3753 sets `last_end = start+1` and continues, so the candidate is gone from the graph with no review row.
  - **Conflicts with:** "confetti never dropped" (caught for review, never dropped).
  - **Next:** record rejected candidates (offsets + the votes) for review; and decide whether one-line utterance records are paragraphs (S8: transcript format).
- **S9 add (11:41 UTC):** line 2 (chars 51–107) was also rejected after 6x YES on order: the next request's state shows 'ended at offset 52', 0 captured. So far every one-line utterance fails the coherence check, and the transcript is heading to ZERO paragraphs, each candidate skipped without a review row.
- **S4 operator decision (re-confirmed 2026-12-01 after the correction):** LEAVE config.toml's api_key values as they are for now.
- **S10 (2026-12-01 W3, operator: "not hearing anything from the I-Loop reflection"):** nothing has been spoken since the host started (10:08 UTC).
  - **spoken.jsonl:** 1 `no-confirmed-voice` (11:48:15) + `superseded` rows.
  - **Chain:**
    - the chooser is claude-code (`voice_profile_select`, captured);
    - the voter = `resolve_meta_voter` = the next meta_fallback entry = bitnet-i2_s;
    - the BitNet vote exec:b4fb0820 queued 11:40:36, ran 11:43:39–11:48:15 and completed success:true; 0.08 s later "the chosen voice was not confirmed attempt=1" + "no voice was confirmed … not spoken". The same at 10:55:57 (attempt 0).
  - **GAP:** the voice confirmation votes are NOT captured anywhere (`confirm_choice` in voice_loop.rs calls `executor.execute(PROMPT_PIPELINE_ID, …)` directly; no zero-shot capture row; the response is not logged). What BitNet answered (no / unparseable / other) is unrecoverable. With S2, an unparseable reply = "no".
  - **To fix:** capture every vote (prompt, model, raw response, parsed outcome) at the voice call site, like every other site.
  - **Operator decision:** voter choice: meta_fallback order (BitNet is the only non-chooser before openrouter/free).
- **S11 ROOT CAUSE of S10 (2026-12-01, operator: "bitnet should be working so identify why its not"):** BitNet works; the Prompt pipeline did not speak its chat format.
  - **What was wrong:**
    - The GGUF's own template (`tokenizer.chat_template`): `Human: {content}\n\nBITNETAssistant: ` … `<|end_of_text|>`.
    - `execute_bitnet`'s CLI spawn sent the generic `System: … User: …` raw completion, so BitNet never reached an assistant turn and never emitted its EOS.
    - It generated to the window limit (~2,048 tokens, ~4.5 min per vote; `-n` = ctx/2 by the no-response-cap doctrine), with `{"answer": "YES"}` buried in prose and chat-marker noise (`<|im_sep|>`).
    - `parse_yes_no` sliced from the first `{` to the last `}` (spanning prose and a second fragment) → None → counted "no" (S2).
    - Intermittent: one reflection was confirmed + spoken at 12:25:25 UTC on the old path.
  - **Probes** (`target/build_logs/bitnet_probe/`):
    - old path: the response quoted in `out.json`;
    - own template via llama-cli: EOS after 13 tokens, 21 s, ```json {"answer": "YES"}```;
    - the REBUILT prompt binary, same input: 13 tokens, 30 s, finish stop, YES.
  - **FIX 1 BUILT + LIVE:** `assets/pipelines/general/prompt/main.rs` `build_bitnet_chat_prompt` (CLI spawn path only; the keep-warm server path sends chat messages and the server applies the template).
    - Prompt crate rebuilt 2026-12-01 08:25 local (summary.txt OK); new spawns use it with no host restart.
  - **FIX 2 EDITED (host test + restart pending):** `shared/contracts/k_validation.rs` `parse_yes_no` reads EVERY JSON object with an `answer`.
    - All agree → that vote; YES and NO both present → None (never pick-first).
    - Tests added from the real BitNet replies.
- **S11 FIX 2 TESTED (2026-12-01):** host lib k_validation 7/7 OK (dev profile, guarded), including the new real-BitNet-reply assertions. It takes effect in the host + pipelines at the next rebuild + restart (the shared module is compiled into each).
- **S5 add (2026-12-01 12:27 UTC):** karate.gml (a network GML file) was linked as modality Text and is getting the TEXT pipeline's section / paragraph analysis, not a network graph. The route table maps .gml to text; to check against the network route (graph tool).
- **S11b (2026-12-01 ~12:40–12:58 UTC):** the template fix alone was NOT enough.
  - **What happened:** the live 12:34 voice vote still ran ~4 min.
    - Probe with the REAL reflection: `{"answer": "YES"}<|im_sep|>`, then 2,047 tokens / 366 s of prose (out3.json).
    - BitNet writes its end-of-turn marker `<|im_sep|>` as TEXT instead of emitting EOS on some prompts.
  - **FIX BUILT + VERIFIED + LIVE:**
    - `execute_bitnet` CLI adds `-r "<|im_sep|>"` (stdin is null, so it never waits for input);
    - `strip_bitnet_turn_markers` trims trailing `<|im_sep|>` / `[end of text]`.
    - llama-cli probe: 11 tokens / 10 s. Rebuilt prompt binary (08:55 local) on the same real vote: rc 0, 11 s, 11 tokens, response exactly `{"answer": "YES"}` (out4.json).
    - New spawns use it with no host restart.
- **S11c (2026-12-01, operator: "llama-cli is optional … keep-warm was optional as well … BitNet worked prior without this; review all"):**
  - **Paths:** BitNet runs ONLY through pipeline 9, by either route, both optional; no in-process engine exists in the code:
    - the keep-warm `llama-server` (OZONE_LLAMA_SERVER_URL, chat messages; the server applies the template);
    - or a `llama-cli` spawn.
  - **Fix extended to the server route:** `"stop": ["<|im_sep|>"]` + the same marker trim.
  - **Verified on BOTH routes with the real voice vote:**
    - CLI: 11 tokens / 11 s, `{"answer": "YES"}`;
    - server (temporary 127.0.0.1:18089, stopped after): 7 tokens / 9 s, finish stop, `{"answer": "YES"}`.
  - **"Worked prior":** BitNet's GENERATION sites always worked through the host's JSON extraction (fenced or noisy JSON recovered); history rows from 11-15 on.
    - BitNet was never a VOTER until N6/M4 (2026-11-30) made it the voice confirmer.
    - The strict vote reader + its run-on reply is the new combination that failed.
  - **Since the stop went live:** BitNet calls ~12 s each; generation sites still return JSON; no empty responses.
  - **Live result:** voice confirmed + spoken 13:04:43 UTC (ozone-default, played locally, self-heard Speech).
  - **Residual risk:** an 11-17 BitNet reply BEGAN with `<|im_sep|>` (old format). With the stop, such a reply would be empty, which is a visible failure (retried), not silent. None observed since the fix.
- **S12 privacy review (2026-12-01, operator question):**
  - **`classify_destination` (jurisdiction/policy.rs:718):** bitnet / llama / gguf with no endpoint = `local`; mcp = the MCP-hop region; an endpoint → its provider row, else `default_region_unlisted_endpoint` (third_country_unverified).
  - **Who leaves the device:**
    - llama-cli: local, cannot leave the device.
    - OpenRouter + any remote API: leaves the device.
    - A custom endpoint: per its provider row / declaration.
    - claude-code (MCP-as-model): leaves the device to the agent's own provider.
  - **GAPS:**
    - (a) OZONE_LLAMA_SERVER_URL is read inside pipeline 9 and NOT seen by `classify_destination`: a keep-warm URL on another machine would be classified `local` while data leaves the device.
    - (b) No per-call privacy display in the UI was found (the status bar's "Local Only" is P2P peer state; GateChip is gate reviews). The region classification feeds only the jurisdiction gate (personal-data outbound).
- **S13 — TWO INDICATORS, NOT ONE (operator ruling 2026-12-01):** "local only doesn't have to do with p2p … connected has to do with P2P which we keep but then local only is the privacy indicator … split into two different indicators, one for p2p and another for privacy." Status: CAPTURED, NOT BUILT.
  - **Today (the defect):**
    - `ui/src/components/StatusBar.tsx` getConnectionDisplay() folds both into ONE chip: Offline / Paired N / N unpaired / "Local Only".
    - "Local Only" there only means "no P2P peers" (since 9f381c1, 2026-02-01). It says nothing about where model calls go, so it shows "Local Only" while calls leave the device (OpenRouter text votes; claude-code judgements).
  - **INDICATOR 1 — P2P CONNECTION (kept):** Offline / Paired N (trusted) / N unpaired / no peers.
    - Source: what the chip reads today (isConnected, systemStats.p2pEnabled, peerCount, pairedCount).
    - "Local Only" text is REMOVED from this chip (the no-peers state gets its own wording).
  - **INDICATOR 2 — PRIVACY (new):** "Local only" only while every model call in the recent window stayed on this device; otherwise a privacy-broken state that names the off-device destinations.
    - Hover / detail: per destination, which call sites, how many calls, last time.
    - **Source (host):** each model call's destination from `classify_destination` (jurisdiction/policy.rs:718). The per-route meaning:
      - local runtime (bitnet / llama-cli / gguf, no endpoint) = local;
      - OpenRouter / remote API = off-device;
      - a custom endpoint = per its provider row (declared local / private → local; otherwise off-device / unverified);
      - MCP-as-model (claude-code) = off-device (the agent's own provider);
      - the keep-warm server: local ONLY when OZONE_LLAMA_SERVER_URL is loopback; else off-device (fixes S12 gap a).
    - The host keeps a rolling record of the destinations actually used and serves it on the status route; the UI never guesses.
    - **Honest states:** "no model calls yet" ≠ local; unknown destination = not local (never assume local).
  - **Build order (when the operator says build):**
    1. host destination record + status field;
    2. keep-warm URL classification;
    3. StatusBar split into the two chips;
    4. tests;
    5. host rebuild + restart (this also activates the S11 fix-2 vote parser).
- **S5 FIXED + LIVE (2026-12-01 ~13:20 UTC):**
  - **Cause:** `file_link` wrote its fine modality names (DNA, Chemistry, Geospatial, 3D, CAD, Kinematics) into a container's `metadata.modality`, which is the host's COARSE container `Modality` enum (container.rs:870). The host could not deserialize, CreateContainer failed, and `.ok()?` hid it, so there was no FileReference container and graph-on-link never queued the file.
  - **Fix** (`assets/pipelines/general/file_link/main.rs`):
    - (1) `coarse_modality`: the exact coarse names pass through, others "Unknown" (the modality pipelines' own convention); the fine name stays in keywords;
    - (2) a CreateContainer failure / no ContainerID is reported on stderr (no silent None);
    - (3) `wire_missing_container`: re-linking an already-linked file that has NO container now creates it on the same ref (single, multiple and folder links; idempotent, never a second ref).
  - Built (file_link OK 09:20 local).
  - **Live:** re-linked via ozone_link → containers fasta 54227, sdf 54228, geojson 54229, obj 54230, step 54231, urdf 54232.
- **S14 (2026-12-01, A2):** route-table check for the 2 real files linked as Text.
  - **karate.gml:**
    - The route table (`modality_ext::modality_for_extension`) lists `"graphml" | "gexf" | "dot" | "gml" | "net" | "pajek" | "cyjs"` as TEXT ("text formats with no dedicated reader").
    - BUT the network pipeline has had a NATIVE reader since 2026-11-27 (`modalities/network/edgelist.rs` `read_edge_list`: GML / JSON / text edge lists; `ReadEdgeList` action).
    - The table is STALE for .gml (and possibly the other graph formats). Re-routing is an OPERATOR decision (every table updated: modality_for_extension, graph_extractor / route, file_link detect_modality, docs). NOT changed.
  - **uci_standing.csv:** CORRECT per the table. A bare .csv is text; IMU needs a column map + units + sample rate the file does not state (`rejection_reason` "imu"). The IMU name hints (imu / accelerometer / gyroscope) are not in the filename. To graph it as IMU, a column map / rate has to be declared: an operator / data decision.
- **S15 (2026-12-01):** 777-126732.trans.txt `failed_analyze`: "pipeline child killed: ceiling (1800s …)".
  - The text pipeline's per-execution ceiling (30 min) kills a line-transcript analysis (~7 calls per line × 66 lines, S8).
  - Each retry starts from zero, so it can never finish.
  - Conflicts with "no response cap / failure pauses + resumes".
  - Next: find the ceiling's source (executor watchdog) and whether progress can resume (checkpointed chunks) instead of restarting.

## T. DECISIONS 2026-12-01 (operator: "never kill — pause and resume … keep yes for review … you decide on all other open decisions … ensure all edits captured, no omission")
- **T1 (S15) NO EXECUTION LIMIT, NEVER KILL (operator ruling):** "there is no limit … we never kill, it pauses and resumes, never killed; we always find clean pause and resume instead of killing and restarting from zero."
  - The executor's `ABS_CEILING` (1800 s, src/pipeline/executor.rs:107) violates this: it KILLS the child, and graph-on-link's retry restarts the analysis from zero.
  - **TO BUILD:**
    - remove the kill ceiling;
    - a long pipeline is never killed for time;
    - a stop that must happen (operator stop, shutdown, cancel) is a clean PAUSE at a call-site boundary with progress kept, and the resume continues from there;
    - for the text pipeline, completed chunks / sections / paragraphs and their votes persist, so a resume skips them.
- **T2 (S9) REJECTED CANDIDATES ARE KEPT FOR REVIEW (operator: "keep yes for review"):** a rejected paragraph (or section / sentence) candidate is recorded with its offsets, text and every vote. It is never silently skipped. The `last_end = start+1` advance stays (no loop), but the candidate becomes a review row.
- **T3 (S14) .gml and the other network formats route to the network pipeline's NATIVE reader (decided by CC under "you decide"):** network/edgelist.rs reads GML / JSON / edge lists since 11-27.
  - Every table updated together: `modality_for_extension`, `route`, file_link `detect_modality` / pipeline id, docs.
  - Only the formats edgelist.rs actually reads move: gml now. graphml / gexf / dot / net / pajek / cyjs stay text until a reader exists (checked per format, not assumed).
- **T4 (S2) 3-way vote outcome (decided: build):** Confirmed / Refused / Failed(cause). A Failed vote pauses + retries (never counted as "no"). Every vote's outcome is captured. The asymmetric gates stay fail-closed (no action without real yeses).
- **T5 (S7) votes keep their call site + exclusion on every path (decided: build):** pipeline 9's direct paths carry `call_site` and honour `exclude_models` the same as `/model/call`.
- **T6 (S10) voice votes captured (decided: build):** each confirmation vote is recorded (prompt, model, raw reply, parsed outcome).
- **T7 (S6) one main AMT per project (decided: build):** a restart reuses the project's existing main AMT, never mints "initial main AMT" again. The AMT loop never deepens an AMT whose request is its own / another AMT's build label.
- **T8 (S13) two indicators (decided: build after the presentation-blocking items T1–T3):** P2P connection + PRIVACY.
- **T9 (P9) live self-heard renders join the Voice Box EVALUATION set (decided):** as evaluation material labelled "engine output", never as ground truth for fitting.
- **T10 live training (decided: stays OFF):** not switched on until T1 / T4 are built and the Voice Box §9 run order (P2) has run; readiness is re-reviewed then.
- **T11 .csv IMU (decided):** stays text unless a column map / units / rate is declared with the file (the route table's own reason). The real uci_standing.csv gets a declared map in the data manifest, then the IMU route.
- **T1 / T2 / T3 EDITED (2026-12-01 ~13:40 UTC, not yet compiled):**
  - **T1:** no time-based kill anywhere on the pipeline path.
    - `src/pipeline/executor.rs`: ABS_CEILING (1800 s soft + 300 s no-progress) and OZONE_CHILD_HARD_CEILING_SECS (14400 s) REMOVED; the only stop is the caller's cancel (pause).
    - `src/orchestrator/mod.rs` `progress_bounded`: never abandons; WARN "STALLED" every 5 min; the walk's wait for a running I-Loop has no ceiling.
    - `src/orchestrator/adapters.rs` backstop: never abandons; WARN every 5 min.
    - **Remaining (T1b):** resume from progress (checkpointed text chunks / sections / paragraphs / votes) instead of from zero after a pause; graph-on-link's retry still restarts a job from the start.
  - **T2:** text/main.rs `catch_rejected_candidate` → `model_calls/rejected_candidates.jsonl` (status caught_for_review) at every rejection: section, paragraph, embedded modality, sentence order, sentence duplicate. Offsets in bytes (post-L16), the covered text, the rejecting stage.
  - **T3:** `.gml` → graph tool `network` (modality_ext; native ReadEdgeList verified on karate.gml); NOT network_topology. Documented in WORKSPACE_EXTENSION_MATRIX.
  - **Build + restart order:** text pipeline, file_link, host release (guarded), then a host restart. That restart also activates S11 fix 2 (vote parser).
  - **Then:** re-link karate.gml (re-route); the 6 repaired files graph; serve.
  - **Next window:** T4 (3-way vote), T5 (site / exclusion on all paths), T6 (voice vote capture), T7 (one main AMT), T8 (indicators), T1b (resume from progress).
- **T6 EDITED (2026-12-01):** `src/consciousness/voice_loop.rs` `confirm_choice`: each vote is captured via `capture_loop_model_call("voice_profile_confirm", prompt, result)`, the same capture as every loop call site (closes the S10 gap).
- **T7 ROOT CAUSE + EDIT (2026-12-01):** S6 is a self-feeding loop, not a restart effect.
  - **The loop:**
    - every AMT built without a prior appends an `InitialBuild` candidate (amt.rs:518);
    - the AMT loop registers each candidate as a `source: amt-loop` TASK (a lifecycle record) and runs it INLINE (`try_reexpand_one`);
    - but the task executor (`OZONE_AUTO_EXECUTE_TASKS`, on) took the first queued prompt task of any source and walked it, so the same re-expansion ran again as a FULL WALK;
    - the walk built a new AMT for the request text "AMT re-expansion [InitialBuild] container X — initial main AMT for this project" (54050 from 53962);
    - that AMT appended a new candidate → a new task → a new walk …
  - **Edit:** `src/lib.rs` task executor takes the first queued task that is NOT an `amt-loop` record (scans up to 200 queued); amt-loop records are run and completed by the AMT loop only.
- **T5 ROOT CAUSE CORRECTED + EDITED (2026-12-01):** S7 was NOT a direct pipeline-9 path. The live text process had neither OZONE_MODEL_OVERRIDE_JSON nor OZONE_PROMPT_DIRECT, so its votes DID go through `/model/call`.
  - **The cause:** `/model/call` filtered the chain with `!exclude.contains(id)`, comparing chain ids ("claude-code", "bitnet-i2_s") against the `model_used` labels a call reports ("mcp:agent:claude-code", "bitnet:/…/ggml-model-i2_s.gguf"). They never matched, so the proposing agent was never excluded.
  - **Edit:** `src/grpc/mod.rs` `excluded_chain_id` (matches id, identifier, `<kind>:<id|identifier>`, the local model path / `bitnet:<path>`) is used for both the chain filter and the primary check.
  - **Unit test:** `excluded_chain_id_tests` uses the real labels.
  - My earlier S7 statement ("a direct path") is superseded by this evidence.
  - The agent request's `origin.call_site` showing "prompt" is the agent-provider row's own origin label (from the executed pipeline-9 call), not the site; the site is captured by `/model/call` (`capture_loop_model_call(site…)`).
- **S16 DOCTRINES AS METHODOLOGIES (operator 2026-12-01: "how do doctrines look like methodologies"):** checked against the 45 methodologies + the created ones (text match, then the names read).
  - **PRESENT as methodologies:**
    - "Gates That Cannot Judge Await";
    - "Zero-Shot Calls Are Never Dropped";
    - "There Is No Skip: Fix It or Pause and Retry";
    - "Gates That Remove Data Must See Evidence";
    - "Chunk to the Reading Model's Window";
    - "Related Knowledge Is Linked by Explicit Reference and Reached Through the Graph" (span-out);
    - "Meta Self-Surgery …";
    - NEW today, "Checkpointed Pause and Resume for Long-Running Work" (drafted by the meta loop from the missing-capability signal "capability checkpoint manager", 13:54 UTC; the never-kill doctrine T1 / T1b).
  - **NOT FOUND as a methodology:**
    - no self-reported confidence;
    - never cap training data / no letter-to-sound in training;
    - the privacy indicator / which routes leave the device (S13);
    - never kill for time as its own rule (now covered by the checkpoint methodology's principles).
  - **Path:** these reach the graph through the meta loop's normal creation / refinement (not hand-written files): each is recorded as a methodology gap for the loop.
- **S17 (2026-12-01, found while building the call-graph deck):** `keyword_validate` made 29,129 captured calls today; 28,636 failed with "API key not found in env var: OPENROUTER_API_KEY".
  - **Rate:** up to ~4,700 per hour (13 UTC).
  - **Cause:** the keyword settlement loop calls pipeline 9 WITHOUT a model_override_config, so the call reads the key from the environment. The vault is locked in this host, so there is no key there.
  - **Doctrine conflict:** the loop retries instead of PAUSING on a missing key (quota-economics / "failure pauses" doctrine: a background actor must stop on a missing key, not burn calls).
  - **Fix paths (both on design):**
    - (a) the loop follows meta_fallback through /model/call (BitNet local first after the agent), like the other loops;
    - (b) a missing key = a paused loop with a visible reason.
  - The vault unlock (S4 chip) would also supply the key.
- **S18 (2026-12-01):** 493 `keyword_validate` calls held by the jurisdiction gate: "AWAITING_OPERATOR: personal data (card_number) bound for region 'third_country_unverified'". The content is speech-corpus manifest graphs (11-24 rows).
  - The matched string is NOT in the capture (preview cut), so it is unverified.
  - Likely a false positive on LibriSpeech-style utterance IDs (dashed digit runs, e.g. 777-126732-0000).
  - **Next:** read one held call's full input in the held-calls store; if it is an utterance ID, the deterministic card detector needs the Luhn / format check it may lack (a detector refinement, not a skip).
- **W4 LIVE CHECKS (host restarted 14:10 UTC with T1 / T2 / T3 / T5 / T6 / T7 + S11 fix 2):**
  - **T6 LIVE-OK:** the first `voice_profile_confirm` row was captured at 14:15:34 UTC (bitnet:…gguf, success, fenced `{"answer": "YES"}`).
  - **Graph-on-link:** the boot sweep queued 18 files; the worker started with the text transcript (no kill now).
- **S19 (T5 NOT EFFECTIVE LIVE, 14:14 UTC, open):** a `text_yes_no_vote` (ar-d6b7b2d25d7be1b7, trace 1f99bac3bafb4ca7) still reached claude-code, although the vote input carried `exclude_models: ["mcp:agent:claude-code"]` (seen in the prompt process args).
  - **Host log around it:**
    - user-tier chain: openrouter/free + pool candidates (nemotron-3.5-lightning, particle-1) all "other error" in ~1 s;
    - then `Pipeline call failed, trying next fallback … fallback_model=claude-code` (orchestrator/mod.rs:5096, inside walk_fallback_chain_standalone).
  - claude-code is not in [models.fallback] (openrouter/free, openrouter/auto, bitnet-i2_s), so the chain that reached it is not the configured user chain as read here, and the exclusion did not apply to it.
  - **NOT yet traced:** which list held claude-code (runtime-added agent entry? a second chain?) and whether the vote went through /model/call's walk branch.
  - **Next:** log the chain + exclusions per /model/call call; read where an offered agent enters a chain at runtime.
  - Answered YES (offsets exact) meanwhile.
  - Also seen: the OpenRouter free candidates fail with "other error" within ~50 ms in this window (cause not read yet).
- **S19 ROOT CAUSE + FIX (T5b, 2026-12-01 ~14:20 UTC):** pipeline 9's `PromptInput` had no `exclude_models` field, so serde DROPPED it from every nested call, and `/model/call` (fixed in T5) never received an exclusion. Field added (serde default, skipped when absent); prompt crate rebuilt; live with no host restart. Verify: the next text vote is answered by a model other than claude-code.
- **S19 live note (14:20 UTC):** the coherence vote that still reached claude-code was carried by prompt process 163901, started 10:16:20 local, one minute BEFORE the T5b rebuild (10:17). Its old binary had already dropped exclude_models when forwarding to /model/call (the host-spawned chain process 165386, parent = the host, has no exclude_models in its input). Votes started after 10:17 are the real test.
- **T5 + T5b LIVE-OK (2026-12-01 14:29 UTC):**
  - The four text votes started 10:23 local carry `exclude_models: ["mcp:agent:claude-code"]`, and the host's chain processes for them carry it too.
  - None reached claude-code (no agent request since 14:23).
  - They ran on BitNet first ("fallback candidate answered … model=bitnet-i2_s"), then openrouter/free.
- **S20 (2026-12-01, new):** BitNet votes take 219–334 s each here (`latency_ms` 219550 / 225287 / 333888). The 4-vote concurrent route (OZONE_OPT_CONCURRENT_VOTES, high_end) runs 4 BitNet CPU processes at once against one local model. The same vote alone is ~10–30 s (S11b probes).
  - **To review:** for a LOCAL voter the concurrent vote route costs more than it saves (CPU-bound).
  - **Candidates:**
    - (a) sequential votes when the voter is local;
    - (b) the keep-warm llama-server (one loaded model, parallel slots).
  - An operator decision under the high_end profile.
- **S21 (2026-12-01 14:33–14:35 UTC):** text votes FAILED on the OpenRouter side.
  - **What failed:**
    - the 3 free pool models (particle-1, nemotron-3-ultra, nemotron-3.5-lightning) returned HTTP 429 "the per-minute limit", after ~84 s each;
    - the `openrouter/free` router served a TOOL-CALL-ONLY model: "HTTP 400: The toolcall model requires a non-empty 'tools' array; it can only respond with a tool choice" (after 243 s).
  - **Consequences:**
    - the router can pick a model that cannot answer plain chat;
    - nothing in the chain filters tool-only models.
  - **With S2 (T4 not built)** each failed vote counts as "no". T2 should then write the rejected paragraph to `zsei_data/model_calls/rejected_candidates.jsonl` (the text process cwd is the repo, no OZONE_ZSEI_DATA_DIR override); no row yet at 14:36: the round's retries are still running.
  - **To review:**
    - a tool-only model must be excluded from plain-text chains (a catalog capability check);
    - T4 (a failed vote ≠ no) becomes urgent because OpenRouter is rate-limited now.
- **T2 LIVE-OK (2026-12-01 14:45:12 UTC):** the first rejected candidate was kept for review: `zsei_data/model_calls/rejected_candidates.jsonl`, kind paragraph, rejected_by validate_paragraph, chunk 0, "777-126732-0000 ALL IDEALISATION MAKES LIFE POORER", status caught_for_review. Before T2 it was silently skipped (S9).
  - **But the rejection was NOT a judgement:**
    - its votes FAILED (S21: OpenRouter 429 / daily free limit, a tool-only model HTTP 400);
    - with S2 a failed vote counts as "no".
    - T4 (Confirmed / Refused / Failed) is what stops a failure from rejecting text; the review row is what lets this one be re-judged.
- **T4 EDITED (2026-12-01 ~14:50 UTC):** `shared/contracts/k_validation.rs` `confirm_consecutive_with` → `confirm_consecutive_with_backoff(…, 5000)`.
  - **Behaviour:** a FAILED or unparseable vote (`None`) is asked again after a growing pause (5 s doubling, held at 60 s), logged per retry, until it is a real YES / NO. A failure is NEVER counted as "no". Both routes (sequential; concurrent 4: failed ones re-asked).
  - **Fail-closed unchanged:** nothing confirms without real matching answers; a gate that cannot get an answer WAITS ("Gates That Cannot Judge Await").
  - **Scope:** every strength-N caller inherits it (text ×2, voice_loop, jurisdiction policy, keyword_settle, orchestrator) with no caller edits.
  - **Tests:** `a_failed_vote_is_asked_again_never_counted_as_no` (failure→YES confirms; failure→NO refuses).
  - **Known limit (recorded, not hidden):** a model that ALWAYS replies unparseably at temperature 0 is re-asked indefinitely (visible as repeated retry logs). The chain's own failure ordering moves a failing model back; a per-site capture of the raw replies (T6 pattern) shows it.
  - **Live:** after the pipelines + host are rebuilt; the running text job keeps the old binary until its next spawn.
  - **TESTED (2026-12-01 10:57 local):** text crate 45 / 0 / 1 incl. `a_failed_vote_is_asked_again_never_counted_as_no`; host test + release build running.
- **W5 (2026-12-01 15:28 UTC):** host restarted with T4 live (host release 24m31s, rc 0). Live check: no further rejected_candidates rows caused by failed votes, and host-side 'vote FAILED … retry N' lines on failures. The transcript restarted from zero (T1b not built).
- **S22 TEXT WINDOWS / PATHS / VOTES REVIEW (2026-12-01; full: docs/TEXT_WINDOWS_PATHS_AND_VOTES_REVIEW_2026-12-01.md):**
  - (4a) Path 1 lists sentences only inside ACCEPTED paragraphs, so rejected spans' text is missing from the graph in the mixed case.
  - (4b) model-class routing (SLM → Path 2) is described but NOT WIRED: every graph-on-link text job runs Path 1.
  - (4c) "paragraph" on line-record text gets opposite verdicts by model.
  - (4d) = T1b.
  - §3: T4 holds the window on a failed vote (decision: keep, or window-aware for in-window structural votes).
  - §5: 7 modalities (audio, chemistry, code, DNA, EEG, image, video) have NO model-call site: measurement-only, correct in the call graph; the presentation's "others have one" applies to the 20 pipelines with model calls.

## U. OPERATOR RULINGS + EDIT PHASE (2026-12-01 ~15:50 UTC: "provider down … of course it's paused … pause/resume properly … path 1 and 2 are more for testing … both paths can work with each model, both also chunk … build and design for all other modalities / pipelines in which it is missing, even MCPs / tools which traverse context: ensure we have windows / chunks appropriately … all designed, finalized, captured … no design should be unbuilt … capture all edits, no build, no tests")
- **U0 rulings:**
  - **T4 STAYS:** a failed vote pauses; resuming properly is T1b.
  - **S22 §4b CORRECTED:** Path 1 / Path 2 / OMEX are TEST / selection options that work with ANY model and both chunk. Not model-bound; "SLM→Path2 not wired" is NOT a defect. What is missing is SELECTING a path for a linked file (operator / test choice).
  - **Windows / chunks must be right for EVERY pipeline, MCP and tool that sends content to a model** (doctrine: chunk to the reading model's window, never refuse or cut).
  - **Phase:** EDIT ONLY (no build, no test); every design becomes code; everything captured.
- **U-list (edit order):**
  - **U1:** path selection for linked text (env / config `OZONE_TEXT_PROCESSING_PATH`, default Path 1) so both paths can be run on the same file.
  - **U2:** Path 1 gap coverage (S22 4a): spans not inside an accepted paragraph still get sentences (paragraph = none, tied in Phase 2).
  - **U3:** T1b resume from progress for the text pipeline (per-chunk checkpoint keyed by content hash + chunk index + path; a resumed run skips completed chunks).
  - **U4:** windows audit + edits: every model call site (19 modality llm_zero_shot, host loops, MCP / tools that traverse context) fits its content to the reading model's window (chunk, never cut).
  - **U5:** T8 / S13 two indicators (host destination record + status field + keep-warm URL classification + StatusBar split).
  - **U6:** S17 keyword_validate through the meta chain (/model/call) and a paused loop on a missing key.
  - **U7:** S21 a tool-call-only model is kept out of plain-text chains.
  - **U8:** S18 verify the card_number holds, then detector refinement (Luhn).
  - **U9:** register §Q (18 designed call sites).
  - **U10:** vault item (b): chain calls read provider keys from the vault (config.toml kept, operator).
  - **U11:** S20 (concurrent votes on a local voter) = operator decision recorded as open.
- **U0 CORRECTED (operator 2026-12-01 ~16:00 UTC):** "the model routing not wired should be [a gap], it's right, … at first we use [the paths] to test, and the point was to identify all from Path 1 and Path 2, the pros from each, to make it one combined, the default PATH 3 for all models."
  - So S22 §4b STANDS (routing not wired is a real gap).
  - **The intended evolution:**
    - (1) run Path 1 and Path 2 on the same files (testing);
    - (2) identify each path's strengths and weaknesses from that evidence;
    - (3) design and build PATH 3, one combined path, the DEFAULT for every model.
  - My U1 ("env selector, default Path 1") is WITHDRAWN: the edit was refused by the operator before it was written (no file changed).
  - U1 is replaced by: **U1′** a Path 1 vs Path 2 comparison (from the code now; from runs when testing resumes) → the Path 3 design → Path 3 edits.
- **U1′ Path 3 design DRAFT:** docs/TEXT_PATH3_COMBINED_DESIGN_2026-12-01.md. It covers: Path 1 vs Path 2 strengths / weaknesses from the code + live evidence; Path 3 = sentences first (every byte covered), call shape adapts to the reading model, paragraph boundaries from surface evidence (nominate) + graph evidence + a vote only when weak, format-aware record units, T4 / T2 / T5 votes, a T1b checkpoint, both carries; the test plan (both paths on the same real files) that confirms it before Path 3 becomes the default. Operator review before edits.
- **E1 EDITED (2026-12-01, S22 4a):** text Path 1 lists sentences for every GAP between accepted paragraphs that holds real text (paragraph = none), so every byte of a chunk is under some sentence. Before, rejected / unjudged spans were missing from the graph in the mixed case.
- **E2 EDITED (2026-12-01, T1b):** text per-chunk CHECKPOINT `<data>/analysis_cache/text/<reuse key>.chunks/<index>.json`.
  - **Contents:** the chunk's text, section nodes, processed chunk, chunk graph, modality detections, plus the 4 cross-chunk carries it leaves.
  - **On a resume:** a later run of the same text + parameters restores finished chunks with no model calls and continues at the first unfinished one.
  - **Write:** atomic (tmp + rename); a failed write is said.
  - **Off with** OZONE_ANALYSIS_REUSE=0.
  - **Reviewed like a compiler:** types serialisable; carries are mutable locals; RawChunk.index u32.
- **E5 EDITED (2026-12-01, S17):** `src/orchestrator/keyword_settle.rs`.
  - **(1) Routing:** the `keyword_validate` and `keyword_settle` calls now carry the META CHAIN's model (`resolve_meta_model` → `model_override_config`), the established pattern of i_loop / amt_loop. They no longer read the base config's env key.
  - **(2) PAUSE:** a "API key not found" / no-model failure pauses the pass. The remaining terms stay unresolved; `settle_once` stops with a note "PAUSED this pass: <reason> (resumes next pass)"; the next pass starts unpaused (resume).
  - **CONSEQUENCE TO WATCH (recorded, not hidden):** meta_fallback order starts with claude-code (operator 11-17: loops answered by the agent for testing), so keyword validation will reach the agent once live. Volume will be far below the 29k failures (successful passes settle containers), but it is new agent load. The meta order is the operator's lever (BitNet first for this loop if preferred).
  - The keeper vote (line ~228) uses the shared primitive: with T4 a missing key there waits with backoff (≤ 60 s), not a burn.
- **E7 EDITED (2026-12-01, S18 VERIFIED):** the card_number detector is regex + Luhn (`policy.rs`).
  - **Verified on the real transcript:** LibriSpeech utterance IDs (13 digits, 3-6-4) pass Luhn by chance, 8 of 82 in 777-126732.trans.txt. The held-call store keeps only content hashes (privacy), so the holds themselves are not readable, but the detector mechanism is confirmed.
  - **Edit:** `card_layout_ok`: a card layout (no separators, or 4-4-4-4[+1–3], Amex 4-6-5, Diners 4-6-4) AND a payment-network prefix (Visa / MC / Amex / Discover / JCB / Diners / UnionPay).
  - **Test:** `an_utterance_id_is_not_a_card_number_but_real_card_layouts_are`.
  - Still a nominating detector: a match HOLDS the content for the operator, never drops it.
- **E6 DESIGN RESULT (S21):** NO reliable edit. The tool-call-only model was chosen INSIDE OpenRouter's `openrouter/free` router (server side), and the HTTP 400 does not name the served model.
  - Pool candidates already pass `is_non_chat_model` (id markers).
  - What handles it: the attempt is recorded as failed, the chain moves on, and T4 re-asks the vote.
  - **To do when evidence exists:** a served model id identified as tool-only (from response metadata) is added to the non-chat markers. Inventing an exclusion would be an unsourced static rule.
- **E8 EDITED (2026-12-01, T8 / S13 / S12a): the two indicators.**
  - **Host:**
    - new `src/privacy.rs` (a rolling record of model-call destinations: region + model label + kind + time, no content; summary states no_calls_yet / no_recent_calls / local_only / off_device; display window OZONE_PRIVACY_WINDOW_SECS default 900; since-boot totals; `url_is_loopback`; 2 tests);
    - `lib.rs` `pub mod privacy`;
    - `jurisdiction/policy.rs`:
      - records every pipeline-9 call's `classify_destination` region BEFORE any exemption / policy-off return;
      - records MCP-as-model destinations in `check_outbound_to_agent`;
      - a non-loopback OZONE_LLAMA_SERVER_URL is classified like any endpoint (S12 gap a; it was always "local");
    - `grpc/mod.rs`: GET /privacy/status + "/privacy/" in PROTECTED.
  - **UI:**
    - `ozoneClient.ts` `fetchPrivacyStatus`;
    - new `components/PrivacyChip.tsx` (Local only / Off-device: names with per-destination hover / no model calls);
    - `StatusBar.tsx`: the P2P chip's no-peers state now says "No peers" (it said "Local Only"), plus the PrivacyChip.
- **E12 EDITED (2026-12-01, grafts vs forks in UI):**
  - **Host:** `amt.rs` `merge_back_to_main(project, amt, fork_container)`:
    - each grafted branch carries metadata `grafted_from_amt`, `grafted_from_container`, `grafted_at`;
    - one row per merge-back is appended to `<data>/amt/grafts.jsonl` (project, main file + id, fork AMT id + container, grafted branch ids + content);
    - GET /amt/grafts?project_id (unreadable rows counted), with "/amt/" protected.
  - **UI:**
    - `data/amtLineage.ts` `loadAmtGrafts` + `AmtGraft`;
    - `views/hierarchy/ForkLineageView.tsx` `GraftSection` in the detail panel: a fork shows what it grafted into main; main shows every graft received; "a fork existing ≠ it grafted" is shown explicitly.
  - Stale "v2, next" labels corrected additively in AMT_EXPANSION.md + STATE_CAPTURE.md.
- **E11 DESIGN SATISFIED BY EXISTING CODE (2026-12-01, vault item b): no edit.**
  - prompt/main.rs `execute_api` takes the key from the override / config `api_key`, else from env `api_key_env`.
  - The executor injects vault ApiKey items (label = env-var name) into every pipeline child's env while the vault is unlocked (`provider_env_for_pipelines`).
  - So any chain call whose model entry has no raw `api_key` already reads the vault key. Chain calls use config.toml's keys only because they are present (operator: leave config.toml for now).
  - Switching to vault-only = removing those config values (operator action; no code).
- **E14 EDITED (2026-12-01, part):** the REVIEW STORE in the UI.
  - **Host:** GET /capture/rejected-candidates (text T2 rows, newest first, `kind` filter, paged like the other capture routes).
  - **UI:** `views/capture/ReviewStoreView.tsx` (rejected candidates with kind filters + unparsed model replies) as the Capture panel's "Review store" tab.
  - **Already reachable / built:** voice confirmation votes = /capture/zero-shot-calls?call_site=voice_profile_confirm (Model calls tab); work-order checklists = the task / work-order views.
  - **Still open for E14:** T4 retry and T1 stall events are LOG lines only (no capture row): a capture row per retry / stall is the next edit.
- **E13 FINDING:** UI_UX_FORK_PLAN's open rows E2 (Decision Review panel), E4 (failure / confetti highlighting) and E5 (model-switch timeline) are BUILT: `views/capture/DecisionReviewPanel.tsx`, `ConfettiViewer.tsx`, `ModelSwitchTimeline.tsx` are tabs in CapturePanel. The plan's checkboxes are stale. Only D2 (3D Fabric, optional stretch) remains.
- **E9 EDITED (2026-12-01, windows / chunks per site; operator: text windowing is text-specific, review each):**
  - **Review doc:** `docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md` (shapes A / A′ / B / B′ / C / D / T and per-site verdicts).
  - **Host:** `config/mod.rs` exports OZONE_READING_WINDOW (the smallest chain window).
  - **Shared:**
    - `semantic_relations::reading_window_tokens` reads it first;
    - new `assets/pipelines/shared/window_batch.rs` (independent-item batches, 2 tests).
  - **Edits:**
    - 15 independent-item sites: window batches instead of `.take(N)`;
    - BCI cognitive: index shift;
    - 3 fixed-20 batch sites: window-sized;
    - 3D / control / biology relations: established windows_for;
    - sound identities: windows + union-find;
    - biology enrichment: every pathway, yes/no, the FABRICATED `enrichment_fdr = 1 − model score` removed.
  - **Open (review §5):** B′ sites, gate chunked judgement, time-series carry, sound representatives, enrichment query chunking + native statistic, per-field cuts.
- **E9 second pass EDITED (2026-12-01):** see the review doc §6.
  - B′ all-pairs plan, non-recursive;
  - IMU / BCI time-series carry + keyed answers;
  - sound representatives join;
  - biology query chunking;
  - 23 per-field cuts classified (13 removed);
  - place references chunked.
  - **Doctrine fixes:**
    - 5 invented failure labels → Option;
    - BCI defaults removed;
    - hyperspectral absorption MEASURED natively (test);
    - geocode importance → Option.
  - **New gaps:**
    - G-GEOCODER: a geocoder tool is missing (LLM coordinates are recall, not measurement); tool creation on identified need;
    - G-UNWIRED-PLACEREF: geospatial extract_place_references has no caller.
- **E9 5.2 EDITED (2026-12-01):** the consciousness gate judges the AMT in window spans (asymmetric merge). The verdict table for the other 23 host trim sites is in review §8; their edits are the next items.
- **E9 §8 batch 1 EDITED (2026-12-01):** compliance spans, simulation spans + merge, request never cut, rule gate per branch span (intersection); feasibility "unstated" not "medium". Review §9.
- **E9 §8 batch 2 EDITED (2026-12-01):** previous outputs newest-first whole + referenced; blueprint per branch span + merge; oversize AMT chunks re-chunked. tool_results and the methodology / pool context blocks are kept as recorded trims (verdicts in review §10).
- **E14 remainder EDITED (2026-12-01):** stalls and vote re-asks are capture rows, not log lines only.
  - `orchestrator::record_stall_row` (progress_bounded + the adapter watchdog) → `model_calls/stalls.jsonl`.
  - `k_validation::record_vote_retry` (T4 backoff; host + pipelines) → `model_calls/vote_retries.jsonl` with the caller's OZONE_ORIGIN.
  - GET /capture/stalls-and-retries.
  - The Review store tab shows both lists.
  - E14 is now complete: review store, voice votes (Model calls tab), retries, stalls, work orders.
- **E10 EDITED (2026-12-01): register §Q — all 18 designed call sites built.**
  - **Shared:**
    - new `assets/pipelines/shared/judge.rs` (`confirm`: the yes/no strength-N site through `k_validation::confirm_consecutive_with_backoff` — T4: a failed vote is re-asked, never a no; `verdict_record`);
    - new `shared/model_call.rs` (the pipeline-9 call + capture for crates without one).
  - **Per site** (each crate gains `judge` / `k_validation` mods; a `judge` input flag, default false = rule output labelled a nomination):

    | Site | Judgement |
    |---|---|
    | 55 | graph-tool text.py labels co-occurrence RelatesTo `nominated` (the judged relations are the text pipeline's own sites) |
    | 57 | CAD ReadKicadPcb: decoupling "does C decouple U?" (NO → no edge in pcb.py) |
    | 60 | eeg SignalWindows: "functionally related?" per |r| pair (sigseries.py: CorrelatesWith kept, FunctionallyRelated on YES) |
    | 62 | audio AnalyzeMusic: "is this segment chord X?" (NO → "N") |
    | 64 | audio AnalyzeMusic: "structural section boundary?" (NO → merged, rejected boundary kept) |
    | 63 | thermal ComputeTileZones: "is zone A a detail of B?" (NO → row kept, rejected; grid.py no edge) |
    | 40 / 41 | content sniff in modality_ext (`structure_content_kind`: HETATM-only .pdb → chemistry; macromolecular .cif → proteomics) + file_link judgement for AMBIGUOUS structure files |
    | 53 | biology GRN: "regulatory hub?" for upper-quartile out-degree nominees |
    | 59 | biology GRN: free-text sign label → activation? / repression? (neither = unknown) + FFL coherence recomputed |
    | 45 | chemistry: borderline bonds (±0.15 Å of the cutoff) "covalent bond?" |
    | 48 | hyperspectral: RX regions "genuine anomaly warranting review?" (verdicts on pixels + results.anomaly.review) |
    | 47 | haptic: references in |ΔRa| order "is this surface material X?" |
    | 51 | eeg: annotation text → one proposal + yes/no confirmation of the EventType |
    | 39 | IMU: near-tie dominant axis (ratio ≥ 0.9) "meaningful?" (NO → provisional) |
    | 43 | CAD AnalyzeFile: open shell "intended open surface or modelling error?" |
    | 42 | graph_on_link awaiting_extractor → `record_capability_gaps` (kind extractor; necessity vote in the established closure) |
    | 46 | BCI EstimateCognitiveState `claims` judged on published indices, marked UNVALIDATED (labelled-data gap); the uncalled 0–1 estimator marked LEGACY |

  - **Host wiring:** `file_reader.rs` payloads set `judge: true` for the host route (chemistry AnalyzeMolecule, eeg Analyze, hyperspectral AnalyzeEnvi, CAD AnalyzeFile). Graph-tool routes (no model access) emit labelled nominations.
  - **Open:**
    - the host payloads for audio AnalyzeMusic / thermal ComputeTileZones / biology ReadRegulatoryNetwork / haptic ClassifyTexture / IMU CreateGraph / BCI claims / eeg SignalWindows / CAD ReadKicadPcb are not on the link route today (those actions are called by tools or later steps): the caller sets `judge`;
    - DATA gap for 46.
- **E3 + E4 EDITED (2026-12-01):** text Path 3 is the default (layout-nominated paragraphs, sentences first, no per-paragraph votes); host Auto → Path 3 (model-class split removed); Paths 1 / 2 selectable. See TEXT_PATH3_COMBINED_DESIGN §5. Open: the disagreement vote between layout and graph evidence.
- **E15 EDITED (2026-12-01):** three doctrine gaps (no self-reported confidence; never cap training data / no letter-to-sound; privacy routes) recorded once at boot as methodology gaps for the meta loop.
- **E3 CORRECTED (2026-12-01, operator review):** the first Path 3 (c1dd7b1: blank lines accepted as paragraphs, Path 1's unchecked listing) was the weaknesses of both paths. Replaced by a dedicated `process_chunk_path3` (verified listing + gap coverage, meaning-validated corrections keeping the original, layout-nominated / call-site-proposed / vote-on-disagreement paragraph boundaries). New call site `text_paragraph_boundaries` (ZERO_SHOT registry). See TEXT_PATH3_COMBINED_DESIGN §5.
- **REVIEW EDITS (2026-12-01):** tool selection (overlap nominates, strength-N judges) and blueprint BRANCH COVERAGE (judged; uncovered branch → `Address:` step; the old reconciliation pass had been removed while comments still referred to it). Open: tool-search proposal call site. See FULL_STATE §11.
- **TEXT RELATIONSHIPS REVIEW EDITED (2026-12-01):** see TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW_2026-12-01.md. Built: paragraph nodes + hierarchy + section nesting, Follows / Precedes, Coreferences, ModalityReference nodes, validated cross-sentence relations with window-derived reach. Open (doc §5): SubjectOf / ObjectOf / ModifiedBy + modifier nodes, far-pair nomination, traversal-derived entities / topics, Phase 4 paragraph confirm.
- **PER-MODALITY RELATIONSHIP CAPTURE (2026-12-01):** `docs/MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md` — 177 declared-but-not-emitted relationship types across 26 modalities (61 with no code path, 116 reachable only through model strings), classified (judged 29 / cross-modal pass 9 / domain 139); J1–J16 re-verified (J16 UI + J11 remain); spec §8 / §26 code designs (data flow, type dependency, design pattern, layer, quality metrics, package usage) captured as not built; every doc in root + docs/ + docs/guides reviewed (RELATIONSHIP_GUIDE.md is the human↔OZONE trust guide: nothing graph-related).
- **NO-CAPS / HITS / MEASUREMENT PASS EDITED (2026-12-01):** `docs/WINDOWS_SPANOUT_FANOUT_SEARCH_HITS_AND_CAPS_2026-12-01.md` — span-out floor → 0; pipeline verdicts are training hits (`record_judgment_sample`); geometry emission, video keyframes, IMU harmonics, chemistry angles / near contacts (+ grid for any size) uncapped; network resilience rewritten as real measurements (it was √n / log / density / min-degree / degree-named-betweenness). OPEN: 3D 256 MiB size refusal, image EXIF string cuts, typed cross-modal relations to the other modality's graph, remove unused MAX_ANGLES / MAX_NEAR consts.
- **FULL CAPTURE PASS (2026-12-01):** `EDIT_MANIFEST_2026-12-01.md` (85 commits / 89 files; none missing or empty), `MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md` (all 177 gaps, per-type proposal: DERIVE 106 / JUDGE 42 / RESERVE 20 / XMOD 9), `WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md` (text paragraphs + windows, the audit procedure, every model call site per modality, static-threshold candidates, per-modality matrix, call-site rows 87–117), `MASTER_OPEN_ITEMS_2026-12-01.md` (one index of everything open).
- **GAP COMPLETION PASS (2026-12-01, EDITED):** 71 RESERVE / XMOD / JUDGE gaps reserved WITH reasons; 7 DERIVE types derived by rule (`src/graph_derive.rs`, rules file, `POST /graph/derive`); code `DependsOn` / `Tests` / call-graph metrics built; 97 DERIVE types in `to_emit_next` with the data they need (`to_emit_next_reasons`); sentiment over the whole text; paragraph Follows / Precedes; image metadata whole. Detail: MODALITY_RELATIONSHIP_GAPS_DECISIONS §RESULT.
- **STATUS ADDENDUM — SUPERSEDED ITEMS (2026-12-01 currency review; this register is additive, so the old rows stay and these lines govern):**
  - **S22 4a** (bytes outside accepted paragraphs) → BUILT (E1; Path 3 verbatim guard + gap coverage). **S22 4b** (model-class routing not wired) → CLOSED by design (Path 3 default for all models; host Auto no longer splits). **S22 4d / T1b** (resume) → BUILT (E2).
  - **E1 – E15, U-section rulings, T-section decisions:** all EDITED (see FULL_STATE "CURRENT STATE"); E11 satisfied by existing code; E13 found already built; E6 no reliable edit; E15 = three doctrine gaps seeded for the meta loop.
  - **Section Q (18 call sites)** → BUILT (judge.rs sites); **S20** → decided + built (local-CLI lock); **S16** doctrines-without-methodology → seeded as methodology gaps (E15).
  - **J-ledger:** J1–J10, J13–J15 edited; J11 partial, J12 run-step, J16 UI open.
  - **Relationship rows:** replaced by the checked ledger — 670 = 445 + 121 + 7 + 97 (`reserved_edge_types.json`, `tools/relationship_audit`).
- **CROSS-MODAL LINK BUG FOUND + FIXED (2026-12-01, currency review; EDITED):** the host's cross-modal pass (`graphs.rs run_cross_modal_reference_pass`) sent ONE `LinkToModality` shape with `relationship: "ReferencesModality" | "ReferencedBy" | "RelatesTo"` to every pipeline. (a) The typed `CrossModalityRelation` enums of text / image / audio / video / math / chemistry / dna / eeg have no such variants → the action failed to deserialize → no link; (b) 3D / CAD / kinematics take a different action (`graph_id` + a domain-typed `link_type`) → could never match. Now `link_action_for` builds the payload per executing pipeline (`{"Custom": name}` for the typed-enum and Value-typed ones; 3D / CAD / kinematics get their own typed link by target modality, none when no typed pair exists), and the text handler writes TYPED container relations (`References` / `ReferencedBy`; was a generic `RelatedTo`) and accepts the host's names. Expect more cross-modal container links on the next live run; verify (MASTER_TEST_GUIDE §30).

## V. 2026-12-01 third pass — captured (additive)
BUILT (EDITED, not compiled): cross-modal link payloads per pipeline + typed container relations; grammar-edge vote; far cross-sentence pairs; ContainedBy inverse; cross-chunk coreference merge; Phase 4 paragraph confirmation; judgment rollup route + UI; radar LocatedAt; code: documentation_coverage / has_doc, structural test_coverage, manifest `dependency_kind`, `imported_items` call counts, TypeDependency (same file), judged architectural layer + design pattern. DECIDED: hits learners never pre-answer a vote (FULL_STATE §17). STILL OPEN (nothing dropped): MASTER_OPEN_ITEMS §A–§I, in particular §H (code: DataFlowGraph, cross-file References, lockfile / transitive, class-method doc coverage, judged RelatesTo / SimilarTo / AlternativeTo / Refactors, structure-based pattern nominator, cross-modal code links, metric quality, tests) and §I (the whole-stretch list).
