# Full state + everything left (2026-12-01 ~16:10 UTC)

**Sources swept:**
- CHECKLIST.md (45 unchecked lines);
- `NOT_BUILT_REGISTER.md` (A–U);
- `REMAINING_2026-12-01.md`;
- `ALL_REMAINING_WORK_2026-11-26.md`;
- `MASTER_REMAINING_WORK_GUIDE.md`;
- `REMAINING_EDITS_LEDGER_K1_K22`;
- `VOICE_Y1_Y16` ledger;
- `DESIGNED_NOT_BUILT_REGISTRY.md`;
- `UI_UX_FORK_PLAN.md`;
- `CALL_SITE_EXPANSION_REVIEW` §A;
- `SUPERSEDED_CODE_REGISTER`;
- the text reviews of today.

**Operator rule for this phase (2026-12-01):** every design becomes code; EDIT ONLY (no build, no test); every edit captured.

**Levels:** LIVE = verified on the running host · TESTED = unit tests pass · EDITED = code changed, not compiled · DESIGNED = written, no code · DECIDE = the operator's call.

## 1. Done and LIVE today (W3–W5)
- O1 arena fragmentation (MALLOC_ARENA_MAX=2)
- S1 vault label guard + delete-id
- S5 / file_link containers (6 files)
- S11 / S11b / S11c BitNet format + stop (both routes)
- T2 rejected candidates kept for review
- T5 / T5b votes skip the proposer
- T6 voice votes captured
- T7 no amt-loop walks
- T3 .gml → graph tool network (reader verified; graph after its job)
- T4 failed vote re-asked (live since W5, 15:28 UTC; first live retry pending)
- T1 no time kill (live since W4)

## 2. To BUILD now (designed or decided; EDIT ONLY in this phase)
| # | Item | Source | Notes |
|---|---|---|---|
| E1 | Path 1 gap coverage: spans outside accepted paragraphs still get sentences | S22 4a | text |
| E2 | T1b resume from progress: per-chunk checkpoint, a resume skips completed chunks | T1b, S22 4d | text (+ graph-on-link passes nothing new) |
| E3 | Text Path 3 combined default (sentences first; adaptive call shape; boundaries = surface + graph evidence, vote only when weak; format-aware record units; T4 / T2 / T5; checkpoint; both carries) | U1′ design doc | text; Paths 1 / 2 kept selectable for testing |
| E4 | model-class routing wired (an executor model / path for linked files) | S22 4b | text + graph-on-link payload |
| E5 | S17 keyword_validate through /model/call (meta chain) + PAUSE the loop on a missing key | S17 | keyword_settle.rs / keyword_model |
| E6 | S21 a tool-call-only model is kept out of plain-text chains (catalog capability check) | S21 | orchestrator chain build |
| E7 | S18 verify the card_number holds, then detector refinement (Luhn / format) | S18 | jurisdiction policy detector |
| E8 | T8 / S13 two status indicators: host destination record + status field + keep-warm URL classification + StatusBar split | S13, S12 | host + UI |
| E9 | U4 windows audit + edits: every model call site (19 modality llm_zero_shot, host loops, MCP / tools that traverse context) chunks to the reading model's window | U4 | all pipelines / tools |
| E10 | Register §Q: 18 designed call sites (55, 57, 60, 62, 64, 63, 40, 41, 39, 42, 43, 45, 46, 47, 48, 51, 53, 59) | §Q | per modality |
| E11 | Vault item (b): chain calls read provider keys from the vault when unlocked (config.toml kept) | DESIGNED_NOT_BUILT §5 | host |
| E12 | UI: AMT GRAFTS shown (merge-back is live in the backend; the UI shows forks via ForkLineageView / C9 but NO graft: "graft" appears nowhere in ui/src) | grafts vs forks review §3 | ui |
| E13 | UI plan open rows: E2 Decision Review panel, E4 failure / ReviewPending highlighting, E5 model-switch timeline (D2 3D Fabric = optional stretch; B15 dropped) | UI_UX_FORK_PLAN | ui |
| E14 | UI: today's new data surfaced: review store (rejected candidates), voice confirmation votes, vote retries (T4), stalls (T1), work-order checklists per file | today | ui |
| E15 | Methodology gaps (doctrines without a methodology): no self-reported confidence; never cap training data / no letter-to-sound; privacy routes | S16 | via the meta loop (not hand-written) |

## 3. Grafting vs forks (review requested 2026-12-01)
- **Forks (Continuation):**
  - every later AMT generation for a project is an island with ForkOf / ContinuedBy edges + `amt-fork-of:<prior>`;
  - route `Continuation` (AMT_EXPANSION.md);
  - UI: ForkLineageView (D4) + the lineage overlay (C9) + AmtActivitySection (H4), all built.
- **Grafts (merge-back):**
  - `merge_back_to_main` grafts a fork's verified branches into the project's main AMT (content-match dedup, process-wide lock, durable write);
  - LIVE (LIVING_GRAPH_STATUS 2026-09-21);
  - the "v2, next" labels in AMT_EXPANSION.md / STATE_CAPTURE.md are STALE;
  - UI: NONE.
- **Work-order graft:** an AMT re-expansion task hangs under the walk that produced that AMT (amt_loop.rs). UI: shown inside the work-order tree only if the tree view renders `parent_task_id` (to verify).
- **Gap (E12):** the UI shows that a fork EXISTS but not what it GRAFTED back (which branches, when, from which fork). Design: a graft event (container, fork id, grafted branch ids, ts) recorded on merge-back + rendered on the main AMT in the lineage view.
- **"Forks" in the CC sense** (agent fork reports, FINDINGS_FORK_* / FORK_*_EDITS under evidence/full-review) are review records, not graph structure; their edits are in EDIT_RECONCILIATION.md / ALL_EDITS.md (no open UI need).

## 4. To VERIFY (built earlier, status not re-checked this session)
- CHECKLIST L204–L210 jurisdiction phase 3 (marked parse-only on 11-26/27): inventory, check_outbound_to_endpoint at mcp.rs / pipeline, prompt jurisdiction_clearance, /jurisdiction/ PROTECTED, P2P body scan, region IP lookup switch, tools/bridges inventory.
- CHECKLIST 191–198: model_used routed name, switch notification, fallback escalation, a second methodology, interrupted-task resumability, BitNet speed (now ~10 s per vote, S11b), openrouter/free end to end.
- 7910–7913: pipeline DECIDE rows, superseded general pipelines port (§8.2), context-flow plan, the 11-26 consolidated list.
- UI audit leftovers (CHECKLIST 395–398): App.css duplicate selectors, plan file retire, StatusBar contribution placeholders, unaudited views.

## 5. To DECIDE (operator)
- S20 concurrent votes on a local voter (sequential vs keep-warm server)
- Path 3 design confirmation (E3)
- P9 (decided T9) / live training (decided OFF, T10)
- IMU csv column map (T11, data)
- L210 bridges A / B / C

## 6. To TEST later (no tests in this phase)
- MASTER_TEST_GUIDE §29 (all pipelines on real files + all flows + monitoring)
- PIPELINE_TESTS_NEEDED (still-needed list)
- the Path 1 vs Path 2 test plan (Path 3 design §4)
- T4's first live retry
- re-judging the review store

## 7. Data / runs (later)
- Remaining real files: 6 repaired (DNA, chemistry, geo, 3D, CAD, robot) + karate.gml queued behind the transcript
- Voice Box P1–P11 run order
- EEG download walk + batches 2+ via web_search → link → download_check
- Results display + the narrated presentation (after the content checks)
