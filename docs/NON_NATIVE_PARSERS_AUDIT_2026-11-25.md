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
| graph-mcp extractors/grid.py, cerebrix karaone.py, eeg_trials.py, voicebox verify_karaone_pairing.py | scipy.io.loadmat, h5py | MATLAB v5 / v7.3 (HDF5) files: hyperspectral cubes, EEGLAB .set/.fdt, KaraOne epochs | NO native MAT/HDF5 reader (0 refs in eeg / hyperspectral) | PORT a native MATLAB v5 reader (and the EEGLAB .fdt float32 layout — trivial) into the shared signal code; HDF5 (v7.3) next |
| cad-mcp freecad_* | FreeCAD (OpenCASCADE kernel) | STEP/IGES/BREP/FCStd load, tessellation, B-rep study | CAD pipeline parses CAD formats (28 refs) — a B-rep KERNEL (booleans, exact tessellation) is not native | KEEP as the external kernel until a native B-rep kernel exists; record per result which fields came from FreeCAD |
| ears-mcp `music_study.py` | scipy.signal.lfilter | one IIR filter | shared/acoustics.rs has native DSP | PORT the filter (one function) and remove scipy |
| voicebox `stage_wer.py`, `intelligibility_wer.py`, `align_phones.py` | pywhispercpp (Whisper) | ASR used as the EVALUATION RULER (and the legacy aligner) | own aligner replaced Whisper for alignment; ASR ruler is an external judge by design | KEEP as the ruler (it measures our output, it is not our parser); remove from `align_phones.py` (superseded by the own aligner) after confirming no caller |

## Order (my call)
1. trivial ports: scipy `lfilter`; EEGLAB `.fdt` float32 reader (layout already verified in build_eeg_features.py) → native.
2. switches where native already covers: proteomics FASTA/ProtParam, DNA FASTA/GC, math expressions, video scenes (native Measure) — each with a parity check recorded and `not_native_yet` lists.
3. ports: native MATLAB v5 reader; geodesic area/length + GeoJSON validity; mesh watertight/manifold/volume; image hue/gradient/line measures; code-parser language coverage.
4. keep with provenance: FreeCAD kernel (until native B-rep), Whisper ruler.
5. after each switch: remove the Python path and its venv dependency; the import scan in this doc is re-run (`grep` command in the header of this file's history) to prove it is gone.
