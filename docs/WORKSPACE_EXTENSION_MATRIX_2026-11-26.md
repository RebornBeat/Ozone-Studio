# Workspace file linking — every modality, by extension (2026-11-26)

**Question answered:** can every modality's files be added to a workspace, and does adding one actually read it?

**How linking works:** `shared/modality_ext.rs` decides whether an extension is ACCEPTED. Then `src/orchestrator/file_reader.rs` prepares that pipeline's `Analyze`-family input, the pipeline analyses the file, and `CreateGraph` builds the graph. An extension works end to end only if all three hold.

**Status meanings:**
- **READS:** native analysis, so a graph is built.
- **REFUSES:** accepted, but the pipeline's Analyze honestly fails ("not implemented"), so the link fails and is retried.
- **NOT ACCEPTED:** rejected at link time with the stated reason.

| modality | accepted extensions | link status | native path that exists elsewhere / what is missing |
|---|---|---|---|
| text | txt md pdf doc(x) rtf odt csv tsv cif mol2 gff vcf graphml gexf dot sbml … | READS | — |
| code | rs py js ts go java c cpp … json yaml toml xml html css svg | READS | Python and JS/TS parsers are not native yet (capture §5.5) |
| math | tex latex nb m ipynb rmd qmd … | READS | — |
| image | png jpg gif webp bmp tiff raw cr2 nef arw dng psd … | READS | — |
| audio | mp3 wav flac ogg m4a aac aiff opus mid … | READS | — |
| video | mp4 mov avi mkv webm … | READS | — |
| chemistry | mol sdf pdb xyz smi smiles inchi | READS | `.pdb` goes to chemistry (the collision rule). Protein PDB structures are better served by proteomics: link them as `.ent` / `.mmcif`, or settle the rule (operator decision) |
| dna | fasta fa fna faa fastq gbk gb genbank | READS | — |
| eeg | edf bdf gdf set fif vhdr eeg cnt mff ncs nev ns* plx | **REFUSES** | `Analyze` → `analyze_eeg` is the honest not-implemented. The native EEGLAB `.set/.fdt` reader and span-wise `Measure` exist but `Analyze` does not route to them. **EDIT: route Analyze → native readers (EEGLAB first; EDF next)** |
| 3d | obj glb gltf stl ply | READS | blend fbx dae usd 3ds not accepted (no reader) |
| parametric_cad | step stp iges igs brep **brp** (new) occ fcstd | READS | — |
| parametric_cad | f3d sat x_t x_b sldprt sldasm | **REFUSES** | proprietary / binary kernels with no native reader. **Decision: keep accepted (refusal names the format) or move to NOT ACCEPTED (acceptance == readability)** |
| kinematics | urdf | READS (new: urdf.rs) | — |
| kinematics | mjcf bvh c3d osim (and sdf by path rule) | **REFUSES** (new, honest) | was an EMPTY success until today. **EDIT: native MJCF (XML, reuse urdf.rs parse_xml), BVH (text), C3D (binary), OSIM (XML)** |
| control_systems | slx mdl simulink | **REFUSES** | **EDIT: Simulink .slx is a zip of XML; .mdl is text — readable natively** |
| thermal | rjpeg fff | **REFUSES** | the radiometric FLIR reader is missing. **EDIT: FLIR JPEG APP1 / FFF raw + Planck constants from the file's own metadata** |
| depth | pcd las laz | **REFUSES** | header sniffing exists in file_reader but the depth Analyze refuses. **EDIT: native PCD (ascii/binary) and LAS reader; LAZ needs a decompressor** |
| geospatial | geojson kml kmz shp gpx osm pbf | **REFUSES** | `Analyze` refuses, while the native `GeoStudy` (GeoJSON) exists. **EDIT: route Analyze(GeoJSON) → GeoStudy → GeoAnalysisResult; GPX / KML are XML (urdf.rs parse_xml reusable)** |
| proteomics | mmcif **ent** (new) | READS (new: structure.rs routed) | `.cif` is read as text by the collision rule (small-molecule CIF vs mmCIF; an `_atom_site` content sniff would settle it) |
| hyperspectral | (none accepted) | NOT ACCEPTED | `.hdr` is rejected as "not self-describing", but an ENVI header states samples / lines / bands / wavelengths and `ReadEnviCube` is now wired. **EDIT: accept `.hdr` → route Analyze → ReadEnviCube**. `.mat` cubes → `ReadMatCube` (the `.mat` extension is ambiguous across modalities) |
| radar, sonar, electromagnetic, IMU, haptic, BCI, sound, biology, network_topology | (none accepted) | NOT ACCEPTED | their raw files need parameters the file does not state (sample rate, carrier, geometry). The native handlers take explicit parameters: RangeDopplerCfar, FuseOrientation, ComputeContactFrame. A workspace link of those files needs a **sidecar** stating the parameters. **EDIT: sidecar design `<file>.ozone.json`, accepted only when the sidecar states every required parameter** |
| graph-mcp-only formats | kicad_pcb, nwk / newick / tre, npy / npz, urdf, pdb / cif (protein_structure) | graphable via `graph_build`, NOT via workspace link | **EDIT: let the workspace link fall back to a graph-mcp extractor when the host table rejects but an extractor accepts the extension** |

