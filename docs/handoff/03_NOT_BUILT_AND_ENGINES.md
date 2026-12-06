# Not built: features, engines, databases

Each of these either fails with a message or is absent. The suggested approach is a **suggestion**, not a decision; check `tools/` before writing anything new.

| area | missing | suggested way | note |
|---|---|---|---|
| depth | Mesh reconstruction from points | estimate normals, then Poisson or ball-pivoting (own code, or an existing mesh library / tool in tools/mesh-mcp, check it) | normals or sensor poses must exist or be estimated and labelled as estimated |
| depth | Frame fusion (TSDF) | needs per-frame pose and camera intrinsics from the caller; integrate into a voxel TSDF | never assume poses |
| depth | Segmentation methods other than Euclidean clustering | region growing / model fitting | thresholds from the caller |
| radar | Raw IQ files, pulse compression, SAR formation | define the accepted file formats (e.g. SigMF) that STATE sample rate, carrier, PRI; matched filter; SAR back-projection | refuse when parameters are not stated |
| sonar | Vendor formats XTF, JSF, S7K, GSF; echo / target detector | write binary readers from each published specification; detector measures and nominates only | need real sample files |
| thermal | Analyze from CSV grid / logs | accept a format that states unit and layout (or take them from the caller) | no assumed unit |
| sound | Vocalization detector, array localisation, spectrogram images, live streams | signal-processing detector that only measures; localisation needs microphone geometry from the caller | a judge cannot hear audio |
| haptic | FSR calibration; slip / deformation detection | define the calibration file format with coefficient order |  |
| network | OSPF / IS-IS databases, looking glass | read the detailed `show ip ospf database router/network` output (summaries lack masks/adjacencies) | MRT TABLE_DUMP / V2 is read natively; BGP4MP message records are not |
| network | Network discovery | only through a real scanning tool the owner authorises (tools/security-mcp: check) | authorisation required |
| proteomics | Pathway mapping | database: Reactome or KEGG (check licence) downloaded or queried through a tool | no ids may be made up |
| proteomics | Interaction networks from databases | database: STRING / IntAct / BioGRID through a tool (SIF files already read) | check licence |
| proteomics | Identification and quantification from spectra | a search engine (e.g. Comet, MSFragger, Sage) + a sequence database; mzML binary arrays must be decoded first | check tools/proteomics-mcp first |
| proteomics | Docking, structure prediction | external engine (e.g. AutoDock Vina, a structure predictor) | large compute |
| dna | Annotation, variant calling, structure prediction, multiple alignment, BLAST | external tools (tools/dna-mcp: check first) | pairwise alignment is already native |
| chemistry | SMARTS matching, MACCS keys | a substructure query engine or a chemistry library through tools/chemistry-mcp |  |
| math | Multi-symbol equations, general roots, other solving | a computer algebra engine through a tool | never present an unverified result as proven |
| geospatial | Compressed / tiled / BigTIFF GeoTIFF; geographic (degree) grids | add deflate / LZW decoding and tile reading | ESRI grids and uncompressed GeoTIFF are read; slope, curvature, fill, watershed, viewshed exist |
| geospatial | OpenStreetMap queries around a point | tools/geospatial-mcp `geo_features_near` (check its output format first) |  |
| 3D | Streaming readers for very large meshes | rewrite STL / PLY / OBJ readers to process in chunks; today a size bound derived from memory refuses |  |
| kinematics | C3D motion capture; cam profiles other than angle/lift; gear joints from model files | C3D: read markers and decide how they map to segments; URDF has no gear joint type | URDF, MJCF, SDF, OpenSim and BVH are read |
| control | Analyze from other model sources | a model-file reader that states system matrices |  |
| BCI, hyperspectral, depth, electromagnetic, sonar, haptic, radar, thermal | Domain export formats (NWB, LAS, GeoTIFF, SigMF, NetCDF …) | the stored graph holds no recordings, samples or frames for them. A plain view of the stored graph (GraphML / Cytoscape JSON / TSV) IS written by these pipelines since 2026-12-05; store the data first for the domain formats | nothing reaches ExportProduct from the host or the UI yet: every exporter is callable only by a hand-written pipeline call |
| code | Data flow across calls / files and for other languages; cross-file identifiers; glob imports; re-exports | extend the per-language readers and the cross-file index | see 07 |

