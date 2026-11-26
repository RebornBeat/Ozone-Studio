# MASTER STATUS — everything done and everything remaining (captured 2026-11-25, operator: "capture full status of all and all remaining to do")
Restored 2026-11-25 after the accidental restart truncated this file to 0 bytes (it was then recommitted empty in 6ccea0d — caught by an empty-file scan; the only file lost; the five other empty tracked files have been empty since their first commit). Content = the original capture (f9859cf) brought up to HEAD 72bebf7.
Rule in force for edits: capture all, no omission, no caps, real data only, no confidence scores, graph-first, per profile and per modality. UI is LAST (operator).

## 0. How to read this
DONE-BUILT = compiled (and where stated, tested). EDITED = code written, **not compiled, not tested** (operator: "no builds, no tests" for the J/K/X7 edit passes; the one capped build pass covered only what is marked). RUN = operator-controlled run, no edit needed. PARKED = operator deferred. DECISION = needs the operator.

## 1. Build / test state (the truth)
| item | state |
|---|---|
| host library (`cargo check --lib -j1`, 3.5 GB cap) | **compiles** after one fix (graph_index histogram borrow) — checked BEFORE the K edits; later edits to `src/grpc/mod.rs` (`/capability/gap`) and `src/consciousness/voice_loop.rs` (X7) need a re-check |
| pipelines audio, eeg, BCI, voice, spss | **compile** (capped, -j1) — before the K / K17 edits |
| EEG `Measure` unit test | **passed** (10 Hz sine → alpha, short span `too_short`, file path refused) |
| everything edited since (K1–K21; K17 emissions in video, radar, sonar, DNA, thermal, EM, depth, geospatial, image, chemistry, hyperspectral, kinematics, network, CAD, proteomics, haptic, control, 3D; native Measure in IMU/radar/hyperspectral/video; engine cell backoff/coverage/reductions; SPSS coverage; re-mcp; graph-mcp; security-mcp; ears-mcp; stage_wer; ladder; fitters) | **EDITED, uncompiled/untested** |
| host + ALL tool servers | **DOWN** after the restarts; auto_start is the operator's per-tool opt-in, not changed |
| builds must use | `tools/build_guarded.sh` (build_guard + -j1 + MemoryMax); the first crash was an OOM kill from a -j3 check |
| repository | the restart truncated the last commit object (f9859cf) + 3 related objects; `.git` backed up, empties removed, `main` re-pointed at f28860d (branch pointer only — no working file reverted), lost work recommitted; `git fsck` clean |

## 2. DONE (built and verified)
Own aligner (flat-start EM/Viterbi/refinement, streaming 63 MB peak, self-test 19 ms / 92.6 % ≤ 50 ms); native any-format measurement + acoustics-4 (10 kHz formants validated on synthetic and glottal-source vowels); voice formant engine with fitted loaders (duration −1.5 pts; tables rejected by the gate); own vocoder + SPSS core + spss pipeline (compile; real-speech round trip NOT run); graph machinery H1–H24 (compile); relationship-emission audit tool + baseline (runs; the Rust ratchet test file is not compiled yet); EEG native Measure (tested); security-mcp hardware/host-health tools (run live once); health probe.

## 3. EDITED but not compiled/tested — by ledger
- **J1–J15** (docs/RELATIONSHIP_CAPTURE_AUDIT… §12–13): audio/EEG/BCI emissions; `eeg_trials`, `corpus_index` extractors; `graph_link` lineage; pairing verifier; EEG permutation-null fit; Lexeme-hub crosslink; entry_points; reserved edge types; EEG Measure (J11). J16 UI captured.
- **G/H** (graph-native training): graph_index + routes, training seeds, edge classes, sketches/fan-out, ported fitters, context cells, profile/run-record/span/speech-link extractors, Lexicon alternates.
- **X**: X7 host-resolved class profile + provenance fix; X11 delivered as K2 (engine fields `brightness`/`breathiness` already existed).
- **Y**: Y14 probe done + run; Y13 → K10 (reference voices, comparison only, never training); Y15 phone parked.
- **K1–K21**: K1 class-profile registration check; K2 source inversion; K3 cell backoff (engine + fit); K4 coverage + provenance; K5 `graph_tokens`; K6 reductions + engine; K7 ladder; K8 second-ruler flag; K9 SPSS coverage; K10 reference voices; K11 per-class timing; K12 EEG feature builder; K13 window band power; K14 native Measure IMU/radar/HSI/video; K15 h5py fallback; K16 triage; K17 emissions (below); K19 `/capability/gap` graduation; K20 `tool_servers` report; K21 `build_guarded.sh`.
- **R1–R7** re-mcp (profile, probe gate + log, yes/no findings, profile get, no confidence, registered, graduation); R8–R10 parked.
- **K17 emissions** (ratchet: no regression at any step): audio, EEG, BCI, video, radar, sonar, DNA (intervals, upstream/downstream, splicing), thermal, electromagnetic (frequency adjacency, same emitter), depth (cluster adjacency), geospatial (bbox topology; elevation-profile product + HasElevationProfile), image, chemistry (pathways, PartOf), hyperspectral (PartOf), kinematics (link/joint tree, chains, segments, step-event product, gait containment), network (VLAN/router topology), CAD (B-rep product + id relations), proteomics (annotation nodes + relations), haptic (FeelsForce by time), control (CascadeOuter, MeasuredBy), 3D (modifier/shape-key/texture product, HasModifier, ShapeKeyAffects). Meaning corrections made along the way are recorded in the K ledger (LinkConnects, KinematicallyLinked, SegmentProximal/Distal, ParametricDrivesFeature).

