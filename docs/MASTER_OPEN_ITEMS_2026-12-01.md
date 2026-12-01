# MASTER OPEN ITEMS — the one current list (rewritten 2026-12-01 after the currency review; supersedes the earlier layered version)
Rule in force: EDIT / CAPTURE ONLY (no build, no test). Landed: `EDIT_MANIFEST_2026-12-01.md` (85+ commits; none missing, none empty). Counts below are from `tools/relationship_audit` over `reserved_edge_types.json`.

## A. Relationships per modality and cross-modality
1. **96 types in `to_emit_next`** (radar LocatedAt built 2026-12-01; ledger now 446 emitted) (with `to_emit_next_reasons`: the data each needs): derive when the builder / reader exposes it, else move to `reserved` WITH the reason. Ledger: 670 declared = 445 emitted + 121 reserved + 7 derived by rule + 97 next. Per-type proposals: `MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md`.
2. The Rust **ratchet test** (J1) that fails when a declared type is in no bucket (the audit script already reports 0 silent today).
3. **Spec §8 code designs** not built: DataFlowGraph, TypeDependency (BUILT 2026-12-01 same-file: parameter / return type names → References edge with role; cross-file needs the project type index), DesignPattern + ArchitecturalLayer BUILT 2026-12-01 as judged sites (name / path nominates, strength-N yes/no judges; `CreateGraph.judge`; first model call in the code pipeline), QualityMetrics (documentation_coverage BUILT 2026-12-01 as a measured file+function property; test_coverage BUILT 2026-12-01 as a structural share from the Tests edges, not line coverage), PackageRelationType manifest classification BUILT 2026-12-01 (`dependency_kind` on DependsOn from Cargo.toml / package.json / requirements.txt; transitive needs a lockfile reader) + PackageUsageAnalysis BUILT 2026-12-01 as `imported_items` with measured call counts on the DependsOn edge (non-call uses / aliases not counted). (Built: `DependsOn`, `Tests`, call-graph fan-in / out / recursion.)
4. **Typed cross-modal relations**: CONTAINER-level links are now fixed and typed (`link_action_for`; text ↔ modality `References` / `ReferencedBy`; 3D / CAD / kinematics domain-typed links) — see the register entry "CROSS-MODAL LINK BUG". STILL OPEN: in-graph typed edges (`Describes*`, `TranscribedFrom`, `AppearsIn`, `Represents`) between the two graphs and the Lexeme-hub join beyond EEG / audio / text.
5. J-ledger leftovers: **J11** (EEG band-power Measure partly), **J12** (a real recorded graph per modality; 14 fixture dirs without one), **J16 UI**.
6. Per-modality **UI renderers** for newly emitted types (text done).

## B. Text
7. ~~Phase 4 confirm / merge of paragraphs~~ BUILT 2026-12-01 (graph-tied adjacent paragraphs nominated, strength-N vote, merge or review row `paragraph_merge`; within a chunk).
8. ~~Strength-N judgement of the grammar edges~~ BUILT (2026-12-01; `OZONE_TEXT_GRAMMAR_EDGE_VOTES`, default on).
9. ~~Far cross-sentence pairs~~ BUILT (2026-12-01: shared-entity nomination beyond the reach, same validation).
10. Entities / topics / keywords **by traversal** of the grammar graph (the guide) vs the current separate extraction — decision + build.
11. ~~`ContainedBy` inverse~~ BUILT 2026-12-01 (every Contains edge gets its reverse); cross-chunk coreference merge BUILT 2026-12-01 (same canonical form nominates, strength-N vote on the anchor sentences decides, rejected → review store).
12. **Path 1 / 2 / 3 comparison runs** on the same files, then confirm Path 3 as the default.

## C. Windows, chunks, caps, hits
13. 3D **streaming readers** (the size bound is now derived from available memory, still a refusal above it); voice `take(60)`, context_aggregation `take(3)`.
14. Host recorded-trim context blocks (tool_results, methodology / pool summaries, jurisdiction + file-relationship summaries) and the `provider_graph` 8-capability line: decide span-out-by-query vs keep.
15. **Hits:** `GET /capture/judgment-rollup` (+ Review store "Judgments by kind") now rolls up EVERY verdict per kind (and per subject with `?subjects=1`) from the whole file — BUILT 2026-12-01. DECIDED (FULL_STATE §17: no vote is ever skipped by a prior; rollup feeds review order + a held-out-evaluated local nominator; needs live verdict volume). The remaining learners work =  (was: the LEARNERS that turn the rollup into priors (`text_vote`, E10 site kinds, `tool_selection`, `blueprint_branch_coverage`; the keeper learns only `keyword_keeper` today) and confirming harnesses pass unbounded `top_k` / `max_results`.
16. Per-modality window audit (`WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md` §3–§5): modalities with many static thresholds and few call sites (image 48, proteomics 31, audio 29, IMU / control 19, eeg 17, geospatial / haptic 16, BCI / EM 14, 3D 13).

## D. Call-site expansion
17. Turn the §4 threshold candidates into judged sites where they decide a judgement (rows continue at 118).
18. E10 leftovers: callers that should pass `judge` on non-link actions (audio AnalyzeMusic, thermal ComputeTileZones, biology ReadRegulatoryNetwork, haptic ClassifyTexture, BCI claims, eeg SignalWindows, CAD ReadKicadPcb; the host's graph-creation payloads already pass it); geospatial place-reference extraction has no caller; the **geocoder tool** is missing; BCI cognitive-state **labelled data**; biology pathway gene membership.

## E. Orchestrator / verify
19. Verify list (earlier parse-only items): CHECKLIST 191–198, UI audit leftovers (App.css duplicates, plan retire, StatusBar contribution placeholders, unaudited views); jurisdiction phase 3 L204–L209 (L210 closed 2026-11-12).
20. §27 UI connection display (contribution / ZSEI depth) — partial (P2P + privacy chips built).

## F. Decided 2026-12-01 (built where code was needed)
S20 local-CLI lock · compliance T4 backoff · Path 3 default (corrected) · judge volume kept (no quota gating) · graph-tool routes label nominations · L210 + T11 closed.

## G. Build + test (when told)
Host `check` + tests; every crate in the manifest; shared `judge.rs` / `model_call.rs` / `window_batch.rs`; `graph_derive` (2 tests written). UI typecheck: DONE (tsc --noEmit exit 0). Tests written: window_batch ×3 (+ all_pairs), absorption gaussian, privacy ×2, graph_derive ×2, the relationship ledger ratchet. Needed: MASTER_TEST_GUIDE §30 (+ cross-modal addendum), TEXT_RELATIONSHIPS review §1 / §6 / §7, WINDOWS…CAPS §4.5. Live: T4 retry, privacy chip, review store (+ judgments by kind), grafts, gate spans, one judged file per E10 site, a Path 3 text run, `POST /graph/derive`, cross-modal links.

**Ratchet (2026-12-01):** `tools/relationship_audit/audit_relationship_emission.py --check-buckets` + `tests/relationship_emission_ratchet.rs::every_unemitted_relationship_type_is_in_exactly_one_bucket` (item A2 is EDITED); the regression baseline `emission_baseline.json` was refreshed to today's emission. Both need a build to run as Rust tests; the script runs today (0 silent, 0 duplicate, 0 without a reason).

- 2026-12-01: `to_emit_next` triage recorded in docs/TO_EMIT_NEXT_TRIAGE_2026-12-01.md (1 built, 3 probed-and-kept with the reason, the rest need extractor carriage).
