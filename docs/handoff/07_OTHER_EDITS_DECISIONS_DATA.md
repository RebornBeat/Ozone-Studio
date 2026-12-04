# Other edits, decisions, data, cleanup

## Code pipeline
- Data flow across calls and files; other languages (Go, Java, C…); destructuring ASSIGNMENTS without `let/const/var`; member targets (`this.x =`), loop-header variables.
- Cross-file references other than annotated types (variables, constants); glob imports; re-exports.
- Rust classes and imports from the native parser (functions only today); non-call uses of imports inside bodies.
- Documentation detection beyond `///`, `/**`, docstrings and Go's convention. Cognitive complexity and Halstead values have never been checked for correctness.
- Native Python / Rust paths are off until parity is checked.

## Text, graphs, UI, host
- Lexeme-hub join beyond EEG / audio / text. UI item J16 (spec: `docs/RELATIONSHIP_CAPTURE_AUDIT_EEG_WORD_LINKING_AND_ALL_MODALITIES_2026-11-25.md` §8): two panels built (graph query, relationship coverage); open: cell explorer, profile page, gate timeline, composition / bias dashboard, Lexicon view, EEG trial browser, span-out inspector, campaign monitor, acquisition wishlist, per-modality profiles, zero-edge graph list. Per-modality UI renderers beyond code / math / text / image (generic ones show real vs not real).
- Status bar contribution counters need a real statistics source.
- Host: analyses returned to methodology steps are not passed to `CreateGraph` by any step found (the walk code was not fully audited); the text flow cannot request `GeocodeReferences`.
- Not wired from a linked file because a parameter or signature is not stated: depth Segment / ExtractPlanes, haptic Analyze, control Analyze, biology regulatory network, radar CFAR, MGF / mzML, terrain.

## Decisions only the owner can make
1. When to build; whether and when to push and sync the EU server.
2. A rule for the verdict on a whole code pair when only its pieces were judged.
3. Whether `Method` and field nodes should exist in code graphs.
4. Whether nominating only the nearest / strongest partner at each judged site is enough (other true pairs are never asked).
5. Which databases and engines (licence, size, network access) may be added.

## Data that does not exist yet
- Labelled BCI data. Enough live verdicts, with a held-out set, to train the learners over judgement hits. A recorded real graph per modality fixture folder.
- Real sample files for every reader listed as never checked against a real export.

## Current summary, copied from the open-items list
## L. CURRENT: everything left, after all forks (2026-12-03, HEAD d0e9b9b). Supersedes §K, which is kept above as the record.

**Nothing written since 2026-12-01 has been compiled, tested or run.** "Built" below means edited, parsed and checked by `tools/edit_check/shape_check.py` (0 findings on 94 files; it is not a type checker).

### L1. To make it WORK (needs a build and runs; no editing can replace this)
1. Compile the host and every modality crate; fix what fails. Order: `shared/` users first (judge, k_validation, xml, modality_ext), then host `cargo check`, then each crate with -j1 and a memory cap.
2. Run the unit tests written in this phase.
3. UI: build and look (type check passes; nothing has been viewed).
4. Live: link one real file per new reader; run each judged site against a real model (co-expression asks one question per protein, uncapped by decision); walk with an attached binary file; privacy chip, T4 retry, review store, grafts, gate spans, cross-modal links.
5. Parity: native Python / Rust code paths; text Path 1 / 2 / 3.
6. Check against real exports: STEP PMI (its test file is hand-written), MaxQuant, haproxy, bgpdump, pcapng, OrthoXML, MGF / mzML, ENVI library.

### L2. Relationships
671 declared = 543 emitted + 121 reserved with a reason + 7 derived + **0 to emit**. What is open is PRODUCERS: many types appear only when a caller of `CreateGraph` fills the stating field (`TO_EMIT_NEXT_ALL` §E, §F, F.1, F.2).

