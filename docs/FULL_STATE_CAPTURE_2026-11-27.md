# Full state capture: 2026-11-27

> **Operator, 2026-11-27:** "ensure we can natively edit on the graph with everything on the graph, and create and modify, nothing lost … a full state capture of all … all other modalities … all ledgers … all new findings, state of all open, done and new to capture."

**Status of everything below:** all of it is EDITED. Nothing is compiled, built or tested; the build pass runs on the operator's go.

**Ledgers this document indexes (§9):**
- ALL_REMAINING_WORK (§0–§16);
- SUPERSEDED_CODE_REGISTER;
- CAPLESS_HANDLING_REVIEW;
- HEADLESS_PROCESS_AUDIT (round 2);
- CONFIDENCE_FIELD_INVENTORY;
- EXTRACTOR_CONVERGENCE_PORT_LIST;
- CHECKLIST (2026-11-27 entry).

---

## 0. The principle this capture is organised around

The graph is the place where everything lives and is worked on:
1. **Create:** every input becomes nodes and relationships, with the FULL measured content: geometry, series, attributes, provenance.
2. **Read back:** a graph loads exactly as it was stored. No invented fields, no silently emptied parts.
3. **Modify:** UpdateGraph, hooks, links and refinement change THAT graph, the one the host indexes and spans out over. Not a side copy.
4. **Nothing lost:** no caps, no slices, no dropped records, no stripped geometry. Unreadable input is captured for review, never discarded.
5. **Honest outputs:** an action that did not do its work fails with the reason. Never a success with nothing, or with invented values.

Each item below is labelled by which of these it serves.

---

## 1. NEW CRITICAL FINDING: G-EDIT. Most modality graphs cannot be modified (or queried / exported) by the id they return

**Where:** 17 crates (BCI, biology, CAD, control, depth, electromagnetic, geospatial, haptic, hyperspectral, IMU, kinematics, network, proteomics, radar, sonar, sound, thermal). Read in depth; the same structure is in each.

**What happens:**
1. CreateGraph builds the graph under a locally generated id N.
2. `executor.save_graph` writes it to `<zsei>/local/<m>_graph_<N>.json`, twice (after "created" and after "enriched").
3. `persist_<m>_graph` creates the ZSEI container C, writes `graphs/<m>_<C>.json`, points the container's `object_store_path` at it, then sets `graph.graph_id = C`.
4. The output returns `graph_id: C`.

**Consequence:**
- Every later action takes `graph_id = C` and calls `executor.load_graph(C)`, which reads `local/<m>_graph_<C>.json`. **That file was never written.** This hits UpdateGraph, QueryGraph, TriggerSemanticHook, LinkToModality, ExportProduct, HeadlessProcess, StreamToUI, Segment and the rest.
- So the graph the host knows **cannot be modified, queried, streamed or exported** through its own id.
- Where an action does load a graph (by N), its `save_graph` writes ONLY the local copy. The registered `graphs/<m>_<C>.json`, which the host's span-out / graph_index / `/graph/query` read, never sees the change. **Two copies diverge; the indexed one is stale.**

**3D (variant):** the internal id is kept, so loads work. But the registered `graphs/3d_graph_<id>.json` is written once at creation, and every later `save_graph` goes only to `local/`, so it is stale.

**The other 9 crates** (audio, chemistry, dna, eeg, image, math, text, video, code) use `get_graph` from the registered sidecar (`graphs/<m>_<id>.json`):
- chemistry / eeg / audio / video / image were fixed today to read it faithfully.
- **Checked 2026-11-27 (read, not run): UpdateGraph write-back.**
  - **audio, chemistry, dna, eeg, video:** `update_graph` applies the updates IN MEMORY, returns success, and **never writes anything**. Every modification is silently LOST: a fake-success modify.
  - **image:** writes back (`persist_image_graph`). **math:** writes back (`fs::write`).
  - **text / code** (`update_graph` is a method): still to read.

**Fix (next edit, one pattern, every crate): ONE copy, the registered one.**
- `save_graph` writes the full graph to `graphs/<m>_<id>.json` (the path the container points at), durable replace.
- `load_graph` reads it.
- `persist_<m>_graph` writes there once, with the container id as the id, before any later save.
- A legacy `local/` file is migrated on first load (read, then saved to the registered path), never silently ignored.
- The host is told of modifications through the existing ripple (`UpdateContainer`), so span-out / graph_index / keywords see the new content.

**Test rows (for the build pass):**
- create → update by the returned id → query → export;
- the registered file equals the local view; the host `/graph/query` sees the update.

---

## 2. Per-modality state (graph-native view)

Legend:
- **R** = native reader(s) for raw files.
- **Geom** = full geometry / series kept on the graph.
- **Exp** = export writes a real file.
- **G-EDIT** = §1 bug present.
- **legacy** = Python legacy kept explicit-only.

### Fully native modalities (17 crates with the G-EDIT bug)

**3D**
- R: OBJ / STL / PLY / glTF (earlier).
- Exp: real (ExportScene).
- G-EDIT: **variant** (registered copy is stale).
- Open: StepSimulation / ApplyModifier / Boolean / LOD made honest (refuse); general tessellation C5b.

