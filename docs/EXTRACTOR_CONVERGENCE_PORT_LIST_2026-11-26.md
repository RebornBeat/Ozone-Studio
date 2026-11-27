# Extractor convergence: measurement in the native engines, graph building in the graph tool (2026-11-26)

**The operator's model:**
- The file LINKER attaches files.
- The graph EXTRACTOR turns content into graphs.
- Measurement belongs in the native engines.

So a graph-tool extractor that parses a raw file in Python is moved to the matching native reader. **Rule: port every measure the Python extractor has and the engine lacks FIRST** (no work lost), then switch the extractor to call the engine and build the graph from its output, as `code_symbols` and `protein_structure` already do.

## Already converged (the extractor calls the native engine)
code_symbols, protein_structure, video, mathdoc, lines, hue, mesh (partly), codegraph (partly).

## Not raw readers (they build graphs from Ozone's own records; they stay as they are)
run_record, identity_hub, evidence_review, profile, corpus_index, eeg_trials, context_cells, lexicon_timing, span_events, speech_corpus, speech_links, phone_profile, baseline_graph, radar_graph.

## To converge, in order (with the port list)

| extractor | parses in Python | native engine today | PORT FIRST (measures the engine lacks) | then |
|---|---|---|---|---|
| kin | URDF (ElementTree) | kinematics `urdf.rs` (2026-11-26): links, joints, origins, axes, limits, inertia | `has_visual` / `has_collision` / `has_inertial` link flags; the FollowedByJoint order (graph logic, stays in the extractor) | the extractor calls kinematics `AnalyzeChain` |
| geo | GeoJSON (Within / Intersects / NearTo), GPX tracks in 50-point segments | geospatial `Analyze` (2026-11-26): GeoJSON / GPX / KML → locations / routes / regions with geodesic measures; `exact_relation` in geodesy.rs | point-in-polygon Within / Intersects edges; NearTo (nearest feature); the GPX segment chunking | Analyze output + relations |
| chem | XYZ (distance bonds, BFS rings) | chemistry `molparse` (parse_xyz, infer_bonds, sssr) | nothing beyond a graph mapping of atoms / bonds / rings (check: the per-bond length property) | a chemistry action returning atoms / bonds / rings |
| dna | FASTA (GC windows of 500 bp, ORFs on both strands, circular-genome origin wrap, overlaps) | dna `AnalyzeSequence` (ORFs, statistics) | the 500 bp GC windows; circular ORF wrap; ORF overlap edges (check native ORF parity: ≥ 30 codons, both strands) | the native output → the graph |
| protein | FASTA (50-residue GRAVY windows, tryptic peptides with monoisotopic masses) | proteomics `seqprops` (GRAVY, pI, MW …), `structure.rs` | GRAVY windows; the trypsin digest (K/R not before P) with monoisotopic peptide masses | `SequenceProperties` + new digest output |
| text | sections / paragraphs / sentences, entities, definitions, citations, discourse cues, readability | the text pipeline (Analyze) | compare per feature: definitions, citation regexes, discourse cues, readability (Flesch etc.), MATTR | text Analyze output → the graph |
| audio | music study (chords, sections, onsets; numpy) | `shared/acoustics.rs` + audio Analyze (onsets, loudness, LRA, tempo / key) | the chord templates (triads) and the chroma-novelty sections. Audio itself lists chords and sections as absent, so the port CLOSES those gaps | audio Analyze → the timeline graph |
| sigseries | .npz / .npy / .csv multichannel (bands per 1 s window, channel correlations) | EEG `Measure` (Welch band powers per span) | per-window band peaks; channel correlation edges | EEG / IMU Measure |
| grid | 2-D field → 32×32 tile terciles → zones | thermal `real.rs` ComputeGridRegions (wired) | the tercile-zone definition, or replace it with ComputeGridRegions' own regions (decide by comparing on real fields) | ComputeGridRegions |
| pcb | KiCad (.kicad_pcb: components, pads, nets, tracks, vias, zones, decoupling) | **none** | everything: a native KiCad S-expression reader (new crate module, e.g. in `network` or a new `electronics` pipeline) | — |
| phylo_graph | Newick (clades, tips, genus monophyly) | **none** | a native Newick reader (biology pipeline) | — |
| net | edge lists (CSV / whitespace / JSON) | network pipeline: Analyze refuses (description only) | the edge-list reader + degrees + components into the network pipeline | — |
| expr_graph | GEO series matrix (samples, groups, PCA, DE via craft studies) | **none** (biology Analyze refuses) | the series-matrix reader, PCA, Welch t + permutation FDR (craft expr.py) | — |
| grn_graph | directed edge list, feed-forward loops | **none** | the edge list + motif search | — |

## Fixed values removed in this pass (2026-11-26)
- **net:** the 20 000-edge cap.
- **grn:** the top-5 `hub` label (a fixed count standing in for a judgement) and the 500-motif cap.
- **sigseries:** the invented 250 Hz default (the sampling rate must now be stated). The 25 fps default for Cerebrix spectral frames stays, because that dataset's own docs state it.
- **chem:** the ≤ 8-atom ring limit, and the invented 0.8 Å radius for elements without a table entry (no bond is inferred for them, and they are reported).

## Open gaps this exposes (each an EDIT)
Native readers for KiCad, Newick, edge lists, GEO matrices and GRN edge lists; the audio chords and sections (closing the audio pipeline's own "absent" list).

## Status 2026-11-26 / 27 (EDITED; operator rule: the Python version becomes `<name>_legacy.py`, explicit-only, until the native path is built, run and compared)
| extractor | state |
|---|---|
| kin | converged (kin_legacy kept) |
| chem | converged (chem_legacy kept). Native molparse now capless (cell-grid bonds, no 5000-atom skip) |
| dna | converged (dna_legacy kept). Ported natively first: GC per 500 bp window, circular origin-wrap ORFs (forward; reverse = gap), soft-masking. Native multi-record CHIMERA bug fixed (one record per call) |
| protein | converged (protein_legacy kept). Ported natively first: GRAVY 50-residue windows, tryptic digest + monoisotopic masses (unknown residues never 0) |
| geo | NATIVE PORT DONE (exact point-in-polygon with holes, NearTo); the extractor itself NOT yet switched (geo.py still the Python parse). Gaps: region-region holes in exact_relation; GPX 50-point segments |
| text | readability + normalize ported (Readability / NormalizeWhitespace actions); definitions / citations / discourse cues / MATTR comparison still to do; extractor not switched |
| audio (chords + sections), sigseries, grid | not started |
| pcb (KiCad), phylo (Newick), net (edge lists), expr (GEO matrices), grn | no native reader yet |
