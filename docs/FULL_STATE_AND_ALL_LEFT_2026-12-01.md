# Full state + everything left (2026-12-01 ~16:10 UTC)

> ## CURRENT STATE (authoritative; written 2026-12-01 after the currency review) — sections §1–§7 below are the original sweep and §8–§15 are dated updates; where they disagree, THIS block and `MASTER_OPEN_ITEMS_2026-12-01.md` win.
> - **Rule in force:** EDIT / CAPTURE ONLY — nothing compiled, nothing tested. "EDITED" never means "works".
> - **Done (EDITED, committed; `EDIT_MANIFEST_2026-12-01.md`: 85+ commits, no file missing or empty):** E1 E2 E3 (Path 3, corrected) E4 E5 E7 E8 E9 (+ host spans) E10 (18 judge sites) E11 E12 E13 E14 E15; tool-selection judge + proposal; branch coverage; graph-first methodology gather; step-time capability identification; text graph structure (paragraphs, hierarchy, order, grammar, coreference, modality refs) + validated cross-sentence relations; the no-caps pass; relationship-gap completion (`graph_derive`, reserved / to_emit_next ledger); decisions S20 / compliance backoff.
> - **Relationship ledger (checked by `tools/relationship_audit`):** 670 declared = 445 emitted + 121 reserved with a reason + 7 derived by rule + 97 `to_emit_next` (one bucket each, 0 silent).
> - **Left:** the 97 `to_emit_next` types (data the builders do not expose yet); spec §8 code designs (DataFlowGraph, DesignPattern, ArchitecturalLayer, quality metrics, package classification); Phase 4 paragraph confirmation (Path 3); grammar-edge judgement; far cross-sentence pairs; traversal-derived entities / topics; typed cross-modal relations; learners for the new hit kinds; 3D streaming readers; per-modality UI renderers + J16 UI; the verify list; **build + tests** (§8.5, MASTER_TEST_GUIDE §30).
> - **Closed / decided:** E3 / E4 / E15 (built); S20; compliance T4 backoff; judge volume; graph-tool routes; L210; T11.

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

---

# §8. FULL STATE UPDATE — end of the 2026-12-01 edit phase (CC, additive; ~commits 50801a1 → 14ea303)

**Rule in force:** EDIT ONLY (no build, no test). Every item below is **EDITED (not compiled)** unless it says LIVE / TESTED.

## 8.1 Done this phase (EDITED)
| # | What | Commits |
|---|---|---|
| E1 | Path 1 gap coverage | 2d9e53a |
| E2 | per-chunk checkpoints, resume | 2d9e53a |
| E5 | keyword_validate via the meta chain + pause on a missing key | a0052d2 |
| E7 | card detector: layout + network prefix (+ test) | bb732fe |
| E8 | PRIVACY indicator (src/privacy.rs, /privacy/status, PrivacyChip) separate from the P2P chip ("No peers"); keep-warm URL classified | 50801a1 |
| E11 | vault keys for chain calls: satisfied by existing code (no edit) | 2418137 |
| E12 | AMT graft provenance (metadata + amt/grafts.jsonl + GET /amt/grafts) + grafts in ForkLineageView | 1cff9cb |
| E13 | UI plan E2/E4/E5: found already built (stale boxes) | 15e14fc |
| E14 | Review store tab (rejected candidates + unparsed replies) + stall and vote-retry capture rows + GET /capture/stalls-and-retries | 15e14fc, 5d880c9 |
| E9 | windows / chunks per site (text windowing kept text-only), see `WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md` §1–§10 | 970d351 → 299c9fe |
| E10 | all 18 §Q call sites built (`shared/judge.rs`, `shared/model_call.rs`), host payloads set `judge` | 5fe2643 → 14ea303 |

**E9 contents:**
- OZONE_READING_WINDOW (smallest chain window);
- window_batch.rs;
- 15 `.take(N)` cuts → batches;
- relation sites → windows_for;
- geo / CAD all-pairs plan (non-recursive);
- IMU / BCI time-series carry + keyed answers;
- sound group join + representatives pass;
- biology enrichment yes/no + query chunking;
- 23 per-field cuts classified (13 removed);
- **host spans:**
  - consciousness gate (asymmetric merge);
  - compliance;
  - simulation (merge, lowest feasibility);
  - rule gate (intersection across spans);
  - blueprint (per branch span);
  - previous step outputs newest-first;
  - oversize AMT chunks re-chunked;
  - request never cut.