## 4. REMAINING EDITS (all of them)
### 4.1 K17 tail — never-emitted types (triage at 72bebf7: DERIVE 0 · CROSS 12 · ANALYSIS 195; candidates: 84 of 207 have a possible carrier field, 123 have none)
Per modality (read the call site; emit from exact ids/times where the analysis carries the product; otherwise ADD the analysis product / Measure first, or reserve with a reason): biology (most need annotation products) · math (variable binding/use) · code (exports/types/tests/dependencies) · sound · image/video/audio cross-modal (DescribedBy, Represents, SimilarTo — judgment/cross passes) · geospatial (routes OnRoute, geocoding, terrain) · radar (pulses) · kinematics (GRF, gear/transmission, drives) · chemistry (ReactsWith/Produces/Catalyzes need participant ids) · DNA (Transcribes/Translates/Regulates/Homology need annotation products) · EM (propagation/antenna/TDOA) · depth (surfaces, reconstruction, volumes) · 3D (animation/rig/NLA/keyframes/collision) · haptic (vibration, materials, slip) · control (set points, gains, trajectories) · network (switch/LB/prefix/NAT) · proteomics (catalysis, inhibition, co-expression) · IMU/sonar/thermal/hyperspectral leftovers. The live list is docs/EMISSION_TRIAGE_K16_2026-11-25.md and docs/EMISSION_CANDIDATES_K17_2026-11-25.md (regenerated after every step).
### 4.2 CROSS class (12 types) — written by link passes, not builders (DescribedBy/ImplementedBy/Describes/Represents/ExportsTo/Fused*/SoundDescribes/MaterialFrom126/TranscribedTo/SynchronizedWith …): the cross-modal link pass per pair (graph_crosslink typed output, speech_links, eeg pairing).
### 4.3 Voice / WER path (study levers)
K3 context-cell trajectories need the aligned corpora + Measure track=9 run; K6 position reductions beyond function words; K9 literal shared cell source between SPSS and the rule engine; L5 same-word retrieval consumed by the renderer (tool exists, renderer does not use it yet); SPSS real-speech round trip + Train on the cells; second-ruler model (operator downloads through quarantine); thin per-sex cells (ZH, single-sex cells) need more corpora; registered-profile REFRESH on re-fit (host creates only — needs a host update path).
### 4.4 EEG
Runs below; Sentdex features are not native (spectral bins, not samples — a native route needs the raw 16-ch recording); KaraOne trial↔prompt pairing UNVERIFIED until `verify_karaone_pairing.py` runs; `none` stays an unverified State label.
### 4.5 UI (last): J16 + H23 — graph/aggregate views from `/graph/query`, coverage and lineage views, per-profile and per-modality status, review/approval views, marketplace relations. Captured, none built.
### 4.6 Parked (operator "later"): phone / USB (R8–R10; no attach event on any hotplug port — cable/port/controller level), OTG; Piper removal (only after the reference set + approval).

## 4.7 Added 2026-11-25 (later)
Native CAD kernel C1–C8 and native speech recognition A1–A7 + Voicebox continuation order and demo milestones: docs/NATIVE_CAD_KERNEL_NATIVE_ASR_AND_VOICEBOX_CONTINUATION_2026-11-25.md. Non-native parser removal plan: docs/NON_NATIVE_PARSERS_AUDIT_2026-11-25.md. Identity hubs I1–I8: docs/IDENTITY_HUBS_AND_EXACT_MATCH_REVIEW_2026-11-25.md. FreeCAD graph caps (20 000 faces, 300 constraints) removed.

