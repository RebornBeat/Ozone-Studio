# ALL remaining work: one consolidated picture (end of 2026-11-26)

**Sources, every one read for this file:**
- CHECKLIST.md (the open `- [ ]` rows);
- FULL_STATE_CAPTURE §5–§13;
- the K1–K22, G/H1–H24, V, W, X1–X14 and Y1–Y17 ledgers;
- EDITS_PENDING_BUILD_TEST, TEST_BACKLOG, NOT_BUILT_REGISTER;
- the call-site review §A, SALVAGE, CONFIDENCE, CAPLESS;
- the extractor port list, the workspace matrix;
- the pipeline review, the context-flow review, the supersession review.

Nothing here is new scope: each line points to where it is defined. Status words used below:
- **NOT EDITED** — work not yet written.
- **EDITED** — written, uncompiled.
- **RUN** — needs the operator-run pipeline / build.
- **DATA** — needs real data through quarantine.
- **DECISION** — operator.

## 0. ContextAggregation (21): the answer, with data (operator's questions of 2026-11-26)
- **Is it redundant?** Not as a function. As a separate PROCESS it is the wrong shape.
  - Every input it assembles already comes FROM the host: session text, prior design, span-out text, the coordination store, the consciousness files.
  - It calls back into the host over HTTP for every search and container (walk 1152 died on the 300 s flat watchdog doing exactly that).
  - It makes no model calls. The prompt pipeline (9) is a pipeline because it is the model / provider boundary; 21 has no such reason.
- **What is legacy in ForStep:** its own keyword search runs on the raw whitespace words of prompt + step, HOST-WIDE (no project scope), then a fixed depth-2 traversal, then renders into the "remaining" budget, cutting the last item mid-text and dropping the rest.
  - That is exactly the pre-hygiene, pre-scope path span-out replaced on 2026-11-08.
  - It is not de-duplicated against what span-out packed.