### L3. Still not built (each fails and says so)
| area | left | why |
|---|---|---|
| depth | mesh reconstruction, frame fusion | need normals / poses and a surface algorithm; not attempted |
| radar | raw IQ files, pulse compression, SAR | file format / parameters unstated |
| sonar | vendor formats XTF, JSF, S7K, GSF; echo / target detector | binary readers not written |
| thermal | Analyze | a CSV grid states no temperature unit |
| sound | vocalization detector, localisation, spectrogram images, live streams | not attempted; a judge cannot hear audio |
| haptic | FSR calibration | coefficient order unstated |
| network | OSPF / IS-IS databases, MRT binary, looking glass, discovery | summaries lack masks / adjacencies; no tool path looked for |
| proteomics | pathway mapping, interaction databases, docking, structure; identification from spectra | need databases / engines |
| dna | annotation, variant calling, structure prediction, multiple alignment | need external tools |
| geospatial | viewshed, hydrology, curvature; OSM near-query | not written; tool output not checked |
| 3D | streaming mesh readers | readers would need rewriting |
| chemistry, math | SMARTS, MACCS; multi-symbol / general roots | need a query or algebra engine |
| exports | BCI native, hyperspectral | the graph does not hold the needed data |
| kinematics | cam profiles other than angle / lift; Gear joints from model files | URDF has no gear joint type; no MJCF reader |

### L4. Host wiring not done
depth Segment / ExtractPlanes, haptic Analyze, control Analyze, biology regulatory network, radar CFAR, MGF / mzML, terrain: their parameters or signatures are not stated by a file. Analyses returned to methodology steps are not passed to `CreateGraph` by any step found (walk code not fully audited). The text flow cannot request `GeocodeReferences`.

### L5. Other editable items not built
Code: flows across calls and files; data flow in other languages; destructuring assignments without `let` and member targets; cross-file identifiers other than types, glob imports, re-exports; Rust classes / imports from the native parser; non-call uses inside bodies. Text: none of the listed items remain. Lexeme-hub join beyond EEG / audio / text. UI J16.

### L6. Needs data or a source
BCI labelled data; learners over judgement hits; status-bar contribution counters.

### L7. Needs your decision
Build now; EU sync and push; whole-pair verdict rule for code judged in pieces; `Method` / field nodes.

### L8. Not re-verified
`CARRIED_OPEN_ITEMS_ALL_PRIOR_STATES.md` (older open lines, not triaged one by one). Stub sweeps look for particular shapes, so a fake success of another shape could remain. J11 (EEG band power) is marked built from the ledger and an action that exists, not from a run.
- 2026-12-03 J16: built the graph query console and the relationship coverage panel. STILL OPEN from the J16 list (audit doc 2026-11-25 §8): cell explorer, profile page, gate / validation timeline, corpus / speaker composition and bias dashboard, Lexicon view, EEG trial / window browser, span-out inspector, fan-out / campaign monitor, acquisition wishlist, per-modality profile views, zero-edge graph list.
- 2026-12-03 reserved pass: 57 reserved types now have an emitter. **671 declared = 600 emitted + 64 reserved + 7 derived + 0 to emit.** Most appear only when a caller fills the stating field. The remaining 64 reasons were corrected where they claimed a writer that does not exist.
- Judged volume note: the math and DNA judged sites ask about every nominated pair (uncapped, per the operator).
- New readers: UniProt flat file, VCF, MJCF, SigMF (needs a caller threshold). Terrain curvature / fill / watershed / viewshed.
- Still open per the forks: C3D / SDF / OSIM, XTF / JSF / S7K / GSF, GeoTIFF, BAM / BigWig, MRT binary readers; sonar echo detector; 3D streaming; depth mesh reconstruction / frame fusion; radar pulse compression / SAR / raw IQ; producer lists in 05 were not individually examined by the spatial fork (no verdict per list).
- 2026-12-03 (no forks): built SDF + OpenSim + MRT readers, eeg 10-20 ConnectedTo, thermal CausesContraction proposal row, import reference counts. Ledger 671 = 601 emitted + 63 reserved + 7 derived. Still refused on purpose: radar ProcessPulse (the input does not say real or I/Q), C3D (marker data has no joint model here), Rust reference counts (no tokenizer used there yet).