## 5. RUNS needed (no edit) — operator-controlled, after the capped build + tests
1. `build_guarded.sh` check/test for the host and every edited pipeline crate; fix compile errors (expected — the K17 post-passes are uncompiled).
2. Start host + tool servers (auto_start opt-in per tool); `tool_servers` to confirm.
3. Lexicon resolve for the new corpora (`lexall.sh` was killed by the first crash) incl. pat/pot/knew/gnaw/left/right/none via `link_prompt_words.py`.
4. Streaming alignment of dev-other + train-clean-100; `remeasure_baselines.py`; `calibrate_source.py` then `make_class_profiles.py --calibration`; `check_class_profile_registration.py`.
5. `build_context_cells.py` / `fit_trajectories.py` / `fit_reductions.py --install` / `fit_variation.py --class` / `run_fit_all.sh`; SPSS Train.
6. `ladder.py` on the held-out set (+ second ruler); whole-corpus held-out (test-clean/other, dev-*).
7. EEG: `verify_karaone_pairing.py --record`, `build_eeg_features.py`, `eeg_trials` graph with `features`, `link_lineage.py`, `fit_eeg_trials.py` contrasts.
8. K18: one real recorded graph per modality (14 fixture dirs have none); re-run `triage.py` / `product_candidates.py` after each emission.
9. Host restart picks up Lexicon alternates, routes, `/capability/gap`.

## 6. DECISIONS / operator-side items
G21 DECIDED (normal review, no standing scope). Open: auto_start opt-in per tool (`POST /mcp/tools/<name>/autostart`); OpenRouter key rotation (pasted in chat once) and vault unlock from an operator session; choice of the second ASR model; modality priority for the K17 tail; phone/USB when ready (known-good data cable, other controller path; `usb_ports`/`usb_events` show attach live).

## 7. Known compile risks to check first
audio `create_graph` closure borrows (J2); EEG `time_range` f32→f64 casts; BCI `matches!` use; K14 `measured` field on output structs (constructions use `..Default::default()` — verified by scan); `Strand` gained `PartialEq`; hyperspectral edge enum lacks PartialEq (`matches!` used); CAD and proteomics and 3D local macros capture `node_id`/`edge_id` mutably; chemistry `Value::from(Vec<String>)`; network/haptic/kinematics `materialized_path` lookups borrowing `nodes` while pushing (kinematics passes `&nodes` explicitly — check the haptic `by_path` closure borrow against `edges.push`); `/capability/gap` route + `GapInput` fields; `profile_resolved` serde into `Profile`.

## 8. Lesson recorded
After any hard restart: scan for zero-byte files (tracked and recently written) before trusting a recommit — `git fsck` alone does not catch a working file truncated to empty.