**Changed today:**
- `.brp` and `.ent` accepted, with reader branches and the unit-test list updated.
- proteomics `Analyze` reads PDB / mmCIF / AlphaFold / FASTA.
- kinematics reads URDF.
- MJCF / BVH / C3D / OSIM / SDF stopped returning an empty success.

**Update (later on 2026-11-26):**
- **eeg `.set`:** now READS. `Analyze` routes EEGLAB .set + .fdt to the native reader: every channel and event marker, duration / rate / samples, and whole-recording Welch band powers per channel. Quality is absent (NaN). EDF/BDF and the other EEG formats still REFUSE; native EDF is the next EDIT.
- **geospatial `.geojson` (and inline GeoJSON):** now READS. `Analyze` maps every feature with the native geodesy: Points → locations; LineStrings → routes (geodesic length); Polygons → regions (geodesic area, perimeter, centroid; invalid rings recorded). KML, GPX, SHP and OSM still REFUSE; KML and GPX are XML, and urdf.rs `parse_xml` is reusable.
- **geospatial `.gpx` / `.kml`:** now READ. They are converted to GeoJSON by the shared XML reader (`shared/xml.rs`, moved out of urdf.rs; text content and namespace-prefixed names handled) and mapped with the same native geodesy. KMZ (zipped), SHP and OSM still REFUSE.
- **Still REFUSING after today:** eeg EDF/BDF/…; cad f3d / sat / x_t / x_b / sldprt / sldasm; kinematics mjcf / bvh / c3d / osim; control slx / mdl; thermal rjpeg / fff; depth pcd / las / laz; geospatial kmz / shp / osm / pbf.
- **Not accepted but with a native reader now:** hyperspectral `.hdr` (ReadEnviCube).
- **Not accepted because parameters are missing:** radar, sonar, EM, IMU, haptic, BCI. These need the sidecar design.
- **Graph-mcp-only formats:** kicad_pcb, newick, npy / npz. These need the workspace → extractor fallback.
- Each is an open EDIT, listed in the table above.
- **eeg `.edf` / `.bdf` (EDF+ included):** now READ through a native reader (`eeg/edf.rs`): every signal at its own rate, EDF+ annotations as events, Welch band powers per sampling-rate group. `Measure` reads EDF/BDF too. The remaining EEG formats (gdf, fif, vhdr, cnt, mff, the Neuralynx and Blackrock files) still REFUSE.
- **depth `.pcd` / `.las`:** now READ through native readers (`depth/pointcloud.rs`):
  - PCD ascii, binary and binary_compressed (native LZF);
  - LAS 1.0–1.4, any point format, header scale and offset, every point.
  - Measured: bounding box, exact mean nearest-neighbour spacing (cell grid) and XY bounding-box density.
  - `.laz` still REFUSES (the LASzip decoder is not native yet).
  - The coordinate reference in LAS VLRs is not interpreted. The analysis keeps the default `SensorLocal` label: a known limitation, recorded here.
