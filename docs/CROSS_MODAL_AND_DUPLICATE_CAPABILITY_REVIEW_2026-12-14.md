# Cross-modality and duplicated capability (2026-12-14)
Asked by the operator. This session worked modality by modality; this is a FIRST pass on the cross-modal side, not a complete review.

## 1. What exists
- One written truth for cross-modal links: typed `context.relationships` between containers; `src/cross_modal_index.rs` derives the pairs from them (no second writer). Modality pipelines have `LinkToModality`.
- Relationship gap decisions per type: docs/MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md. Stacking / viewers: MODALITY_ENGINES_STACKING_AND_VIEWERS_2026-11-18.md.
- Tools per modality: MODALITY_TOOL_AFFINITY_GUIDE.md. Every row is `autostart: none`; auto-run is NOT built, so nothing runs twice by itself today.
- Shared code across pipelines (assets/pipelines/shared): judging, semantic relations, link handler, capture, XML, MATLAB, acoustics, source graph, graph export, window batching; PLY reader (3D -> depth), BVH (kinematics -> 3D).

## 2. Duplicated capability found
| capability | copies | to do |
|---|---|---|
| GenBank reading | my converter beside dna/genbank.rs | FIXED: uses genbank.rs |
| force / torque CSV | my reader hid the existing one | FIXED: merged |
| FFT / spectrum / Welch | audio, eeg, video, radar/real (fft); IMU, haptic, electromagnetic, radar/vitals, shared acoustics | one shared numeric module; compare outputs before replacing |
| percentile | audio, image | share |
| FASTA parsing | proteomics seqprops and structure; dna inline | compare record handling, then one |
| delimited numeric files | IMU, haptic (x2), thermal log, control, kinematics, geospatial points | one table reader with declared columns |
| WAV reading | audio parse_wav (keeps channels), shared acoustics::decode (mono) | one decoder, channels kept |
| checkers vs native | graph-mcp autotool_mesh_check (trimesh) and autotool_geo (shapely) repeat the native 3D / geospatial measures | keep as reference checks only; never both as auto-run |
| *_legacy extractors | chem, dna, geo, grid, kin, net, pcb, phylo, protein, radar/grn, sigseries, text | legacy kept by rule; auto: false must hold for every one (several route entries share extensions) |
The list comes from name and routing searches; an arm-by-arm comparison has not been done.

## 3. Routing does not reach the new readers
tools/graph-mcp/server.mjs routes by extension. It has no entry for .gb / .gbk, .vcf, .gff, .fastq, .pcap, .mrt, .kicad_sch-independent formats, .raw (sonar / radar), FLIR .jpg, .owl / .sbml, .mgf / .mzML, .e57, .xtf, among others. Files of these kinds are not analysed automatically. Changing routing is an operator decision (extension clashes: .txt, .csv, .json, .xml, .raw, .jpg).

## 4. Cross-modal capabilities and their owners (rule: one owner, others call it)
| need | owner | used by |
|---|---|---|
| speech / sound from video | audio, sound, voice | video, text |
| frames, objects in images and video | tools/visual-mcp (YOLOv8 detect / segment / pose, depth) feeding the image graph | image, video (tracking not wired) |
| geometry / mesh | 3D | CAD, depth, kinematics, image-to-3D later |
| signals (spectra, filters) | (none yet: see §2) | EEG, BCI, IMU, haptic, radar, sonar, electromagnetic, audio |
| coordinates / geodesy | geospatial | radar, EM propagation |
| molecules / sequences | chemistry, dna, proteomics | biology |
| documents, figures | text, math, uidocument, image | all |
## 5. Before auto-run is built
One route table; one owner per capability; a capability registry entry names the owner so a second implementation is refused; outputs carry which engine produced them; cross-modal edges only from stated or judged relations; the generation plan (docs/GENERATION_AND_CROSS_MODAL_PLAN) starts after this.