## 9. Added later on 2026-11-25 (all EDITED, uncompiled/untested)
Native speech recognition A1–A7 (graph LM, Lexicon export with alternates, prefix-tree beam decoder on the own aligner's models, `Recognize`, native-vs-Whisper eval + per-cell attribution, LID); A8 = switch the Voice Box's own whisper-rs STT after A4. Native STEP reader C1 wired into CAD Analyze (FreeCAD no longer needed to read/graph STEP); FreeCAD graph caps removed. RDKit removed (chemistry native; hybridization + SSSR ported; graph identity). Native MATLAB Level-5 reader + EEGLAB .set/.fdt reader + `ReadMat`; Python EEG/hyperspectral scripts switched off scipy/h5py. Music study loudness native. Caps removed: autotool_chem 200 molecules, music_study 200 chords, lexicon_phones 2000 words, FreeCAD 20 000 faces / 300 constraints; lexicon_phones now passes Lexicon alternates. Identity hubs I1–I8 designed (I6 canonical CIDR done). Remaining order: parser switches (proteomics, DNA, math, video scenes, cerebrix karaone.py), ports (geodesic, mesh checks, image measures, code-parser coverage), C2–C6, I1–I8, K17 tail, then the capped build + tests, then runs, UI last.

## 10. Non-native parser removal — status at a6ccb85 (all EDITED, uncompiled/untested)
REMOVED (native replacements written): RDKit (chemistry), Biopython (proteomics autotool — the native "stand-in" MW/pI also replaced by the published methods; dna-mcp — native GenBank + NCBI codes 1/4/11), sympy (math: diff, linear solve, equivalence, full tree), PySceneDetect (video MeasureFile, ffmpeg kept as the labelled decoder), trimesh (3D: area, Euler, components, genus ported; ReadMesh), shapely + pyproj (geospatial: authalic area, Vincenty, validity, centroid; GeoStudy), OpenCV (image: VisionStudy), scipy/h5py .mat (native MATLAB Level-5 + EEGLAB readers; ReadMat; every EEG/hyperspectral script incl. the cerebrix worker), ffmpeg loudness (audio LUFS).
CAPS REMOVED in the same pass: autotool_chem 200 molecules; music_study 200 chords; lexicon_phones 2000 words; FreeCAD 20 000 faces / 300 constraints; geo 3000 features; mesh.py 300 000-face refusal; lines.py 900-px downscale / 400 segments / 600 pairs; hue.py 64 zones; codegraph 400 files; sympy tree depth 6 / 12 args.
STILL NON-NATIVE (labelled, with plans): FreeCAD (Tier 3 regeneration only; STEP reading is native), ffmpeg (video decoding), Whisper (evaluation ruler + the Voice Box STT → A8), tree-sitter + Python `ast` (code: syn / Python grammar / ECMAScript plan), craft-mcp own-Python studies (cinema etc. → port into pipelines), v7.3 HDF5 .mat (gap). not_native_yet lists in results: stereo identity, logP, SMARTS, fingerprints, instability index (DIWV table to fetch through quarantine), convex hull ratio, nonlinear solving, loudness range.

## 11. Graph feedback loops (2026-11-25)
Inventory: every modality is analyse → graph (open loop) except text (grammar from graphs), code (cross-file sidecar) and voice (graph-fitted tables). Rule, per-modality candidates, verdicts, gates and ledger F1–F14: docs/GRAPH_FEEDBACK_LOOPS_AUDIT_ALL_MODALITIES_2026-11-25.md.
Feedback loops EDITED so far (2026-11-25): F1 contract, F2 lines, F3 video (candidates), F4 voice error-cell refit, F6 EEG suspect channels, F7 geospatial exact relations, F8 chemistry atom balance, F9 CAD topology checks, F11 code receiver types, F12 DNA splice signals, F13 proteomics transfer candidates, F14 by design. Remaining: F5 audio, F10 tracking loops; gates for F2/F3/F4 to RUN. Also: CAD C2b (.brp in FCStd) / C3 IGES / C4–C6 tessellation, native Python + JS/TS parsers, convex hull, cinema port, A8, identity hubs I1–I8, K17 tail.

## 12. Progress since §11 (2026-11-25, all EDITED — uncompiled, untested)
- Identity hubs: I1 Compound (IdentityKeys + identity_hub extractor + builder), I2 tetrahedral stereo (SMILES chirality, stereo-aware isomorphism, stereo subgroups; 5000-char refusal removed), I3–I5 authoritative-id hubs (taxon/gene/protein/drug), I7 code-symbol hub, I8 review call site (judge site `identity_equivalence`, YES-only merges). Remaining: double-bond stereo; reference backbones via quarantine.
- Feedback: F5 audio speaker consistency; F10 sonar. F10 thermal/EM/IMU/depth not applicable until they produce tracks.
- CAD: C2b native .brp reader (FCStd faces, tessellated areas stated), C3 native IGES, C4 exact planar straight-edged areas, C5 analytic discs/washers/cylinder bands. Remaining: general tessellation (cones/spheres/tori/B-splines/partial arcs), volumes, binary BRep.
- Cinema ported: video `Cinema` action (own FFT; deterministic chance baseline; every shot); autotool switched.
- K17: 11 CROSS types via crosslink typed rules; ANALYSIS batch: chemistry IsomerOf, IMU RotatesAbout/AcceleratesAlong/SensorMeasures, dna ORF→TranslatesTo→Protein, video TransitionsTo/ContinuesFrom, geospatial ConnectsTo. Recorded gaps: ThermalBridgeTo (zone extents), TranscribesTo (transcripts), ExperiencesForce (segment mass). ~175 ANALYSIS types remain.
- Still non-native, kept deliberately: Python `ast` / tree-sitter JS/TS (grammar crates added with the build pass), ffmpeg decoder, Whisper ruler, FreeCAD Tier 3.
- NEXT when the operator says go: capped per-crate build+test (tools/build_guarded.sh) — first compile of a large body of new code; expect errors crate by crate.

## 13. FULL STATE CAPTURE (2026-11-25, end of day)
Everything open — EDIT / RUN / DATA / DECISION / PARKED, measured — is in docs/FULL_STATE_CAPTURE_AND_ALL_GAPS_2026-11-25.md. New findings there:
- §1: the crate generator would have dropped 7 hand-added dependencies (fixed), and `--check-only` is a full cargo check.
- §3: 177 open relationship types in four kinds.
- §4: seven evidence flags with no reader (E1–E3).
- §10: a doctrine check on this period's own code (H-conf, H-cinema2, H-imu).

## 14. Progress after the capture (2026-11-26, EDITED: uncompiled, untested)
These items are done as edits; the full detail is in FULL_STATE_CAPTURE §11.
- **E1 / E2:** the evidence-review call site (`review_evidence_flags.py`).
  - Six judge sites; YES answers only are applied, as an `evidence_review` graph, with the originals kept.
  - Undecided isomorphism goes to the capability-gap record through the new graph-mcp `capability_gap` tool.
- **Hygiene:**
  - H-conf: legacy confidence removed from the DNA and chemistry graph and analysis structs.
  - H-cinema2: an interval-based sync verdict.
  - H-imu: ties are explicit and the second/largest std ratio is stated.
  - H-dep: hyperspectral `ReadMatCube` uses the native .mat reader; the unused reqwest is removed.
  - H-empty: the two dead placeholders were deleted.
- **Remaining:** H-conf2 (SemanticAnnotation and min_confidence), E3 (UI), and the rest of capture §5.2–§5.8. Builds and runs wait for the operator.

### 14.1 Later on 2026-11-26 (EDITED: uncompiled, untested; commits 75c7d2f → 331c6d8)
**Done as edits:**
- **Confidence cleanup:** H-conf2 (DNA/chemistry analysis structs, the canned DNA stubs deleted, invented constants in 4 consciousness crates). Fleet inventory: `docs/CONFIDENCE_FIELD_INVENTORY_2026-11-26.md`.
- **Identity:** I2b cis/trans stereo; I8b; I9 identity index; I10 speaker hub.
- **CAD:** C6/C7 .brp shell volume and centroid.
- **Native items:** fingerprint similarity; SMILES-syntax substructure search; EBU 3342 loudness range; polynomial roots.
- **Gates:** the F5 gate script.
- **Fixes:** radar TrackTargets invented lat/lon/alt removed.
- **Relationship judgement:** the generic call site, plus the chemistry SimilarTo nominator (`SimilarityNeighbours`).

**Remaining EDITS (complete list):**
- **New capabilities:**
  - CAP-diar: native diarization. The F5 flag is dormant without it.
  - CAP-track: native radar/sonar association. F10 is dormant without it; F10 for thermal/EM/IMU/depth also waits on track products. The F10 gate comes after CAP-track.
- **Confidence:**
  - H-conf-fleet: per the inventory.
  - self_awareness: the awareness formula needs a measured replacement.
  - ToneProfile.confidence → `assertiveness`.
- **Cinema:** H-cinema (a single decode pass).
- **CAD:** C5b general tessellation (STEP/IGES areas and volumes), C8 (.brp Locations, binary BRep), IGES orientation, PMI and assembly relations.
- **Parsers:** Python and JS/TS; v7.3 HDF5 .mat; code_symbols for other languages.
- **Chemistry and math:** full SMARTS and MACCS; conjugation-aware hybridization; stereo marks on ring closures; general nonlinear roots.
- **Voice:** the levers of §4.3.
- **Relationships:** kinds 2–4 of the 177 open types, and nominators for the other kind-1 types.
- **UI:** E3, J16/H23 (last).

**DATA, RUNS and DECISIONS:** unchanged from capture §6–§8. Additions:
- **DATA:** RTTM truth sets for the F5 gate (once CAP-diar exists); gazetteer, material and emitter registries (I10).

### 14.2 Later on 2026-11-26
- **Salvage and wiring:** see `docs/SALVAGE_LEDGER_2026-11-26.md`.
- **Workspace links:** `docs/WORKSPACE_EXTENSION_MATRIX_2026-11-26.md`.
- **Extension consistency:** every extension table was updated (shared table, ModalityType lists, file_reader, file_link dispatch, cad-mcp, UI registry).
- **Deferred study:** `docs/SENSE_OF_DIRECTION_AND_BEING_DESIGN_2026-11-26.md` (after the higher-priority items).
- **Open EDITS (priority order):**
  - the matrix REFUSES list: EDF, PCD/LAS, Simulink, FLIR, MJCF/BVH/C3D/OSIM, KMZ/SHP/OSM, hyperspectral `.hdr`;
  - the sidecar design;
  - the workspace → graph-mcp fallback;
  - CAP-diar, CAP-track;
  - H-conf-fleet;
  - C5b / C8;
  - the Python and JS parsers;
  - the voice levers.