**BCI**
- Exp: refused (no writer).
- G-EDIT: **yes**.
- Open: LLM self-reported states (confidence cleanup); export writers.

**biology**
- R: ReadRegulatoryNetwork (GRN) **new 2026-11-27**.
- Exp: refused.
- G-EDIT: **yes**.
- Open: GEO series matrix native reader + PCA / Welch / permutation (expr port); craft-mcp grn study port.

**CAD**
- R: STEP / IGES / BRep / FCStd; **KiCad .kicad_pcb new 2026-11-27**.
- Exp: refused (part / drawing).
- G-EDIT: **yes**.
- Open: C5b tessellation (TessellateToMesh now refuses, was fabricated); C8; IGES orientation; PMI / assembly; ee-mcp pcb_study port.

**control**
- Exp: real (JSON only).
- G-EDIT: **yes**.
- Open: other export formats.

**depth**
- R: PCD / LAS (LAZ refused).
- Geom: clusters keep centroid + bbox only.
- Exp: refused.
- G-EDIT: **yes**.
- Open: geometry audit (cluster membership, plane polygons); `euclidean_cluster` is UNUSED dead code (silent size-drop + O(n²)), to wire properly or remove after review; LAS / PCD streaming.

**electromagnetic**
- Exp: refused.
- G-EDIT: **yes**.
- Open: sidecar `<file>.ozone.json` parameters.

**geospatial**
- R: GeoJSON / GPX / KML, plus **new 2026-11-27**: KMZ, Shapefile, OSM XML, CRS transforms.
- Geom: **FIXED 2026-11-27** (polygons + holes, lines, tracks + timestamps).
- Exp: **REAL 2026-11-27** (GeoJSON / CSV / GPX / KML).
- G-EDIT: **yes**.
- Open: OSM PBF; TM with non-zero origin, Albers / polar / datum shifts; region-region holes in `exact_relation`; GPX segments; spatial index; the 80-character evidence cut; Terrain / Overlay / time-Coverage now refuse (were fabricated).

**haptic**
- Exp: refused.
- G-EDIT: **yes**.
- Open: sidecar; LLM self-reports.

**hyperspectral**
- R: ENVI.
- Exp: refused.
- G-EDIT: **yes**.
- Open: ENVI band streaming; ClassifyLandCover now refuses (was fabricated).

**IMU**
- Exp: refused.
- G-EDIT: **yes**.
- Open: K14 span Measure; sidecar.

**kinematics**
- R: URDF; **BVH new 2026-11-27**.
- Geom: BVH full series.
- Exp: refused.
- G-EDIT: **yes**.
- Open: MJCF / C3D / OSIM / SDF; AnalyzeGait from BVH; From3D / FromCAD now refuse (were empty successes).

**network**
- R: **ReadEdgeList new 2026-11-27**.
- Exp: real.
- G-EDIT: **yes**.
- Open: dense-network sharding; similarity blocking.

**proteomics**
- R: FASTA / PDB / mmCIF.
- Exp: refused.
- G-EDIT: **yes**.
- Open: structural alignment (salvage).

**radar**
- Exp: refused (already honest).
- G-EDIT: **yes**.
- Open: CAP-track; sidecar.

**sonar**
- Exp: refused.
- G-EDIT: **yes**.
- Open: CAP-track; sidecar.

**sound**
- Exp: real.
- G-EDIT: **yes**.

**thermal**
- R: grid arrays; **ComputeTileZones new 2026-11-27**.
- Geom: **FIXED 2026-11-27** (ComputeGridRegions `pixel_runs`).
- Exp: refused.
- G-EDIT: **yes**.
- Open: FLIR rjpeg / fff.

### Modalities read through the registered sidecar (9 crates)

All nine are open for: G-EDIT check (do mutations write back?).

**audio**
- R: WAV etc.
- Exp: n/a.
- **Fixed today:**
  - native chords + sections;
  - hop never skips samples;
  - 5000-beat cap removed;
  - Describe measures every window (was 5, max 200);
  - get_graph honest;
  - confidence cleaned.

**chemistry**
- R: molparse (XYZ etc.).
- Exp: n/a.
- **Fixed today:** get_graph was FAKE (empty graph for any id), now loads.
- Open: SMARTS / MACCS / conjugation / stereo; logP / DIWV data.

**code**
- R: rust symbols (syn).
- Exp: real.
- Open: Python / JS / TS grammars.

**dna**
- R: FASTA / GenBank; **Newick new 2026-11-27**.
- Exp: n/a.
- Open: reverse-strand wrap ORFs; craft-mcp phylo study port.

**eeg**
- R: EDF / BDF / EEGLAB / MAT; **BrainVision + GDF 2.x new 2026-11-27**.
- Exp: n/a.
- **Fixed today:**
  - get_graph was FAKE (300 s / 256 Hz / 19 channels invented), now loads;
  - SignalWindows native.
- Open: FIF / CNT / MFF; GDF 1.x; `.vmrk` / `.eeg` linked alone (sidecar rule).

**image**
- R: PNG / JPEG / GIF / BMP.
- Exp: n/a.
- **Fixed today:** confidence removed; decode guard is memory-based; get_graph name / time.
- Open: tiled decoding; dominant top-6 (decide).

