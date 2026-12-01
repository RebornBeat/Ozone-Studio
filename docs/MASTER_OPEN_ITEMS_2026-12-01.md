# MASTER OPEN ITEMS — everything captured and not yet built or verified (2026-12-01, CC)
Rule in force: EDIT / CAPTURE ONLY (no build, no test). **Landed and committed:** 85+ commits, 89+ files (`EDIT_MANIFEST_2026-12-01.md`: none missing, none empty, tree clean). Each item names the document that holds its detail.

## A. Relationships per modality and cross-modality
1. **177 declared-but-never-emitted relationship types** (26 modalities): decide + build or reserve each — `MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md` (proposals: DERIVE 106 · JUDGE 42 · RESERVE 20 · XMOD 9); lists + class / reach in `MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md`.
2. The Rust **ratchet test** (J1) so the count can only fall; `reserved_edge_types.json` entries WITH reasons for the RESERVE rows.
3. **Spec §8 / §26 code-analysis designs** never built: DataFlowGraph, TypeDependency, DesignPattern, ArchitecturalLayer, QualityMetrics (all but cyclomatic), call-graph fan-in / out / count / recursion, PackageRelationType + PackageUsageAnalysis builder.
4. **Cross-modal typed relations** to the other modality's own graph (`Describes*`, `TranscribedFrom`, `AppearsIn`, `Represents`) for every embedded / linked modality (container-level `ReferencesModality` exists; typed ones do not); the Lexeme-hub join beyond EEG / audio / text; entries `analysis.entry_points` for any modality still lacking them.
5. J-ledger leftovers: **J11** (EEG band-power Measure partly), **J12** (a real recorded graph per modality; 14 fixture dirs without one), **J16** UI.
6. Per-modality **UI renderers** (`ui/src/graphRenderers/*`) for every newly emitted type (text done).

## B. Text (grammar, relationships, windows, paragraphs)
7. Phase 4 **confirm / merge of paragraph nodes from graph evidence** for Path 3 (the layout-vs-graph disagreement vote).
8. Strength-N **judgement of the grammar edges themselves** (verbatim-validated only today).
9. **Far cross-sentence pairs** (beyond the window-derived reach): nominate by shared entity / coreference / keyword, judge.
10. Entities / topics / keywords **by traversal** of the grammar graph (guide) vs the current separate extraction — decision + build.
11. Paragraph-to-paragraph `Follows`; the `ContainedBy` inverse; cross-chunk coreference merge; `analyze_sentiment` reads only 2000 chars.
12. **Path 1 / 2 / 3 comparison runs** on the same files (design §4), then confirm Path 3 as the default.

## C. Windows, chunks, caps, span-out / fan-out / search / hits
13. 3D 256 MiB **size refusal** → streaming reader; image EXIF string cuts (80 / 200 / 120); voice `take(60)`; context_aggregation `take(3)`; remove unused `MAX_ANGLES` / `MAX_NEAR`.
14. Host recorded-trim context blocks (tool_results, methodology / pool summaries, jurisdiction + file-relationship summaries): decide span-out-by-query vs keep as context; `provider_graph` per-line 8-capability cut.
15. **Hits:** confirm every training harness reads the new `judgment_samples.jsonl` kinds (`text_vote`, E10 site names, `tool_selection`, `blueprint_branch_coverage`) and passes unbounded `top_k` / `max_results`.
16. Per-modality window audit continues with `WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md` §3–§5 (modalities with many static thresholds and few call sites: image 48, proteomics 31, audio 29, IMU 19, control 19, eeg 17, geospatial 16, haptic 16, BCI 14, EM 14, 3D 13).

## D. Call-site expansion
17. Turn the §4 threshold candidates into judged sites where they decide a judgement (measurements stay static, stated on the edge); rows continue at 118.
18. E10 leftovers: callers that should pass `judge` on non-link actions (audio AnalyzeMusic, thermal ComputeTileZones, biology ReadRegulatoryNetwork, haptic ClassifyTexture, IMU CreateGraph, BCI claims, eeg SignalWindows, CAD ReadKicadPcb); geospatial place-reference extraction has no caller; the **geocoder tool** (G-GEOCODER) is missing; BCI cognitive-state **labelled data** (UNVALIDATED verdicts); biology gene membership on pathway nodes (no real enrichment statistic yet).

## E. Orchestrator
19. Verify list (earlier parse-only items): jurisdiction phase 3 L204–L210 (L210 resolved 2026-11-12), CHECKLIST 191–198, UI audit leftovers (App.css duplicates, plan retire, StatusBar contribution placeholders, unaudited views).
20. The §27 UI connection display (contribution / ZSEI depth) — partial.

## F. Decisions already taken (2026-12-01) — recorded, built where code was needed
S20 local-CLI lock · compliance T4 backoff · Path 3 default (corrected) · judge volume kept (no quota gating) · graph-tool routes label nominations · L210 + T11 closed.

## G. Build + test (when told)
Host `check` + tests; every crate touched (EDIT_MANIFEST lists files): text, prompt, CAD, eeg, audio, thermal, biology, chemistry, hyperspectral, haptic, IMU, BCI, geospatial, sound, control, 3D, network, kinematics, proteomics, electromagnetic, depth, video, file_link; shared `judge.rs` / `model_call.rs` / `window_batch.rs`; UI typecheck. New tests written: window_batch ×3 (+ all_pairs), absorption gaussian, privacy ×2. Needed tests listed in MASTER_TEST_GUIDE §30, TEXT_RELATIONSHIPS review §1 / §6, WINDOWS…CAPS §4.5. Live checks: T4 retry, privacy chip, review store, grafts, gate spans, one judged file per E10 site, a Path 3 text run.

---

## UPDATE — completion pass (2026-12-01, EDITED, not compiled)
**Closed by edits:** A1 (all 177 gaps now either reserved with a reason [71], derived by rule [7: `src/graph_derive.rs`, `assets/graph_derivation_rules.json`, `POST /graph/derive`], built in the code builder [`DependsOn`, `Tests`, call-graph fan-in / out / recursion], or listed in `to_emit_next` with the exact data they need [97]); B11 (paragraph `Follows` / `Precedes`; sentiment over the whole text with no invented defaults); C13 (image PNG tEXt / EXIF uncapped; 3D size bound derived from available memory instead of a fixed 256 MiB; chemistry caps removed); D18 (the host's graph-creation payloads carry `judge: true`, so the builders' judgement sites run on the host route); the spec §8 call-graph metrics and package dependency edge.
**Finding (hits):** `judgment_samples.jsonl` now receives every pipeline verdict, but the only kind the keyword program LEARNS from today is `keyword_keeper` (`keyword_program.rs`); `text_vote`, the E10 site kinds, `tool_selection`, `blueprint_branch_coverage` are logged raw (training corpus) with no consumer yet — building the learners / rollups per kind is OPEN (item 15).
**Still OPEN (counts):** 97 DERIVE types in `to_emit_next` (data the builders do not yet expose); the other spec §8 code designs (DataFlowGraph, DesignPattern, ArchitecturalLayer, remaining QualityMetrics, PackageRelationType manifest classification); 3D streaming readers; Phase 4 paragraph confirmation; grammar-edge judgement; far cross-sentence pairs; traversal-derived entities / topics; cross-modal typed relations; per-modality UI renderers; J16 UI; the verify list; build + tests.