**E10 contents:** the 18 sites 39, 40, 41, 42, 43, 45, 46, 47, 48, 51, 53, 55, 57, 59, 60, 62, 63, 64.

## 8.2 Findings made during the phase (all captured in the register / review docs)
- **FABRICATED values removed:**
  - biology `enrichment_fdr = 1 − model score`;
  - BCI cognitive defaults 0.5 / 0.5 / 0.2;
  - geocode `importance` (0.5 default, 1.0 hard-coded);
  - hyperspectral absorption depth / width / symmetry defaults (absorption is now MEASURED natively, `measure_absorption_features`, + test);
  - simulation feasibility default "medium" → "unstated".
- **INVENTED failure labels removed** (now Option + an honest "unclassified" text, no keyword):
  - 3D "Generic";
  - CAD "General_Purpose";
  - control "Control system";
  - depth "Unknown";
  - kinematics "Custom";
  - hyperspectral "Unknown".
- **Positional-answer misalignment:** IMU classify_motion assigned classes by position (a short reply shifted every later window). Now keyed by window index.
- **Trim on the wrong end:** previous step outputs were trimmed from the NEWEST end.
- **Silent cuts:** 15 `.take(N)` item cuts in model prompts; text cut at 2000 chars in geospatial place extraction; 20-sample spectrum in hyperspectral.
- **Unwired code:**
  - geospatial `extract_place_references_from_text_llm` has no caller (G-UNWIRED-PLACEREF);
  - BCI `estimate_cognitive_states_llm` has no caller (marked LEGACY).
- **Missing tool:** a geocoder (LLM geocoding = recalled coordinates, not measurement): G-GEOCODER, to the tool-creation closure.
- **Data gaps:**
  - pathway gene membership not on biology nodes (no real enrichment statistic yet);
  - labelled cognitive-state data (§A 46 verdicts are UNVALIDATED).
- **Doctrine tension noted, not changed:** the compliance check gives up after 2 retries (outcome "unjudged", surfaced loudly; the step is not blocked). Candidate: T4-style backoff instead (operator).
- **Legacy:** `text/structure.rs` + `graph-mcp text_legacy.py` co-occurrence = comparison only (§A 55 labelled there).

## 8.3 Still LEFT to build (designs exist)
1. **E3:** text Path 3 (combined default; TEXT_PATH3_COMBINED_DESIGN). Paths 1 / 2 stay selectable for testing.
2. **E4:** model-class routing wired (executor model / path for linked files).
3. **E15:** methodology gaps (no self-reported confidence; never cap training data / no letter-to-sound; privacy routes), through the meta loop.
4. **E9 leftovers:**
   - text `analyze_sentiment` reads the first 2000 chars (text-specific; Path 3 work);
   - tool_results stays a recorded trim (design option: tool output → graph + span-out);
   - methodology / pool context blocks stay recorded trims.
5. **E10 leftovers:**
   - callers that should set `judge`: audio AnalyzeMusic, thermal ComputeTileZones, biology ReadRegulatoryNetwork, haptic ClassifyTexture, IMU CreateGraph, BCI claims, eeg SignalWindows, CAD ReadKicadPcb (not on the link route today);
   - wire geospatial place references;
   - the geocoder tool;
   - the two data gaps.
6. **§4 verify list** (earlier parse-only items: jurisdiction phase 3 L204–L210, CHECKLIST 191–198, UI audit leftovers).

## 8.4 To DECIDE (operator)
- S20 concurrent votes on a local voter;
- Path 3 design confirmation;
- IMU csv column map (T11);
- L210 bridges A / B / C;
- compliance retry → T4 backoff?;
- judge volume: every host-route file now runs strength-N votes for borderline / ambiguous / nominated items (quota economics);
- whether the graph-tool routes should also get model access for judging.