**math**
- Exp: n/a.
- **Fixed today:** confidence removed crate-wide.

**text**
- R: StructureDocument **new**.
- Exp: n/a.
- **Fixed today:** serve-handler action substitution.

**video**
- Exp: n/a.
- **Fixed today:** Scene cut_score measured; confidence removed; get_graph honest.

### uidocument
- Truncation to the removed host limit is gone; full text / attributes kept; unmapped relations reported; invented confidence numbers removed.
- Open: rename `confidence` classes to `basis` (rules / svg / a11y_json).

---

## 3. DONE on 2026-11-27 (commits `01b392c` … `5d1607c`; full lines in CHECKLIST)

**Convergence** (Python extractor → native engine; `<name>_legacy` kept explicit-only per the LEGACY rule):
- geo, text, sigseries, grid, net, phylo, grn, pcb;
- audio chords + sections (Python kept as the parity reference).

**New native readers:**
- KMZ, Shapefile, OSM XML, CRS (TM / UTM, Web Mercator, LCC);
- TransformCoordinates (real projected → 4326);
- BrainVision, GDF 2.x, BVH;
- GRN, Newick, KiCad, edge lists.

**Fabrications refused** (they claimed success):
- 13 export arms;
- CAD TessellateToMesh; hyperspectral ClassifyLandCover;
- geospatial Terrain / Overlay / time-Coverage (and its invented 5000 m default);
- kinematics From3D / FromCAD;
- 7 query catch-alls;
- the chemistry / eeg fake graph loaders; invented sources and times in the audio / video / image loaders.

**Silent loss removed:**
- serve handlers substituted a different action;
- audio hop skipped samples;
- geospatial 3- / 5-point sampling;
- uidocument truncation;
- grid single tiles; net self-loops / repeats; GRN autoregulation + invented +1 sign;
- KiCad 5 / arcs; Newick annotations / multi-tree;
- expr median fill; model-prompt slices (batching / pair-batching);
- host `read_jsonl` (one bad byte emptied a file);
- geometry stripping (geospatial, thermal).

**Caps:**
- MemAvailable guards (graph_build, 5 MCPs, image decode);
- `maxBuffer` → Infinity (20 tool modules);
- sharded recording;
- default limits removed (queries, logs, Describe).

**Confidence:**
- removed (math, text, audio, video, image, methodology_create, 18 relation JSON sites, uidocument numbers, semantic_relations);
- measured values renamed;
- host `Relation.verification` added (it was stripped on every round-trip).

**Review capture:**
- `shared/llm_review.rs` (18 crates + control);
- `GET /capture/unparsed-replies`;
- the host's one JSONL reader.

**Studies kept current but honest:** grn sign words, pcb_study KiCad 5 / arc counts, phylo multi-tree / annotation counts, expr complete-probe analysis.

---

## 4. Bug classes found, and where each was searched

| class | fixed | still to search / open |
|---|---|---|
| fake success (claims work not done) | exports (13), tessellation, land cover, terrain, overlay, coverage, From3D / FromCAD, query catch-alls, fake loaders | HeadlessProcess NOTE-ONLY ops (13) + "SOMETHING" ops; 7 crates to read by hand (ledger §9) |
| G-EDIT (modify / query / export by the returned id fails; divergent copies) | — | **all 18 crates (§1)**; mutation write-back in the 9 sidecar crates |
| geometry / series stripped in the graph | geospatial, thermal | depth, hyperspectral, CAD faces, sonar / radar tracks, IMU trajectories (CAPLESS §geometry) |
| silent drop / skip / sample | listed in §3 | depth `euclidean_cluster` (unused); consciousness readers (voice_loop, chat_signal) |
| invented values (constants presented as measurements) | listed in §3 | consciousness constants; ToneProfile; self_awareness formula; host AMT confidence |
| fixed caps / slices | listed in §3 | image dominant top-6 (decide); timeouts (progress-based?); affinity base64 / browser download / farm 32 KB bounds (DECIDE) |
| self-reported confidence | 6 crates + relations | host + UI pass (84 lines, CONFIDENCE inventory); uidocument class rename; consciousness |
| unreadable model output dropped | 18 crates captured | reader → review / refinement loop; retry policy per call site |
| lossy file readers | host + 9 earlier sites | consciousness 2 sites |

---

## 5. OPEN: everything not yet edited (consolidated; source ledger in brackets)

**A. Graph-native (this capture; highest):**
1. G-EDIT single-copy fix (§1), 18 crates, plus mutation write-back in the 9 sidecar crates.
2. Geometry kept on the graph for depth / hyperspectral / CAD / sonar / radar / IMU.
3. Exports: real writers per format for depth (PLY / XYZ / OBJ), thermal, biology, sonar, IMU, BCI, hyperspectral, proteomics, kinematics, CAD, haptic, radar, EM. A writer needs the geometry first (A2).
4. Geometry-less features (OSM etc.) as graph nodes, not only reported rows.

