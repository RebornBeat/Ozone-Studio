# FULL STATE CAPTURE + every gap, dwelt on — 2026-11-25 (HEAD after 456085c)

Operator: "do a full state capture of all, update all docs and dwell on all gaps, identify all remaining, no omission."
This document supersedes nothing. It sits above `MASTER_STATUS_AND_REMAINING_2026-11-25.md` (§0–§12, still valid) and every ledger, and is the one place that lists **every** open item with its kind:
- **EDIT:** code still to write.
- **RUN:** operator-controlled execution.
- **DATA:** must be downloaded through quarantine / `download_check`.
- **DECISION:** the operator decides.
- **PARKED:** the operator deferred it.

Numbers below were measured at capture time (audit run, dependency dry-scan, git). Nothing here is estimated unless it says so.

---

## 1. The truth about build and test state

| fact | measured |
|---|---|
| last compile-verified commit | `6545cec`. The host library and the audio / eeg / BCI / voice / spss pipelines compiled there, capped at -j1 and 3.5 GB. The EEG `Measure` unit test passed. |
| Rust files changed since `6545cec` | **45**, across **27 pipeline crates + the host**. |
| crates changed since `6545cec` | 3D, audio, biology, CAD, chemistry, code, control, depth, dna, eeg, electromagnetic, geospatial, haptic, hyperspectral, image, IMU, kinematics, math, network, proteomics, radar, sonar, spss, thermal, video, voice, **plus the host** (`src/grpc/mod.rs`, `src/graph_index.rs`). |
| shared modules changed or new | `shared/align.rs`, `shared/feedback.rs` (new), `shared/matfile.rs` (new), `shared/recognize.rs` (new), `shared/spss.rs`. |
| new crate-local modules | `CAD/step.rs`, `CAD/fcstd.rs`, `CAD/iges.rs`, `CAD/brep.rs`; `chemistry/molparse.rs` (identity, stereo, hybridization, SSSR); `geospatial/geodesy.rs`; `image/vision.rs`; `code/rustsyn.rs`; `dna/genbank.rs`; `proteomics/seqprops.rs`. Every one is **uncompiled**. |
| tests | **None are written** for any new module listed above. The Rust ratchet test `tests/relationship_emission_ratchet.rs` exists but has never been compiled. |
| host + all tool servers | **DOWN** since the restarts. auto_start is the operator's per-tool opt-in and was not changed. |
| builds must use | `tools/build_guarded.sh`: `build_guard`, then -j1, MemoryMax 3500M, swap off. |

**Found during this capture (fixed as edits):**
- **The crate generator would have silently broken builds.** `tools/gen_pipeline_crates.py` rewrites every pipeline `Cargo.toml`, and it scanned only `main.rs` with a dependency table that lacked 7 crates.
  - A regeneration would have **dropped**: `zip` (CAD `.FCStd`), `syn` + `proc-macro2` (code `ParseRust`), `image` features webp/tiff/exr (vision), `symphonia` (decode in audio/sound/spss), `sha2` (consciousness_integrity) and `ed25519-dalek` (auth).
  - Fixed: it now scans every module file plus `#[path]` shared modules, and the table carries all 7.
  - A dry comparison (no cargo) over all 83 crates now differs only by **unused** dependencies: `reqwest` in zero_shot_simulation, and `flate2` in hyperspectral, which no Rust code there uses (the hyperspectral .mat work is in Python via `tools/shared/native_mat.py`).
- **`gen_pipeline_crates.py --check-only` is NOT a dry run.** It runs `cargo check` on all 83 crates, which is an OOM risk on this laptop. I started it once by mistake during this capture, stopped it within the timeout, and verified that no cargo/rustc was left and no file changed. The script now says so in a code comment. The safe dry check is `scan_deps` only.

---

## 2. Everything EDITED since the last build (one line each; detail in the ledgers)
- **Voice / ASR:**
  - K1–K11 (cells, backoff, coverage, provenance, source inversion, reductions, ladder, second ruler, SPSS coverage, reference voices, per-class timing); X7.
  - A1–A7 native recogniser (graph LM, Lexicon export with every alternate, prefix-tree beam decoder, `Recognize`, eval, LID); A8 `native` STT backend (Whisper stays the default until A4 passes).
  - F4 error-cell re-fit.
- **EEG:** native .mat Level-5 + EEGLAB readers, `ReadMat`, `Measure` via file path, J3 emissions, F6 suspect channels, K12/K13 feature builder.
- **Identity hubs:**
  - I1 Compound (`IdentityKeys`, `identity_hub` extractor, builder); I2 tetrahedral stereo; I3–I5 authoritative-id hubs; I6 canonical CIDR; I7 code symbols.
  - I8 review site `identity_equivalence` + `review_identity_candidates.py` + YES-only merges.
- **Feedback loops:** F1 contract, F2 lines (gate written), F3 video (gate written), F4 voice (gate = ladder), F5 audio, F6 EEG, F7 geo exact relations, F8 atom balance, F9 CAD topology, F10 radar + sonar, F11 code receivers, F12 splice signals, F13 transfer candidates.
- **CAD:** C1 STEP; C2 FCStd; C2b `.brp`; C3 IGES; C4 exact planar straight-edged areas; C5 analytic discs/washers/cylinder bands + circle edge lengths; F9.
- **Non-native removal:**
  - RDKit, Biopython, sympy, PySceneDetect, trimesh (convex hull included), shapely/pyproj, OpenCV, scipy/h5py .mat, ffmpeg loudness.
  - craft-mcp cinema → the native video `Cinema` action.
  - 13+ caps removed, including the SMILES 5000-character refusal.
- **Relationships:**
  - J1–J15; K14 Measure in IMU/radar/HSI/video.
  - K17 emissions in every modality; 11 CROSS types via graph_crosslink typed rules.
  - K17 ANALYSIS batch: IsomerOf; IMU RotatesAbout / AcceleratesAlong / SensorMeasures; dna ORF → TranslatesTo → Protein; video TransitionsTo / ContinuesFrom; geo ConnectsTo.
- **Tools:**
  - security-mcp hardware/host-health; `build_guarded.sh`; `health_probe.py`.
  - graph-mcp `graph_link`, `graph_tokens`, `identity_hub`, `code_symbols` extractors.
  - `/capability/gap` (K19).
  - Generator fix (§1).

---

## 3. Relationship emission — measured now
Audit at capture time, after the ratchet:
- **227 declared types are never emitted.**
  - **50** are reserved, each with a reason: they are written by a link pass, or deliberately not derived.
  - **177 are open**: **176 ANALYSIS** + **1 CROSS** (ThermalBridgeTo, reclassified as needing zone extents).
- **No regressions.** 8 types moved to emitted this round; the baseline is ratcheted.

Open ANALYSIS types by modality (live list: `docs/EMISSION_TRIAGE_K16_2026-11-25.md`):

| modality | open | modality | open |
|---|---|---|---|
| radar | 19 (9 are generic semantic types: Implies, Supports, …) | biology | 20 |
| 3D | 12 | network | 11 |
| math | 10 | sonar | 10 |
| CAD | 9 | sound | 8 |
| proteomics | 8 | code / control / EM / haptic | 7 each |
| depth / dna / geospatial | 6 each | thermal | 5 (+ ThermalBridgeTo) |
| video | 3 (AppearsIn, SimilarTo, TranscribedAs) | kinematics | 5 |
| image | 4 | chemistry | 2 (SimilarTo, ImplementedBy) |
| hyperspectral | 3 | IMU | 1 (ExperiencesForce) |

**Dwelling on the 177 — they fall into four kinds, and each needs a different thing:**
1. **Similarity / judgement types** (SimilarTo in 7 modalities, AlternativeTo, Represents, Describes, Implies / Contradicts / Supports / Elaborates / Summarizes, CorrelatesWith).
   - These are **not derivable** by a rule. Each needs a call site: candidate → yes/no strength-N review, the call-site-expansion doctrine.
   - **Gap:** no generic "relationship judgement" call site exists. Only `identity_equivalence` and the five audio/lexicon sites do.
2. **Types needing a product the analysis does not compute.** Examples:
   - TranscribesTo (transcripts), ExperiencesForce (segment mass), ThermalBridgeTo (zone extents), HeatFluxThrough (flux through a boundary).
   - DetectedAtRange (range bins), TDOALocalizes (multi-receiver timing), GearMatesTo (gear geometry), AdvertisesPrefix / NAT_ted_To (routing tables).
   - These need the **analysis product added first** (a Measure step or a parser of the real format).