## External tool servers already in `tools/` (check these first)
`android-mcp`, `browser-farm-mcp`, `browser-mcp`, `cad-mcp`, `cerebrix-mcp`, `chemistry-mcp`, `code-graph-mcp`, `code-mcp`, `connectome-mcp`, `craft-mcp`, `dna-mcp`, `document-mcp`, `ears-mcp`, `ee-mcp`, `gcal-mcp`, `geospatial-mcp`, `git-mcp`, `graph-mcp`, `mesh-mcp`, `ozone-mcp`, `p2p-bridge-mcp`, `proteomics-mcp`, `re-mcp`, `roblox-mcp`, `security-mcp`, `terminal-mcp`, `threed-mcp`, `visual-mcp`, `web-mcp`, `zoom-mcp`

## Every failure / refusal message in the source (generated)
Text scan of string literals in pipeline and host code. It includes refusals that are correct and must stay (bad input, missing parameter), and some in unreachable old code.
It misses failures worded differently, and any function that returns success while doing nothing in a way no scan looks for.

### `assets/pipelines/general/methodology_create/main.rs`
| line | message |
|---|---|
| 547 | Methodology proposal/consensus is not implemented yet — publishing to paired peers needs the peer catalog exchange (signed offers, review states): docs/METHODOLOGY_BLUEPRINT_TOOLS_REVIEW_2026-11-04.md §6; the Marketplac… |
| 608 | no {field} entry has {key} exactly {text:?} — nothing was written |

### `assets/pipelines/general/spss/main.rs`
| line | message |
|---|---|
| 143 | the Lexicon refused |

### `assets/pipelines/general/voice/main.rs`
| line | message |
|---|---|
| 345 | nothing to stop: speech playback completes inside Speak (it waits on the player); interruption (barge-in) is not built |
| 1064 | the Lexicon refused |
| 1084 | the Lexicon refused |

### `assets/pipelines/modalities/3D/glue.rs`
| line | message |
|---|---|
| 357 | MeshDataSource::FromGraph is not supported by AnalyzeMesh: graph meshes carry metrics already (use GetGraph) |
| 465 | only the BVH index is implemented; Octree/KDTree were not built (nothing was faked) |
| 470 | no object has a bounding box: a spatial index over nothing was not built |

### `assets/pipelines/modalities/3D/main.rs`
| line | message |
|---|---|
| 2716 | AnalyzeRig not implemented: {} (no placeholder armature was fabricated) |
| 2720 | AnalyzeAnimation not implemented: no BVH/FBX/Alembic/action reader exists (no placeholder action or 0-250 frame range was fabricated) |
| 2724 | AnalyzePhysics not implemented: no physics-description reader exists (an empty analysis was NOT returned as success) |
| 2749 | AnalyzeMaterials not implemented for this source: only GLTF_PBR parameters are echoed; graph/texture-set materials need a reader (no placeholder material was fabricated) |
| 2945 | physics simulation (no physics backend is wired; a PhysicsCache node was fabricated) is not implemented: nothing was done (the previous output fabricated a record claiming it had been) |
| 2972 | physics baking (no physics backend is wired) is not implemented: nothing was done (the previous output fabricated a record claiming it had been) |
| 2982 | StepSimulation is not built: no native physics engine, and the graph holds rigid-body metadata, not a simulation state (velocities, contacts, constraints) |
| 3057 | ApplyModifier ({modifier:?}) is not built: modifier evaluation needs a native mesh kernel; nothing was changed |
| 3062 | BooleanOperation ({operation:?}) is not built: robust mesh CSG needs a native kernel; nothing was changed |
| 3067 | ComputeLOD is not built: mesh decimation with an error metric needs a native kernel; nothing was changed |

### `assets/pipelines/modalities/3D/readers.rs`
| line | message |
|---|---|
| 631 | PLY format '{}' not supported |
| 800 | sparse accessors are not supported |