- **Next in line (open EDITS, in order):**
  1. **hyperspectral `.hdr`:** the wired `real.rs` handler (ReadEnviCube) returns its own node / edge JSON, not a `HyperspectralAnalysisResult`. Routing needs either a mapping into the analysis struct or a link-flow branch that records handler graphs directly. **Decide the pattern once; the other real.rs handlers share it.**
  2. **Simulink:** `.slx` is a zip of XML (shared/xml.rs plus the zip crate); `.mdl` is text.
  3. **FLIR `.rjpeg` / `.fff`:** APP1 FFF records and Planck constants from the file's own metadata.
  4. **Kinematics:** MJCF and OSIM (XML via shared/xml.rs), BVH (text), C3D (binary).
  5. **Geospatial:** SHP (binary + DBF), OSM XML (shared/xml.rs), PBF (protobuf), KMZ (zip + KML).
  6. **EEG:** GDF, FIF, BrainVision vhdr / vmrk / eeg, CNT, MFF.
  7. The sidecar design for radar / sonar / EM / IMU / haptic / BCI raw files.
  8. The workspace → graph-mcp extractor fallback (KiCad, Newick, NumPy).
- **hyperspectral `.hdr`:** now ACCEPTED and READ. The pattern decided: a path-only `AnalyzeEnvi` action reads the header and data natively (using the wired `real.rs` decoder) and returns the normal `HyperspectralAnalysisResult`, so the link flow is unchanged. The full per-band / NDVI / RX graph stays available as `ReadEnviCube`. Raw `.bil/.bip/.bsq/.img` are rejected with the instruction "link its .hdr". `ReadEnviCube`'s default 64 M-cell refusal is removed. **Open EDIT:** band-by-band streaming, since memory scales with the cube.
- **The same pattern applies to the other `real.rs` handlers** when their modalities get linkable files: a path-only `Analyze*` action that fills the modality's analysis struct; the handler graph stays a second, richer view.
- **workspace → graph-tool fallback, step 1 (done):** `modality_ext::graph_extractor_for_extension` lists the unambiguous extensions only a graph-mcp extractor reads: `kicad_pcb` → pcb, `nwk/newick/tre/tree` → phylogeny, `npz` → signal, and `cif` → protein_structure when asked explicitly. The link-time rejection now names that route.
  - **Step 2 (open EDIT):** the host hook. In `graph_on_link.rs`'s `ModalityType::Unknown` branch, when the extractor table returns Some, call `graph_build` through the MCP registry. The link worker needs an `McpRegistry` handle; `/mcp/call` in grpc/mod.rs shows the invoke and jurisdiction path. Record the graph container as the file's graph.
- **Simulink (decided, open EDIT):** the control crate has no block-level node types, and adding enum variants risks exhaustive matches. Route `.slx` (a zip of XML) and `.mdl` through a graph-mcp `simulink` extractor (blocks, lines, ports, parameters) behind the step-2 fallback. A native Rust reader for control-analysis fields (TransferFcn / StateSpace parameters → PlantModel) follows.

## 2026-11-26: MODEL CHANGE (operator): linking ≠ extraction
- **The rule is reverted.** "Acceptance == readability" was recorded as the operator's rule; it was not, and it is reverted everywhere it was enforced:
  - the shared table header;
  - the host's attached-file check (grpc);
  - the three file_link link sites;
  - the graph_on_link worker;
  - the UI statuses;
  - the verify script m3 R1–R3;
  - the file_reader tests.
