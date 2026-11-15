# EDIT RECONCILIATION (2026-11-15): every non-doc file changed since 6de00a4 (the last pre-surgery commit) mapped to its ledger id

31 files, 26 commits. Unmapped files: none. Ids #537–#541 are build-gate/test fixes that previously had no ledger row; they are added to EDITS_APPLIED_PREP.md in the same commit.

| file | ledger ids | commits touching it |
|---|---|---|
| CHECKLIST.md | pointer line (docs) | 5a6ccf1 af84f74 |
| assets/pipelines/general/context_aggregation/main.rs | #503 (coverage_score None); gate fix: struct/literal drift (#537) | 1d79c4e b438bac |
| assets/pipelines/general/task_manager/main.rs | #506 part (write_json_durable). Hooks removal REVERTED (net none) | b438bac |
| assets/pipelines/general/text_analysis/main.rs | #503 (similarity_score None); gate fix: duplicate/missing TextAnalysisOutput fields (#537) | 1d79c4e b438bac |
| assets/pipelines/general/zsei_write/main.rs | #504 | b438bac |
| assets/pipelines/modalities/code/main.rs | #316 | 1e81462 |
| assets/pipelines/modalities/math/main.rs | #313 (+ test updated verify:false) | 1e81462 |
| assets/pipelines/modalities/text/main.rs | #227 (slice), #523 part (catch_confetti x7) | c2dca99 3e9c92a |
| assets/pipelines/shared/ozone_serve.rs | #509, #510, #511, #512 part | b438bac |
| src/config/mod.rs | #530 (allow_subscription_models, is_subscription) | 777a8dd |
| src/context_mirror.rs | #110 | 3e9c92a |
| src/grpc/mod.rs | #93 part, #94, #513, #77 part, #509 (call_token field), #530 (policy split + apply toggles) | 777a8dd cb213c6 3e9c92a b438bac |
| src/history/mod.rs | #538 (erasure scan searches binary versions lossily) | 1d79c4e |
| src/lib.rs | #524 (prompt path guard), #530 (request flag) | 777a8dd c2dca99 |
| src/orchestrator/amt.rs | #415 part, #129, #108 part, #90, #522, #530 (literal) | 777a8dd c2dca99 cb213c6 e290c21 3e9c92a |
| src/orchestrator/call_graph.rs | #539 (test env isolation) | 1d79c4e |
| src/orchestrator/entry_gate.rs | #539 (test env isolation) | 1d79c4e |
| src/orchestrator/meta_loop.rs | #537 (borrow fix rotate_left), #129 (merge-on-write), #522 | 1d79c4e cb213c6 e290c21 |
| src/orchestrator/mod.rs | #90, #530 (request field) | 777a8dd 3e9c92a |
| src/orchestrator/span_out.rs | #540 (test follows budget-derived fetch cap) | 1d79c4e |
| src/orchestrator/stages.rs | #530 (subscription in availability + override checks) | 777a8dd |
| src/pipeline/executor.rs | #524 + clearance unit test | 02f5b72 c2dca99 |
| src/pipeline/remote.rs | #509 (call token map + header) | b438bac |
| tests/remote_dispatch.rs | #509 integration test | cc60bff |
| tools/gcal-mcp/server.mjs | #111 | 1e81462 |
| tools/ozone-mcp/server.mjs | #541 (session re-auth refreshes body token) | c2dca99 |
| tools/shared/guard.mjs | #95 | 146e4de |
| tools/zoom-mcp/server.mjs | #111 | 1e81462 |
| ui/src/components/JurisdictionPolicyPanel.tsx | #538 (binary versions message) | 1d79c4e |
| ui/src/components/SettingsPanel.tsx | #530 (toggle) | 777a8dd |
| ui/src/graphkit/GraphNativeWorkspace.tsx | #537 (null projectId typecheck fix) | 1d79c4e |

## Commits (oldest first)

- c5f7a19 CC: full-review findings 61-65 (context caps, AMT intent-phase failure skip, max_tokens caps, slug panic, tool-server sync, UI confidence writers), edits 107-112
- 31d07b4 CC: correct finding 62 max_tokens claim; fork A findings 66-77 (edits 113-133)
- 2ee0379 CC: fork B findings 66-79 (edits 213-231), fork index
- 084f141 CC: fork D findings (edits 413-425)
- e13b499 CC: fork C findings (edits 313-322), review index
- 0ef21fa CC: final-pass findings FP-1..5 (general/consciousness pipelines, UI pollers), edits 501-508
- af84f74 CC: live-surgery test plan, per-edit test rows (185), MCP-as-model matrix; checklist/guide pointers
- 5a6ccf1 CC: FP-6 assets/pipelines/shared review (unauth /execute, cred race), edits 509-512, plan/guide counts corrected
- b438bac CC: surgery-prep edits (parse-only): pipeline /execute call-token auth, 400 on bad JSON, 0600 cred, atomic zsei_write snapshots, durable task_manager writes, no fabricated scores, /consciousness/ route protection; docs for prerequisites and applied edits
- 3e9c92a CC: surgery-prep batch 2 (parse-only): exact-origin CORS, /ws Origin check, slug/slice panics, merge-back lock+no-empty-write, gap/review log safety
- 1e81462 CC: surgery-prep batch 3 (parse-only): code graph write errors, math proof honest verify, order-sync outage safety
- e290c21 CC: meta-loop merge-on-write for gap/review logs; surgery readiness doc (checked-by-reading list, blockers, decisions)
- cb213c6 CC: #77 scoped-credential destructive refusal, #522 pending side-file reconcile (parse-only)
- 1d79c4e CC: build gate fixes (compile): meta_loop borrow, context_aggregation/text_analysis breakage, GraphNativeWorkspace null, history erasure scan searches binary versions, test env isolation, span_out test follows budget-derived cap
- cc60bff CC: live run 01 evidence (build gate, live verification of edits, first real walk, defects exposed); call-token integration test
- ba7557e CC: confetti doctrine recorded (edit #523), live baseline capture
- c2dca99 CC: close the third-country hold gap (stale prompt binary refused, rebuilt), no-skip AMT intent phase (#108 part), confetti catch at 7 text-modality drop sites (#523 part), ozone-mcp session refresh after host restart
- 146e4de CC: #95 MCP loopback guard default ON + Origin/non-loopback Host refusal
- 02f5b72 CC: clearance unit test; live-run addendum, batch-5 edit ledger, readiness gates G0-G3, test rows
- d1e8abb CC: methodology draft 58 (meta self-surgery), design rows 525-529 (meta workspace, confetti as meta log)
- 6aff4b5 CC: live-surgery watcher (unified read-only timeline of all feeds with expected-behaviour flags)
- 9318fd4 CC: remove redundant live-surgery watcher — Ozone already exposes every internal feed (walk feed, call graph, held calls, work order, gaps) through ozone-mcp, and the walk calls the agent as a model
- ed3afdb CC: gate G0 passed locally (67 pipelines rebuilt, 0 failed); backup taken
- 777a8dd CC: subscription model class — MCP tool/agent as a model is neither free nor paid: own switch allow_subscription_models (default ON), selectable only; Settings toggle; also apply the previously ignored allow_paid_models/allow_subscription_models updates
- 4eb91e3 CC: capture audit — test rows for edits 513-531, results ledger by level reached, prerequisites §9 (DR instance, subscription class, methodology apply plan)
- f2545f5 CC: NOT-BUILT register — every identified, unbuilt item in one place (167 table edits, 7 partial, plus off-table edits, gates, unrun tests, unreviewed areas, open decisions)