### `assets/pipelines/modalities/BCI/main.rs`
| line | message |
|---|---|
| 2159 | BCI analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a BCI analysis pro… |
| 2655 | decoder {:?} is not native yet — only diagonal LDA is (leave-one-out validated); no accuracy is produced for an untrained decoder |
| 2954 | {:?} has no writer in this pipeline: the stored graph holds no recordings for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written) |
| 2972 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/CAD/fcstd.rs`
| line | message |
|---|---|
| 71 | {n}: not readable as text BRep ({e}) — binary BRep is not read yet |

### `assets/pipelines/modalities/CAD/main.rs`
| line | message |
|---|---|
| 2103 | CAD analysis is not implemented: NO analysis was performed (the previous output guessed `is_assembly` from the file extension and returned a description-only analysis as a success); use mesh-mcp cad_step_info for STEP f… |
| 2299 | TessellateToMesh (part {part_node_id}): general B-rep tessellation is not built yet (C5b) — no mesh was produced and no counts are reported |
| 2354 | CAD export to .{ext} is not built yet — no file was written (2026-11-27: this arm was a fake success reporting a /tmp path it never wrote) |
| 2363 | CAD drawing export to .{ext} is not built yet — no file was written (2026-11-27: this arm was a fake success reporting a /tmp path it never wrote) |
| 2744 | cannot read {file_path}: {e} (binary BRep is not read yet — C8) |

### `assets/pipelines/modalities/IMU/main.rs`
| line | message |
|---|---|
| 2133 | IMU analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a IMU analysis pro… |
| 2885 | IMU export is not implemented: nothing was written (no file exists at any path this arm used to report) |
| 2898 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/audio/main.rs`
| line | message |
|---|---|
| 3246 | query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched |

### `assets/pipelines/modalities/biology/main.rs`
| line | message |
|---|---|
| 2578 | biology analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a biology anal… |
| 2729 | regulatory-network construction is not implemented: nothing was done (the previous output fabricated a record claiming it had been) |
| 2927 | biology export is not implemented: nothing was written (no file exists at any path this arm used to report) |
| 2941 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/chemistry/main.rs`
| line | message |
|---|---|
| 1712 | pattern uses SMARTS query syntax {:?}, which is not native yet (patterns in SMILES syntax are); no matches are fabricated |
| 1724 | MACCS keys need the 166 SMARTS key definitions and a SMARTS engine, which are not native yet; no value is fabricated |
| 2161 | query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched |

### `assets/pipelines/modalities/chemistry/molparse.rs`
| line | message |
|---|---|
| 251 | Molfile V3000 is not supported by this pipeline (V2000/SDF only) |
| 287 | query/pseudo atom '{}' is not supported |
| 764 | wildcard atom '*' is not supported |
| 830 | nested parentheses are not supported |

### `assets/pipelines/modalities/code/main.rs`
| line | message |
|---|---|
| 3900 | code graph {graph_id}: {path} is not readable JSON: {e} |

### `assets/pipelines/modalities/control/main.rs`
| line | message |
|---|---|
| 2479 | control analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a control anal… |
| 2673 | tuning method {:?} is not implemented; no gains are guessed |
| 2960 | MPC design is not implemented: no quadratic-programming solver is available, so no controller is produced |
| 3206 | export format {:?} is not implemented; no file was written |

### `assets/pipelines/modalities/depth/main.rs`
| line | message |
|---|---|
| 1969 | depth analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a depth analysis… |
| 2005 | mesh reconstruction (a mesh with literal vertex/face counts and normals/watertight flags) is not implemented: nothing was computed (the previous output was fabricated: literal metrics / unchanged data presented as a res… |
| 2025 | frame fusion is not implemented: nothing was done (the previous output only wrote a version note claiming it had been) |
| 2041 | segmentation method {method:?} is not native; EuclideanClustering is |
| 2079 | registration method {:?} is not native yet — ICP_PointToPoint is |
| 2098 | normal computation is not implemented: nothing was done (the previous output only wrote a version note claiming it had been) |
| 2334 | {:?} has no writer in this pipeline: the stored graph holds no points or faces for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written) |
| 2349 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/depth/pointcloud.rs`
| line | message |
|---|---|
| 72 | {path}: LAZ is LASzip-compressed — the LASzip decoder is not native yet; nothing was read |
| 77 | {path}: compressed point records (LAZ inside .las) — not native yet |