- **Linking:** `modality_ext::linkable` refuses only a path that does not exist or is not a regular file. Every other file links.
- **Extraction:** the ONE routing table `modality_ext::route` gives `Host(modality)` (host pipeline via file_reader), `GraphTool(extractor)`, or `NoExtractorYet(reason)`.
  - The graph_on_link worker now CALLS the graph tool itself (`graph_build` on graph-mcp's loopback port, with the host internal token) for graph-tool formats. The ledger records `complete` with `extractor: graph-mcp:<m>` and the graph container id, or `failed_extract` (retried).
  - **This is "workspace → graph-tool fallback" step 2: done.**
- **New visible statuses:** `awaiting_extractor` (with the reason; re-runs when the file changes or an extractor is added) and `malformed` (the host-readiness check failed; re-runs when the file changes). `not_accepted` is retired.
- **So in this matrix:** "NOT ACCEPTED" now reads **"links; awaiting extractor"**. Every row stays an open extractor EDIT, and none of those files is refused anymore.
- **Measurement direction (agreed):** the native engines measure. Graph-tool extractors build and record graphs; those that parse raw files in Python (dna, protein, kin, geo, chem, text, audio onsets, pcb, phylo, net, grid, sigseries, expr, grn) move onto native readers. Every measure they have that the engine lacks is PORTED FIRST, so no work is lost. **Inventory and port list:** the next EDIT.

## 2026-12-01: `.gml` route (register T3; additive)
- `.gml` moved from the TEXT list to the graph-tool list: `graph_extractor_for_extension("gml") => "network"`.
  - graph-mcp `net.py` reads it with the NATIVE network engine `ReadEdgeList` (network/edgelist.rs).
  - Verified on the real karate.gml: 34 nodes, 78 edges, 1 component, max degree 17 (member 34). These match the published Zachary values.
- NOT routed to the `network_topology` host pipeline (123): that pipeline's meaning is IT topology (hosts / subnets / zones), a different modality.
- graphml / gexf / dot / net / pajek / cyjs stay TEXT until a native reader exists for each (checked per format).
- One table: `assets/pipelines/shared/modality_ext.rs` is shared by the host and file_link via `#[path]`, so both see the change. A file linked earlier as Text keeps its old row until it is re-linked or its route is re-read by graph-on-link.

## 2026-12-02: specialist readers (ADDITIVE routing; EDITED, not compiled)
Decision (operator: "you decide"; multi-modality cross-ref): a file KEEPS its ordinary route (above) and, where a native structured reader also understands it, gets a SECOND graph from that reader, cross-referenced to the first (`LinkToModality`). Nothing is re-routed away. One table: `modality_ext::specialist_readers`.

| File | Ordinary route (unchanged) | Specialist graph |
|---|---|---|
| `.gff` / `.gff3` | text | dna `ReadGff` |
| `.gtf` | text | dna `ReadGff` (GTF attribute reader) |
| `.gmt` | none (was: no extractor) | biology `ReadGmt` |
| `.biopax`, or `.owl` declaring the BioPAX namespace | text | biology `ReadBioPax` |
| `.sbml`, or `.xml` with an `<sbml` root | text / code | biology `ReadSbml` |
| `.kgml` | none (was: no extractor) | biology `ReadKgml` |
| `.xml` with a KGML signature | code | biology `ReadKgml` |
| `.sif` (text, ≥3 fields) | none (was: no extractor) | proteomics `ReadInteractions` (a binary Singularity `.sif` gets none) |
| `iptables-save` header (no ext / .txt / .conf / .rules / .out / .log) | text / code / none | network `ReadNetworkConfig` iptables_save |
| `lldp.` keys | same | network lldp_keyvalue |
| file named `resolv.conf` | code | network resolv_conf |
| first row `default via …` | same | network ip_route |
| first row `…: x/ip remote …` | same | network ip_tunnel |

Not changed: `.urdf` (kinematics, which now also reads transmissions), `.gltf` / `.glb` (3d, which now also reads skins and animations), other `.owl` / `.graphml` / `.dot` (text; no native reader).
Transition: a file already processed gets its specialist graph at its next trigger (change or boot sweep); its existing graph and ledger row are kept (`specialists` is added to the row and carried over). A route dump with other first rows is not detected — run the action explicitly (`/pipeline/execute`).