3. **Types needing external reference data:** Catalyzes / Inhibits / DerivedFromGene / CausesDisease / PhenotypeOf / LigandReceptorOf / HomologousTo.
   - These need an annotation backbone: UniProt, GO, Reactome, OMIM/HPO, ChEMBL. All are **DATA** items, downloaded through quarantine.
4. **Animation / rig / simulation types** (3D BoundTo, DrivenBy, Animates, KeyframeAt, NLABlends, CollidesWith, CachedAs; control Stabilizes, GainScheduledBy).
   - The parsers do not read those sections of the files yet (.blend animation data, rig constraints, simulation caches, controller schedules). **EDIT**: extend the readers.

Other emission gaps the audit shows:
- **Recorded graphs with ZERO edges:** text × 4 and crosslink × 1. These are graphs that link nothing; they should be re-recorded, or explained.
- **Fixture data with no recorded graph:** antenna, audio, bio, control, depth, eeg, graphfork, hyper, imu, librispeech × 5 splits, mesh, radar, robot, speech_lang, thermal (19 dirs). This is K18, a RUN.

---

## 4. EVIDENCE that has no reader — the biggest systemic gap found in this capture
Several feedback loops write **evidence for review** onto nodes, but **nothing reads them**. A grep over tools/src/assets found no consumer outside the writer:

| evidence property | written by | reader |
|---|---|---|
| `diarization_review` | audio F5 | none |
| `suspect_channel` | EEG F6 | none |
| `candidate_track` | radar / sonar F10 | none |
| `transfer_candidates` | proteomics F13 | none |
| `isomer_undecided`, `undecided_components`, `unresolved_components` | chemistry K17 / I | none |
| `atom_balance` | chemistry F8 | none |
| `candidate_cuts_near_audio_onsets_s` | video F3 | its gate only |

Under the doctrines ("confetti never dropped"; "judgments are yes/no via strength-N"), evidence that reaches no review is **as good as dropped**. Remaining **EDIT**:
- **E1.** One evidence-review call site.
  - Scan recorded graphs for these properties, then send each item, with its evidence, to a yes/no judge site per kind (new JUDGE_SITES: `diarization_review`, `channel_suspect`, `track_association`, `annotation_transfer`, `reaction_balance`, `isomer_review`).
  - Record answers as Run nodes, and apply only YES answers as new versions (originals kept) — the I8 pattern.
- **E2.** The same scanner feeds `/capability/gap` when a flag shows a **missing capability**, not a data question. Example: undecided isomorphism means the search budget ran out, so a better canonicaliser is needed.
- **E3.** Expose each flag in the UI review views (J16/H23, last).

---

## 5. Remaining EDITS — complete list by area

### 5.1 Before / with the build pass
- **B1.** Unit tests for every new module, written in the build pass so they can run. One for each:
  - STEP (a cube: 6 faces, 12 edges, exact areas); IGES (a minimal B-rep file); `.brp` (a box with a triangulation); FCStd (a two-feature document).
  - matfile (v5 compressed); EEGLAB; `recognize` (a two-word grammar); molparse identity + stereo (`C[C@H](N)O` vs `C[C@@H](N)O` must differ; vs `C[C@H](N)O` written another way must match).
  - geodesy (a known Vincenty case); vision (a synthetic line); rustsyn (a fixture file); the Cinema FFT (a sine).
  - Real-data cases come from the fixture dirs, not mocks.
- **B2.** Compile the `relationship_emission_ratchet.rs` test.
- **B3.** Fix the compile errors the first pass will surface. Known risk list: master §7, plus these from this session:
  - chemistry `accept(map)` `&mut Vec` → `&[usize]` coercion;
  - the immediately-called `FnMut` closures in brep.rs / cinema;
  - `IdentityKeys` tuple indices;
  - IMU `mc.windows` borrow inside `if let Some(ref mc)`;
  - DNA ORF node ids computed from max (the counter is not used afterwards — verified);
  - video `Shot` sort by reference.

