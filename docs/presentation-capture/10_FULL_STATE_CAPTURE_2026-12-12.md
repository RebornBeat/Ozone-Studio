# 10 — Full state capture, all modalities (2026-12-12, about 09:15)

CAPTURE ONLY (lives in `docs/presentation-capture/`). Read-only measurements of the repo (HEAD f9610cb plus the uncommitted hyperspectral edit), the disk, and Z.ai's session transcripts.
No repo file changed, nothing installed, nothing built, nothing run. Companion to file 09 (test plan per modality).
Everything labelled MEASURED came from a command run today; everything labelled FROM MEMORY or JUDGMENT did not.

## A. Machine and build state (MEASURED)
- Disk: 233 GB, 209 GB used, 13 GB free (95%). Repo `target/` is 28 GB. `~/ozone-data/real` is 8.9 GB. Cargo registry cache 905 MB.
- Memory: 7.6 GB total, about 2.8 GB available with Claude Code and Z.ai running. `tools/build_guarded.sh` needs 4096 MB free and caps at 3500 MB: it refuses now.
- Tools present: python3 (stdlib), cargo, rustc, NetworkX. Absent: NumPy-linked scipy, Biopython, python-control, spectral, MNE, librosa, RDKit, SymPy (scipy import failed; Bio, control, spectral not found). An install was attempted and declined by the operator.
- Binaries: 69 files under `target/pipelines/release`; every modality binary is dated 11-30 except text (12-01). Nothing since is in any binary.
- Commits: about 50+ since the last build, about 15k lines added in the last 12 commits. Last compile of the host: 2026-12-01 (395 tests passed per the handoff note).
- 3D and thermal gained an `image 0.24` dependency on 12-06; their `Cargo.lock` files are NOT refreshed and an offline resolve needs a crate not in the local cache, so the first build needs network (small crates, but it is a download and needs the operator's go).

## B. Per-modality state (MEASURED: lines and tests at HEAD; register from STATIC_VS_CALL_SITES §7)
Columns: lines of `main.rs`; unit tests in the file; last commit date; extra dependencies beyond serde/tokio/chrono/reqwest; register labels (rows that report work not done); real data on disk.

| modality | lines | tests | last commit | extra deps | register | real data on disk |
|---|---|---|---|---|---|---|
| 3D | 4110 | **0** | 12-12 | image | REAL 3, CANNED 1 | mesh: 2 obj, 1 glb |
| BCI | 3209 | 1 | 12-06 | – | INVENTED 3, REAL 1 | none specific (eeg npz could stand in) |
| CAD | 3739 | 1 | 12-12 | zip | REAL 4, INVENTED 2, CANNED 1 | cad: 1 step, 1 fcstd; pcb: 5 kicad_pcb, 3 kicad_sch |
| IMU | 3805 | 8 | 12-12 | – | INVENTED 4, REAL 1 | imu: 17 files (UCI HAR) |
| audio | 3849 | 18 | 12-05 | symphonia | none | audio: 1 wav; speech: 2 ogg; speech_lang: 11 wav; librispeech sets |
| biology | 4095 | 4 | 12-12 | – | REAL 4 | bio: fasta, json, txt, pdf |
| chemistry | 2481 | 9 | 12-05 | – | none | chem: 1 xyz, 1 sdf |
| code | 5390 | 21 | 12-06 | proc-macro2, quote, regex, syn | INVENTED 1, REAL 2 | the repo itself |
| control | 5314 | 32 | 12-12 | – | REAL 1, CANNED 1, DROPPED 1 | control: 2 npz |
| depth | 2946 | 6 | 12-12 | – | REAL 3 | depth: 4 png, 1 npy |
| dna | 3795 | 14 | 12-12 | – | REAL 2 | bio fasta; graphfork: 2 fasta |
| eeg | 3177 | 9 | 12-12 | flate2, zip | REAL 1 | eeg: 3 npz (171 MB) |
| electromagnetic | 2940 | 2 | 12-06 | – | INVENTED 4, REAL 1 | antenna: 2 json, 1 zip (NTIA RF/antenna) |
| geospatial | 3504 | 1 | 12-06 | zip | REAL 1, INVENTED 1 | geo: 1 geojson |
| haptic | 2935 | 2 | 12-06 | – | INVENTED 3, REAL 2 | **none** |
| hyperspectral | 4285 (+ edits) | 12 | 12-12 + uncommitted | flate2 | INVENTED 2, ECHO 2 | hyper: 2 mat, 1 npz (38 MB) |
| image | 3214 | 17 | 12-05 | base64, image | none | image: 4 jpg |
| kinematics | 3435 | 1 | 12-06 | – | INVENTED 8, REAL 1, CANNED 1 | robot: 1 urdf |
| math | 4554 | 12 | 12-06 | async-trait, regex | CANNED 1, REAL 1 | none needed |
| network | 4054 | 9 | 12-12 | – | REAL 1, INVENTED 1 | network: 1 gml, 1 txt, 1 zip |
| proteomics | 3486 | 1 | 12-06 | – | REAL 1 | bio pdf is a paper, not a structure: **no PDB/mzML on disk** |
| radar | 3256 | 2 | 12-06 | – | INVENTED 1, REAL 1 | radar: 34 files, 485 MB (60 GHz, CC BY 4.0) |
| sonar | 2401 | 1 | 12-05 | – | INVENTED 2, CANNED 1 | **none** |
| sound | 2893 | 1 | 12-06 | symphonia | CANNED 1, INVENTED 4 | animal/environment clips: **none** |
| text | 11374 | 21 | 12-12 | async-trait, regex, tracing | CANNED 1, REAL 3 | the repo's docs |
| thermal | 2784 | 1 | 12-12 | image | INVENTED 3, REAL 2 | thermal: 125 files (TIDS), 332 MB |
| uidocument | (different crate layout: src, rules, observer, py) | not counted | – | – | none | none |
| video | 2728 | 14 | 12-05 | base64 | none | video: 1 mp4 |

Reading the table: 14 crates have 0–2 tests (3D 0; BCI, CAD, geospatial, kinematics, proteomics, sonar, sound, thermal 1; EM, haptic, radar 2). These are exactly the crates carrying the most INVENTED rows. Crates with many tests (control 32, text 21, code 21, audio 18, image 17) are the ones with the fewest open rows.

## C. Register state (MEASURED at f9610cb)
86 rows: 39 INVENTED, 2 ECHO, 1 DROPPED, 8 CANNED, 36 REAL (was 45/17/13/8/3 on 12-05).
Open step 1: hyperspectral DetectAnomalies, AtmosphericCorrection, UnmixPixel (code in the working tree, uncommitted, being reviewed).
Open step 2 (hooks): OnGraphCreated state-only in all 18 typed pipelines; OnCrossModalityLink note-only in 17 (network writes a node and edge); AGIActivity fixed false in 18; control OnInferRelationships calls the unvalidated function and keeps no zero-shot records.
Open step 3: about 42 invented-input rows (kinematics 8, sound 5, IMU 4, EM 4, BCI 3, haptic 3, thermal 3, CAD 2, sonar 3, geospatial 1, hyperspectral 1, network 1, radar 1, code 1, math 1, text 1).
Order Z.ai plans: finish step 1 → BUILD 2d (hooks) → BUILD 3 (invented rows) → BUILD 4 (wiring) → the operator's build gate.

## D. How validation was actually done (MEASURED from Z.ai's main-session transcript)
211 tool calls: Edit 87, Bash 84, Read 30, TodoWrite 5, Write 3, WebFetch 2. Real cargo test/check/build: 0. rustfmt syntax checks: 14. Biopython: looked for, not installed; its source was read through a model-summarised fetch. Expected values in new tests are hand-derived. Several were wrong and were fixed by re-deriving by hand, not by running.

## E. Defects found by reading (so far) — all fixed in source, none compiled
dna: Tm strand concentration ×1000; self-complementary term; 1-based coordinate convention changed; a test forgot both strands; three superseded algorithms deleted.
control: Nyquist sign reversed; loop-reader edge direction; use-after-move; tests building edges backwards; cross-check against the wrong matrix.
biology: permutation test tie; optional-field parsing; description counts not compared.
network: unusable-link list not deduplicated; Yen candidates rebuilt each round; all-paths enumeration deleted.
IMU: three expected test values wrong.
text: term case in test; wrong segment arithmetic in comments; Analyze arm mapped unlocated entities to offset 0.
CAD/3D/thermal: lifetime compile error; invented reflectance; NaN classified; sRGB averaged as linear; guard that could not fire; failed fusion still saved.
hyperspectral: tuple `.is_finite()` compile error; absolute 1e-12 pivot; 0.0 placeholder scores; CBAD with an invented meaning; unmixing proxy labelled FCLS; `?` skipping the refuse path; paren dropped in an edit.
Pattern: every review round finds compile errors or wrong arithmetic. The unbuilt pile should be expected to hold more.

## F. What Z.ai has not covered, or documented but not resolved (JUDGMENT from the hook survey and transcript)
1. No compile gate and no oracle comparison at any point (sections A, D).
2. 3D has no tests at all, and its materials, point-cloud and spatial arms are new.
3. Cross-modal edge strings: in the hook survey, many cross-modal edge variants have no string in each pipeline's `map_*_edge_str`, so a stored edge reads back as the fallback `Affects`. Unmapped counts per survey: 3D 7, biology all 7, CAD 2, control 4, depth 2, EM 2, geospatial 5, haptic 2, proteomics 3, radar 2, sound 1. This is documented in the survey; check that BUILD 2d includes fixing it.
4. radar and sonar `OnInferRelationships` have no `from != to` guard (can create self-loops); control has no `zero_shot_*` fields; kinematics, CAD and 3D lack `link_handler` (bidirectional idempotent link).
5. Audio, chemistry, image, video, uidocument have no register rows although their hook arms return honest zero (success: false). They still need test rows.
6. The 9 uncalled model-judgment functions and ~83+73 never-called functions (STATIC_VS_CALL_SITES §3) have no test plan.
7. Host-side tests for the modality-step path, SuppliedRecord drawing and `supplied.rs` (my own earlier edits, see G) are not in the register.
8. Cargo.lock refresh for 3D and thermal needs network.
9. The subagent transcripts (`model-io-sess_subagent_agent_…`) were not audited by me.
10. No scene-level run: nothing has gone through the host with a real file since 12-01.

## G. My own work is in the same uncompiled pile (must be stated)
Before the pause I edited, uncompiled and unreviewed by anyone: `results_as_analysis` in 19 modality crates; chemistry/math Value wrappers; audio/image/video `carried_analysis`; network `traffic_counts`; `specialist_readers.rs` (`graph_returned_analysis`, `modality_steps_on`); `file_reader.rs`; `stages.rs` `execute_modality_step`; `grpc/mod.rs` `create_graph`; `pipeline/supplied.rs`; `shared/supplied_records.rs` and the 24-crate draw edit (committed by Z.ai as WIP 01e4ca2). Known open risks I recorded: a modality step can graph a file already graphed at attach (double graph); deleting a graph does not delete its kept copy in `supplied_analyses/`. These need the same compile gate and the same oracle-style tests (host unit tests), and are not covered by Z.ai's register.

## H. Things I could not test or verify, and why
| item | why not |
|---|---|
| Any Rust code in any modality | memory guard refuses (2.8 GB free < 4096); building outside the guard risks an OOM that could kill Z.ai's session |
| Any expected value against Biopython, python-control, SPy, MNE, librosa, RDKit, SymPy | not installed; install declined; no network downloads allowed without the operator |
| Library names and versions in file 09 | from memory; no web search was done in this stretch; unverified |
| Whether Z.ai's hyperspectral code compiles | the file is being edited right now (last save 08:50); a compile would test a moving target |
| 3D and thermal builds | lock files need a network resolve |
| Real-data scenes for haptic, sonar, animal sound, proteomics structures, BCI, kinematics motion | no files on disk (see file 07 for what to fetch and the licence check needed) |
| Subagent transcript quality | not read |
| Whether the 14-arm "REAL" labels survive a compile | cannot be known before the gate |

## I. Data we have and do not have, per modality (MEASURED listing)
Have: antenna/RF (EM), audio, speech (ogg), speech_lang (11 languages), librispeech sets, bio fasta (DNA), cad (STEP, FCStd), pcb (KiCad), chem (XYZ, SDF), control (npz), depth (png, npy), eeg (npz), geo (geojson), hyper (mat, npz), image (jpg), imu (HAR), mesh (obj, glb), network (GML), radar (60 GHz), robot (URDF), thermal (TIDS), video (mp4).
Do not have: haptic, sonar, animal and environmental sound, proteomics structure (PDB/mzML), BCI-specific recordings, kinematic motion capture, medical imaging, single-cell, seismology, astronomy, climate grids (see file 03 NX-01..16).
For any file we lack: fetch only through quarantine/`download_check`, keep within a few MB, and read the licence first.

## J. Test levels and what each row needs before the presentation may use it
EDITED → BUILT → UNIT-TESTED → ORACLE-CHECKED → LIVE → REAL-DATA. A scene may use an arm only at ORACLE-CHECKED or above. Today, zero arms are above EDITED.

## K. Ordered next steps (for the operator to approve; none started)
1. Free memory until the guard passes; confirm disk ≥ 8 GB free.
2. Compile gate, one crate at a time with `-j1`: hyperspectral (after Z.ai commits), control, dna, biology, network, IMU, depth, eeg, text, CAD, 3D, thermal; then the host (my edits).
3. Run existing tests; record failures as findings.
4. With the operator's go, a throwaway venv for the oracles, placed where the operator names (inside the repo tree and git-ignored, since nothing is to live outside the repo) (numpy, scipy, biopython, control, mne, spectral), a few hundred MB, then generate small JSON fixtures per crate.
5. Relabel register rows by level; recount by script.
6. Build the results page and deck only from ORACLE-CHECKED or above arms.
7. Reconcile unmapped cross-modal edge strings, self-loop guards, and test rows for audio/chemistry/image/video/uidocument into the BUILD 2d plan.
