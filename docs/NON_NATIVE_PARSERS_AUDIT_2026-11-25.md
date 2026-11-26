# Non-native parsers / measurers — audit across ALL modalities (2026-11-25)
Operator: "remove the non-native parse, ensure we don't drop anything we should or that benefits the native parsers … ensure we didn't miss this with other modalities."
Rule applied: native engine = the modality pipeline (Rust, own parser/measure). A Python/third-party path is REMOVED only after everything it produced is either produced natively or listed explicitly as `not_native_yet` in every result (never silently missing). Until then it stays as a PARITY REFERENCE only (doctrine: measurement belongs in the modality engine; Python only as parity reference).

## Done in this pass (EDITED, uncompiled)
| path | was | now |
|---|---|---|
| chemistry-mcp `chem_analyze` | RDKit (Python) | native chemistry pipeline; hybridization + SSSR ported into `molparse`; identity = molecular-graph isomorphism (replaces canonical SMILES); `not_native_yet` listed: stereo identity, conjugation-aware hybridization, SMARTS, fingerprints |
| graph-mcp `autotool_chem` | RDKit, **capped at 200 molecules** | native pipeline over EVERY molecule (SMILES lines / SDF molfile blocks), parser rejects listed with errors; Lipinski donor/acceptor counts on native atoms; `not_native_yet`: logP (Crippen), stereo identity |
| chemistry relations (K17) | SMILES string equality | molecular-graph identity |

## Remaining non-native paths (every one found by an import scan of tools/, venvs excluded)
| path | library | what it does | native counterpart | verdict / action |
|---|---|---|---|---|
| graph-mcp `autotool_protein` | Biopython SeqIO + ProtParam | FASTA, MW, pI, instability, GRAVY … | proteomics pipeline parses FASTA and computes pI/instability (32 refs) | SWITCH to native after a field-by-field parity check; list any ProtParam field not native |
| dna-mcp `dna_worker.py` | Biopython SeqIO, gc_fraction, Seq | FASTA/GenBank parse, GC, reverse complement, translation | dna pipeline parses FASTA, GC (9 refs) | SWITCH after parity; GenBank feature tables + translation table coverage to check |
| graph-mcp `autotool_geo` | shapely + pyproj | GeoJSON validity, geodesic areas/lengths | geospatial pipeline reads GeoJSON (9 refs) | PORT geodesic area/length (ellipsoidal) + validity checks natively, then switch |
| graph-mcp `autotool_mesh_check` + extractors/mesh.py | trimesh | glTF/PLY load, watertightness, volume | 3D pipeline reads glTF/PLY/GLB (16 refs) | PORT watertight/manifold/volume checks if missing, then switch |
| graph-mcp `autotool_scenes`, `autotool_cinema` | PySceneDetect (+ numpy) | shot boundaries, pacing | video pipeline: native `Measure` (K14: histogram distance, data-derived threshold) | SWITCH scenes to native Measure (frames decoded by the media tool); cinema pacing = derived from native shots |
| graph-mcp `autotool_vfx`, extractors/hue.py, extractors/lines.py | OpenCV | noise, hue, line detection | image pipeline: no edge/line/hue measure found (0 refs) | PORT (native image measures: luma/hue histograms, gradient/line detection) then switch |
| graph-mcp extractors/mathdoc.py | sympy | parse math expressions | math pipeline has its own expression parser (`mexpr`, 13 refs) | SWITCH to the native parser; list sympy-only capabilities (simplification) as not_native_yet |
| graph-mcp extractors/codegraph.py | tree-sitter | parse source code to graph | code pipeline parses (32 refs) | PARITY check per language; switch languages the native parser covers, list the rest |
| graph-mcp extractors/grid.py, cerebrix karaone.py, eeg_trials.py, voicebox verify_karaone_pairing.py, build_eeg_features.py | scipy.io.loadmat, h5py | MATLAB v5 / v7.3 (HDF5) files | **DONE (edited)**: native `shared/matfile.rs` (Level 5 incl. compressed elements, flate2) + EEG `ReadMat` action + `tools/shared/native_mat.py`; native EEGLAB .set/.fdt reader with span-wise `Measure` on the file path. Switched: eeg_trials, verify_karaone_pairing (h5py fallback removed), build_eeg_features (no memmap), grid.py. REMAINING: cerebrix `karaone.py` (worker; its nested feature arrays need a parity check before the switch), v7.3/HDF5 (native refusal with the reason; recorded gap) |
| cad-mcp freecad_* | FreeCAD (OpenCASCADE kernel) | STEP/IGES/BREP/FCStd load, tessellation, B-rep study | CAD pipeline parses CAD formats (28 refs) — a B-rep KERNEL (booleans, exact tessellation) is not native | KEEP as the external kernel until a native B-rep kernel exists; record per result which fields came from FreeCAD |
| ears-mcp `music_study.py` | ffmpeg ebur128 for loudness; scipy lfilter inside the in-repo `lufs()` | integrated loudness; chords/meter/sections in Python | the audio pipeline ALREADY computes BS.1770-4 LUFS for any sample rate (`Analyze` → `loudness_lufs`, absent-with-reason); tempo/chords exist natively (`tempo_bpm`, `chords`) | DONE (edited): `study()` loudness now from the native engine (LRA listed not_native_yet); the 200-chord cap removed; `lufs()`/ffmpeg kept ONLY as test parity references. NEXT: compare music_study chords/meter/sections with the native ones and switch |
| voicebox `stage_wer.py`, `intelligibility_wer.py`, `align_phones.py` | pywhispercpp (Whisper) | ASR used as the EVALUATION RULER (and the legacy aligner) | own aligner replaced Whisper for alignment; ASR ruler is an external judge by design | KEEP as the ruler (it measures our output, it is not our parser); remove from `align_phones.py` (superseded by the own aligner) after confirming no caller |

## Order (my call)
1. trivial ports: scipy `lfilter`; EEGLAB `.fdt` float32 reader (layout already verified in build_eeg_features.py) → native.
2. switches where native already covers: proteomics FASTA/ProtParam, DNA FASTA/GC, math expressions, video scenes (native Measure) — each with a parity check recorded and `not_native_yet` lists.
3. ports: native MATLAB v5 reader; geodesic area/length + GeoJSON validity; mesh watertight/manifold/volume; image hue/gradient/line measures; code-parser language coverage.
4. keep with provenance: FreeCAD kernel (until native B-rep), Whisper ruler.
5. after each switch: remove the Python path and its venv dependency; the import scan in this doc is re-run (`grep` command in the header of this file's history) to prove it is gone.

## Data-cap sweep (found while removing the RDKit path — two real caps: `mols[:200]` in autotool_chem, `chords(...)[:200]` in music_study, both removed)
A scan of tools/ for slicing caps (`[:N]`, `.slice(0,N)`, `.take(N)`; venvs excluded) finds 318 occurrences; nearly all truncate MESSAGES (error text, labels, previews — fine). Flagged for review as possible DATA drops: ee-mcp ERC/DRC `sample: v.slice(0, 10)` (full counts kept — a sample beside totals, check the full list is recorded somewhere), android-mcp rolling log `log.length > 200` (a live-tail buffer — confirm the full log is persisted), craft-mcp studies/expr.py `argsort(...)[:10]` (top-10 summary — confirm the full ranking is in the result), graph-mcp autotool `say` summaries `slice(0, 5)` (summary text only — confirm the recorded graph holds every item). Each needs: full data recorded, summary labelled as a summary.
