# Edits actually MADE in the surgery-preparation phase (2026-11-14) — parse-checked with rustfmt only; NOT compiled, NOT run
Operator direction: "continue with all edits, no build no tests, to prepare for surgery protocol". Direction rule: meta may call non-meta; non-meta may not call into meta.
| edit | what changed | files | state |
|---|---|---|---|
| #509 | pipeline `/execute` requires the host call token (`x-oz-call`, constant-time compare), refuses any request carrying an `Origin` header; serve-mode generates a 256-bit OS-RNG token, hands it to the host in the registration body, refuses to serve without OS randomness; host stores it in memory per pipeline id and sends it on dispatch | assets/pipelines/shared/ozone_serve.rs, src/pipeline/remote.rs, src/grpc/mod.rs (RemotePipelineRegisterRequest.call_token + set_call_token) | made, uncompiled |
| #510 | malformed JSON body → 400 (was: empty action run through the handler) | ozone_serve.rs | made |
| #511 | credential file created with mode 0600 from the first byte (OpenOptions mode) | ozone_serve.rs save_cred/write_secret_file | made |
| #512 (part) | honest HTTP status (401/400/500), serialization failure no longer an empty 200 | ozone_serve.rs write_response_status | made (capture.rs append + span id NOT yet) |
| #504 | zsei_write: atomic_write (temp+fsync+rename+dir fsync) for state, snapshots, embeddings; snapshot returns an id only when its files were written; absent state = legit, read/parse/write failure = error; no `.ok()` | zsei_write/main.rs | made |
| #506 (part) | task_manager: write_json_durable replaces 7 `let _ = fs::write(..unwrap_or_default())` (a serialization failure no longer writes an empty file); single-owner design (#57) NOT done | task_manager/main.rs | made |
| #503 | similarity_score / coverage_score are `Option<f32>`, now None (no fabricated 0.8/0.9/1.0) | text_analysis/main.rs, context_aggregation/main.rs | made |
| #513 | `/consciousness/` added to the protected-route list (reads were open). Consider the UI: reads go through hostGet (bridge/device session) | src/grpc/mod.rs PROTECTED | made — operator may veto (it was a judgment call) |
| (reverted) | task_manager consciousness hooks + context_aggregation consciousness reads were removed then RESTORED at the operator's instruction | — | net: no change |
Not yet made from Wave A: #93/#94 (/ws Origin+ticket, exact-origin CORS), #95, #57, #59 rest, #110 slug, #90 slices, #108/#114/#115 AMT, #129, #415, #413, #86 identity, #77 credential scope.

## Batch 2 (same session; parse-checked only)
| edit | what changed | files | state |
|---|---|---|---|
| #94 | CORS: exact-origin check `is_allowed_browser_origin` (null | http(s)://localhost|127.0.0.1|[::1] + optional numeric port); was substring `contains` | src/grpc/mod.rs | made |
| #93 (part 1) | `/ws` refuses a non-allowed `Origin` (403); non-browser clients with no Origin unaffected. Part 2 (session ticket for every client under strict mode; UI fetches a ticket) NOT done | src/grpc/mod.rs websocket_handler | partial |
| #110 | `slug()` truncates by chars (was `String::truncate` → multibyte panic) | src/context_mirror.rs | made |
| #90 | `raw[start..end]` slicing replaced by the guarded `extract_json_from_response` at orchestrator/mod.rs (alignment review) and amt.rs (domain-id) | mod.rs, amt.rs | made |
| #227 | text modality `trim_to_sentence_boundary` steps back to a char boundary before slicing (5533 slice still unchecked — plausible only) | assets/pipelines/modalities/text/main.rs | made |
| #415 (part) | merge_back_to_main: process-wide async lock around read→graft→write; serialization failure no longer writes an empty file (`unwrap_or_default`). Still NOT done: writing to the file the container actually points at after version bumps | src/orchestrator/amt.rs | partial |
| #129 | gap/review logs: missing file = empty; unreadable/unparseable = Err → log left untouched, entry captured to `*.pending.jsonl` (durable append) so nothing is dropped; in-process lock around the read-modify-write | src/orchestrator/amt.rs | made |