## 8.5 To BUILD + TEST (when the operator says build)
- **Host:** check + tests (new tests in privacy.rs, k_validation, E7).
- **Crates touched** (each needs a build + its tests):
  - text, prompt;
  - CAD, eeg, audio, thermal, biology, chemistry, hyperspectral, haptic, IMU, BCI, geospatial, sound, control, 3D, network, kinematics, proteomics, electromagnetic, depth;
  - file_link.
- **New tests written:**
  - window_batch (3);
  - absorption gaussian;
  - all_pairs_plan;
  - privacy (2).
- **Live:** T4 first retry, the privacy chip, the Review store tab, grafts after a merge-back, the gate in spans on a large AMT, one judged file per E10 site (MASTER_TEST_GUIDE §30).

---

# §9. DECISIONS (CC decided on the operator's "you decide", 2026-12-01) + what was built from them (EDITED, not compiled)
| Open item | Decision | State |
|---|---|---|
| S20 concurrent votes on a local voter | One local CLI inference per model file at a time (lock in the prompt pipeline; votes queue). Concurrent votes stay concurrent for remote models, agents and a keep-warm server. | EDITED (`local_cli_lock`, prompt/main.rs) |
| Compliance retry | T4 behaviour: re-ask with backoff (5 s → 60 s), never given up or counted. | EDITED (stages.rs) |
| Path 3 (E3) | Build it as the default; Paths 1 / 2 stay selectable for testing. | NOT YET BUILT |
| E4 model-class routing, E15 methodology gaps | Build. | NOT YET BUILT |
| Judge volume | Keep judging on the host route; no quota gating (the no-quota doctrine). | decided, nothing to build |
| Graph-tool routes judging | No model access there; they emit labelled nominations; judgement is the host route. | decided |
| L210 bridges A / B / C | Already resolved 2026-11-12 (console retired, folded into the host; A/B/C superseded). Stale open item. | closed |
| T11 IMU csv | Already decided (text unless a column map is declared with the file). | closed |

**No work lost (audited):** the git tree is clean, every edit's marker is present in the code, and the only zero-byte files are package / lock markers.

**Left:** E3 Path 3, E4 routing, E15, the §8.3 leftovers (judge callers, place-reference wiring, geocoder tool, text sentiment), the verify list, then build + tests (§8.5).

---

# §10. Update after the decisions (2026-12-01, EDITED, not compiled)
- **E3 text Path 3 — built as the default:** see TEXT_PATH3_COMBINED_DESIGN §5. Layout-nominated paragraphs, sentences first, no per-paragraph votes, cross-chunk carry. Open: the layout-vs-graph disagreement vote.
- **E4 model-class routing — closed by Path 3:** the host's Auto no longer splits SLM → Path 2 / LLM → Path 1; graph-on-link jobs get Path 3 by default.
- **E15 methodology gaps — recorded for the meta loop:** `seed_doctrine_methodology_gaps` (once, marker-guarded, at boot) records three gaps — no self-reported confidence; never cap training data + no letter-to-sound; privacy routes. The meta loop drafts the methodologies (never hand-written).
- **Decisions built:** S20 local-CLI lock; compliance T4 backoff (§9).

**Left now:**
- the Path 3 disagreement vote (after the Path 1 / 2 / 3 comparison runs);
- E9 / E10 leftovers (§8.3): judge callers on non-link actions, place-reference wiring, geocoder tool, text sentiment cut, tool_results trim;
- the §4 verify list;
- **build + tests** (§8.5, plus: text Path 3 — one-utterance-per-line file vs a prose file, a no-blank-line file, a multi-chunk file with an open paragraph at a chunk edge).

---

# §11. OPERATOR REVIEW — Path 3 + methodology / tool / blueprint review (2026-12-01, EDITED, not compiled)

