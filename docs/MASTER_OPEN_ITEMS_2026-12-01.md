# MASTER OPEN ITEMS — the one current list (rewritten 2026-12-01 after the currency review; supersedes the earlier layered version)
Rule in force: EDIT / CAPTURE ONLY (no build, no test). Landed: `EDIT_MANIFEST_2026-12-01.md` (85+ commits; none missing, none empty). Counts below are from `tools/relationship_audit` over `reserved_edge_types.json`.

## A. Relationships per modality and cross-modality
1. **96 types in `to_emit_next`** (radar LocatedAt built 2026-12-01; ledger now 446 emitted) (with `to_emit_next_reasons`: the data each needs): derive when the builder / reader exposes it, else move to `reserved` WITH the reason. Ledger: 670 declared = 445 emitted + 121 reserved + 7 derived by rule + 97 next. Per-type proposals: `MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md`.
2. The Rust **ratchet test** (J1) that fails when a declared type is in no bucket (the audit script already reports 0 silent today).
3. **Spec §8 code designs** not built: DataFlowGraph, TypeDependency (BUILT 2026-12-01 same-file: parameter / return type names → References edge with role; cross-file needs the project type index), DesignPattern + ArchitecturalLayer BUILT 2026-12-01 as judged sites (name / path nominates, strength-N yes/no judges; `CreateGraph.judge`; first model call in the code pipeline), QualityMetrics (documentation_coverage BUILT 2026-12-01 as a measured file+function property; test_coverage BUILT 2026-12-01 as a structural share from the Tests edges, not line coverage), PackageRelationType manifest classification BUILT 2026-12-01 (`dependency_kind` on DependsOn from Cargo.toml / package.json / requirements.txt; transitive needs a lockfile reader) + PackageUsageAnalysis BUILT 2026-12-01 as `imported_items` with measured call counts on the DependsOn edge (non-call uses / aliases not counted). (Built: `DependsOn`, `Tests`, call-graph fan-in / out / recursion.)
4. **Typed cross-modal relations**: CONTAINER-level links are now fixed and typed (`link_action_for`; text ↔ modality `References` / `ReferencedBy`; 3D / CAD / kinematics domain-typed links) — see the register entry "CROSS-MODAL LINK BUG". DECIDED (FULL_STATE §19.1): the container relationship is the one cross-modal writer, so NO in-graph cross-graph edges; the target graph id as `linked_graph_candidates` on the text ModalityReference nodes — BUILT 2026-12-01 in `link_to_modality`. STILL OPEN: the Lexeme-hub join beyond EEG / audio / text.
5. J-ledger leftovers: **J11** (EEG band-power Measure partly), **J12** (a real recorded graph per modality; 14 fixture dirs without one), **J16 UI**.
6. Per-modality **UI renderers** for newly emitted types (text done).

## B. Text
7. ~~Phase 4 confirm / merge of paragraphs~~ BUILT 2026-12-01 (graph-tied adjacent paragraphs nominated, strength-N vote, merge or review row `paragraph_merge`; within a chunk).
8. ~~Strength-N judgement of the grammar edges~~ BUILT (2026-12-01; `OZONE_TEXT_GRAMMAR_EDGE_VOTES`, default on).
9. ~~Far cross-sentence pairs~~ BUILT (2026-12-01: shared-entity nomination beyond the reach, same validation).
10. Entities / topics / keywords by traversal: DECIDED (FULL_STATE §19.2: traversal candidates = a second nominator beside the extraction; agreement or strength-N vote; type from the existing taxonomy). Build open.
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

## H. Code pipeline — what is still open after the 2026-12-01 code work (captured in full)
Built (EDITED) this phase: `DependsOn` (+ `dependency_kind` from the nearest manifest, `imported_items` + measured call counts), `Tests`, fan-in / fan-out / recursion, `documentation_coverage` + `has_doc`, structural `test_coverage` + `tested_by`, same-file `TypeDependency` (`References` with role), judged `architectural_layers` + `design_patterns` (first model call sites; `CreateGraph.judge`).
Still open:
1. **DataFlowGraph** (spec §8: Variable / Parameter / Return / Property / External nodes; Assignment / Transformation / PassThrough / Conditional edges): needs variable flow through function bodies. Rust has `rustsyn` (syn); other languages have only the regex extractor → either a per-language flow reader or a judged nomination. Not started.
2. **Cross-file `References` / `TypeDependency`** (identifier → definition across files): needs the project-wide type + symbol index (the structural call layer already resolves cross-file calls by import name; types need the same).
3. **Transitive dependencies**: needs a lockfile reader (Cargo.lock / package-lock.json / poetry.lock); `dependency_kind` today = direct / dev / build / peer / optional only.
4. **Documentation coverage for class methods** (methods live in `class.methods`, not the file's function list → not counted) and doc detection by language beyond the `///`, `/**`, `"""` prefixes (JSDoc between decorators, Go comment blocks, Java annotations > 4 lines).
5. **`PackageUsageAnalysis` remainder:** non-call uses (types, traits, inheritance), aliases, `depends_on_features`, `version_constraints` (the manifest values are read but not recorded on the edge).
6. **Judged code edges with no code path:** `RelatesTo`, `SimilarTo` (embedding / AST-shape neighbours nominate, the shared `similarity.rs` nominator exists), `AlternativeTo`, `Refactors` (diff + names nominate).
7. **Design patterns / layers:** only the nominated candidates are asked (name word / path segment); a pattern with no telltale name is never found (a structure-based nominator is open); layer judgement is per file, not per module; the host's code payload must pass `judge` (Wrapped shape does) — verify live; cost = one vote set per nominated layer per file.
8. **Cross-modal code links:** `ImplementedBy` (code ↔ chemistry / math / 3D / control models), `ImplementedInCode` (3D), code ↔ text `Describes*` in-graph edges (container-level links are fixed; in-graph typed edges still open — item A4).
9. **Code metrics:** `cognitive_complexity` and Halstead are in the analysis struct but their measurement quality was never verified (the analyzer is regex-based for non-Rust languages); `QualityMetrics` is a set of properties, not one node (spec shows one struct).
10. **Tests + build:** none of the code edits is compiled; add tests (manifest parse for each manifest kind, doc-window cases incl. python, `Tests` / `tested_by`, TypeDependency tokenisation, a judged layer with a stub model).

## I. Whole-stretch open list (everything this session left open, one place)
Relationships: 96 `to_emit_next` types (extractor carriage; `TO_EMIT_NEXT_TRIAGE_2026-12-01.md`), in-graph typed cross-modal edges, Lexeme-hub join, per-modality UI renderers. Text: entities / topics by traversal (decision + build), Path 1 / 2 / 3 comparison runs, tests for the new votes (grammar edge, coreference merge, paragraph merge, far pairs, ContainedBy). Windows / caps: 3D streaming readers, host recorded-trim blocks, `provider_graph` 8-capability cut, voice `take(60)`, context_aggregation `take(3)`, per-modality window audit. Hits: learners (decided: nominator only after held-out evaluation; needs live volume). Call sites: threshold → judged rows from 118, E10 leftovers (non-link `judge` callers, geospatial place-reference caller, geocoder tool, BCI labelled data, biology pathway membership). Code: §H above. UI: J16, §27, non-text renderers, verify list (CHECKLIST 191–198, L204–L209). Gates: host build (-j1, memory cap), every crate in EDIT_MANIFEST, Rust tests, MASTER_TEST_GUIDE §30, EU sync + push only on the operator's go.