## Leftover cleanup: unreachable old code kept behind honest failures
Kept on purpose until replacements are built and run; then remove after reading each block.
| file | blocks |
|---|---|
| `assets/pipelines/modalities/3D/main.rs` | 2 |
| `assets/pipelines/modalities/BCI/main.rs` | 1 |
| `assets/pipelines/modalities/CAD/main.rs` | 1 |
| `assets/pipelines/modalities/IMU/main.rs` | 1 |
| `assets/pipelines/modalities/biology/main.rs` | 2 |
| `assets/pipelines/modalities/depth/main.rs` | 4 |
| `assets/pipelines/modalities/eeg/main.rs` | 6 |
| `assets/pipelines/modalities/electromagnetic/main.rs` | 1 |
| `assets/pipelines/modalities/haptic/main.rs` | 1 |
| `assets/pipelines/modalities/hyperspectral/main.rs` | 1 |
| `assets/pipelines/modalities/network/main.rs` | 1 |
| `assets/pipelines/modalities/proteomics/main.rs` | 2 |
| `assets/pipelines/modalities/radar/main.rs` | 1 |
| `assets/pipelines/modalities/sonar/main.rs` | 1 |
| `assets/pipelines/modalities/thermal/main.rs` | 1 |

## Marker comments in the source (generated: TODO, FIXME, NOT BUILT, STILL OPEN …)
| where | comment |
|---|---|
| `assets/pipelines/general/voice/frontend.rs`:15 | ! WHAT IT DOES NOT YET DO (honest): syntactic phrasing from the sentence's grammar (the text modality already extracts subject/verb/object/modifiers and discourse |
| `assets/pipelines/modalities/3D/main.rs`:2941 | In production: dispatch to physics backend (Bullet, MuJoCo, PhysX, Havok) |
| `assets/pipelines/modalities/3D/main.rs`:2967 | In production: drive physics engine to bake frames to disk cache |
| `assets/pipelines/modalities/code/main.rs`:2876 | TODO: Parse parameters` and a hardcoded `None` for |
| `assets/pipelines/modalities/code/main.rs`:4614 | (`// TODO: Parse parameters`). These prove real values now come |
| `assets/pipelines/modalities/depth/main.rs`:1297 | In production: KD-tree + BFS. Here: simple distance-based grouping |
| `assets/pipelines/modalities/depth/main.rs`:1976 | In production: collect point cloud from nodes, run Poisson/BPA/TSDF |
| `assets/pipelines/modalities/depth/main.rs`:2004 | 2026-11-26 (fake-success audit): returned success with an EMPTY cluster list ("In production: load point cloud"). Now real |
| `assets/pipelines/modalities/eeg/main.rs`:1257 | In production, use MNE-Python or similar for actual analysis |
| `assets/pipelines/modalities/electromagnetic/main.rs`:2620 | 2026-11-26: the previous body only wrote "Coverage updated" as a version note ("In production: … re-run ComputeCoverage"). |
| `assets/pipelines/modalities/image/main.rs`:1916 | In production, use reqwest to fetch |
| `assets/pipelines/modalities/image/main.rs`:2315 | In production, this would load from ZSEI, apply updates, and save |
| `assets/pipelines/modalities/math/main.rs`:56 | with a "// In production, load from ZSEI" comment). |
| `assets/pipelines/modalities/math/main.rs`:2018 | NOT YET WIRED into `analyze_proof` — this function is real and correct |
| `assets/pipelines/modalities/network/main.rs`:2514 | In production: invoke nmap/masscan with constructed arguments, parse output |
| `assets/pipelines/modalities/proteomics/main.rs`:2720 | In production: run TM-align / DALI |
| `assets/pipelines/modalities/text/main.rs`:8722 | In production, this would call ZSEI to perform semantic enrichment |
| `src/task/mod.rs`:758 | TODO(operator-gated wiring): `config.tasks.max_queued_tasks` (config/mod.rs) |
| `src/task/mod.rs`:2281 | TODO: Implement automatic splitting via LLM |
| `src/task/mod.rs`:2312 | TODO: Implement automatic splitting via LLM |
| `src/task/mod.rs`:2327 | TODO: Implement modality detection |
| `src/task/mod.rs`:2339 | TODO: Implement deduplication |
| `src/types/container.rs`:411 | that governs it. NOT YET WIRED to any real construction site as of |