## Batch 3 (parse-checked only: rustfmt for .rs, `node --check` for .mjs)
| edit | what changed | files | state |
|---|---|---|---|
| #316 | code modality: `create_graph` helper returns every write error (atomic write); `update_graph` fails (`success:false`) when the graph file was not saved or does not serialize | assets/pipelines/modalities/code/main.rs (write_file_atomic helper added) | made |
| #313 | math `analyze_proof`: no verifier exists → `verify:true` is an honest Err (never "valid"); otherwise `is_valid=false` ("not verified") and confidence 0.0 (not computed); the one unit test that passed `verify:true` now passes `false` | assets/pipelines/modalities/math/main.rs | made |
| #111 | gcal-mcp + zoom-mcp order sync: `hostPost` catches fetch failure, map saved per item, a failed retire during supersede keeps the old task and does not create a duplicate | tools/gcal-mcp/server.mjs, tools/zoom-mcp/server.mjs | made |
Direction rule honored: no consciousness code changed in this batch.
Remaining Wave-A/B edits NOT yet made are listed in the "Not yet made" line of the first table plus the rest of ALL_EDITS / FORK_*_EDITS / FINAL_PASS_EDITS (≈160). Many need an operator decision (see SURGERY_PREREQUISITES §5 and the decision list in the plan §6) or a build to be safe (AMT no-skip rewrite #108/#115/#413, identity binding #86, task store #57).
| 522 | meta loop reconciles methodology_gaps.pending.jsonl / methodology_reviews.pending.jsonl back into the logs (merge-on-write) | meta_loop.rs, amt.rs | P1 (needed by #129 side-file design) |

## Batch 4
| #129 (meta side) | `write_json_log_merged`: meta_loop's review and gap passes merge-write (loop's rows for indices it read + rows appended meanwhile; unreadable = Err/retry) instead of overwriting with the stale copy | src/orchestrator/amt.rs, meta_loop.rs | made |
| #77 (part) | `/zsei/query`: a per-pipeline scoped credential (without the internal token or a session) is refused `DeleteContainer` and `Rollback`; spawned modality pipelines (internal token) unaffected. `/Consciousness/*` target refusal (#514) NOT done | src/grpc/mod.rs query_zsei | made |
| #522 | `reconcile_pending_log`: meta loop folds `*.pending.jsonl` side files back into the gap/review logs before each pass (same lock as the recorders; damaged line/log = Err, nothing cleared) | amt.rs, meta_loop.rs | made |

## Doctrine added by the operator mid-turn (2026-11-14): CONFETTI IS NEVER DROPPED
"We never drop anything on confetti; we have a doctrine around it; it is a catch to review." Confetti (garbled / multi-candidate model output, the BitNet bug in TOP_DOWN_REVIEW_GUIDE §3.6) must be CAUGHT and kept for review, never discarded, never silently resolved by picking one candidate.
| edit | what must change | where | pri | state |
|---|---|---|---|---|
| #523 | text modality: after MAX_GRAMMAR_ATTEMPTS the sentence grammar is dropped ("still confetti after N attempts, dropping this sentence's grammar", `break None`) and cross-sentence pairs dropped after repeated confetti (OPEN_WORK 2.7, reported only on stderr) → instead capture the raw responses + attempt trail durably in the confetti review catch and keep the item PENDING (retry later / reviewed), never finalized as absent | assets/pipelines/modalities/text/main.rs (~5940, pairs path) | P1 | NOT made — needs the existing catch location confirmed (the `cause=confetti` model-ledger kind) before editing |
| #99 (restated) | confetti pick-first: choosing the first candidate silently discards the rest → catch all candidates for review | orchestrator confetti extractors | P1 | not made |
| #98 (restated) | reasoning-salvage fabricating answers is a form of resolving garbled output → capture, do not fabricate | model-call path | P1 | not made |
| (review) | sweep every `still confetti`/`dropping`/`break None` site for the same drop; the fork C/D passes did not audit this doctrine | assets/pipelines/**, src/orchestrator/** | P1 | to do |

## Batch 5 (compiled and tested where stated; 2026-11-14/15)
| edit | what | files | verification |
|---|---|---|---|
| #524 (new) | stale-binary gate: host refuses a `prompt` binary without the outbound clearance; no OZONE_PROMPT_PIPELINE_PATH for it | src/pipeline/executor.rs, src/lib.rs | unit test; live: 36 calls held, 0 successful after rebuild |
| #108 (part) | AMT intent phase retries failed/held chunks with backoff + wake; raw unparseable answers kept in the event (confetti doctrine) | src/orchestrator/amt.rs | compiled; lib tests pass; live event not yet seen. Detail/crossref/branch_lane/domain_id/methodology_synthesis sites NOT yet converted |
| #523 (part) | `catch_confetti` at 7 text-modality drop sites → `model_calls/confetti_catch.jsonl` (whole raw response, trace ids). Marking the item pending-review (#523b) NOT done | assets/pipelines/modalities/text/main.rs | compiled; not yet observed live |
| #95 | MCP loopback guard default ON; refuses Origin / non-loopback Host before the token check | tools/shared/guard.mjs | node --check; not yet run live |
| (fix) | ozone-mcp session re-auth also refreshes the body `session_token` and detects "Invalid session token" | tools/ozone-mcp/server.mjs | node --check; the MCP process must be restarted to load it |
| (fix) | history erasure scan searches binary versions (lossy) | src/history/mod.rs | lib test erase_tombstones... passes |

## Design rows added 2026-11-15 (operator; NOT made)
| 525 | auto-created meta-owned "Ozone-Studio (meta)" workspace at boot (idempotent, marker, scoped, user's own Ozone-Studio workspace separate) | src boot + workspace_tab | P1 |
| 526 | meta edits land on the clone via the history store; promotion only after the wave's rows pass | meta workspace + history | P1 |
| 527 | clone/copy mechanism (worktree vs directory copy) — decision needed | design | P1 |
| 528 | confetti catch → ripple event + shared-context mirror → meta loop reviews and acts | meta_loop.rs, ripple_class.rs, confetti_catch.jsonl | P1 |
| 529 | methodology #58 (surgery) drafted — apply only on operator go | docs/evidence/methodology-final/drafts/58_* | docs |

## Batch 6 — build-gate and test fixes that previously had no ledger row (compiled; lib tests 334/334)
| id | what | files |
|---|---|---|
| #537 | build-gate compile fixes: meta_loop `rotate_left` borrow; context_aggregation + text_analysis struct/literal drift (duplicate and missing TextAnalysisOutput fields, coverage 0.85 literal); GraphNativeWorkspace `projectId ?? 0` | meta_loop.rs, pipelines, ui |
| #538 | history erasure scan searches non-UTF-8 versions lossily (GDPR gap: PDF/DOCX/image versions were never searched); UI message says what still cannot be detected | src/history/mod.rs, JurisdictionPolicyPanel.tsx |
| #539 | test isolation: call_graph + entry_gate tests take ENV_LOCK (they raced OZONE_ZSEI_DATA_DIR users; intermittent amt_loop failure) | call_graph.rs, entry_gate.rs |
| #540 | span_out test follows the budget-derived fetch cap (budget_filled OR fetch_cap_hit) | span_out.rs |
| #541 | ozone-mcp: re-authentication also refreshes the body `session_token`; detects 200 + "Invalid session token" | tools/ozone-mcp/server.mjs |
| #542 | new integration test: dispatch sends x-oz-call only when registered with a token; new unit test for prompt-binary clearance | tests/remote_dispatch.rs, executor.rs |

## Batch 7 (2026-11-15, DR host on the real store)
| id | what | state |
|---|---|---|
| #543 (finding, not fixed) | `POST /config/set` RE-SERIALIZES the whole config.toml: drops every comment, reorders, materializes defaults ([k_algorithms], [jurisdiction], [web_search], [models.meta_fallback]…), non-atomically. Observed live when adding the MCP model: the operator's annotated file was rewritten (backup of the rewritten file: ~/ozone-backups/pre-surgery-2026-11-15/config.toml.after-set_config; original restored, the new [[models.available_models]] block appended by hand). Fallback order/free_only were preserved. Fix needed: patch-in-place (toml_edit) + atomic write (ties to #60/#61) | NOT fixed |
| #544 | add_model for a subscription (MCP/agent) model skips the paid-provider-name check (provider label "claude-code" was misread as a paid direct provider) | made, host rebuilt + restarted, verified: add_model accepted |
| ops | agent:claude-code registered via ozone_agent_offer; real local host (DR) running on the real store, P2P enabled (operator's config); MCP model added to config.toml (original file restored + block appended) | done |

## Batch 8 — methodology apply on the REAL local store (DR host), 2026-11-15
Ledger: docs/evidence/methodology-final/applied-local-2026-11-15.json; rollback files + before-copies under ~/ozone-backups/pre-surgery-2026-11-15/methodology-before{,-2,-3,-4}/; store backup taken before any write. Result: 49 of 58 drafts applied (41 creates, 8 updates); local methodology root children 16 → 57.
| id | finding / change |
|---|---|
| #545 (finding, NOT fixed) | the call-level jurisdiction review (pipeline-execute-review, RequireConfirmation matches) FAILS CLOSED: when every review model fails or is held ("review-failed / all review models returned unusable responses") the call is reported "blocked by the jurisdiction gate (review): a Block-action rule matched". Doctrine says a gate that cannot judge must AWAIT (durable awaiting item, retry with backoff), never fail closed or open. Four drafts hit it (child / "personal data" keyword matches): work-order-completion-is-final (11), history-chunked-verified-reversible (38), every-entry-point-names-its-credential (43), jurisdiction-per-instance-policy (45); draft 50 depends on 11 |
| #546 (made) | tools/methodology-from-prompts/apply.mjs silently dropped drafts whose status was "confirmed" (neither ready nor needs_confirm): drafts 14 and 26 were skipped without a word. Now applied and any unrecognised status is reported. Both applied (40183, 40184) |
| #547 (state) | 4 updates (28, 29, 41, 53) target EU-only methodologies ("Tune From Measured Metrics, Never Preemptive Caps", "Enforcement Actions Need Real Behavior, Not Just Labels", "Verify the Artifact, Not the Status" = EU container 30033) that the local DR store does not have (local had 16 methodologies, EU 95): the EU→local reconcile (diff, then import preserving ids so blueprint citations like m40126:r0 stay valid) is a prerequisite |
| ops | methodology #58 (meta self-surgery) is now an ACTIVE local methodology (40180); the rule gate will apply it to meta's own surgery |

## Batch 9 — methodology body-file collision: found live, fixed, 25 containers repaired (2026-11-15)
**What happened:** while the golden walk ran, the rule gate asked about methodologies whose names did not match their rules (e.g. "Model Routing Respects the Operator's Chain" listed tool-publication rules). Cause: `methodology_create` wrote the body to `methodologies_created/methodology_<unix SECONDS>_new.json`; every methodology created within the same second OVERWROTE the previous body. My methodology apply created several per second, so 12 body files were each shared by 2–4 containers and **25 applied methodologies held another methodology's rules**. (The collision is exactly what the methodology "Identifiers Come From the Store, Never From a Clock" forbids.) Disclosed here: this damage came from my apply run on the real store.
**Fixed:** (a) pipeline 12 now writes body files unique by construction — nanoseconds + pid + process counter, `create_new` (never overwrites), fsync (assets/pipelines/general/methodology_create/main.rs; rebuilt release); (b) `tools/methodology-final/repair_bodies.py` rebuilt each affected body from the final drafts (create payload + the update drafts applied to it, in ledger order) into a NEW unique file and repointed the container through the store's UpdateContainer (versioned); previous paths are in `docs/evidence/methodology-final/repair_bodies_ledger.json` (each repair reversible). Verified: all 45 methodology containers 40132+ now have a body whose name equals the container's, and no body path is shared (was 12 shared paths). Nothing was deleted.
| id | what |
|---|---|
| #569 | methodology body file naming collision — FIXED + 25 containers repaired |
| #570 | `apply.mjs` must verify each created methodology by reading its body back (name equals; path unique) BEFORE continuing — the "verify independently" rule would have caught this at the first collision |
| #571 | the walk's methodology synthesis (domain → methodology) also creates through pipeline 12 and is covered by the same fix; methodologies it created this session ("Version Control and History", "Data Integrity and Verification") verified intact |
| note | the live walk's first rule-gate/AMT answers were given while 25 methodology bodies were wrong; the golden walk must be re-run from the start after the repair |