**B. Readers / formats [ALL_REMAINING §1.9, §1.10]:**
- OSM PBF; Simulink; FLIR rjpeg / fff;
- MJCF / OSIM / C3D / SDF;
- EEG FIF / CNT / MFF; GDF 1.x; LAZ; HDF4; v7.3 HDF5 .mat;
- native npz / npy / csv array readers (sigseries / grid still read arrays in numpy);
- GEO series matrix (expr);
- capless streaming: ENVI bands, MAT elements, EEGLAB embedded, LAS / PCD.

**C. Study ports (current Python → native):** craft-mcp phylo, grn, expr; ee-mcp pcb_study; craft-mcp video (parity reference).

**D. CRS:** TM with a latitude of origin; Albers; polar stereographic; Mercator 1SP ellipsoidal; datum shifts (NAD27 / ED50).

**E. Other open edits [ALL_REMAINING §1]:**
- sidecar `<file>.ozone.json` (radar / sonar / EM / IMU / haptic / BCI raw);
- CAD C5b / C8 / IGES orientation / PMI;
- parsers (Python / JS / TS);
- chemistry SMARTS / MACCS / conjugation / stereo;
- salvage leftovers;
- CAP-diar / CAP-track;
- K17 emission per modality + ratchet;
- K14 span Measure (IMU / radar / video / hyperspectral);
- relationship kinds 2–4;
- I10 hubs;
- browser-mcp Xvfb;
- similar past tasks.

**F. Voice [Y / K / X ledgers]:**
- Y17 grid run;
- X7 profile route;
- levers L5 / K9 / K3 / K6 / K11;
- reference voices as graph entities;
- living baseline;
- LID;
- IPA stress translation (non-English);
- V8 CJK.

**G. Confidence:** host + UI pass (§4); uidocument rename.

**H. Review loop:** read `llm_unparsed_review.jsonl`; a retry / strength-N policy per call site.

**I. Context [ALL_REMAINING §0, §5]:** host-native step-context assembly; 21's extra keyword search (training signal, KEPT); mid-step re-gather. All three are operator decisions.

**J. UI (last) [§6]. K. Consciousness (last) [§7], plus: default limits 10 / 20 / 50, voice_loop / chat_signal readers, constants.**