### `assets/pipelines/modalities/dna/main.rs`
| line | message |
|---|---|
| 1178 | this sequence source is not readable here: only Raw and FASTA text are supported — no sequence was read (a placeholder sequence is NOT substituted) |
| 1301 | this sequence source is not readable here: only Raw and FASTA text are supported — no sequence was read (a placeholder sequence is NOT substituted) |
| 1424 | sequence annotation is not implemented: no annotation database is wired (the previous output was a canned example gene); use the dna-mcp provider |
| 1439 | {other:?} is not native: only NeedlemanWunsch and SmithWaterman are run here (use the dna-mcp provider) |
| 1441 | pairwise alignment needs exactly 2 sequences, {} were given (multiple alignment is not native) |
| 1520 | structure prediction is not implemented: no predictor is wired (the previous output was canned); use a protein-structure provider |
| 1530 | codon table {codon_table} is not implemented: only the standard genetic code (table 1) is supported — nothing was translated |
| 1576 | variant calling is not implemented: no variant caller is wired (the previous output was a single invented SNP); use the dna-mcp provider |
| 2201 | query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched |

### `assets/pipelines/modalities/eeg/arrays.rs`
| line | message |
|---|---|
| 20 | object array (pickled Python objects): refused — never unpickled |

### `assets/pipelines/modalities/eeg/brainvision.rs`
| line | message |
|---|---|
| 35 | {vhdr}: DataFormat {} is not read (only BINARY; stated, not guessed) |

### `assets/pipelines/modalities/eeg/gdf.rs`
| line | message |
|---|---|
| 46 | {path}: signal {k} has data type {dtype}, which is not read (1–7, 16, 17 are) |

### `assets/pipelines/modalities/eeg/main.rs`
| line | message |
|---|---|
| 1111 | EEG analysis is not implemented in this pipeline: no analysis was performed on the recording (the previous output was synthetic placeholder data and has been removed); use the cerebrix / connectome MCP providers for rea… |
| 2158 | query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched |

### `assets/pipelines/modalities/electromagnetic/sigmf.rs`
| line | message |
|---|---|
| 22 | sample type `{other}` is not read (cf32_le, ci16_le, ci8, cu8 are) |

### `assets/pipelines/modalities/geospatial/crs.rs`
| line | message |
|---|---|
| 48 | datum ellipsoid a={a}, 1/f={invf} is not WGS 84 / GRS 1980: a datum shift is required and is not built — not transformed (no wrong-datum coordinates) |
| 58 | Transverse Mercator with latitude of origin {lat0} ≠ 0 is not built (needs the meridian-arc offset) — not transformed |
| 65 | projection '{proj}' is not built (Transverse Mercator, Web Mercator and Lambert Conformal Conic are) — not transformed |
| 81 | EPSG:{code} is not built here (3857 and WGS 84 UTM 326xx / 327xx are; others by WKT) |

### `assets/pipelines/modalities/geospatial/dem.rs`
| line | message |
|---|---|
| 41 | not a classic TIFF file (BigTIFF is not read) |
| 65 | compressed TIFF (compression {}) is not read |
| 67 | tiled TIFF is not read (strips only) |
| 68 | a ModelTransformation matrix (rotated grid) is not read |
| 71 | sample format {format} with {bits} bits is not read |

### `assets/pipelines/modalities/geospatial/geometry.rs`
| line | message |
|---|---|
| 1355 | WKT type '{}' is not supported (POINT, LINESTRING, POLYGON and MULTI* only) |