- **AMT re-expansion:** 21 does not use the AMT at all, apart from the branch keywords passed as `priority_order`.
  - Span-out seeds the AMT container (score 1.0), so branches the re-expansion loop deepens (`amt_loop.rs`, which itself spans out) reach the NEXT step through span-out.
  - Session reconstruction is AMT-branch-scoped.
  - Within one step nothing re-gathers after a mid-step re-expansion (the step's context is built once at step start). That is a design point to decide, not a bug.
- **Training signal (measured, `keyword_hits.jsonl`, 83,750 lines):** search rows = 17,703 meta-loop (typed methodology) + 4,240 span-out / host `token` + ~1,350 exact / scan … and **21 = 42 rows (0.18 %)**. Span-out also writes 8,369 `packed` events.
  - So hits and training are overwhelmingly ELSEWHERE.
  - 21's rows are raw-token host-wide searches, the kind the 11-08 hygiene removed from span-out as noise.
- **Recommendation (needs the operator's yes; nothing moved):**
  - Move the ForStep ASSEMBLY into the host (a `context_assembly` module beside `span_out.rs`: layers session → prior design → span-out → coordination → consciousness as a meta-side layer, one budget allocation, overflow → compaction).
  - Keep the extra keyword search ONLY if the operator still wants its 42-per-11-days rows: it can run host-side with the same terms so the rows stay identical.
  - Keep 21 as the EXTERNAL entry for scoped context (ForProject: done today; ForQuery / ForTask / Custom / ForBlueprint on span-out) OR fold those into `/context/span_out` + a `/context/project` route.
  - The consciousness layer stays meta-only (direction rule, 11-14) and goes to the consciousness review.
- **Found while measuring, FIXED (EDITED):**
  - The training-data readers stopped at the first non-UTF-8 line (`map_while(Result::ok)`) and silently skipped unparseable lines. The hit log has one crash-truncated line (5659: 3,010 NULs).
  - Now: one shared streaming `lossy_lines` reader (9 sites: keyword_program, call_graph, walk_feed); unreadable lines are counted and reported; `durable_write` appends `sync_data`, and replaces fsync tmp + dir (#504 discipline).

## 1. NOT EDITED: work to write (by area; source in brackets)

**Pipelines and host**
1. Context flow (`CONTEXT_FLOW…REVIEW` §5 + §0 above): the host-native assembly (decision); 21 ForQuery / ForTask / Custom / ForBlueprint on span-out; workspace scope; one budget allocation; the coordination layer reports what it omits; session reconstruction chunks / spans instead of dropping.
2. ZSEI declared-but-unhandled variants: SemanticSearch (embedding cosine; the removed Reordering's relevance basis, rebuild in git `6f0f1a9`), GetPackageInfo, GetURLContext, GetContextForTask, LinkFile / LinkURL / LinkPackage / UnlinkFile / Rollback (implement or decide) [supersession §9.4].
3. Live fake-success arms in the MODALITY crates [pipeline review §5]:
   - StreamToUI × 16;
   - 3D StepSimulation / ExportScene / ApplyModifier / BooleanOperation / ComputeLOD;
   - depth Segment / ComputeOccupancy;
   - geospatial TemporalChange / BuildSpatialIndex;
   - sound ExportProduct;
   - the CAD CheckInterference label.
   - (Voice arms + workspace_tab: DONE today.)
4. Gaps recorded today: persisted bootstrap peers (network); browser-mcp Xvfb + VNC; "similar past tasks" (similarity over task keywords); #505 (traversal_ml `./` default).
5. security-mcp tools: package_inventory, lockfile_audit, advisory_check, upgrade_diff, package_connections, auth_events, kernel_watch (opt-in), audit_log, package_events, graph recording [SECURITY_MCP capture]; download gate items 8 + 10.
6. Jurisdiction L204–L210 are parse-only rows (CHECKLIST 7592–7598): L210 is the operator choosing A / B / C for the `tools/bridges` direct provider calls.

**Modalities** [FULL_STATE §13.4; port list; matrix; CAPLESS]
7. Extractor convergence (port first): geo, chem, dna, protein, text, audio (chords + sections), sigseries, grid.
8. New native readers: KiCad, Newick, edge lists, GEO series matrices, GRN.
9. Awaiting-extractor formats:
   - Simulink, FLIR rjpeg / fff;
   - MJCF / OSIM / BVH / C3D;
   - SHP / OSM / PBF / KMZ;
   - EEG GDF / FIF / BrainVision / CNT / MFF;
   - proprietary CAD (stated not readable);
   - LAZ, HDF4.
10. Capless OPEN rows: ENVI band streaming; MAT element streaming; EEGLAB embedded data; LAS / PCD streaming; similarity inverted-index blocking; sharded recording (dna / text / protein_structure / dense networks); geo spatial index.
11. Parameter sidecar `<file>.ozone.json` (radar / sonar / EM / IMU / haptic / BCI raw).
12. Re-extract files whose route changed (.pdb → proteomics) (RUN after build).
13. CAD: C5b general tessellation, C8 (.brp Locations, binary BRep), IGES orientation (186 / 514), PMI / assembly relations.
14. Parsers: Python and JS / TS grammars; v7.3 HDF5 .mat; code_symbols beyond Rust.
15. Chemistry: full SMARTS / MACCS; conjugation; ring-closure stereo; nonlinear roots; logP / DIWV (DATA).
16. Salvage leftovers: geospatial CRS transform; proteomics structural alignment; EEG parity items [SALVAGE].
17. Capabilities: CAP-diar (native diarization: un-dorms F5), CAP-track (radar / sonar association: un-dorms F10).
18. K17 the emission edits per modality (J2-style), then re-ratchet `emission_baseline.json`.
19. K14 span Measure for IMU / radar / video / hyperspectral; K13 Measure results back onto eeg_trials Window nodes (check the K ledger: some are EDITED).
20. G ledger CAPTURED rows: H2 sidecar index, H4 columnar measurement store, H14 per-modality span measurement, H15 EEG pairing, H17 EEG / IMU / radar signal core.

**Voice / Voicebox** [Y ledger §7–§9; master §4.3; K ledger]
21. **Y17** instrument calibration grid (F1 × F2 × F0 × bandwidth, both sexes) through the same Measure path; estimator improvements for low F1 (captured; edit next).
22. X7: the engine loads profiles from a graph ROUTE (needs a host route); X11 / Y5 source tilt / breathiness after the X5 data.
23. Levers: L5 same-word retrieval consumed by the renderer (K5 tool EDITED; the renderer consumer to confirm); K9 one shared cell source for SPSS and the rule engine; profile REFRESH on re-fit; recogniser context trees; K3 / K6 / K11 per the K ledger status.
24. Y13 / K10 reference voices (Piper / others) as graph Recording entities (reference only). Then Piper + robotic fallback removal (operator approval only).
25. Living-baseline default voice; language / LID self-trained; reply-profile settings (docs-only designs: SOUND_CORPORA…, LANGUAGES_LEXICON…, BASELINE_V2…). Own MAS-style aligner (planned in docs).
26. V8 CJK segmentation / tones / nasal vowels / Arabic (check its status in the V ledger).

**Relationships / identity / judgement / feedback** [FULL_STATE §13.6; call-site §A]
27. Relationship kinds 2–4 of the 177 open types; more kind-1 nominators.
28. I10 hubs: Material / Place / Emitter (needs DATA registries).
29. Confidence cleanup:
    - H-conf-fleet (CONFIDENCE inventory), the self_awareness formula, ToneProfile;
    - LLM self-reported scores (haptic, BCI states, inferred classes);
    - the legacy `confidence: 1.0` on DNA ORF nodes;
    - call-site §A rows still marked EDIT;
    - the new candidates: text_analysis' removed `detect_methodology_hints` / `detect_topics` (static rules for a judgement).
30. Feedback loops: F2 / F3 / F4 gates RUN; F5 / F10 need CAP-diar / CAP-track + truth DATA.

**Studies (deferred)**
31. Bearings / sense of direction and being (after all of the above).

## 2. EDITED, waiting for the build pass (operator go)
- Everything since `6545cec`: commits `7f88312 … 1cf1c68` (the commit ledger is FULL_STATE §12.5 + §13.1 + §13.9–§13.12).
- **Compile-risk lists:** FULL_STATE §5.1 B3; the Y ledger §4 (spss / vocoder); master §7.
- **Today's new modules:** `readability.rs`, `build_log.rs`, `lossy_lines`, `edf.rs`, `pointcloud.rs`, `urdf.rs`, `shared/xml.rs`, `zsei_client.rs`, plus the host query / auth / device / storage edits.
- **B1:** unit tests for every new module (fixtures, not mocks). **B2:** the relationship-emission ratchet test.
- **Order:** the generator (only in the build pass), then `tools/build_guarded.sh` per crate (-j1, MemoryMax): host → audio / voice / spss / eeg → the rest.

## 3. RUNS (operator-controlled) [FULL_STATE §6; Y ledger §9; K ledger]
1. Build + B1 tests; start tool servers (K20 autostart: re, android, browser, farm, document); K21 `build_guard` in the scripts.
2. Voice:
   - Lexicon resolve (~33 k words, Y8);
   - streaming alignment (Y9) of dev-other + train-clean-100 + dev-clean;
   - re-fit;
   - sanity check on every corpus;
   - `run_fit_all.sh` + SPSS Train;
   - group gates (Y11);
   - the K7 ladder + the K8 second ruler;
   - A4 native-vs-Whisper.
3. Gates F2 / F3 / F4 (adopt only on a pass).
4. EEG: KaraOne pairing → `build_eeg_features.py` → eeg_trials graph → lineage → fit.
5. Hubs: identity / name hubs → review → rebuild; code_symbols on the repo.
6. K18 one real recorded graph per fixture dir (14 have none) → re-run audit / triage.
7. Cinema on a real video (parity with the retired study).
8. The live-surgery waves with the updated rows (LIVE_SURGERY_TEST_PLAN §11; T-CTX / ZQ / AUTH / DEV / JUR / PKG / TXT / CODE / VOICE / STORE).
9. CHECKLIST live confirmations (191–198):
   - a real routed `model_used`;
   - the switch notification;
   - fallback escalation;
   - a second real meta-loop methodology;
   - interrupted-task resumability;
   - BitNet `max_tokens` speed;
   - a free-tier `/orchestrate` end to end.
10. EU: local first; diff EU against local, reconcile EU-only pipelines into local, deploy. Nothing from this period is on EU.

## 4. DATA (all through quarantine / download_check)
- **Reference backbones:** NCBI taxonomy, HGNC, UniProt + GO, DrugBank / ChEMBL, Reactome, OMIM / HPO.
- **Tables and registries:** DIWV, Crippen logP; gazetteer / material / emitter registries; WMM coefficients (Bearings).
- **Advisory snapshots:** OSV / RustSec / PyPA (security-mcp).
- **Models and corpora:** the second ASR ruler model; thin-cell corpora (ZH, single-sex).
- **Truth sets:** labelled lines (F2), RTTM diarization truth (F5), tracked targets (F10).

## 5. DECISIONS (operator)
- **Context:** host-native context assembly (§0); keep or drop 21's extra keyword search; mid-step re-gather after an AMT re-expansion.
- **Earlier open decisions:**
  - `.cif` content sniff;
  - OpenRouter key rotation + vault unlock (still open);
  - auto_start per tool;
  - the second ASR model;
  - K17 tail priority;
  - geo interior junctions;
  - F5 / F10 gates before display;
  - flipping F2 / F3 defaults;
  - L210 bridges A / B / C;
  - H21 campaign approval scope;
  - X14 / SPSS adoption after the gates;
  - Piper removal.
- **Restore any removed crate?** Each is recoverable from git (supersession review §2).

## 6. UI (last) [K22, J16, H23, CHECKLIST 395–398]
- Review / approval views (E3, I8, feedback evidence); aggregate / coverage / lineage views via `/graph/query` group-by.
- Link statuses (labelled); a plain log list; security views; the device profile editor; the code_editor theme.
- Marketplace relations.
- App.css duplicate selectors (~90 groups); StatusBar collective fields (build the stats or remove them); the plan file refresh; the un-audited panels (pairing, ConnectedAgents, Library / Workspace / Tasks content).

## 7. Consciousness (last; untouched until its full capture)
- 21's consciousness layer: invented defaults, the `take(3)` cap, the direction rule.
- decision_gate canned ethics: the binary should refuse and name the host path.
- self_awareness constant; ToneProfile; consciousness constants.
- Six crates with no registry id; rows 48 / 49 with no crate; the "DECIDE" consciousness rows of the pipeline review.

## 8. Parked
- Phone / USB OTG (no attach event; xHCI resume fault needs root).
- Microphone OFF (consent gate).
- Bearings study.

## 9. Added after consolidation (2026-11-26)
- **DONE (EDITED):**
  - StreamToUI real in 18 crates (`shared/stream_ui.rs`);
  - sound ExportProduct real writers;
  - geospatial TemporalChange / BuildSpatialIndex real;
  - depth Segment / ComputeOccupancy real (with `source_path`);
  - HeadlessProcess EMPTY / SELF-LOOP ops honest in 6 crates (`HEADLESS_PROCESS_AUDIT_2026-11-26.md`).
- **NOT EDITED (new):**
  - HeadlessProcess NOTE-ONLY ops (13) + "SOMETHING" ops + 7 crates to read by hand;
  - 3D StepSimulation / ExportScene / ApplyModifier / BooleanOperation / ComputeLOD;
  - the CAD CheckInterference label;
  - review the 2 stored self-loop edges (BCI, CAD).

## 10. Done after §9 (2026-11-26, EDITED; commits 6bbb79d … 421f562)
- **3D:** ExportScene real writers (OBJ / STL / PLY / BlenderManifest); StepSimulation / ApplyModifier / Boolean / LOD honest.
- **CAD CheckInterference:** honest labels + corrected box-to-box clearance.
- **HeadlessProcess, all 18 crates:** every self-loop / empty / note-only / catch-all op reported. EM ReClassifySignals no invented measurements; ReLocalizeEmitters honest; biology enrichment (no model score into hotness) / biodiversity (richness only); EM UpdateCoverage, control ExportToMatlab.
- **ZSEI:** SemanticSearch, GetURLContext, GetPackageInfo implemented. GetContextForTask stays unhandled: it is a span-out, served by `/context/span_out`.
- **#505:** the host passes absolute data roots. task_manager child_count and host integrity dependent tasks read the REAL stores.
- **Network:** `bootstrap_peers`.
- **security-mcp:** packages_logs.mjs (9 tools); the process_top cap removed.
- **ContextAggregation:** ForTask / ForQuery / Custom / ForBlueprint on span-out; the coordination layer states omissions.
- **Voice:** Y17 calibration grid + fit provenance; K1 profile refresh; X7 confirmed built; L5 same-word consumer.

**Still NOT edited** (in order): modality convergence (§1.7–1.8), awaiting-extractor readers (§1.9), capless OPEN rows (§1.10), sidecar (§1.11), CAD C5b / C8 / IGES / PMI (§1.13), parsers (§1.14), chemistry (§1.15), salvage leftovers (§1.16), CAP-diar / CAP-track (§1.17), K17 ANALYSIS (216 types) + CROSS (17), relationships kinds 2–4, confidence cleanup (§1.29), browser-mcp Xvfb, similar past tasks, the living-baseline / LID designs (docs-only by operator ruling).

## 11. Same-bug-class sweep (operator: "identify where else such a bug may have occurred"), 2026-11-26
**Fixed (EDITED):**
- **Stress** carried through the whole speech graph: alignment → manifest → graph → graph_tokens → same-word → engine.
- **Index semantics:** `pos_in_word` (`index` was the recording position); `aligned_words` (extractors used a different tokenizer from the aligner, which misattached phones).
- **lexicon_timing** keyed by stress; speech_links Realisations carry stress.
- **dna extractor:** records FASTA soft-masking before upper-casing.
- **file_beacon:** missing files recorded (was silent).

**Still OPEN (each an EDIT):**
- **Native DNA engine** (`dna/main.rs` 973 / 1105 / 1106 / 1210) also upper-cases FASTA, erasing soft-masking: record the masked intervals in the native analysis before upper-casing (then the extractor's own record converges onto it).
- **Aligner tokenizer** `[a-z']+` is ASCII-only: accented / non-Latin letters are cut ("café" → "caf"). Fix before any non-English alignment, as a Unicode letter class, recorded in the manifest (`word_tokenizer`); old runs keep their rule.
- **corpus_baseline:** split its manifest / window helpers into a shared module (remeasure_baselines needs them), then retire its speech_study measurement path. Re-measure the baselines it produced.
- **file_beacon `KNOWN_USER_IDS`** (0, 1): enumerate users from the store.
- **word_table** uses one pronunciation per word (the Lexicon cache): words with several pronunciations get variants only for the primary one. Recorded.

**Register:** `docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md` is the one place for superseded code (removed / parity reference / port pending) and the surgery re-index note.

## 12. Operator ruling 2026-11-26: LEGACY until fully transferred
- align_phones / dtw_align / fit_phone_tables RESTORED as LEGACY.
- word_table_legacy_rows, chem_legacy and kin_legacy kept as comparison copies.
- **Retirement gates** are in SUPERSEDED_CODE_REGISTER. Each needs a RUN step after the build: the graph / native path on the same data → a recorded comparison → retire.
- **New EDIT:** the `graph_build` 512 MB refusal → streaming / sharded recording.

## 13. Progress 2026-11-26 (later; EDITED)
- **DNA soft-masking:** native (RepeatRegion features `source = soft_masked`) + extractor.
- **file_beacon:** discovers EVERY FileReference by type (`KNOWN_USER_IDS` gone).
- **graph_build:** 512 MB refusal removed.
- **corpus_baseline split:** `baseline_native.py`.
- **One aligner tokenizer** (`align_tokens.py`): English unchanged, Unicode for other languages.
- **Per-language Lexicon lookup** in the aligner (it was hard-coded to "en"; cache keys `lang|word` for non-English).

**Recorded gap:** stress extraction in the aligner reads ARPAbet digits. A non-English Lexicon in IPA marks stress with ˈ / ˌ, which needs a translation (IPA stress → 1 / 2 / 0), done the way the English digits are carried. Do this before the first non-English alignment.

## 14. Progress (2026-11-26 → 27; EDITED)
- **Convergence:** dna, protein (native ports first; legacy kept); geo native port; chem capless. Status table in EXTRACTOR_CONVERGENCE_PORT_LIST.
- **Same-class bugs fixed:**
  - native DNA multi-record chimera;
  - protein unknown residues as 0 Da;
  - `prot_nodes.append` swallowed into a comment (by my own cap-removal edit; checked everywhere else: no other instance);
  - geo holes ignored for point-in-polygon.
- **Next in order:**
  1. Switch geo.py to the native path (geo_legacy kept).
  2. Text feature comparison (definitions / citations / discourse / MATTR) and port.
  3. Audio chords + sections (closes audio's own "absent" list).
  4. Sigseries per-window band peaks + channel correlations → EEG / IMU Measure.
  5. Grid tercile zones vs ComputeGridRegions.
  6. The new native readers (KiCad, Newick, edge lists, GEO matrices, GRN).
  7. The rest of §1.

## 15. Hotness doctrine sweep (2026-11-27, EDITED)
- 19 sites in 18 modality crates (the "OnEdgeCompletion" hook template) added `degree / max_degree × 0.1 / 0.15 / 0.2` (invented factors) to `hotness_score`.
- Hotness = OBSERVED USE only (memories `trust-stored-hotness` and `no-paid-no-quota-policy-train-forever`), so these writes are REMOVED.
- Every pipeline now creates nodes at 0.0 and never writes hotness.
- The host's only writer is `keyword_program` (packed / returned traced searches = observed use).

## 16. Progress (2026-11-27; EDITED)
- **Converged:** geo (CreateGraph `structural_only`, no model hook / save) and text (native `structure.rs`, a faithful port). Legacy copies kept, explicit-only.
- **Generic sharded graph recording:** nothing fails to record. Shards are linked at container level for span-out. Recorder keywords come from every node.
- **Size-refusal sweep:** `graph_build` → MemAvailable-derived guard; text 5 MB and phylo / grn 20k refusals removed. Per-tool file caps are capless OPEN rows (stream first); security / fair-use bounds marked DECIDE / KEEP.
- **Hotness doctrine:** 19 degree-based writes removed.
- **Serve handlers substituting a DIFFERENT action on a parse failure** (text → GetGraph 0, voice → StopListening, task_manager → GetDetails 0): now explicit errors. The text one fired on EVERY host call in serve mode (it parsed the inner action as the whole input).

**Next:**
1. Audio chords + sections.
2. Sigseries → EEG / IMU Measure.
3. Grid vs ComputeGridRegions.
4. The new native readers (KiCad, Newick, edge lists, GEO, GRN).
5. Per-tool capless streaming.
6. The remaining §1 list.
- **2026-11-27 audio:**
  - Native chords and section boundaries (per-frame chroma, ported rules); `music_study` reports native values with Python as the parity reference.
  - The 5000-beat cap is removed.
  - `MAX_ANALYSIS_FRAMES` skipping samples on long audio is recorded as OPEN (capless).
- **2026-11-27, same bug class as the audio hop (sampling that skips data):** in geospatial CreateGraph, routes tested ~3 points and trajectories ~5 points for the regions they pass through. Now every point is tested, holes are honoured, there is one edge per region, and nested regions each get linked.
- **2026-11-27, sigseries + grid converged:** native EEG `SignalWindows` and thermal `ComputeTileZones`; legacy copies are explicit-only.
  - **Fixed natively:** grid single-tile zones were dropped (only counted); ComputeGridRegions' 4M-cell refusal is removed; `"confidence": "certain"` becomes `basis`.
  - **OPEN:** native .npz / .npy / .csv array readers (the extractors still read the arrays in numpy; reading only).
- **2026-11-27, net / phylo / grn converged** (native network ReadEdgeList, dna ReadNewick, biology ReadRegulatoryNetwork). Each fixed silent data loss in the legacy; details in the register.
- **2026-11-27, expression (expr) — invented-value fix (Python; the native port is OPEN):**
  - The study FILLED missing values with the matrix-wide median, so PCA, correlations and t-tests ran on invented values. Now the probes measured in every sample are used, and the excluded probes are COUNTED and LISTED.
  - The fixed top-2000-variance cut is removed (every probe). The extractor and the test mirror this.
  - **OPEN:**
    - native GEO series-matrix reader + PCA / Welch / permutation port;
    - the control-group regex `control|ctrl|normal|healthy|wt` is a static rule standing in for a judgement (CALL_SITE_EXPANSION candidate);
    - top-3 SimilarTo is a fixed count;
    - categorical variables with more than N/2 levels are skipped (rule).
- **2026-11-27, the three Python STUDIES that keep the lossy readers until their native port (current code, not legacy):**
  - **grn:** a non-numeric sign word was +1 (invented). Sign words are now read and anything else is unknown; coherence is computed only with all three signs known.
  - **pcb_study:** KiCad 5 `module` footprints are read; arcs are COUNTED as not analysed; numbers that defaulted to 0.0 are COUNTED.
  - **phylo:** a multi-tree file is no longer refused (the first tree is studied, further trees counted); stripped `[..]` annotations are COUNTED.
  - The native readers (ReadKicadPcb, ReadNewick, ReadRegulatoryNetwork) read all of it. The study ports stay OPEN.
- **2026-11-27, awaiting-extractor formats (§1.9):**
  - **KMZ:** read natively (zip → doc.kml → the KML mapping).
  - **Shapefile:** read natively (shp.rs: every shape type incl. Z, rings → outer / holes by orientation, DBF attributes, .prj CRS). A projected / unrecognised / missing CRS is REFUSED with the reason. A caller-stated EPSG:4326 counts only when there is no .prj. The CRS transform is the recorded gap (salvage §1.16).
  - **Still awaiting:**
    - OSM / PBF;
    - Simulink, FLIR rjpeg / fff;
    - MJCF / OSIM / C3D (BVH DONE 2026-11-27);
    - EEG FIF / CNT / MFF (GDF 2.x DONE 2026-11-27: gdf.rs, typed records, scaling, event table; GDF 1.x refused with the reason);
    - LAZ, HDF4.
  - **BrainVision (DONE same day):** brainvision.rs reads the .vhdr / .vmrk / .eeg (INT_16 / INT_32 / FLOAT_32, multiplexed / vectorized, per-channel resolution, every marker), span by span. Analyze gives channels, markers as events and whole-recording band powers in 60 s chunks; Measure works on .vhdr. ASCII DataFormat is stated as not read. A `.vmrk` / `.eeg` linked ALONE is still refused at Analyze; they belong to their .vhdr (OPEN: a sidecar rule that links them to the header's graph).
- **2026-11-27, kinematics:**
  - **BVH read natively (bvh.rs):** every joint is a Link, with its offset and end sites. Joints carry the channels (3 rotations = Spherical). The FULL motion series and per-channel stats are on the link; units are the file's, never assumed. Bad frame lines are reported, never padded.
  - **Fake success fixed:** From3D / FromCAD fell into `_ =>`, which returned an EMPTY SUCCESS. They are now explicit refusals.
  - **OPEN:** AnalyzeGait from BVH (it refuses honestly today; bvh.rs now supplies the data).
- **2026-11-27, OSM XML read natively (osm.rs):**
  - tagged nodes → points; ways → lines, or polygons by the stated area rule;
  - multipolygon / boundary relations assembled into rings by role (unclosed rings reported);
  - ways with nodes outside the extract keep their tags with the reason (no partial geometry);
  - features without geometry are reported by id with the reason (they were folded into "type '' not mapped").
  - **OPEN:** OSM PBF (protobuf); a geometry-less feature as a graph node (today it is a reported row).
- **2026-11-27, CRS transform (salvage §1.16, partly):**
  - **crs.rs** gives native inverse projections from a WKT PROJCS:
    - Transverse Mercator / UTM (Krüger 4th order, checked in Python against a published UTM example: within 0.5 m, the example's own rounding);
    - Web Mercator;
    - Lambert Conformal Conic with two standard parallels.
  - Only WGS 84 / GRS 1980 datums are accepted; any other is REFUSED (datum shift not built). The linear unit and the prime meridian are applied.
  - Shapefiles with a projected .prj are now transformed instead of refused.
  - **OPEN:** TM with a non-zero latitude of origin; other projections (Albers, polar stereographic, Mercator 1SP ellipsoidal); datum shifts (NAD27, ED50); the `TransformCoordinates` action (still refused) can now use crs.rs, given a WKT.

## Update 2026-11-30 (additive; nothing above is removed)
- **Since 11-26**, everything done or found is in:
  - `docs/evidence/full-review/NOT_BUILT_REGISTER.md` §L–§Q;
  - `docs/FULL_STATE_CAPTURE_2026-11-27.md` §12–§15;
  - `docs/GRAPH_PATH_DIVERGENCE_REVIEW_2026-11-30.md` §8–§14;
  - `docs/PIPELINE_TESTS_NEEDED_2026-11-30.md`, `docs/REAL_TEST_DATA_INVENTORY_2026-11-30.md`, `docs/VOICE_LIVE_CAPTURE_STATE_2026-11-30.md`;
  - ZERO_SHOT_CALL_REGISTRY §39–§40; CALL_SITE_EXPANSION_REVIEW §A rows 57–69.
- **Remaining, consolidated:**
  1. O1 host memory growth (cause);
  2. the restart + live verification of N1–N10;
  3. the 18 Q call sites;
  4. the Voice Box P1–P7 runs / edits;
  5. the real-data acquisition (batch 1 paused; batches 2+ via web_search → URL link → download_check);
  6. L7 graph-mcp test conversion;
  7. the OMEX span unit;
  8. EEG native readers on real recordings;
  9. operator decisions (P1, P9, the OpenRouter key, live-training readiness).

- **2026-12-01 consolidated remaining list:** docs/evidence/full-review/REMAINING_2026-12-01.md (A blocking the presentation, B built-not-live, C live defects, D designed-not-built, E Voice Box, F earlier sections, G data, H decisions).