### 5.2 Identity
- **I2b:** double-bond (cis/trans) stereo from `/` and `\`.
- **I8b:** apply YES answers for "name without an id" candidates (only "one name, different ids" merges are applied today).
- **I9:** write the hub id back onto source nodes (`identity` property), so every graph points at its hub, not only container to container.
- **I10:** hubs for the remaining domains: Material, Place (gazetteer), Device / Emitter (EM), Person / Speaker (voice — the speaker hub already exists informally via profiles).

### 5.3 Feedback loops
- **F-gates:** gate scripts for F5 and F10 (labelled data needed: diarization truth; tracked targets with truth).
- **F10:** thermal / EM / IMU / depth need an **association (track) product** first.
- **F2 / F3 / F4:** gates written, but not RUN (§6).

### 5.4 CAD
- **C5b:** general tessellation for cones, spheres, tori, B-splines and partial arcs, giving areas.
- **C6:** volumes (divergence theorem over a closed tessellated shell, orientation from the shell).
- **C7:** centroids; GD&T/PMI reading from STEP AP242.
- **C8:** binary BRep; Locations in `.brp`.
- **IGES:** areas, and 186/514 orientation.
- CAD ANALYSIS relations: ToleranceChain, GDTAppliesTo, DatumOf, MatesWidth, ConstrainsComponent (need PMI and assembly reading).

### 5.5 Native parsers still to write
- Python grammar (replacing `ast`) and ECMAScript / TypeScript (replacing tree-sitter). The grammar crates are pulled in the build pass.
- v7.3 HDF5 .mat (native HDF5 reader).
- `code_symbols` covers **Rust only**; Python / JS / TS symbol hubs follow the parsers.

### 5.6 Chemistry / biology non-native lists (each named in `not_native_yet`)
- logP (Crippen table — **DATA**), SMARTS, fingerprints, the instability index (DIWV table — **DATA**).
- Nonlinear solving (math), loudness range (audio).

### 5.7 Voice / WER levers (master §4.3, unchanged)
- L5 same-word retrieval consumed by the renderer.
- One shared cell source for SPSS and the rule engine.
- Registered-profile REFRESH path on re-fit (the host only creates profiles).
- Recogniser context trees, replacing the context-independent Gaussians.
- Thin per-sex / ZH cells need corpora (**DATA**).

### 5.8 Relationships
- The 177 open types, in the four kinds of §3.
- E1–E3 (§4).
- A generic relationship-judgement call site (§3, kind 1).

### 5.9 Hygiene found in this capture
- **H-dep:** remove or use `flate2` in hyperspectral; remove the unused `reqwest` in zero_shot_simulation, or leave it to the generator.
- **H-gen:** run the generator (it writes the files) **only** in the build pass, then build with `build_guarded.sh`. Never `--check-only` outside it.
- **H-cinema:** `Cinema` decodes the video twice (once for the boundary histograms, once for RGB). That is correct but costs double I/O; merge the passes later.
- **H-empty:** `sonar/real.rs`, `electromagnetic/real.rs` and `craft-mcp/studies/__init__.py` have been zero bytes since their first commit (checked in history). They are not losses: either delete them or give them content.

### 5.10 UI (LAST, operator)
J16 + H23: graph / aggregate / coverage / lineage views, per-profile and per-modality status, review / approval views (E3, I8, the feedback evidence), and marketplace relations.

---

## 6. RUNS (operator-controlled, in order)
1. `build_guarded.sh` per crate. Order: host lib → shared-heavy crates (audio, voice, spss, eeg) → the rest. Fix the errors, write the B1 tests, run them.
2. Start the host and tool servers (auto_start opt-ins); confirm with `tool_servers`.
3. Lexicon resolve for the new corpora; `link_prompt_words.py`.
4. Streaming alignment of all graphed speech, then remeasure baselines → `calibrate_source` → class profiles → registration check.
5. Fits: context cells, trajectories, reductions `--install`, variation `--class`; SPSS Train.
6. Ladder on the held-out set plus the second ruler; A4 native-vs-Whisper on held-out human speech (decides A8).
7. **Gates:** F2 `eval_lines_feedback.py`, F3 `eval_video_feedback.py`, F4 via ladder `--table`. Adopt only on a pass; the operator flips the defaults.
8. **EEG:** `verify_karaone_pairing.py --record`, `build_eeg_features.py`, then the eeg_trials graph, `link_lineage.py`, `fit_eeg_trials.py`.
9. **Hubs:** `build_identity_hub.py`, then `build_name_hub.py` × 4, then `review_identity_candidates.py`, then rebuild with `--accepted`; `code_symbols` on the repo.
10. **K18:** one real recorded graph per fixture dir (19), then re-run audit / triage / candidates.
11. Cinema on a real video. This is the parity check against the retired Python study on the same file.
12. **EU:** local first, then sync. Diff EU against local, reconcile EU-only pipelines into local, then deploy. **Nothing from this whole period is on EU yet.**

## 7. DATA (all through quarantine / download_check)
- **Reference backbones:** NCBI taxonomy, HGNC, UniProt (+ GO), DrugBank / ChEMBL, Reactome, OMIM / HPO.
- **Tables:** DIWV (instability index), Crippen logP.
- **Models:** the second ASR ruler model.
- **Corpora:** for thin cells (ZH, single-sex); labelled lines (F2 gate), diarization truth (F5 gate), tracked targets (F10 gate).

## 8. DECISIONS (operator)
- auto_start opt-in per tool.
- **OpenRouter key rotation** (it was pasted in chat once) and a vault unlock from an operator session.
- The second ASR model.
- K17 tail priority by modality.
- Whether an interior route crossing without a node is a junction (geo ConnectsTo is endpoints-only today).
- Whether F5 / F10 evidence flags need gates before they are shown (they change no measurement).
- When to flip the F2 / F3 defaults after their gates.

## 9. PARKED
- Phone / USB (R8–R10, OTG): no attach event on any port.
- Piper removal (only after the reference set and approval).
- Microphone stays OFF (consent gate unchanged).

## 10. Doctrine check on this period's own work (my call)
- **No caps:** the remaining slices are message truncations only (master §10). The 60-keyframe cinema cap and the SMILES 5000 cap are gone.
- **No confidence:** new code writes yes/no or present/absent. `confidence: 1.0` is still set on new DNA ORF nodes because the struct field is required. It is a **legacy field**, not a judgement; removing it from the struct is an EDIT (**H-conf**) across the DNA and chemistry structs.
- **Static rules standing in for judgement** (call-site review):
  - The F5 IQR fence and the F10 3 × median gate are data-derived thresholds that only **nominate** candidates. Acceptable only if E1 reviews what they nominate; today nothing does (§4).
  - The 0.7 × chance factor in Cinema `closer_than_chance` is a fixed constant presented as a yes/no. It should become a paired comparison (cut-to-onset distances against the chance distribution, with an interval). **EDIT: H-cinema2.**
  - IMU "axis of largest std" picks one axis even when two are nearly equal. Report all three stds (already in the content) and the ratio, and let review judge ties. **EDIT: H-imu.**
- **Real data only:** every gate and test in §5 / §6 names real fixtures or corpora; no mocks.

---

## 11. Progress after the capture (2026-11-26; all EDITED, uncompiled, untested)
- **E1 (done as an edit): the evidence-review call site.** `tools/voicebox-presentation/review_evidence_flags.py` scans every recorded graph, with no cap, and turns each flag of §4 into a review item with its evidence:
  - Six new JUDGE_SITES in `src/grpc/mod.rs`: `diarization_review`, `channel_suspect`, `track_association`, `annotation_transfer`, `reaction_balance`, `isomer_review`. Unsure means NO.
  - Answers go to `<out>.reviews.json` and a Run record. A vote that reached no model is an ERROR row, never a silent NO.
  - YES answers only are applied, as a new graph (modality `evidence_review`, extractor `tools/graph-mcp/extractors/evidence_review.py`: EvidenceReview › ReviewedFinding › SourceRef). The source graphs are never rewritten; each source container is linked to the review graph (Mentions / ReferencedBy).
  - `--dry` scans and writes the items without voting.
  - Video F3 `candidate_cuts_near_audio_onsets_s` is deliberately left to its own reader, the F3 gate (labelled cuts). A text vote on a bare timestamp has no evidence to judge.
- **E2 (done as an edit):** undecided isomorphism (`isomer_undecided`, `undecided_components`) is sent as ONE capability gap ("molecular-graph canonicaliser beyond the isomorphism search budget", with every occurrence in the detail).
  - Route: the new graph-mcp tool `capability_gap`, then POST /capability/gap (the internal token stays in graph-mcp). The route now takes `source`; the default is still reverse-engineering, so re-mcp is unchanged.
  - `unresolved_components` is a DATA gap. It is listed in the report, not judged and not a capability gap.
- **E3** stays with the UI (last).
- **H-conf (done):** the legacy `confidence` field is removed from DNAGraphNode, ChemistryGraphNode, ReactionAnalysis and PropertyPrediction, with all their constructions, and from the two RelatedTo relationship JSONs. A DNA variant's QUAL stays as the measured `qual` property.
  - Still present (API and query structs, not graph values): `SemanticAnnotation.confidence` (DNA and chemistry, always constructed empty); `min_confidence` query options; the canned, unreachable DNA annotation and structure stubs (they return errors before use).
  - Remaining EDIT **H-conf2:** remove those too, together with the query filter.
- **H-cinema2 (done):** `closer_than_chance` is now decided by a distribution-free 95 % interval of the median cut-to-onset distance (order statistics, exact binomial ½ tails) against the chance median.
  - true = the upper bound is below chance; false = the lower bound is above chance; null = not decided. With fewer than 6 transitions it is null, and the output says why.
  - New outputs: `median_distance_ci95_s` and `closer_than_chance_basis`.
- **H-imu (done):** every axis whose std equals the largest gets its own AccelerationEventNode, with no index tie-break. Each node's content states the ratio of the second-largest std to the largest, so near-ties are visible.
- **H-dep (done):**
  - hyperspectral now USES the native .mat reader: the new action `ReadMatCube {path, variable?, ground_truth_path?, ground_truth_variable?}` gives per-band statistics over every pixel, plus per-class pixel counts and mean spectra from a label map. Label 0 is reported like any class.
  - The unused `reqwest` is removed from zero_shot_simulation's Cargo.toml.
  - The generator's dry comparison (scan_deps) now matches both Cargo.toml files exactly.
- **H-empty (done):** the empty `sonar/real.rs` and `electromagnetic/real.rs` were deleted. They were unreferenced placeholders from a dead fork (commit 4af0752); git history keeps them. `craft-mcp/studies/__init__.py` is a real package marker and now has a one-line docstring, so the zero-byte scan no longer flags it.
- **B1 additions** (tests to write in the build pass):
  - `review_evidence_flags.py --dry` on a recorded graph that carries each flag.
  - `ReadMatCube` on a real benchmark scene (via quarantine).
  - The Cinema interval at n = 5 (null) and n = 6 (the order statistics are d[0] and d[5]).
- **B3 risk additions:**
  - hyperspectral `pick` with nested lifetimes and `gt.dims() != [rows, cols]` (slice against array);
  - the IMU `sorted` copy of `[f32; 3]`;
  - the video `lo_k` closure captures.
- **Still open from §4/§5:** E3 (UI); everything else in §5.2–§5.8 is unchanged.
- **H-conf2 (done, 2026-11-26):**
  - DNA: confidence removed from Gene, SequenceFeature, StructurePrediction, SecondaryStructure and SemanticAnnotation, and the unread `min_confidence` from DNAQuery and HookOptions. The two unreachable canned bodies (`annotate_sequence`, `predict_structure`: a fabricated gene and a structure with `vec![0.8; 21]`) are deleted; their error returns are unchanged.
  - Chemistry: SemanticAnnotation confidence, and `min_confidence` from ChemistryQuery and HookOptions.
  - Consciousness: the invented constants are removed from emotional_state (0.8 / 0.9), experience_playback (0.7), reflection (0.7) and relationship (`model_confidence`, which started at 0.2 and grew by +0.05 per interaction).
- **H-conf-fleet (open EDIT):** the inventory is in `docs/CONFIDENCE_FIELD_INVENTORY_2026-11-26.md`. It covers 46 files: 81 fields, 47 placeholder 0/1/None inits, and 43 computed or propagated inits that each need a per-site look. The only invented constants left outside tests are:
  - `self_awareness.confidence_in_self_model`: it feeds a constant-weighted awareness formula, which needs a measured replacement (design work).
  - `self_model.ToneProfile.confidence`: a voice style dimension, to be renamed `assertiveness`.
- **I2b (done, 2026-11-26):** cis/trans stereo of double bonds.
  - Parsing: `molparse` records every `/` and `\` mark per bond in written order (`bond_dir`). `double_bond_configs()` derives (u, n, v, w, cis) for a non-aromatic double bond only when BOTH ends carry a marked neighbour bond (the SMILES rule: F/C=C/F is trans, F/C=C\F is cis).
  - Comparison: `stereo_consistent` maps each configuration through the atom mapping and re-expresses B's relation for the mapped substituents (choosing the other substituent on one end flips it). One side specified and the other not counts as different.
  - Stated gap: a mark on a RING-CLOSURE bond is not interpreted. `dir_on_ring_closure` makes `same_molecule_stereo` return None (undecided, never guessed), and E2 names it in the capability-gap detail.
  - The IdentityKeys basis and the IsomerOf comments are updated.
  - B1 test: `F/C=C/F` vs `F\C=C\F` same; vs `F/C=C\F` different; `FC=CF` vs `F/C=C/F` different; `C1CC/C=C/1`-style ring-closure mark undecided.
- **I8b (done):** YES answers for "name without an id" are applied. Candidates are now one per (member, id), labelled `<graph:node> ≟ <dom>:<id>`, so a YES is never ambiguous. The member joins that group with `added_by_review`. A YES on "one id, different names" sets `alternates_confirmed_by_review`. Accepted candidates are not re-listed.
- **I9 (done, as a derived index):** `tools/voicebox-presentation/identity_index.py` maintains `zsei_data/identity_index.json` (`graph:node` → domain → hub container + identity key), and both hub builders call it. The source graphs are not rewritten; the hub's MemberRefs remain the truth.
- **I10 (partly done):** a SPEAKER hub keyed by the corpus-scoped id. The speech_corpus extractor now writes `corpus` and `corpus_speaker_id` on Speaker nodes; `build_name_hub.py speaker`. Diarization labels are deliberately not keys.
  - Still open: Place, Material and Emitter. No pipeline writes an authoritative id for them: geo features carry only names, materials are names, and `emitter_id` is per capture. They need a gazetteer, a CAS/material registry and an emitter registry (**DATA**, via quarantine). Until then they are judgement-only, and a hub without ids would be all review candidates.
- **C6 / C7 (done for .brp, 2026-11-26):** `brep::shells()` computes, from the STORED triangulations:
  - Steps: vertices are welded at 1e-7 × the bbox diagonal (stated); the shell must be closed (every edge used by exactly two triangles); orientation is made consistent by propagation across shared edges (geometry, not OCC flags); then the divergence theorem gives the enclosed volume and the centroid (uniform density).
  - The FCStd analysis now fills `bodies` (SolidBodyInfo gained `centroid_mm`) and writes a note per shell.
  - Not computed, each with the reason stated:
    - Locations present (C8);
    - a face without a triangulation;
    - an open or non-orientable shell;
    - a flat shell.
  - Several shells are listed one by one; cavities are not resolved, so no total is claimed.
  - Still open: STEP and IGES volumes need tessellation (C5b).
  - B1 test: a FreeCAD box .brp gives the volume a·b·c and the centroid at the box centre.
- **§5.6 native items (done as edits, 2026-11-26):**
  - **Fingerprint similarity:** `molparse::circular_fingerprint` gives unfolded ECFP-style identifier sets, radius 2. `CompareMolecules` gives Tanimoto, Dice, cosine and ECFP4 natively. MACCS is refused by name (it needs SMARTS). Values are comparable within this engine only (not RDKit-identical, stated in the result).
  - **Substructure:** `molparse::substructure_matches` matches patterns in SMILES syntax by subgraph embedding, on element, aromaticity, charge and bond order, one embedding per atom set, with a 20 M-step budget (exhausted = an error saying undecided). `FindSubstructure` refuses SMARTS-only syntax (`#` in brackets, `~`, `*`, `;`, `,`, `!`, `$(`, `&`) by name; bracket primitives such as [CX4] fail the strict bracket parser.
  - **Loudness range:** audio `loudness_range_lu` per EBU Tech 3342 (3 s blocks, 0.1 s step, -70 / -20 LU gates, 95th − 10th percentile with interpolated ranks; this can differ from libebur128's 0.1 LU histogram by up to a bin). When not measurable it is listed in `absent` with the reason. music_study reads it, and `not_native_yet` is gone from there.
  - **Nonlinear solve:** math ExprStudy solves a polynomial in one symbol: exact coefficients (Taylor at 0) → Durand–Kerner → Newton polish; real roots with residuals, plus the count of non-real roots. Not native yet, each with a stated reason: other symbols, and non-polynomial forms (general numeric root-finding).
  - The `not_native_yet` lists in chemistry-mcp and autotool are updated.
  - **Still not native:**
    - full SMARTS / MACCS;
    - conjugation-aware hybridization;
    - ring-closure stereo marks;
    - general nonlinear roots;
    - logP and DIWV (DATA tables).
  - **B1 tests:**
    - aspirin vs itself, Tanimoto 1; vs benzene, below 1 and the same both ways;
    - `c1ccccc1` in toluene, 1 match (6-atom set);
    - LRA of a 20 s tone with a 10 dB step, about 10 LU;
    - `x^2 = 2` gives ±√2 with residual ≈ 0;
    - `x^3 - x = 0` gives -1, 0, 1.
- **F5 gate (written, 2026-11-26):** `tools/voicebox-presentation/eval_diarization_flags.py`, against RTTM truth.
  - Per segment, the true speaker is the one with the largest overlap; system labels map to true speakers by majority overlap.
  - It measures how often flagged segments are wrong compared with segments in general (flag precision minus the base error rate), with a file-level bootstrap 95 % interval. `flags_informative` (= `accept`) is true when the interval lies above 0. The run is recorded.
- **FINDING (F5 and F10 cannot fire natively today):**
  - Audio: `diarize_audio` returns ABSENT_DIARIZATION, so no native Segment has a `speaker_id`, and the F5 flag never fires. The gate reports "not applicable" with that reason rather than a pass or fail over nothing.
  - Radar: `TrackTargets` creates tentative tracks with NO association, so `RadarTarget.track_id` is never set natively and F10 `candidate_track` never fires. Sonar is the same.
  - **New capability items (open EDITS):**
    - **CAP-diar:** native speaker diarization (segment embeddings from the native acoustics → clustering → speaker labels; gated by this F5 gate's truth sets).
    - **CAP-track:** native target association for radar and sonar (prediction + gating + assignment over frames → track_id; its own gate needs tracked truth). The capture's F10 line for thermal / EM / IMU / depth ("needs a track product") now covers radar and sonar too.
  - E1 and the F5 / F10 flags are correct but dormant until these exist.
- **Fabrication found and removed (radar `TrackTargets`):** `lat = azimuth/360` and `lon = azimuth/180` were invented, and `alt_m` was the elevation ANGLE written as metres.
  - `TrackPosition.lat` / `lon` are now `Option<f64>` = None: geodesy needs the sensor's own position, which the action does not receive.
  - `alt_m` = range · sin(elevation), the height relative to the sensor, stated.
- **Generic relationship-judgement call site (done as an edit, 2026-11-26; §3 kind 1):**
  - New JUDGE_SITE `relationship_judgement`.
  - `tools/voicebox-presentation/judge_relationships.py` takes candidate rows from nominators. The question names the type and its definition, read from the variant's doc comment in the modality's enum (no comment = said so).
  - YES answers only become TYPED edges, in an `evidence_review` graph (the extractor writes SourceRef(A) —type→ SourceRef(B)). The originals are kept, and the source containers are linked to the review graph.
  - First nominator: `nominate_chem_similar.py`, using the new chemistry action `SimilarityNeighbours {items, k}` (k nearest per molecule by native-fingerprint Tanimoto, ties kept, all pairs). That gives chemistry SimilarTo a real path: nominate, judge, edge.
  - Remaining EDIT: nominators for the other kind-1 types; each needs its own evidence source (text Describes / Summarizes need text spans; radar Implies / Supports need claims), so they are written type by type.
- **SimilarTo expansion (2026-11-26, EDITED):**
  - A shared `assets/pipelines/shared/similarity.rs` does set-Jaccard neighbours over all pairs, k nearest with ties kept, candidates only. Chemistry was refactored onto it.
  - New native `SimilarityNeighbours` actions:
    - **dna:** Jaccard of canonical (strand-independent) k-mers; windows with letters other than ACGT are skipped and counted.
    - **code:** Jaccard of token 3-shingles, with comments dropped and strings counted as STR, so it works for any language.
  - `nominate_similar.py <chemistry|dna|code|features>` replaces `nominate_chem_similar.py`:
    - dna reads sequences from the graph's subject FASTA, since nodes do not store them;
    - code reads each function's lines from the subject tree;
    - `features` ranks any modality's nodes by z-scored, already-measured numeric properties. It measures nothing new, and nodes missing a feature are listed, not imputed.
  - SimilarTo now has a nominate → judge → edge path for chemistry, dna and code, and for image/video/3D through `features`.
  - Still open: math (expression-tree similarity).
- **Stale fixed values removed (2026-11-26 sweep, beyond the Cinema 0.7):**
  - **Graph extractors:**
    - dna: the 50-record cap, the 2 Mbp refusal, and the 20 kb circular-scan limit (the whole record is now used);
    - protein: the 200-record cap and the 2000-residue sequence cut;
    - audio: onsets capped at 2000;
    - geo: the 3000-feature cap, and a 200-vertex sample in the Within test (it could call a line Within when its unsampled tail left);
    - expr_graph: correlation over the top 2000 genes (now every gene);
    - sigseries: 400 correlations;
    - text: 2000 sections, 5000 paragraphs, 500 co-occurrences, and truncated sentence/definition content;
    - grid: 64 zones;
    - mathdoc: statement content cut to 300;
    - speech_corpus: transcripts cut to 200;
    - lines: a stale summary count.
  - **Studies:** craft expr `top_genes` was a fixed top 10; it is now every gene with |t| > 3, whose permutation FDR is reported.
  - **Pipelines (graph nodes and measures):**
    - haptic: pressure maps ("first 20 only");
    - EM: 50 spectrum snapshots;
    - hyperspectral: 200 signatures;
    - BCI: spike waveform mean/std over the first 100 spikes (now every spike);
    - CAD: 50 joint edges in ExportForKinematics;
    - geospatial: the 20 nearest within a radius (now every node within it);
    - uidocument: 20 CSS declarations per rule.
  - **Eval:** intelligibility_wer's 10-speaker / first-utterance LibriSpeech sample is now every utterance.
  - **Kept, by doctrine:** Describe / prompt summary lists (`take(20)` in text sent to a model or a person), identifier sanitizers, the chunk-carry tail and the consciousness recent-windows (design parameters, listed for the consciousness audit).
- **Fixed constants presented as judgements, sweep 2 (2026-11-26, EDITED):**
  - **BCI `EstimateCognitiveState`:** only PUBLISHED indices remain, as raw values: engagement β/(α+θ) (Pope 1995; NaN → None when α+θ = 0, where it used to be an invented 0.5, and no longer clamped), θ/α ratio (no longer scaled to 0–1), and frontal alpha asymmetry (no longer clamped). Removed and now None: attention (0.6/0.4 weights), fatigue (0.4/0.4/-0.2/+0.2), arousal (0.6/0.4), vigilance (0.8/0.2), and the flow / mind-wandering threshold booleans. CognitiveStateEstimate fields became Options; the graph node says "not assessed".
  - **Haptic KNN texture match:** `match_score` 0.8 and a flat 0.7 for every candidate were constants. Now there is no score (NaN → null), and every reference is listed with its measured |ΔRa| in µm. An LLM-returned score that is missing is absent, no longer a default 0.5.
  - **Image:** `ImageAnalysisResult.confidence` (1.0 with pixel stats, an invented 0.5 without) is removed.
  - **Network:** the DependsOnService weight 0.7 for non-critical dependencies is now 1.0, with `is_critical` as the fact on the edge.
  - **Open, listed for H-conf-fleet and the consciousness audit:**
    - LLM self-reported scores: haptic `match_score` from the model; BCI `estimate_cognitive_states_llm`; EEG / radar / sonar / EM "inferred" classes with scores.
    - Consciousness constants: decision_gate alignment_score 0.88–0.95; experience_memory importance 0.7 / 0.8 and novelty 0.4; collective quality 0.5; emotional_calibration resilience 0.6; relationship mutual_understanding 0.3; experience_playback decision_quality 0.85; the self_awareness awareness formula.
    - The EEG unreachable canned body (quality_score 0.95 / 0.92 / 0.98) is dead code to delete, as was done for DNA.
- **Correction (2026-11-26):** the 51-block deletion above was REVERTED (0c29a8b) at the operator's question. Whole-block deletion threw out working logic together with the fabricated values. The salvage pass (read each block; port what works into the live path; remove only the fabricated values; record a verdict per block) replaces it. It is an open EDIT.

---

## 12. FULL STATE: end of 2026-11-26 (all EDITED: uncompiled, untested; commits 7f88312 … latest)

### 12.1 Model changes decided by the operator today
1. **Linking ≠ extraction.**
   - Every existing file links.
   - One route table (`modality_ext::route`) sends content to: a host pipeline, the graph tool (the link worker calls `graph_build`), or a visible `awaiting_extractor` gap.
   - Malformed files get a visible `malformed` status.
   - "Acceptance == readability" was NOT the operator's rule and is reverted everywhere (code, UI, verify script, tests, docs).
2. **Measurement is native; graph building is the graph tool's job.** Python raw-file extractors converge onto native readers, porting their measures first: `docs/EXTRACTOR_CONVERGENCE_PORT_LIST_2026-11-26.md`. Done so far: kin.
3. **No deletion without reading and wiring:** memory `feedback_read_and_wire_before_deleting`; ledger `docs/SALVAGE_LEDGER_2026-11-26.md` (51 verdicts).
4. **No caps, no invented defaults, no constant "scores":** swept again across the extractors, studies, pipelines and the newly wired code.

### 12.2 Done today (edits)
- **Evidence and review:**
  - E1 / E2 evidence review (6 judge sites);
  - the generic relationship judgement;
  - SimilarTo nominators (chemistry / dna / code / features) on the shared `similarity.rs`.
- **Identity:** I2b cis/trans, I8b, I9 identity index, I10 speaker hub.
- **Native measures:** CAD shell volume and centroid (.brp); fingerprints; SMILES substructure; EBU 3342 LRA; polynomial roots; BCI calibration (LOO diagonal LDA, rebuilt); depth ICP (real); network export (real writers); proteomics alignment (real NW, any length via Hirschberg).
- **Wired previously unwired work:**
  - `proteomics/structure.rs`;
  - 5 × `real.rs` handlers;
  - 18 crates' input contract (stdin + the {action} wrapper);
  - file_link proteomics / geospatial / hyperspectral dispatch;
  - the CAD plain .brp route.
- **New native readers:**
  - URDF (`kinematics/urdf.rs`);
  - shared XML (`shared/xml.rs`);
  - GPX / KML / GeoJSON → geodesy;
  - EEGLAB .set;
  - EDF / EDF+ / BDF (`eeg/edf.rs`);
  - PCD / LAS (`depth/pointcloud.rs`);
  - ENVI .hdr (`AnalyzeEnvi`);
  - PDB / mmCIF / AlphaFold / FASTA → proteomics analysis;
  - `protein_structure` topology extractor.
- **Workspace linking:** see `docs/WORKSPACE_EXTENSION_MATRIX_2026-11-26.md`.
- **Fixed values / fabrication removed:**
  - Cinema's 0.7 factor; the IMU axis tie;
  - legacy confidence in DNA, chemistry, image and 4 consciousness crates;
  - BCI invented composites; haptic 0.8 / 0.7; the network 0.7 weight;
  - radar lat / lon / alt;
  - ~35 data caps (extractors, studies, pipelines, real.rs, structure.rs);
  - the sigseries 250 Hz default; the chem 0.8 Å radius and ring limit;
  - the ReadEnviCube 64M refusal.
- **Studies (deferred):** sense of direction, researched with sources (`docs/SENSE_OF_DIRECTION_AND_BEING_DESIGN_2026-11-26.md`). The earlier ears framing is corrected.
- **Findings recorded:** F5 / F10 are dormant (CAP-diar, CAP-track); the H-conf fleet inventory.

### 12.3 OPEN EDITS (complete, priority order)
1. **Extractor convergence (port list):** geo, chem, dna, protein, text, audio (chords + sections, which closes audio's own absent list), sigseries, grid; then the native readers that do not exist yet: KiCad, Newick, edge lists (network), GEO matrices, GRN.
2. **Extractors for formats with no reader yet** (`awaiting_extractor`):
   - Simulink (graph-tool extractor);
   - FLIR rjpeg / fff;
   - MJCF / OSIM / BVH / C3D;
   - SHP / OSM / PBF / KMZ;
   - EEG GDF / FIF / BrainVision / CNT / MFF;
   - proprietary CAD (F3D / SAT / Parasolid / SolidWorks: not natively readable; the gap is stated);
   - LAZ (LASzip);
   - HDF4.
3. **The parameter sidecar** (`<file>.ozone.json`) for radar / sonar / EM / IMU / haptic / BCI raw files, whose formats do not state their parameters.
4. **ENVI band-by-band streaming** (memory scales with the cube).
5. **New capabilities:**
   - CAP-diar (native diarization; un-dorms F5);
   - CAP-track (radar / sonar association; un-dorms F10);
   - the F10 gate.
6. **Confidence and judgement cleanup:**
   - H-conf-fleet (inventory doc);
   - self_awareness formula; ToneProfile → assertiveness;
   - consciousness constants (decision_gate canned ethics: the binary should refuse and name the host `decision_review`);
   - LLM self-reported scores (haptic, BCI LLM states, inferred classes).
7. **Salvage leftovers:**
   - a real geospatial CRS transform;
   - proteomics structural alignment (CA coordinates exist);
   - EEG structural parity items.
8. **CAD:** C5b general tessellation (STEP / IGES areas and volumes), C8 (.brp Locations, binary BRep), IGES orientation, PMI and assembly relations.
9. **Parsers and voice:** Python and JS / TS native parsers; v7.3 HDF5 .mat; code_symbols for other languages; the voice levers (master §4.3).
10. **Relationships:** kinds 2–4 of the 177 open types; more kind-1 nominators (math expression similarity …).
11. **Chemistry:** full SMARTS / MACCS; conjugation-aware hybridization; ring-closure stereo marks; general nonlinear roots; logP / DIWV (DATA).
12. **The Bearings / sense-of-direction study** (deferred; after the above).
13. **UI (last):** E3 review views; the new statuses (awaiting_extractor, malformed, failed_extract) are already labelled.

### 12.4 RUNS / DATA / DECISIONS
Unchanged from §6–§8, plus:
- **DATA:** RTTM truth sets (F5), gazetteer / material / emitter registries (I10), WMM coefficients (Bearings).
- **Decisions:**
  - `.pdb` routing (chemistry vs proteomics; it stays chemistry until decided);
  - `.cif` (text vs mmCIF content sniff);
  - whether proprietary CAD stays `awaiting_extractor` or is marked "not readable".
- **The capped build** (`tools/build_guarded.sh`) waits for the operator; nothing has been compiled since 6545cec.

### 12.5 Commit ledger 2026-11-26 (every commit of the day, so no work is uncaptured)
- `d890893` CC: operator decisions (.pdb→proteomics, proprietary CAD→awaiting extractor); capless handling — EDF streaming reader + chunked whole-recording powers (EDF + EEGLAB), ICP exact grid NN; CAPLESS_HANDLING_REVIEW; call-site review §A 33-56; no 
- `3fff095` CC: FULL STATE capture §12 (end of 2026-11-26): model changes, all done, complete open list in priority order, runs/data/decisions; CHECKLIST; no build, no test
- `ce09753` CC: converge kin extractor onto native URDF (ported visual/collision/inertial flags + robot name into urdf.rs/Link first); no build, no test
- `ad97546` CC: extractor convergence port list (measurement native, graph building in graph tool; port-first rule); extractor fixed values removed (net 20k cap, grn top-5 hub + 500 motifs, sigseries invented 250 Hz, chem <=8 rings + invented 0.8 Å radius); m
- `5c29eb9` CC: linking != extraction (operator) — acceptance==readability reverted (not the operator's rule): linkable() + one route() table (Host / GraphTool / NoExtractorYet); graph_on_link calls graph-mcp graph_build for graph-tool formats; awaiting_extr
- `555fb26` CC: graph-tool fallback step 1 (graph_extractor_for_extension + rejection names the graph_build route); Simulink + host-hook decisions recorded; no build, no test
- `016b711` CC: hyperspectral .hdr accepted + AnalyzeEnvi path-only native read (host file_reader + file_link); ReadEnviCube 64M refusal removed; pattern for real.rs handlers decided + recorded; no build, no test
- `1e5daf1` CC: rewrite sense-of-direction study from web research with sources; operator's words verbatim; correction of my earlier ears/inner-ear framing; still deferred; no build, no test
- `805aebd` CC: matrix next-in-line list + CHECKLIST; no build, no test
- `3754f2a` CC: native point-cloud readers (depth/pointcloud.rs: PCD ascii/binary/binary_compressed+LZF, LAS 1.0-1.4; exact NN spacing via cell grid); depth Analyze reads .pcd/.las; matrix; no build, no test
- `f985e70` CC: native EDF/EDF+/BDF reader (eeg/edf.rs: all records, physical scaling, TAL annotations, per-rate groups); EEG Analyze + Measure read .edf/.bdf; matrix updated; no build, no test
- `901dce1` CC: capture deferred study — sense of direction / sense of being (Bearings meta component, consent-gated); master §14.2 + CHECKLIST; no build, no test
- `255cd49` CC: extension consistency — .brp/.ent/.occ/bvh/c3d/osim in ModalityType lists; file_link dispatches Proteomics (mmcif/ent) + Geospatial (geojson/gpx/kml) to the native Analyze readers (same as host graph_on_link); .brp in file_link CAD map, cad-m
- `28a0da8` CC: shared native XML reader (shared/xml.rs, text + namespaces) used by URDF; geospatial Analyze reads GPX + KML natively (→ GeoJSON → geodesy mapping); matrix + CHECKLIST; no build, no test
- `3b4de7b` CC: workspace link — eeg Analyze reads EEGLAB .set natively (channels, events, whole-recording band powers); geospatial Analyze reads GeoJSON natively (locations/routes/regions with geodesic measures); matrix updated; no build, no test
- `267631b` CC: salvage ledger (51 verdicts) + workspace extension matrix; kinematics native URDF reader (urdf.rs) replaces empty success, other kinematic formats refuse honestly; proteomics Analyze reads PDB/mmCIF/AlphaFold/FASTA natively; .brp/.ent accepted 
- `5d7c4d6` CC: salvage part 3 — 14 analysis arms keep their real input-description match in the honest error (fabricated rest dropped, verdicts in ledger); CAD plain .brp routed to the native BRep reader (shared brep_into); no build, no test
- `b63787e` CC: salvage part 2 — 5 never-wired real.rs native handlers WIRED (IMU FuseOrientation, haptic ComputeContactFrame, hyperspectral ReadEnviCube/ComputeCubeIndex, radar RangeDopplerCfar, thermal ComputeGridRegions) + their caps removed; protein_stru
- `a215909` CC: salvage pass part 1 — network export revived (+GraphML/GEXF/GeoJSON, real errors), BCI real LOO diagonal-LDA calibration, depth real ICP + Register revived, control JSON export revived, proteomics structure.rs WIRED (was never declared) + Ali
- `7070912` CC: record revert of the 51-block deletion + salvage-pass method; no build, no test
- `0c29a8b` Revert "CC: delete 51 unreachable canned/fabricated bodies behind honest early returns (18 crates, -1261 lines; lexer-guarded, brace balance verified) + EEG rand_float; no build, no test"
- `a175220` CC: delete 51 unreachable canned/fabricated bodies behind honest early returns (18 crates, -1261 lines; lexer-guarded, brace balance verified) + EEG rand_float; no build, no test
- `cb5011d` CC: constants-as-judgements sweep — BCI cognitive state = published raw indices only (invented composites/thresholds removed), haptic KNN measured |ΔRa| not 0.8/0.7, image analysis confidence removed, network 0.7 weight removed; remaining LLM-sc
- `cd294ef` CC: SimilarTo expansion (shared similarity.rs; dna k-mer + code shingle SimilarityNeighbours; nominate_similar.py chemistry/dna/code/features) + stale-cap sweep (~25 fixed data limits removed in extractors, studies, pipelines, eval); docs; no build
- `363fdd9` CC: master §14.1 — later-26th progress + complete remaining-edit list; no build, no test
- `331c6d8` CC: generic relationship-judgement call site (relationship_judgement site, judge_relationships.py, typed YES edges in evidence_review graph) + chemistry SimilarityNeighbours action + SimilarTo nominator; docs; no build, no test
- `d0a48c7` CC: F5 gate (eval_diarization_flags.py, RTTM truth, lift CI); finding: native diarization + radar/sonar association absent → F5/F10 dormant (CAP-diar, CAP-track recorded); radar TrackTargets fabricated lat/lon/alt removed; no build, no test
- `83335c4` CC: native fingerprint similarity (circular, unfolded; Tanimoto/Dice/cosine) + SMILES-syntax substructure search (SMARTS refused by name) + EBU 3342 loudness range + polynomial roots (Taylor coefficients, Durand–Kerner, Newton; residuals); not_na
- `bebe5f7` CC: C6/C7 — closed-shell volume + centroid from stored .brp triangulations (weld, closedness, orientation propagation, divergence theorem); FCStd bodies filled; reasons stated when not computed; no build, no test
- `031fab4` CC: I2b cis/trans double-bond stereo (bond_dir, double_bond_configs, mapped comparison; ring-closure marks → undecided) + I8b apply name-without-id YES + I9 derived identity index + I10 speaker hub (corpus-scoped id); docs; no build, no test
- `75c7d2f` CC: H-conf2 — DNA/chemistry analysis + annotation + query confidence removed, canned unreachable DNA stubs deleted, fabricated confidence constants removed from 4 consciousness crates; fleet inventory doc (H-conf-fleet open); no build, no test
- `7f88312` CC: E1/E2 evidence-review call site (6 judge sites, YES-only evidence_review graph, capability_gap tool) + hygiene H-conf/H-cinema2/H-imu/H-dep/H-empty; docs §11/§14/CHECKLIST; no build, no test

---

## 13. FULL STATE: 2026-11-26, end of day (supersedes the §12 ordering; §5–§12 stay as the detail)
**Build / test truth:**
- Nothing has been compiled since `6545cec`. Every edit from `7f88312` to `6a723f9` is EDITED, uncompiled and untested.
- The last real build and sanity pass was the voice one (2026-11-25): audio 30/30, voice 20/20, spss 22 tests (VOICE ledger §6).
- Builds wait for the operator: `tools/build_guarded.sh`, -j1, MemoryMax.

### 13.1 Done since §12 (commits `6f0f1a9`, `0372304`, `6a723f9`)
- **The full pipeline review:** `docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md`.
  - Evidence: static callers, 188,564 runtime spans, implementation profile; the TSVs are in `docs/evidence/`.
- **Removed with full feature capture** (operator):
  - 15 PipelineCreation (§3: every action mapped to tool_creation, methodology_create, /pipelines/register, the MCP routes, the marketplace and the generator);
  - 19 PackageContext → package_link + security-mcp;
  - 22 GraphVisualization → the native engines and UI graph views;
  - 23 TaskRecommendation (and its host call, which failed on every response because of the "Suggest" mismatch) → dynamic tab attention / injection, assistant proposals and task steps;
  - 37 LogViewer → the callgraph routes and UI views for Ozone logs; security-mcp for security logs.
  - The runtime index went from 83 to 78.
- **Rebuilt on real data** (keep / remove pending): library_tab (UI tab: keep), reordering, package_relationship, consensus, device_register, plus `shared/zsei_client.rs`.
  - device_register is a duplicate of the host auth devices. The right fix is five host routes: rename, type, primary, unregister, current.
- **security-mcp capture and design:** `docs/SECURITY_MCP_PACKAGES_AND_LOGS_CAPTURE_2026-11-26.md`.
  - Package and supply-chain tools: inventory, lockfile audit, offline advisories, upgrade diff, package → process → connection.
  - Security logs: auth events, a following kernel watch, audit / AppArmor, package events. Read-only, never escalating; continuous watching is opt-in.
- **Earlier on the 26th** (§12.2): the capless review and fixes (EDF streaming, chunked powers, ICP grid) and call-site review §A 33–56.

### 13.2 OPEN: pipelines (operator decisions, then EDITs)
1. **Decisions on the DECIDE rows** (review §2):
   - 24 / 27 / 29 (rebuilt);
   - 3 / 4 ZSEI query / write (vs the host `/zsei/query`);
   - 11 / 13 (vs the host stages);
   - 16 (vs decision_review);
   - 18 / 20 (vs the code / text modality engines: compare features, port first);
   - 25 (vs browser-mcp); 26 (vs ZSEI VerifyIntegrity + src/integrity);
   - 28 (vs 30 / 31 / 32); 33 (vs the host P2P / sync);
   - 38 DeviceStatus (canned; host /health and monitor);
   - 55 ContextViewer;
   - the consciousness rows 40–42 / 44 / 50 / 51 / 52 / 54;
   - ROW-only 35 / 36 / 48 / 49;
   - the six crates with no id (consciousness_config / integrity / query / sync, emotional_calibration, self_awareness).
2. **device_register:** add the five host routes, then remove the pipeline (or revert my rebuild).
3. **Live fake successes** (review §5), each handled like the 51 blocks:
   - StreamToUI × 16;
   - 3D StepSimulation, ExportScene, ApplyModifier, Boolean, LOD;
   - depth Segment / ComputeOccupancy;
   - geo TemporalChange / BuildSpatialIndex;
   - sound ExportProduct;
   - voice Start/StopListening, StopSpeaking, ArchiveInteraction;
   - workspace_tab's "would call" marker;
   - decision_gate binary ethics (refuse and name the host decision_review);
   - CAD CheckInterference (an honest "bounding-box overlap" label).
4. **Host `list_devices`** scans user ids 1..999 (a hidden cap): iterate the real user set.
5. **"Similar past tasks"** (from 23) is a recorded gap: `similarity.rs` over task keyword sets, if wanted.

### 13.3 OPEN: security-mcp (new)
- package_inventory, lockfile_audit, advisory_check (local OSV / RustSec / PyPA snapshot through download_check), upgrade_diff, package_connections;
- auth_events, kernel_watch (opt-in), audit_log, package_events;
- recording as a graph;
- download gate items 8 and 10 (inventory, retro-audit of the venvs / Flatpak).

### 13.4 OPEN: modalities (link → measure → graph)
- **Per-modality link status:** `docs/WORKSPACE_EXTENSION_MATRIX_2026-11-26.md`. Every existing file links. Content routes to a host pipeline, the graph tool, or `awaiting_extractor`.
- **Extractor convergence:** `docs/EXTRACTOR_CONVERGENCE_PORT_LIST_2026-11-26.md`.
  - Remaining: geo, chem, dna, protein, text, audio (chords + sections), sigseries, grid.
  - Native readers that do not exist yet: KiCad, Newick, edge lists, GEO matrices, GRN.
- **Awaiting extractor:**
  - Simulink; FLIR; MJCF / OSIM / BVH / C3D; SHP / OSM / PBF / KMZ;
  - EEG GDF / FIF / BrainVision / CNT / MFF;
  - proprietary CAD (operator: awaiting extractor); LAZ; HDF4.
- **Capless OPEN rows** (`CAPLESS_HANDLING_REVIEW`):
  - ENVI band streaming; MAT element streaming; EEGLAB embedded data;
  - LAS / PCD streaming; similarity inverted-index blocking;
  - sharded recording for dna / text / protein_structure / dense networks; a geo spatial index.
- **Re-extract** files whose route changed (.pdb → proteomics).
- **Parameter sidecar** (`<file>.ozone.json`) for raw radar / sonar / EM / IMU / haptic / BCI.
- **CAD:** C5b, C8, IGES orientation, PMI / assembly relations.
- **Parsers:** Python and JS / TS grammars; v7.3 HDF5 .mat; code_symbols beyond Rust.
- **Chemistry:** SMARTS / MACCS; conjugation; ring-closure stereo; logP / DIWV (DATA).
- **Salvage leftovers:** geospatial CRS; proteomics structural alignment; EEG parity.
- **Capabilities:** CAP-diar (native diarization, un-dorms F5); CAP-track (association, un-dorms F10).

### 13.5 OPEN: voice / Voicebox (ledgers: `VOICE_Y1_Y16_REMAINING_EDITS_LEDGER_2026-11-25.md`, master §4.3)
- **Built and tested on 11-25:** Y1 / Y1b / Y1c (vocoder, SPSS core, SPSS crate).
- **Measure validated:** F2 / F3 within 2 %. The F1 "bias" was a test artefact (realistic source).
- **Y17 instrument calibration grid:** captured, to edit next.
- **Run order (ledger §9):**
  1. Lexicon resolve for the new corpora (~33 k words);
  2. streaming alignment of dev-other + train-clean-100 + dev-clean;
  3. re-fit;
  4. sanity check on every corpus;
  5. `run_fit_all.sh` + SPSS Train;
  6. group gates (Y11).
- **Levers:** L5 same-word retrieval in the renderer; one shared cell source for SPSS and the rule engine (K9); profile REFRESH on re-fit; recogniser context trees; K3 trajectories; K6 reductions; thin per-sex / ZH cells (DATA).
- **Doctrine items still open:**
  - no letter-to-sound in training (gap words close only with real pronunciations);
  - training is graph-native (G1–G24, `GRAPH_NATIVE_FANOUT_SPANOUT_SEARCH_FOR_ALL_TRAINING_2026-11-25.md`; G21 decided: normal review);
  - never cap training data.
- **Later, by operator decision:** remove the robotic fallback and Piper, but only after a Piper reference set is captured (Y13) and approved.
- **Living-baseline default voice and language / LID:** design captured, docs-only:
  - `SOUND_CORPORA_AND_LIVING_BASELINE_2026-11-23.md`;
  - `LANGUAGES_LEXICON_AND_LANGID_2026-11-23.md`;
  - `BASELINE_V2_LANGUAGE_REPLY_AND_LIVE_TRAINING_2026-11-23.md`.
  - Plus: per-class species baselines are the rules; LID comes before language rules; an own MAS-style aligner.
- **Microphone stays OFF** (consent gate). The voice StartListening arm is in the fake-success list.

### 13.6 OPEN: feedback loops, relationships, identity, judgement
- **Feedback:**
  - F2 / F3 / F4 gates written, not RUN;
  - F5 / F10 dormant (need CAP-diar / CAP-track and truth DATA);
  - adopt only on a pass; the operator flips the defaults.
- **Relationships:** kinds 2–4 of the 177 open types; more kind-1 nominators (math expressions …); E3 review views (UI).
- **Identity:** I10 hubs for Material / Place / Emitter (DATA: gazetteer, material and emitter registries).
- **Confidence / judgement:**
  - H-conf-fleet (`CONFIDENCE_FIELD_INVENTORY_2026-11-26.md`);
  - the self_awareness formula; ToneProfile;
  - consciousness constants;
  - LLM self-reported scores (haptic, BCI states, inferred classes);
  - the legacy `confidence: 1.0` field on DNA ORF nodes;
  - call-site review §A rows still marked EDIT.

### 13.7 Build pass (when the operator says go), RUNS, DATA, DECISIONS
- **Build:** B1 tests for every new module (STEP / IGES / .brp / FCStd / matfile / EEGLAB / EDF / PCD-LAS / URDF / XML / ENVI / geodesy / molparse stereo / similarity / zsei_client users …); B2 the ratchet test; B3 the compile-risk list.
  - Then run the generator (only in the build pass), then `build_guarded.sh` per crate: host → audio / voice / spss / eeg → the rest.
  - Removed crates (15, 19, 22, 23, 37) no longer exist; the generator's DEP_TABLE needs no change, because it scans folders.
- **RUNS** §6 (unchanged): hubs, K18, Cinema parity, EEG, voice. **EU:** local first; diff EU, reconcile, deploy. Nothing from this period is on EU.
- **DATA** §7, plus advisory snapshots for security-mcp.
- **DECISIONS** §8, plus 13.2(1), device_register, `.cif` content sniff, and the OpenRouter key rotation (still open).
- **PARKED:** phone / USB OTG; Piper removal; the Bearings / sense-of-direction study (deferred meta component, after everything above); the microphone.
- **UI (last):**
  - E3 / I8 review views; aggregate / coverage / lineage views;
  - a plain filtered log list over the callgraph routes (replacing 37);
  - the security-mcp views;
  - marketplace relations; the new link statuses (already labelled).

### 13.8 Capture audit: is all prior work captured? (checked 2026-11-26)
- **Commits:** every commit of the 26th is in §12.5 plus §13.1. The working tree is clean after `6a723f9`, apart from untracked runtime data (`zsei_data/`).
- **Operator rulings and where each is recorded:**

| ruling | recorded in |
|---|---|
| salvage | memory `feedback_read_and_wire_before_deleting` + SALVAGE_LEDGER |
| linking ≠ extraction | memory `project_linking_is_not_extraction` + matrix |
| .pdb / CAD routing | §12, matrix |
| sense of direction | study doc + correction |
| pipeline 15 / 19 / 22 / 23 / 37 removals | review §3 / §7 |
| capless | CAPLESS review |
| call-site expansion | §A 33–56 |
| security packages / logs | the new capture doc |

- **Ledgers:** salvage (51 verdicts), confidence inventory, capless, extractor port list, workspace matrix, pipeline review, security capture, voice Y-ledger, CHECKLIST.
- **Known non-losses:** the deleted pipeline crates stay in git history (`git show 6f0f1a9^:assets/pipelines/general/<crate>/main.rs`, likewise `6a723f9^`). The H-empty files (sonar / EM real.rs, craft studies `__init__`) have been empty since their first commit.

### 13.9 STOP POINT 2026-11-26 (commit `03bafab`)
- **Where we are:** general pipelines, superseded set: features PORTED first, removals NOT yet done. Exact state is in `PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md` §8.
  - 8.1 ported;
  - 8.2 read but unfinished: 33, 55, 1, 38, 2, 24 / 27 / 29, 34, rows 35 / 36;
  - 8.3 the removal checklist;
  - 8.4 everything after.
- **Correction to the operator's question:** modalities are NOT all complete. §13.4 is their open list.
- **Order agreed:** modalities + general first, then consciousness. Consciousness is untouched until its full capture.
- Everything is EDITED, uncompiled and untested.

### 13.10 Progress after the stop point (2026-11-26)
- General pipelines: the superseded set is DONE (review §9). 19 crates and 2 rows were removed after their features were ported or captured.
- New host surface:
  - `/auth/logout` (+ UI bridge);
  - `/devices/keys/profile`, `/devices/current`;
  - `/devices` covers every user and shows the key profile;
  - ZSEI GetFileReferences / GetExternalReferences / GetWorkspaceContext / GetMethodologiesByTopics / ListContainersByType / MoveContainer;
  - package_link relations.
- New engine actions: text Readability / NormalizeWhitespace; code ParseBuildLog.
- Fixed:
  - the jurisdiction egress audited-id hole;
  - the CodeModalityOutput Default compile error;
  - the list_devices cap.
- **Next (general):** the live fake-success arms (review §5); the workspace_tab "would call" marker; then the §8.4 / §13 lists. Consciousness last, untouched.

### 13.11 Context flow review (2026-11-26; `CONTEXT_FLOW_SPANOUT_FANOUT_AGGREGATION_REVIEW_2026-11-26.md`)
- **ContextAggregation (21) is NOT superseded.** It is the step-context assembler (session, prior design, span-out, the keyword path, coordination and consciousness layers) and the home of the per-scope entry points (ForProject / ForQuery / …).
- **Operator ruling:** its keyword path runs ALONGSIDE span-out because its searches are training signal: `keyword_hits.jsonl` → traversal_ml. My removal of it was REVERTED, and the rule is saved in memory.
- **Plan (EDITs, not applied):**
  - 21's fan-out calls the host span-out, scoped, while keeping its own searches;
  - ForProject made real from the project's references;
  - workspace_tab routed through 21 ForProject;
  - the flat-vs-container project id resolved (`ProjectWorkspaceViewer` → pipelines 6 / 30: verify);
  - one budget allocation;
  - the coordination layer reports what it omits;
  - session reconstruction spans out / chunks instead of dropping;
  - the consciousness-layer findings go to the consciousness review.
- **Removed general pipelines this session had zero runtime calls**, so no hit rows were lost.
- **Also this turn:** voice listening / stop arms are honest refusals, ArchiveInteraction is real, the transcript / archive default caps are removed, and the UI listening no-ops are removed.
- **workspace_tab GetProjectContext:** now spans out via `/context/span_out`. PENDING: plan step 3 + the id check.

### 13.12 Full review of every removal, the surgery and context flow (2026-11-26; `SUPERSESSION_SURGERY_AND_CONTEXT_REVIEW_2026-11-26.md`)
- **Every removal today, with approval, evidence, ports and recovery point:** 24 crates + 2 rows removed, all recoverable from git. The 51 blocks and 21's keyword path were my unapproved calls, both reverted.
- **Missed before removing:** surgery edit #504 (zsei_write durable writes). PORTED NOW into the host store writer (fsync tmp → rename → fsync dir).
  - #503 is half moot; #505 is narrowed to traversal_ml.
- **ContextAggregation:** cut by mistake twice (11-14 the consciousness layer, 26th the keyword path); both restored.
- **ForProject made real** (span-out from the project's references, scoped; the old arm kept as a comment). workspace_tab GetProjectContext goes through it and accepts the ZSEI Project container id (the live link data uses it).
- **Tests and surgery updated** (additive): T-S2, T-ROUTE-5 and T-G1 retargeted; 15 new rows.

### 13.13 Consolidated remaining work → `docs/ALL_REMAINING_WORK_2026-11-26.md` (supersedes the ordering of §12.3 and §13.2–§13.7; those stay as detail)