**L. LEGACY retirements:** each `_legacy` file is retired only after its native path is built, run on the same data and compared (the register's gate).

---

## 6. Build-pass compile risk: modules written 2026-11-27 (none compiled)

**New files:**
- `text/structure.rs`;
- `eeg/signal_windows.rs`, `eeg/brainvision.rs`, `eeg/gdf.rs`;
- `network/edgelist.rs`; `dna/newick.rs`; `biology/grn.rs`; `CAD/kicad.rs`;
- `geospatial/shp.rs`, `geospatial/osm.rs`, `geospatial/crs.rs`;
- `kinematics/bvh.rs`;
- `shared/llm_review.rs`; `tools/shared/mem_guard.mjs` (node-checked).

**Larger edits:**
- the geospatial ExportProduct writers;
- thermal ComputeTileZones;
- the audio / video / chemistry / eeg / image loaders and persists;
- the confidence removals (struct field deletions in math / text / audio / video / image);
- host `Relation.verification` (13 literal sites);
- `durable_write::read_jsonl`;
- the grpc unparsed route.

**New deps (the generator scans them):** `zip` (geospatial), `regex` (text), `chrono` (geospatial).

**Specific things to watch:**
- recursive async calls with `Box::pin` (batching);
- `ref other` in the math query catch-all;
- closures capturing a mutable counter (kicad `num`);
- `let … else` (kicad, bvh, osm);
- `crate::xml` reuse in osm.

---

## 7. Decisions pending (operator) [ALL_REMAINING §5 + new]

- **New today:**
  - image dominant colours top-6 vs every bin;
  - affinity base64 / browser download / farm message bounds;
  - progress-based timeouts;
  - whether a GRS 1980 datum may be treated as WGS 84 (stated ~1–2 m) or must be refused.
- **Carried:**
  - context assembly;
  - `.cif` sniff;
  - OpenRouter key rotation;
  - auto_start;
  - the second ASR model;
  - K17 priority;
  - F gates;
  - L210;
  - H21;
  - X14 / SPSS;
  - Piper removal.

---

## 8. Next edits, in order

1. **G-EDIT fix** (§1), every crate, plus write-back checks in the sidecar crates.
2. **Geometry on the graph** for depth / hyperspectral / CAD / sonar / radar / IMU, then their export writers.
3. Readers (§5B); then study ports (§5C); then CRS extensions (§5D).
4. Confidence host + UI pass; review-loop reader.
5. UI; consciousness (last).
6. Build pass, runs, EU sync: on the operator's go.

---

## 9. Ledger index

- `docs/ALL_REMAINING_WORK_2026-11-26.md`: §0–§16, the running list.
- `docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md`: every `_legacy` file and parity reference, with its retirement gate.
- `docs/CAPLESS_HANDLING_REVIEW_2026-11-26.md`: caps, slices, readers, geometry stripping.
- `docs/HEADLESS_PROCESS_AUDIT_2026-11-26.md`: fake-success audits, rounds 1 and 2.
- `docs/CONFIDENCE_FIELD_INVENTORY_2026-11-26.md`: per-crate status and the host inventory.
- `docs/EXTRACTOR_CONVERGENCE_PORT_LIST_2026-11-26.md`: convergence status.
- `CHECKLIST.md`: the additive 2026-11-27 entry.
- Earlier, still current:
  - PIPELINE_USAGE_AND_SUPERSESSION_REVIEW;
  - CONTEXT_FLOW_SPANOUT_FANOUT_AGGREGATION_REVIEW;
  - SUPERSESSION_SURGERY_AND_CONTEXT_REVIEW;
  - SALVAGE_LEDGER;
  - SECURITY_MCP capture;
  - WORKSPACE_EXTENSION_MATRIX;
  - LIVE_SURGERY_TEST_PLAN;
  - MASTER_TEST_GUIDE;
  - TEST_ROWS_PER_EDIT;
  - NOT_BUILT_REGISTER;
  - FULL_STATE (§13.x);
  - the K / X / Y ledgers.

---

## 10. G-EDIT fix: EDITED 2026-11-27 (after this capture; uncompiled)

**17 crates** (BCI, biology, CAD, control, depth, electromagnetic, geospatial, haptic, hyperspectral, IMU, kinematics, network, proteomics, radar, sonar, sound, thermal):
- `persist_<m>_graph` writes the FULL graph under the container id it returns.
- `load_graph` reads that registered file first (an error names the file on a schema mismatch); legacy `local/` only when no registered file exists.
- `save_graph` rewrites the registered file once it exists (durable tmp + rename); before registration, `local/` as before.
- So create → modify / query / export by the returned id works, and the host indexes the modified graph.

**3D:**
- The registered file now holds the full graph (+ `zsei_container_id`); later saves rewrite it, keeping that key.
- Load reads it, falling back to `local/` for a pre-2026-11-27 partial registered file.

**audio, chemistry, dna, eeg, video:** `update_graph` now WRITES the updated graph back (it was lost in memory).

**text:**
- UpdateGraph writes back (it was an in-process cache only).
- Insert / Reorder were EMPTY arms reporting success: now refused.
- A schema-mismatched file is logged, not "not found".

**Semantic hooks:**
- 7 crates (audio, chemistry, dna, eeg, video, image, math): `trigger_semantic_hook` did NOTHING and returned success. Now success false, with the reason.
- **Host `graphs.rs` PASS 2:** marked every graph `SemanticEnriched` regardless of the hook result. Now it advances only on a reported success; otherwise it warns with the reason.

**Still OPEN:**
- **Host notification of a modification:** `save_graph` is synchronous and writes the file; the container's keywords / topics are not refreshed after an edit. Needs an `UpdateContainer` ripple from the async callers, or a beacon on `graphs/`.
- **Graphs registered before 2026-11-27:** their registered file is partial and their full copy sits under an old local id (no mapping), so they must be RE-EXTRACTED (RUNS step "re-extract").
- **Real semantic-hook processing** for those 7 modalities (today: an honest refusal).
- **code / math / image:** confirm their write-back paths at the build pass.
- **Test rows:** create → update by id → query → export → host `/graph/query` sees the update, per crate.

---

## 11. BUILD PASS (operator go, 2026-11-27): results so far

**Generator, write step only:**
- `scan_deps` / `toml_for` / `wire_serve_module` were applied to all 59 crates. Its `cargo check` of every crate was NOT run: that is the memory-heavy path; each crate is built under the guard instead.
- 29 Cargo.toml files changed. Mostly dependency reorders. **Additions:** `zip` (geospatial), `reqwest` (library_tab). **Other:** spss header comment replaced, version 0.1.0 → 0.4.0; ozone_serve wired into spss.

**Host `cargo check`:** 1 error, now FIXED.
- `src/auth/mod.rs:107` built a `KeyEntry` without the `device_type` / `primary` fields added on 2026-11-26.
- Re-check: clean (warnings only).

**Host `cargo test --lib`:**
- **First attempt:** OOM-killed at the 3500 MB cap during the test link. Re-run with `CARGO_PROFILE_DEV_DEBUG=0` and a 4500 MB cap.
- **Result:** 389 passed, 3 failed. All three were fixed, and the re-run gives **392 passed, 0 failed**.
  1. **`durable_write` retry test:** the wait loop counted '\n' characters. After failures the first successful append starts with a protective '\n', so the loop stopped early. Fixed to count rows. The worker was correct.
  2. **`graph_index` histogram test:** the expectation was wrong. 4 bins over 0..200 are 50 wide, so 100 and 140 both fall in bin 2. Fixed to [0,0,2,0]; the code was correct.
  3. **`graph_fanout` classification test:** a REAL bug. The H9 edit (2026-11-25) put "Overlaps" in the Flow list, shadowing its Spatial meaning. Removed from Flow. **Recorded:** "OccursDuring" in the same Flow list shadows its Order entry (decide which).

**In progress:**
- host `cargo build --release` (4500 MB cap);
- pipelines next, one at a time (`build_pipes.sh`, release, shared `target/pipelines`), in the order audio → voice → spss → eeg → the rest; then per-crate `cargo test`.

**Memory note:** the 3500 MB default cap is too small to link the host's test binary. Use `CARGO_PROFILE_DEV_DEBUG=0` and 4500 MB, or raise the guard default (a DECISION; not changed in the script).

---

## 12. STATE AT RESUME (2026-11-30): the build pass was interrupted by a session restart (2026-11-28 07:32)

**Built with the current code** (binary mtime 2026-11-27 22:12–22:29):
- host release `target/release/ozone-studio`;
- pipelines (9): audio, voice, spss, eeg, text, geospatial, thermal, biology.

**Host tests:** 392 / 392 pass (§11).

**Failed in the build, FIXED, committed `c98b20a`, NOT yet rebuilt:**
- **eeg:** fixed and rebuilt OK earlier. My module inserts had moved the `#[path = "../../shared/matfile.rs"]` attribute off `mod matfile` (it attached to `mod gdf`); ambiguous float in the GDF chunk loop.
- **CAD:** the native STEP / FCStd / IGES / BRep calls passed `executor` where `&PipelineExecutor` is taken (2026-11-25 / 26 edits).
- **network:** the HeadlessProcess `match op` lost its closing brace (2026-11-26 not_done edit).
- **dna:**
  - `genbank.rs gc_percent`: a `//` comment placed MID-LINE swallowed the rest of the function (the prot_nodes comment-swallow class, again);
  - two dangling `///` doc comments left by the 2026-11-26 confidence-field removal.

**NOT YET BUILT (48):**
- **modalities (18):** 3D, BCI, IMU, chemistry, code, control, depth, electromagnetic, haptic, hyperspectral, image, kinematics, math, proteomics, radar, sonar, sound, uidocument, video;
- **general (14):** blueprint_create, context_aggregation, file_link, library_tab, methodology_create, package_link, prompt, settings_tab, task_manager, traversal_ml, url_link, web_search, workspace_tab;
- **consciousness (17):** built only (not edited; consciousness stays last for EDITS).

**NOT YET RUN:**
- `cargo test` per pipeline crate (the new modules' tests: crs UTM known point, uidocument "not truncated", semantic_relations verification, …);
- the graph-mcp / ears / voicebox Python and node checks.

### 12.1 Bug classes the build pass exposed (to search for at every later edit)

| class | instance | how to prevent |
|---|---|---|
| attribute displaced by an inserted line | eeg `#[path]` moved from matfile to gdf | insert new `mod` lines AFTER a `#[path]`-attributed module, never between the attribute and its item. All crates were scanned: no other instance |
| mid-line comment swallows code | dna `gc_percent` (and prot_nodes earlier) | never append `// comment` to a one-line function body; scan `// …` followed by code tokens on the same line |
| dangling doc comment after a field removal | dna Gene / SequenceFeature | when removing a field, remove or convert its `///` lines (scanned: only dna) |
| new struct field not added to every literal | host KeyEntry (`device_type` / `primary`) | grep every `Struct {` literal when adding a field (done for Relation.verification: 13 sites) |
| lost brace in a block rewrite | network HeadlessProcess | rewrite whole arms, not fragments; the compiler catches these |
| value vs reference at a call site | CAD native readers | — |
| wrong test expectation | graph_index histogram, durable_write wait loop | read a failing test's arithmetic before "fixing" code |
| classifier shadowing (first match wins) | graph_fanout "Overlaps" in the Flow list | a relation name in two lists: decide one (OPEN: "OccursDuring") |

### 12.2 Exact sequence from here (on rails)

1. **Rebuild CAD, network and dna** (the fixes in `c98b20a`).
2. **Build the 48 remaining crates** with `build_pipes.sh` (release, shared target, 4000 MB cap). Fix, commit, rebuild until all are OK. Consciousness crates are BUILT only; their compile errors get the minimal fix needed to build, recorded, with no behaviour edits.
3. **`cargo test` per pipeline crate** (`CARGO_PROFILE_DEV_DEBUG=0`, cap 4500, one at a time). Disk is 17 GB free; watch `target/pipelines/debug`.
4. **Python / node:** `py_compile` + `node --check` over the tools touched this week (graph-mcp extractors, ears-mcp, voicebox, security-mcp, shared). Then the craft-mcp tests that exist (test_expr etc.) if their data is present.
5. **Commit; update this capture (§13: results); CHECKLIST; handoff.**
6. **Then the remaining edits in §5 order:**
   - A: G-EDIT host refresh; geometry for depth / hyperspectral / CAD / sonar / radar / IMU; exports.
   - B: readers.
   - C: study ports.
   - D: CRS.
   - E: the rest.
   - G: confidence host + UI.
   - H: review loop.
   - I: decisions.
   - J: UI.
   - K: consciousness last.
7. **RUNS** (live surgery, voice, EEG, re-extraction of pre-2026-11-27 graphs) and the **EU sync**: on the operator's go.

### 12.3 Everything left (nothing dropped)

- **Open edits:** §5 A–L (unchanged), plus §10's open items (host refresh after an edit, re-extraction of old graphs, real semantic hooks, code / math / image write-back confirmation).
- **New decisions:**
  - "OccursDuring" Flow vs Order;
  - the guard default cap (3500 MB is too small for host test links);
  - the earlier list in §7.
- **Ledgers:** §9 index (ALL_REMAINING §0–§16, SUPERSEDED register, CAPLESS, HEADLESS round 2, CONFIDENCE inventory, convergence list, CHECKLIST, K / X / Y ledgers, LIVE_SURGERY_TEST_PLAN, MASTER_TEST_GUIDE, TEST_ROWS_PER_EDIT, NOT_BUILT_REGISTER, SALVAGE_LEDGER, the security capture, the workspace matrix).

---

## 13. STATE 2026-11-30 (after the divergence correction): where everything stands

**Build pass** (operator go):
- **Builds clean:** the host check; all 59 pipelines in release (`39adb8d`), plus later rebuilds of text, geospatial, CAD, dna, math and eeg.
- **Host unit tests:** 392 / 392 (2026-11-27).
- **NOT yet done:**
  - the host RELEASE rebuild (the binary is from 2026-11-27; the host changed since: auth fix, `/graph/file`, file_reader, graphs PASS 2);
  - per-crate pipeline `cargo test` (the first run was refused by the memory guard because I ran the Python tests alongside);
  - graph-mcp extractor tests in their legacy-comparison form.

**Divergence (GRAPH_PATH_DIVERGENCE_REVIEW):**
- **Kept:** stage 1 (ONE host graph per host-owned file; the graph tool returns it; `legacy: true` = an inline comparison).
- **Reverted / dropped:** stage 2 (moving graph-tool formats into CAD / dna / eeg). It was my invention; the route table is the design.
- **Full account:** review §8–§13.

**EEG:** confidence / quality removed (doctrine); band powers on the graph.

**Fixed bugs that stay:**
- dna / math node-id collisions;
- the text failed-analysis fix;
- the `.npz` member-based route (**OPERATOR CONFIRMATION PENDING:** extension re-routing is an operator decision);
- dna duplicate `Translate` (kept as TranslateFrame), code duplicate Default, task_manager call site, network brace, dna gc_percent comment swallow, eeg `#[path]` displacement, CAD `&executor`, voice notes race, math stdin.

**New classes to search everywhere** (next audit rows):
1. **MEASURED data never put on the graph** (EEG band powers were). Audit every modality: analysis fields that create_graph drops.
2. **Comments claiming a hook / call site judges something.** Verify each one, or remove it.
3. **New edge types not in `graph_fanout::classify`.**
4. **Literal structs missed when a field is added** (KeyEntry), **mid-line comment swallow**, **attribute displacement** (§12.1).

**Order from here (no new paths):**
1. Host release rebuild; per-crate pipeline tests, run alone; fix failures on the DESIGNED path only.
2. Commit; update this capture, CHECKLIST, ALL_REMAINING.
3. The audits (1)–(3) above.
4. Then §5 of this capture (A–L) in its order. The convergence items for host-owned formats are DONE by stage 1. The graph-tool-route formats keep the graph tool on native readers.

## 14. PIPELINE TEST PASS (2026-11-30, run alone under the guard; host release rebuilt 08:28)
**Result:** 53 / 60 crates passed first time. The 7 failures and their outcomes:

| crate | failure | cause | outcome |
|---|---|---|---|
| chemistry | `CompareMolecules` must error | similarity is MEASURED natively since 83335c4 (11-26, §A row 35); the test predates it | test now checks the real value (same molecule 1, CCO vs CCN strictly between 0 and 1). OK |
| control | (s+1)³ "roots did not converge"; then k = 0.9972 | Durand–Kerner step test cannot pass for repeated roots (attainable ~ε^(1/3)); DC gain read from an unsettled simulation | backward-error stop (\|p(z)\| ≤ 8ε·Σ\|a_k\|\|z\|^k); exact DC gain num(0)/den(0). The test never passed before. OK |
| geospatial | a line entering a polygon THROUGH its vertices was not "passing through" | only proper crossings / line vertices were checked (code from 10-31) | split each segment at every boundary meeting; locate the midpoint of each piece. OK |
| radar | range 1498.96 m expected | the TEST input slope was 1e6 Hz/s (gives ≈1.5e6 m); the code R = c·f_b/2S is right | test slope 1e9 Hz/s (what its stated answer assumes). OK |
| video | test target did not compile (`LocalVideo` lacks Debug) | — | `#[derive(Debug)]`. OK |
| text | `test_analyze_text`; `test_create_and_query_graph` | (1) MockExecutor canned replies → the call site gives no sentences → the designed FAILED analysis (7831064); (2) CreateGraph needs the live ZSEI host | (1) asserts the designed failure + its message; (2) `#[ignore]` with the reason: run against the live host (no mocks). OK, 1 ignored |
| audio | `tempo_from_a_click_train`: chords on a click train = ["N", "B", "N"] | the 11-27 chord PORT is faithful to music_study.py (Pearson r > 0.6). Pearson is scale-free, so a pitchless broadband chroma can match a triad | **OPEN DEFECT, test left failing on purpose** (it tells the truth). Fixing it needs a decision: a chroma measurement fix (bin-density bias) and / or a call site "is this a chord?" (§A row 62). Not invented here |

**Also verified today:**
- **KiCad 10 boards** (`version 2026xxxx`) have no net table: the reader now lists the nets the items reference (code absent). LoRa_Node_Pro: 0 → 43 nets (= the 43 distinct names in the file), ConnectedTo 0 → 80; interf_u and ecc83-pp unchanged.
- **The graph-tool extractors on native readers** (pcb ×3, phylogeny, signal) run on real files; see the divergence review §14.

**Still open from this pass:**
- the audio chord defect;
- the text live-host test (`cargo test -- --ignored` with the host up);
- restarting the host on the new release binary (`/graph/file` live).

## 15. STATE 2026-11-30 (end of day): where everything stands (full detail in docs/evidence/full-review/NOT_BUILT_REGISTER.md sections L–Q)
- **LIVE today:**
  - security-mcp starts on call; the sensor ticks succeed;
  - tool-call events carry provenance;
  - a failed pipeline Analyze = failed_analyze, retried;
  - KiCad 10 nets.
- **Host STOPPED** at ~23:03 UTC (graceful, imminent OOM: RSS 4.6 → 5.7 GB in 16 min; cause unknown, sampler ready). The download walk is PAUSED (watchdog).
- **Built in the restart window** (results in the register when the job ends):
  - L16 text offsets; the actors created-only (the root cause of the re-expansion loop);
  - M2 nested call sites through the chain; M4 no self-votes (voice + text); M3 chord basis;
  - N8 labels; L6 native .npz; voice capture fixes;
  - k_validation test race fix.
- **Reconciled:**
  - 83 call-site labels code ↔ registry (19 added, §40; no orphans);
  - Voice Box ledger items carried into the register (P1–P11);
  - 18 designed-not-built call sites listed for building (Q).
- **Decisions open (operator):**
  - live renders → evaluation set (P9);
  - Y17 table decisions (P1);
  - the OpenRouter key / vault unlock;
  - live-training readiness, before keyword continuous training is left on unattended.
- **Next:**
  - finish the build window;
  - investigate O1 with the sampler;
  - restart (operator);
  - resume the download walk with M2 live;
  - build the Q sites;
  - run the voice P2 order.

## 16. STATE 2026-12-01 (live surgery W1–W3; full detail: NOT_BUILT_REGISTER S1–S15 + T1–T11; consolidated list: evidence/full-review/REMAINING_2026-12-01.md)
- **Host:**
  - stable with MALLOC_ARENA_MAX=2 (O1: arena fragmentation was the 4.7 GB growth; now ~0.74 → ~1.0 GB over 3 h+);
  - guarded (graceful stop at 4.5 GB).
- **Vault:**
  - the label incident was fixed (S1);
  - OPENROUTER_API_KEY set by the operator;
  - status-bar unlock built (S4);
  - no unlock across restarts, no audit blanking (operator);
  - config.toml api_key LEFT (it IS what chain calls use; S4 correction).
- **Voice:**
  - BitNet confirms voices again (S11 / S11b / S11c, both optional routes);
  - spoken 12:25, 13:04, ~13:17 UTC;
  - confirmation votes captured from the next build (T6).
- **Real-file graphs** (16 files):
  - 7 complete: speech 53987, audio 53988, EEG 53989, phylogeny 53893, image 54163, PCB 54165, video 54171;
  - 6 repaired + queued: DNA 54227, chemistry 54228, geo 54229, 3D 54230, CAD 54231, robot 54232;
  - text transcript failed on the old 1800 s kill (T1 removes it; T1b resume-from-progress open);
  - karate.gml re-routed to graph tool network (T3);
  - IMU csv stays text (T11).
- **Decided today (T):** never kill (pause / resume); rejected candidates kept for review; .gml → network; 3-way votes; vote exclusion; voice-vote capture; one AMT walk per candidate; two indicators; self-heard = evaluation; live training OFF; IMU csv map.
- **Root causes found today:**
  - S5 (fine modality names vs the coarse container enum);
  - S6 (task executor walked amt-loop records → self-feeding AMTs);
  - S7 (exclusion compared chain ids to reported labels);
  - S10 / S11 (BitNet prompted outside its chat format);
  - S15 (executor soft ceiling killed a waiting text job).
- **Open next window:** T4, T1b, T8; Q sites; Voice Box P1–P11; data batches 2+; results display + presentation.
- **§16 add (2026-12-01 14:25 UTC, W4):**
  - Host restarted 14:10 with T1 / T2 / T3 / T5 / T6 / T7 + the S11 vote parser.
  - T6 LIVE-OK.
  - S19 found and fixed (T5b: exclude_models dropped by pipeline 9; prompt tests 3 / 3).
  - Voice speaking (14:18:45).
  - Transcript running with no time kill.
  - Findings S16 (doctrines vs methodologies), S17 (keyword_validate 28,636 failures, no pause), S18 (493 card_number holds).
  - Call-graph deck published (10 slides).
- **§16 add (2026-12-01 ~15:25 UTC):**
  - **Live-OK:** T5 + T5b (votes skip the proposer, 14:29); T2 (rejected candidates kept, 14:45; 33 rows, all from FAILED votes).
  - **S20:** BitNet concurrent votes 219–334 s each.
  - **S21:** OpenRouter free pool rate-limited (per-minute + daily) and a tool-only model served.
  - **T4:** built + tested (text 45/0/1, host 395/0); host release building; the restart makes it live.
  - **Transcript:** detections served to line 34 (exact offsets); every line rejected on failed votes until T4.
