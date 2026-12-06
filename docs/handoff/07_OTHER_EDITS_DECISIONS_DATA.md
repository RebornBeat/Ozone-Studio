# Other edits, decisions, data, cleanup

## Code pipeline
- Data flow across calls and files; other languages (Go, Java, C…); destructuring ASSIGNMENTS without `let/const/var`; later READS of object members, loop-header variables.
- Cross-file references other than annotated types (variables, constants); glob imports; re-exports.
- Rust classes and imports from the native parser (functions only today); non-call uses of imports inside bodies.
- Documentation detection beyond `///`, `/**`, docstrings and Go's convention. Cognitive complexity and Halstead values have never been checked for correctness.
- Native Python / Rust paths are off until parity is checked.

## Text, graphs, UI, host
- Lexeme-hub join beyond EEG / audio / text. UI item J16 (spec: `docs/RELATIONSHIP_CAPTURE_AUDIT_EEG_WORD_LINKING_AND_ALL_MODALITIES_2026-11-25.md` §8): two panels built (graph query, relationship coverage); open: cell explorer, profile page, gate timeline, composition / bias dashboard, Lexicon view, EEG trial browser, span-out inspector, campaign monitor, acquisition wishlist, per-modality profiles, zero-edge graph list. Per-modality UI renderers beyond code / math / text / image (generic ones show real vs not real).
- Status bar contribution counters need a real statistics source.
- Host: returned analyses are graphed on file links, direct calls (`data.create_graph`) and modality steps (`OZONE_MODALITY_STEPS=1`, off); blueprint creation does not author modality steps yet (walk code not fully audited); the text flow cannot request `GeocodeReferences`.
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
## M. CURRENT (2026-12-03, after forks H / I and the no-fork pass; at 2c7900d). Supersedes §L's counts; §L and §K are kept as records.

**Nothing written since commit `c34dee7` (2026-11-30) is known to compile; none of it is tested or run.** "Built" = written, parsed, checked by `tools/edit_check/shape_check.py` (0 findings, 102 files; not a type checker).

**Relationships:** 671 declared = **601 emitted + 63 reserved + 7 derived + 0 to emit**. Many emitted types appear only when a caller fills the stating field (about 330 analysis lists have no native producer by text scan: `docs/handoff/05_PRODUCERS.md`). The 63 reserved: retired / synonym / text-style types kept on purpose; model-proposed only; cross-link or judge-script routes (review graph); a few needing data nobody carries (`docs/handoff/06_RESERVED_RELATIONSHIPS.md`).

**To make it work (needs a build and runs):** compile host and every crate, run the unit tests, link a real file per reader, call each judged site with a real model (several ask one question per nomination, uncapped), view the UI.

**Still not built:** depth mesh reconstruction / frame fusion / other segmentation; radar pulse compression (input does not say real or I/Q), SAR, raw IQ files; sonar XTF / JSF / S7K / GSF and an echo detector; C3D; compressed / tiled GeoTIFF; BAM / BigWig; BGP4MP messages; OSPF / IS-IS databases; 3D streaming readers; thermal Analyze (no unit stated); sound localisation / spectrogram images / live streams; pathway / interaction databases, identification, docking; DNA annotation / variant calling / structure / multiple alignment; SMARTS / MACCS; general math solving; models for image / audio / video recognition.

**Editable and not done:** code data flow across calls and files and in other languages; destructuring assignments without let / const; reads of object members; cross-file identifiers other than types, glob imports, re-exports; Rust classes / imports / reference counts from the native parser; Lexeme-hub join beyond EEG / audio / text; the rest of UI J16; tests for the new judged sites and edge emitters.

**Host not wired:** actions whose parameters no file states (depth segmentation, haptic / control Analyze, biology regulatory network, radar CFAR, MGF / mzML, terrain, SigMF); analyses returned to methodology steps are not passed to `CreateGraph` by any step found.

**Decisions for the owner:** build now; push / EU sync; verdict rule for piece-judged code pairs; `Method` / field nodes; whether nearest-partner nomination is enough; which databases / engines may be added.

**Needs data:** labelled BCI data; live verdicts for learners; real sample files for every new reader; recorded graphs per modality; contribution statistics.

**Not re-verified:** older carried items (`CARRIED_OPEN_ITEMS_ALL_PRIOR_STATES.md`).
- 2026-12-03 (after §M was written): uncompressed GeoTIFF terrain reader; JS / TS member writes in data flow.
- 2026-12-03: analysis action results now come back in `analysis` too (19 crates), so they can be passed to `CreateGraph`; NOT done: no step passes them automatically; audio / image / video results are not carried (their analysis needs measured fields). Every unfilled graph input list (292) has a verdict in `docs/handoff/05_PRODUCERS.md` (101 format, 97 compute, 51 stated, 35 model, 8 external; assessments, not proven on sample files); 37 lists are filled only when an analysis action runs.
- 2026-12-03 (later): audio / image / video results are now carried (analysis measured from the same media, nothing filled in); returned analyses are graphed on file links, on `/pipeline/execute` with `data.create_graph: true`, and by modality steps when `OZONE_MODALITY_STEPS=1` (OFF by default: blueprint steps are model-written — owner decision). NOT done: blueprint creation does not yet author modality steps; the Dropped-name check against `c34dee7` shows 9 names, all intentional (fixed caps and the executor time ceiling removed by ruling; compliance retry count by D5; 3D MAX_FILE_BYTES replaced by max_file_bytes()).
- 2026-12-03: FOUND about 95 declared analysis lists that no graph builder reads (listed at the end of `docs/handoff/05_PRODUCERS.md`): supplied values were not drawn. Now the whole supplied analysis is kept in `zsei_data/supplied_analyses/` (host calls). OPEN: draw them in each crate; deleting a graph does not yet delete its kept copy.