## 11.1 Path 3 — what was wrong and what it is now
The operator asked "is that really the Path 3 we had … why a dumb identifier?". **The first build (c1dd7b1) was wrong:** blank lines were accepted as paragraphs with no judgement (a static rule standing in for a judgement), and only Path 1's listing call was reused — unchecked corrections, a silent EMPTY list when the call failed. The weaknesses of both paths, not the strengths.
**Now (`process_chunk_path3`, commit 4dfeb2d), from the design §3:**
- sentences first, every byte covered: verbatim guard, gap re-listing (2 rounds), uncovered text kept as its own unit + a review-store row, empty listing re-asked 3× (Path 2 + the E1 coverage);
- corrections validated on the meaning axis, the ORIGINAL kept when it fails (Path 2's strength; Path 1 kept the unchecked correction);
- paragraph boundaries: the layout NOMINATES, a zero-shot call site `text_paragraph_boundaries` PROPOSES independently, agreement stands, disagreement is settled by a strength-N vote (never a static decision);
- the carry contract of Path 1; the whole-chunk clean as a reading aid only.
Details + per-item table: TEXT_PATH3_COMBINED_DESIGN §5.

## 11.2 Review of the other creation / selection systems
| System | Finding | Action |
|---|---|---|
| **Methodology selection** (stage 3: `gather_methodologies`) | Already per design: keyword search + graph reach NOMINATE; a strength-N asymmetric relevance vote judges; floor judged too. The floor `request_terms::floor_selection` is a word-overlap static but its output is judged. | none |
| **Tool selection** (`tool_routing::select_tools`, `choose_provider_tools`) | Word overlap with the step text DECIDED which tools to call (≥ half the best score; ties kept; none = fail). A static standing in for a judgement. | **EDITED:** overlap only nominates; each nominee judged strength-N yes/no "does this tool serve this step?" (`judge_tool_serves_step`, installed from the orchestrator executor); recorded as `tool_selection` judgments; provider tools all-NO = honest step failure |
| **Blueprint creation** (stage 6) | The "deterministic branch-reconciliation pass" that comments in stages.rs and walk_expansion.rs refer to NO LONGER EXISTS (removed in an earlier commit): a multi-intent AMT could get a plan that answers one intent. | **EDITED:** `ensure_branch_coverage`: per top-level branch, strength-N "does at least one step carry this branch?"; uncovered (N consecutive NOs) → appended `Address: <branch>` step (same shape as expand_walk); runs before the rule gate |
| Blueprint pipeline coercion / model_override whitelist | Static, security-driven (consciousness pipelines stripped, executable fields stripped, non-9 coerced to 9): correct as statics. | none |
| **Tool creation** (`tool_creation.rs`, `close_capability_gaps`) | Necessity vote (strength-N) → spec draft parsed for real → name-collision check → privacy check before publish. Per design. | none |
| **Methodology creation** (meta loop) | Drafted by the meta loop from recorded gaps; refinement / review votes via the shared vote primitive; E15 now seeds the doctrine gaps. | none |
| **MCP** (`mcp.rs`, provider graph, registry) | Registry-backed; providers by methodology binding, search = fallback; HTTP / agent transports gated by the per-step gate + jurisdiction. `provider_graph.rs:122` shows the first 8 capabilities of a provider in a prompt line (a per-line cut). | recorded: per-line cut kept (a display summary of a provider; its full capability list is in the registry); revisit with the E9 per-field review |
| Tool SEARCH fallback with zero word overlap | A semantically right tool with no shared word is never nominated (static nomination misses it). | **OPEN:** a zero-shot "which registered tool fits this step?" proposal call site for the fallback (nominates; the same judgement then confirms) |

## 11.3 Left (all edits, nothing built)
- the Path 3 comparison runs + Phase 4 confirm / merge of paragraphs for Path 3;
- tool-search proposal call site (11.2 last row);
- E9 / E10 leftovers (§8.3);
- the §4 verify list;
- build + tests (§8.5), now also: Path 3 (one-utterance-per-line file, prose file, no-blank-line file, multi-chunk open paragraph; compare calls / bytes covered vs Paths 1 / 2); a multi-intent request (branch coverage appends an Address step); a step whose tool nominee is judged NO.

**§11.2 last row CLOSED (EDITED):** `propose_tools_for_step` — when no tool survives word overlap + judgement, one zero-shot call (`tool_search_proposal`, captured) proposes tools by meaning from the registered HTTP tools; each proposal passes the same strength-N judgement before it is called. Left now: Path 3 comparison runs + Phase 4 confirm / merge; E9 / E10 leftovers (§8.3); the §4 verify list; build + tests.

---

# §12. Operator review round 3 (2026-12-01, EDITED, not compiled)
1. **Methodology gather is GRAPH FIRST, keyword second** (mod.rs `gather_methodologies`): a span-out along the run's captured graphs (attached files, prompt modality / chunk graphs, project, workspace) reaches Methodology containers by edges; keyword search adds what it missed; the union (graph first) goes to the edge widening and the relevance judgement. It was keyword first, with graph reach only expanding from keyword hits. Provenance recorded per candidate (`graph-span-out` / `keyword-search`).
2. **Capabilities identified during the run:** `identify_step_capability_gaps` runs before EVERY step: one captured zero-shot call names what the step needs that no registered tool / provider / gathered methodology provides; each goes through `close_capability_gaps` (registered-provider identity check, strength-N necessity vote, methodology drafted on the spot, tool created on the identified need, privacy check) before the step runs. An unreadable proposal pauses the step.
3. **Text grammar + relationships review** (`TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW_2026-12-01.md`): paragraph nodes + hierarchy + section nesting; Follows / Precedes; Coreferences; ModalityReference; GrammarVerb / GrammarModifier + SubjectOf / ObjectOf / ModifiedBy; cross-sentence relations validated with window-derived reach (no fixed 8, no invented defaults); the invented "Performs" default removed; UI renderers added. Registry addendum written.
4. **Multi-tool / multi-methodology in the orchestrator:** verified (steps carry `methodology_ids` + `rule_refs` from several methodologies; tool selection returns several; provider steps call every chosen tool; closure creates one methodology + tool per gap).

**Left:** grammar-edge judgement; far cross-sentence pairs by graph nomination; traversal-derived entities / topics; Phase 4 paragraph confirm; Path 1 / 2 / 3 comparison runs; E9 / E10 leftovers (§8.3); the §4 verify list; build + tests (§8.5 + the text-graph tests in the review doc §1/§6, graph-first gather with a project that has methodology edges, a step whose needed capability is missing).

---

# §13. Per-modality relationship capture (2026-12-01)
Captured in full in `MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md`: the 177 unreserved declared-but-never-emitted relationship types per modality (class + reach), the J1–J16 status re-verified, the spec §8 / §26 code-analysis designs that were never built, and the document inventory. Nothing built from it yet (capture only, as instructed).

---

# §14. No-caps / span-out / fan-out / search / hits capture (2026-12-01)
Full record: `WINDOWS_SPANOUT_FANOUT_SEARCH_HITS_AND_CAPS_2026-12-01.md` (mechanics, edits, the cap inventory with verdicts, what is left). Edited: span-out floor, pipeline-side judgement hits, geometry / keyframe / harmonic / chemistry caps, network resilience as real measurements.

---

# §15. Full capture pass (2026-12-01)
Integrity: `EDIT_MANIFEST_2026-12-01.md` — 85 commits, 89 files, none missing, none empty, tree clean. Gaps: `MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md` (177, per-type proposals). Windows / call sites / thresholds / matrix / expansion rows: `WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md`. One index of everything open: `MASTER_OPEN_ITEMS_2026-12-01.md`.

---
## §16. FULL STATE SNAPSHOT — end of third pass (2026-12-01, HEAD 9a210c8); additive, supersedes nothing above

**Phase rule:** EDIT / CAPTURE ONLY. Nothing compiled, nothing tested. Level of every item below = EDITED unless stated; parse-only (rustfmt) clean on all changed Rust files; UI `tsc --noEmit` exit 0; ledger check 0 silent / 0 duplicate / 0 unreasoned. Commits since 2026-12-01 00:00: 97.

### 16.1 FINALIZED (decided, no open question)
Reading window = smallest in chain · text windowing is text-specific (per-site review) · no caps, chunk instead · no fallbacks (pause/retry) · never kill for time · judgements = strength-N yes/no with real evidence, static rules only nominate/measure · legacy kept until transferred · Path 3 default (corrected) · S20 local-CLI lock · compliance T4 backoff · judge volume kept, no quota gating · graph-tool routes label nominations · L210 + T11 closed · "Local Only" = privacy, separate from P2P chip.

### 16.2 BUILT = EDITED (awaiting build + test)
E1–E15 (privacy chip, graft provenance, gate/compliance/simulation/blueprint spans, tool judging + proposal, capability-gap identification, graph-first gather, Path 3, E10 judgement sites in ~25 modality crates, derivation engine + rules + /graph/derive, no-caps pass), relationship ledger + ratchet, text grammar structure + validated cross-sentence relations, sentiment over whole text, **this pass:** cross-modal link payload fix (`link_action_for`) + typed container relations; grammar-edge strength-N vote; far cross-sentence pairs by shared entity; `GET /capture/judgment-rollup` + Review-store tab.

### 16.3 DESIGNED, NOT BUILT (each has a design; none dropped)
- Spec §8 code designs: DataFlowGraph, TypeDependency beyond Extends/Implements, DesignPattern, ArchitecturalLayer, QualityMetrics (all but cyclomatic), PackageRelationType manifest classification + PackageUsageAnalysis.
- Phase 4 paragraph confirm/merge from graph evidence (Path 3) · entities/topics by traversal · ContainedBy inverse · cross-chunk coreference merge.
- In-graph typed cross-modal edges (Describes*, TranscribedFrom, AppearsIn, Represents) + Lexeme-hub join beyond EEG/audio/text.
- Hits learners (priors per kind/subject from the rollup) · 3D streaming readers · recorded-trim host blocks decision · provider_graph 8-capability cut · voice take(60) / context_aggregation take(3).
- Per-modality UI renderers (non-text) · J16 UI · §27 UI connection display · J11 / J12 (14+ fixture dirs without a recorded graph).
- E10 leftovers: judge on non-link actions (AnalyzeMusic, ComputeTileZones, ReadRegulatoryNetwork, ClassifyTexture, BCI claims, SignalWindows, ReadKicadPcb), geospatial place-reference caller, geocoder tool, BCI labelled data, biology pathway gene membership.
- Screenshot→visual-ingest hook (DESIGNED_NOT_BUILT_REGISTRY §1 onward) and the rest of that registry (see its STATE NOTE for what is built).
- 18 call sites "NEEDS SITE" (register §Q) and per-modality threshold→judged-site rows (continue at 118).

### 16.4 LEFT TO DESIGN
- The 97 `to_emit_next` relationship types need builder/reader data first (reasons in the ledger); each is either derived by rule or moved to `reserved` with a reason once data exists.
- Learner design for the rollup (which kinds learn, how priors are applied without self-reported confidence).
- Which per-modality static thresholds become judged sites (image 48, proteomics 31, audio 29, IMU/control 19, eeg 17, geospatial/haptic 16, BCI/EM 14, 3D 13).
- Path 1/2/3 comparison protocol results (runs needed).

### 16.5 NOT RUN (gates)
Host build (-j1, memory cap), every crate in EDIT_MANIFEST, Rust tests (window_batch, absorption, privacy, graph_derive, ratchet), MASTER_TEST_GUIDE §30 live rows, EU sync (operator go only), push (operator go only).

### 16.6 Ledger map (where each lives)
NOT_BUILT_REGISTER (sections A–U, ~1030 lines) · MASTER_OPEN_ITEMS_2026-12-01 (single current list) · EDIT_MANIFEST_2026-12-01 · TEST_ROWS_PER_EDIT · ZERO_SHOT_CALL_REGISTRY §41–§44 · CALL_SITE_EXPANSION_REVIEW · reserved_edge_types.json (modality         declared emitted never
3D                     37      20    17
BCI                    22      12    10) · CHECKLIST.md (additive) · DESIGNED_NOT_BUILT_REGISTRY · older ledgers (K1–K22, V/W/X/Y voice, G1–G24, SALVAGE, SUPERSEDED) are history; their open rows are carried in NOT_BUILT_REGISTER §A–§U.

## §17. DECISION 2026-12-01 (operator: "you decide on all open") — hits learners
The judgment rollup (`/capture/judgment-rollup`) is observed counts. **Decided:** (1) a past yes/no rate NEVER skips, shortens or pre-answers a vote (a prior standing in for the judgement is a static rule; no-evidence = no removal; gates stay asymmetric); (2) the rollup feeds REVIEW ORDER (kinds / subjects with the most "no" and the most review-store rows are read first) and the TRAINING SET of a local classifier, which is only ever trained on the full graphed verdicts (no per-kind caps) and only consulted as a NOMINATOR after a declared held-out evaluation; (3) the keyword keeper stays the only kind the system learns from at run time until (2)'s evaluation exists. So the "learners" item is a build of (2) once real verdict volume exists — it needs live data, not more design.

## §18. Capture addendum (2026-12-01, after §16 / §17)
Since §16: built (EDITED) ContainedBy inverse, cross-chunk coreference merge, Phase 4 paragraph confirmation, radar `LocatedAt`, the code metrics / manifest / usage / type-dependency / judged layer + pattern set. Open lists are now complete in MASTER_OPEN_ITEMS §H (code) and §I (whole stretch); the register entry is §V. `to_emit_next` = 96.

## §19. DECISIONS 2026-12-01 (operator: "you decide on all open")
1. **In-graph typed cross-modal edges (MASTER_OPEN_ITEMS A4): the container relationship IS the cross-modal truth.** `src/cross_modal_index.rs` records the standing decision "one writer, zero drift": `context.relationships` on each container is the ONLY written truth and the cross-modal pair index is derived from it per read. An in-graph edge from a node of one modality's graph to a node of another's would be a SECOND writer of the same fact (and an edge `to_node` cannot address a node of another graph). So: the typed relation lives on the container pair (done: `link_action_for`, `References` / `ReferencedBy`, domain-typed 3D / CAD / kinematics links). What stays in-graph is the span-level pointer: the text `ModalityReference` node (span, modality, NO snippet) — to be given the TARGET GRAPH ID as a property once the cross-modal pass has linked it (a property on a node of the SAME graph, not an edge). That property write is the remaining small build; the typed `Describes*` / `TranscribedFrom` names are carried as the link's relationship name in the pass's `Custom` payload.
2. **Entities / topics by traversal (item B10):** traversal CANDIDATES (grammar subject / object texts by role counts, coreference chain canonical forms, hub nodes by Contains fan-out) are added as a SECOND NOMINATOR beside the model extraction (never replacing it — parallel search paths stay as training signal). A candidate becomes an entity only where (a) the extraction also names it (agreement), or (b) a strength-N yes/no with the sentence evidence confirms it; its TYPE comes from the existing extraction taxonomy via the same call (never invented, never defaulted). Build is open: it changes the Stage 1 keyword / entity path, so it is done with the Path 1 / 2 / 3 comparison runs in view.

## §20. Correction 2026-12-01 — diff-based `Refactors` uses the existing git / git-mcp
Operator: "diff based isn't that git mcp or git we have". Yes: `tools/git-mcp` (:3235; tools `history`, `diff`, `read_version`; MCP wrappers `ozone_history`, `ozone_history_diff`, `ozone_history_read`) over the shared history store (`src/history`: content-defined chunks, Myers line diff, nothing capped or pruned). So there is NO new diff nominator in the code pipeline: the caller reads the hunks from the history diff, pairs the removed block with the added block that replaced it, and sends the pairs to `JudgeRelations` (relation `Refactors`). Same rule everywhere: before proposing a nominator, check the tools registry (git-mcp, code-graph-mcp, code-mcp) for the capability.

## §21. Second "check the tools first" correction (2026-12-01)
The register claimed "the geocoder tool is missing". It is not: `tools/geospatial-mcp` (Nominatim / Overpass, port 3274, registered in `mcp_supervisor`). What was wrong was the pipeline: `Geocode` / `ReverseGeocode` prompted the model for coordinates (invented positions). Fixed: both call the tool via the host's metered `/mcp/call`; the place-reference extractor now has a caller. Rule restated: before recording a "missing tool", read `docs/TOOLS_REGISTRY.md` and `tools/`.

## §22. Snapshot after the autonomous continuation (2026-12-01, HEAD at commit time; additive)
BUILT (EDITED, nothing compiled): code pipeline — doc / test coverage, manifest + lockfile classification, package usage, type dependency (same file + cross-file via the xfile layer), judged layer / pattern, JudgeRelations / NominateAndJudge (chunked pieces) / JudgeProjectRelations + semantic sidecar + `/capture/code-relations` + UI panel, native Python (`pysyn` + `OZONE_CODE_PYTHON_NATIVE`) and Rust (`rustsyn` + `OZONE_CODE_RUST_NATIVE`) paths with data flow; text — grammar vote, far pairs, ContainedBy, coreference merge, Phase 4 paragraph confirm, entities + topics by traversal, `linked_graph_candidates`; host — cross-modal payloads, judge injection at the executor seam (`OZONE_JUDGE_INJECT`), `/zsei/stats`; geospatial — geocoding through geospatial-mcp, place-reference caller; no-caps fixes (voice loop, context_aggregation); UI — code / image / math renderers current, generic emitted-edge renderer (generated JSON), ZSEI status item.
DECIDED: hits learners never pre-answer a vote; container pair = cross-modal truth; keywords by traversal not a build; host recorded-trim blocks stay context; image + video are measurement (static); App.css left alone (visual gate).
NEEDS A BUILD / LIVE RUN (cannot be finished by editing): both parity runs (native Python vs `code_worker.py`; native Rust vs regex), all new unit tests, Path 1 / 2 / 3 comparison runs, J12 recorded graphs, the 3D streaming readers (a real design: per-format span ingestion), live verification of every EDITED item.
NEEDS EXTRACTOR CARRIAGE: the 95 `to_emit_next` relationship types (TO_EMIT_NEXT_TRIAGE).
NEEDS A DECISION OF YOURS: automatic trigger for `JudgeProjectRelations` (cost); a whole-pair verdict from piece edges; flipping the two native-path defaults after parity.

## §23. Operator answers 2026-12-01 ("sure run it automatically, and for others you decide")
1. **Automatic `JudgeProjectRelations`: YES — built** (code_relations.rs; coalesced, fingerprint-reused, SimilarTo only, `OZONE_CODE_RELATIONS_AUTO=0` to stop).
2. **Whole-pair verdict from piece edges: NO.** Decided: piece edges stay piece-level. A "pair is similar because some pieces are" rule would be an invented aggregation (which share of pieces? which pieces?); the judged unit is what the model actually saw. Consumers that need a pair-level statement can ask `JudgeRelations` on the two whole sources chunked by the caller's own policy.
3. **Native-path defaults (Python / Rust): stay OFF until measured, but the measuring is automatic** — `OZONE_CODE_PARITY=1` makes Analyze run BOTH paths for Python / Rust files and append the differences (function / class / import name sets) to `zsei_data/code_parity.jsonl`; the defaults flip when that log shows the native path agreeing or differing only where it is the exact one. (Flipping blind, uncompiled, would replace a working path with an unproven one.)

## §24. 2026-12-02 — native readers (EDITED, nothing compiled). Restart check first: tree clean, fsck quiet, no truncated files.
Built: biology KGML pathway reader; network readers (ip route, iptables-save, lldpctl keyvalue, resolv.conf, ip tunnel); DNA GFF3; proteomics interaction lists; URDF transmissions; glTF skins + animation channels. Relationship ledger: 468 emitted / 121 reserved / 7 derived / **74 to_emit_next** (was 95). Every edge comes from a row the file states; unreadable or unmodelled rows are listed in the result.
NOT WIRED: the new reader actions (`ReadKgml`, `ReadNetworkConfig`, `ReadGff`, `ReadInteractions`) run only via `POST /pipeline/execute`; linking such a file does not call them (`.gff` routes as text today; `.kgml` / `.sif` have no route; network dumps have no distinctive extension). Changing the file route table is the extension re-routing decision.
STILL OPEN of the 74: need data no simple format states (judged / measured relations: CollidesWith, ReflectsFrom, CommunicatesWith, CorrelatesWith, HomologousTo …) or heavier readers (CAD mates / GD&T, radar / sonar processing, thermal flux needing material constants).