### `assets/pipelines/modalities/geospatial/main.rs`
| line | message |
|---|---|
| 2210 | this terrain analysis is not native |
| 2238 | the host refused or could not run the tool (is geospatial-mcp registered and running?) |
| 2338 | {file_path}: the shapefile's CRS is {cs} ({}); geodesic measurement needs lon / lat — a CRS transform is not built yet (recorded gap), so nothing is measured rather than measured wrongly |
| 2399 | geospatial analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a geospatia… |
| 2660 | TransformCoordinates to '{to_crs}' is not built (only projected → EPSG:4326 is) — nothing was transformed |
| 2689 | CoverageAnalysis by TIME needs a routing network and measured speeds, which are not built — no isochrone is returned (the old arm drew a circle from assumed speeds) |
| 2720 | Overlay {:?} of graphs {graph_id_a} and {graph_id_b}: polygon overlay is not built — no graph was created (the old arm created an empty one) |
| 2741 | {other:?} index is not built natively; Grid is (index_type: \"Grid\") |
| 2902 | export to {:?} is not built (GeoJSON, CSV points, GPX and KML are) — no file was written |

### `assets/pipelines/modalities/hyperspectral/main.rs`
| line | message |
|---|---|
| 2301 | hyperspectral analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a hypers… |
| 2640 | {:?} has no writer in this pipeline: the stored graph holds no cube, bands or spectra for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written) |
| 2643 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/image/main.rs`
| line | message |
|---|---|
| 1950 | URL loading not implemented: {} |
| 2508 | query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched |
| 2759 | rotated bounding boxes are not supported by region extraction (axis-aligned crops only) |

### `assets/pipelines/modalities/kinematics/main.rs`
| line | message |
|---|---|
| 1466 | graph {id} is not readable at {}: {e} |
| 2313 | {source_description}: reading an armature from a 3D graph / joints from a CAD graph is not built yet — nothing was read; no empty analysis is returned |
| 2340 | {source_description}: C3D is not read natively yet (URDF, MJCF, SDF, OpenSim and BVH are) — the file was NOT read; no empty analysis is presented as a result |
| 2363 | gait analysis of recorded data (BVH/C3D/IMU) is not implemented: the file was NOT read; only the explicitly synthetic gait generator (GaitDataSource::Synthetic) runs |
| 2432 | biomechanics analysis of recorded data (OpenSim / C3D+force) is not implemented: the file was NOT read and no body parameters are invented; only BiomechanicsDataSource::Synthetic runs |

### `assets/pipelines/modalities/network/main.rs`
| line | message |
|---|---|
| 2170 | OSPF database analysis is not implemented ({file_path}): the summary tables state neither masks nor adjacencies |
| 2171 | IS-IS database analysis is not implemented ({file_path}) |
| 2172 | looking-glass queries are not implemented: {endpoint} was not contacted |
| 2466 | network analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a network anal… |
| 2596 | network discovery (hosts the arm did not discover were returned) is not implemented: nothing was computed (the previous output was fabricated: literal metrics / unchanged data presented as a result) |
| 3104 | no writer for custom format '{s}' |

### `assets/pipelines/modalities/network/pcap.rs`
| line | message |
|---|---|
| 60 | link type {other} is not read |

### `assets/pipelines/modalities/proteomics/main.rs`
| line | message |
|---|---|
| 2588 | proteomics analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a proteomic… |
| 2682 | mass-spec analysis of {:?} data is not implemented ({:?}): only a MaxQuant proteinGroups.txt and MGF spectra are read |
| 2692 | pathway mapping is not implemented: none of {databases:?} is queried |
| 2747 | structural alignment (TM-score 0.85 / RMSD 1.4 / e-value literals) is not implemented: nothing was computed (the previous output was fabricated: literal metrics / unchanged data presented as a result) |
| 2909 | proteomics export is not implemented: nothing was written (no file exists at any path this arm used to report) |
| 2922 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/radar/main.rs`
| line | message |
|---|---|
| 2470 | radar analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a radar analysis… |
| 2619 | PulseCompression is not implemented; use RangeDopplerCfar (explicit IQ, wavelength, PRI) |
| 2631 | FormSARImage is not implemented (no back-projection / omega-k) |
| 2989 | {:?} has no writer in this pipeline: the stored graph holds no pulses, plots or positions for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written) |
| 2994 | ExportProduct is not implemented: no file was written |