## N. CURRENT (2026-12-05, evening, ZCode). Supersedes §M's counts; §K–§M are kept as records.

**Nothing is built or run.** Host binary Dec 1, 11:27; pipeline binaries Nov 30, 19:06–19:35.

**Relationships:** 671 declared = **602 emitted + 62 reserved + 7 derived** (`geospatial.Adjacent` is emitted since `75d1c5e`). `.grn` reaches a reader (`ec6a566`); 8 pipelines write a plain view of their graph (`1a1f838`); the text and code semantic hooks are real (`0405552`).

**The whole left list is in one document with its order:** `docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md` — the call-site map (§2), the 86-row register of arms that report work they do not do (§7.2), whose lines they are (§8), what each awaits and the build order (§9), what supersedes what (§10), the finalized state (§11), and the state measured at `0405552` (§12).

**Found today, not in any binary, must close before the next build:** the reply budget of every model call is a fixed literal while the batch is sized from the reading model's window (§12.3). 19 of 23 `window_batch` sites turn a cut reply into an empty success; the 21 relation windows reserve a fixed 2500 tokens. Closes as step 0: a batch fits the reading window including its reply.

**Order:** step 0 BUILD W (reply-fitting windows) → step 1 BUILD 2 (41 register rows: dropped values, ignored inputs, real `UpdateGraph`, echo arms, the hook arm in 18 pipelines, `AGIActivity`) → step 2 BUILD 3 (42 INVENTED rows; the 23 refusing actions where inputs allow) → step 3 BUILD 4 (call sites and wiring) → step 4 the operator's build and test gate.

**Decisions for the owner:** the build/test gate; push; EU sync; whether the code hook's nomination breadth (k = 1, the host's own value) should be wider; whether the reply reservation should take a quarter of the window (the host's span-out rule) — recommended.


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
| `assets/pipelines/modalities/3D/main.rs`:2948 | In production: dispatch to physics backend (Bullet, MuJoCo, PhysX, Havok) |
| `assets/pipelines/modalities/3D/main.rs`:2974 | In production: drive physics engine to bake frames to disk cache |
| `assets/pipelines/modalities/code/main.rs`:2880 | TODO: Parse parameters` and a hardcoded `None` for |
| `assets/pipelines/modalities/code/main.rs`:4725 | (`// TODO: Parse parameters`). These prove real values now come |
| `assets/pipelines/modalities/depth/main.rs`:1305 | In production: KD-tree + BFS. Here: simple distance-based grouping |
| `assets/pipelines/modalities/depth/main.rs`:2007 | In production: collect point cloud from nodes, run Poisson/BPA/TSDF |
| `assets/pipelines/modalities/depth/main.rs`:2035 | 2026-11-26 (fake-success audit): returned success with an EMPTY cluster list ("In production: load point cloud"). Now real |
| `assets/pipelines/modalities/eeg/main.rs`:1257 | In production, use MNE-Python or similar for actual analysis |
| `assets/pipelines/modalities/electromagnetic/main.rs`:2670 | 2026-11-26: the previous body only wrote "Coverage updated" as a version note ("In production: … re-run ComputeCoverage"). |
| `assets/pipelines/modalities/image/main.rs`:1949 | In production, use reqwest to fetch |
| `assets/pipelines/modalities/image/main.rs`:2354 | In production, this would load from ZSEI, apply updates, and save |
| `assets/pipelines/modalities/math/main.rs`:58 | with a "// In production, load from ZSEI" comment). |
| `assets/pipelines/modalities/math/main.rs`:2040 | NOT YET WIRED into `analyze_proof` — this function is real and correct |
| `assets/pipelines/modalities/network/main.rs`:2597 | In production: invoke nmap/masscan with constructed arguments, parse output |
| `assets/pipelines/modalities/proteomics/main.rs`:2748 | In production: run TM-align / DALI |
| `src/task/mod.rs`:758 | TODO(operator-gated wiring): `config.tasks.max_queued_tasks` (config/mod.rs) |
| `src/task/mod.rs`:2281 | TODO: Implement automatic splitting via LLM |
| `src/task/mod.rs`:2312 | TODO: Implement automatic splitting via LLM |
| `src/task/mod.rs`:2327 | TODO: Implement modality detection |
| `src/task/mod.rs`:2339 | TODO: Implement deduplication |
| `src/types/container.rs`:411 | that governs it. NOT YET WIRED to any real construction site as of |