### `assets/pipelines/modalities/sonar/main.rs`
| line | message |
|---|---|
| 1996 | sonar analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a sonar analysis… |
| 2272 | {:?} has no writer in this pipeline: the stored graph holds no samples, swaths or positions for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written) |
| 2275 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/sound/main.rs`
| line | message |
|---|---|
| 2267 | source kind not analysed natively yet ({}): array localisation, spectrogram images and live streams are not implemented — NO analysis was performed |

### `assets/pipelines/modalities/text/main.rs`
| line | message |
|---|---|
| 8518 | UpdateGraph Insert is not built (content would need parsing into nodes) — the graph was NOT changed |
| 8542 | UpdateGraph Reorder is not built — the graph was NOT changed |

### `assets/pipelines/modalities/thermal/main.rs`
| line | message |
|---|---|
| 1910 | thermal analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a thermal anal… |
| 2174 | {:?} has no writer in this pipeline: the stored graph holds no pixels or frames for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written) |
| 2188 | export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it) |

### `assets/pipelines/modalities/video/main.rs`
| line | message |
|---|---|
| 1956 | query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched |

### `assets/pipelines/shared/matfile.rs`
| line | message |
|---|---|
| 65 | sparse array (not supported natively yet) |
| 66 | function handle / opaque / MCOS object (not supported) |

### `src/agent_requests.rs`
| line | message |
|---|---|
| 148 | agent provider call held by the jurisdiction outbound policy — awaiting the operator |

### `src/auth/mod.rs`
| line | message |
|---|---|
| 209 | an empty name or device type is refused |

### `src/grpc/mod.rs`
| line | message |
|---|---|
| 470 | model_override_refused |
| 1609 | path refused by the link guard: {reason} |
| 3762 | refused: only files under the host data dir or working dir can be ingested |
| 3768 | refused: path is not a file |
| 4735 | set_config refused a paid model selection |
| 4742 | set_config refused a subscription (MCP/agent) model selection |
| 5220 | attached file refused by the link guard: {reason} |
| 6766 | remote pipeline registration REFUSED: built-in id (override requires allow_builtin_override + a valid session) |

### `src/lib.rs`
| line | message |
|---|---|
| 1763 | shutdown: durable writes still pending (the disk refused them) — they stay in the durable-write journal and replay at the next boot (memory-only, i.e. lost, only if the journal itself could not be written: see GET /dura… |

### `src/model_ledger.rs`
| line | message |
|---|---|
| 900 | OZONE_PROBE_FREE_MODELS: HTTP client not built; nothing probed |

### `src/network/mod.rs`
| line | message |
|---|---|
| 852 | P2P: refused a marketplace message from {}: {} |

### `src/orchestrator/awaiting.rs`
| line | message |
|---|---|
| 102 | awaiting open {}: {} |

### `src/orchestrator/file_reader.rs`
| line | message |
|---|---|
| 114 | not implemented |
| 180 | {path}: no reader for .{ext} in pipeline {pipeline_id} — the extension table and file_reader disagree |

### `src/orchestrator/graph_on_link.rs`
| line | message |
|---|---|
| 144 | awaiting_extractor |
| 572 | awaiting_extractor |
| 661 | awaiting_extractor |

### `src/orchestrator/graphs.rs`
| line | message |
|---|---|
| 915 | not implemented |

### `src/orchestrator/jurisdiction/policy.rs`
| line | message |
|---|---|
| 32 | AWAITING_OPERATOR: |
| 1057 | {AWAITING_PREFIX} serving {item_type} '{name}' to a peer waits for the operator to accept: {} |
| 1085 | {AWAITING_PREFIX} body of {item_type} '{name}' carries personal-data shapes ({}); withheld until the operator approves content {content_hash} |
| 1291 | {AWAITING_PREFIX} jurisdiction requirements not accepted: {} |
| 1516 | {AWAITING_PREFIX} personal data ({}) bound for region '{region}' (content {content_hash}) |

### `src/orchestrator/meta_loop.rs`
| line | message |
|---|---|
| 445 | the new methodology's body is not readable or carries no real rule — the original keeps the rule |

### `src/orchestrator/mod.rs`
| line | message |
|---|---|
| 1627 | list_ids is not supported by this store |

### `src/orchestrator/stages.rs`
| line | message |
|---|---|
| 3366 | AWAITING:{} cancelled |
| 3775 | step {}: path refused by the link guard: {e} |
| 4555 | model_override_refused:step{} |
| 5034 | binary not built |

### `src/zsei/hooks.rs`
| line | message |
|---|---|
| 468 | batch hook processing is not implemented: {} hook(s) for graph {:?} were NOT processed |
