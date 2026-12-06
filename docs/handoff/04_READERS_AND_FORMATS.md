# Readers and file formats

## Specialist (additive) readers: how a file reaches them
| line in modality_ext.rs | modality | action | format |
|---|---|---|---|
| 334 | dna | ReadGff | None |
| 338 | network_topology | ReadNetworkConfig | Some("mrt") |
| 341 | dna | ReadVcf | None |
| 344 | biology | ReadSbml | None |
| 347 | biology | ReadGmt | None |
| 350 | biology | ReadBioPax | None |
| 353 | biology | ReadKgml | None |
| 358 | biology | ReadRegulatoryNetwork | None |
| 361 | dna | ReadOrthoXml | None |
| 365 | network_topology | AnalyzeCapture | None |
| 381 | biology | ReadKgml | None |
| 384 | dna | ReadOrthoXml | None |
| 386 | biology | ReadSbml | None |
| 390 | biology | ReadBioPax | None |
| 394 | proteomics | ReadInteractions | None |
| 398 | network_topology | ReadNetworkConfig | iptables_save |
| 401 | network_topology | ReadNetworkConfig | lldp_keyvalue |
| 404 | network_topology | ReadNetworkConfig | resolv_conf |
| 408 | proteomics | ReadProteinGroups | None |
| 412 | network_topology | ReadNetworkConfig | haproxy |
| 415 | network_topology | ReadNetworkConfig | bgpdump |
| 419 | network_topology | AnalyzeRoutingTopology | None |
| 423 | proteomics | ReadUniProt | None |
| 427 | network_topology | ReadNetworkConfig | cisco_monitor |
| 430 | network_topology | ReadNetworkConfig | ip_route |
| 433 | network_topology | ReadNetworkConfig | ip_tunnel |

## `Read…` / `Analyze…File` actions in each modality (generated)
| modality | actions |
|---|---|
| 3D | ReadMesh |
| CAD | AnalyzeFile, ReadKicadPcb |
| biology | ReadBioPax, ReadGmt, ReadKgml, ReadRegulatoryNetwork, ReadSbml |
| code | ParseBuildLog, ParsePython, ParseRust |
| dna | ReadGff, ReadNewick, ReadOrthoXml, ReadVcf |
| eeg | ReadMat |
| hyperspectral | AnalyzeEnvi, ReadMatCube |
| kinematics | ImportFrom3D, ImportFromCAD |
| network | AnalyzeCapture, ReadEdgeList, ReadNetworkConfig |
| proteomics | AnalyzeStructureFile, ReadInteractions, ReadProteinGroups, ReadUniProt |
| text | Readability |

## Extensions with NO reader, with the reason the program gives (copied from `rejection_reason`)
Some formats also have a reader that runs only when a caller supplies parameters (the reason says so).
| extensions | reason |
|---|---|
| zip, tar, gz, rar, 7z, bz2, xz | an archive has no reader: its contents would have to be unpacked first, and nothing unpacks it |
| xls, xlsx | spreadsheet cells are numeric and no tool extracts them |
| bam, cram, bigwig, bw, 2bit | a binary genomics container: no reader takes it (text formats like fasta / fastq / genbank are accepted) |
| cdx, mae, maegz | a binary chemistry container: the chemistry pipeline takes MolFile / PDB / XYZ / SMILES / InChI content |
| f3d, sat, x_t, x_b, sldprt, sldasm | a proprietary CAD kernel format (Fusion 360 / ACIS / Parasolid / SolidWorks): no native reader exists — the file links and awaits an extractor (export STEP or IGES for a full read now) |
| xdf, bcilab | BCI streams need parameters the file does not state (marker channel, paradigm, sample rate); a reader would have to invent them |
| blend, fbx, dae, usd, usda, usdc, usdz, 3ds, c4d, ma, mb, world | the 3D pipeline reads glTF / GLB / OBJ / STL / PLY only |
| kin, dh | a DH table is a parameter list, not a chain file; the kinematics pipeline takes URDF / MJCF / BVH / C3D / OSIM (and SDF) |
| fmu, fmi | a control model needs the model name or system variable, which the file does not state; only Simulink models are self-describing |
| seq, csq, ir2 | thermal video needs frame rate and radiometric coefficients the file does not state; only radiometric FLIR stills (rjpeg / fff) are self-describing |
| pts, e57, zdf | depth scans need scan count, delimiter / columns or camera intrinsics the file does not state; only LAS / LAZ / PCD carry their own header |
| dbf, shx, prj | a shapefile sidecar: link the .shp, which carries it |
| asc | an ESRI ASCII grid states no vertical datum or measure to compute: run geospatial TerrainAnalysis with params.dem_path naming it |
| dem, grd, nc | a raster / grid needs a vertical datum, CRS or variable name the file does not state |
| mzml | linking does not read it: run proteomics AnalyzeMassSpec on it (its declared spectra are listed; nothing is identified) |
| mrc, map, dx, ccp4, xplor, mzxml, wiff | proteomics data needs the mass-spec format and experiment type or the map / density metadata, which the file does not state |
| imu, bag, mcap | IMU data needs a column map and units, the ROS topic, or the sample rate, which the file does not state |
| iq, rf, sigmf, cf32, cs16 | electromagnetic captures need sample rate, centre frequency and gain, which the file does not state |
| cphd, sicd, nitf, ntf, rs2 | radar data needs sample rate / carrier frequency or the SAR format, polarization and orbit, which the file does not state |
| xtf, jsf, s7k, gsf, all, wcd, xse | sonar data needs format, frequency, beam count and swath, which the file does not state |
| bil, bip, bsq, img | a raw ENVI data file: link its .hdr header, which describes it (the data file is found next to it) |
| h4, hdf4 | HDF4 has no native reader yet |
| hdf5, h5, haptic, force, mat | haptic data needs sensor model, array geometry and sample rate, which the file does not state |
| (none) | the file has no extension, so no reader can be chosen |

Any other unknown extension: "no reader exists for this extension". A linked file without a reader is kept and listed as awaiting; it is never refused for linking.

## Graph-tool routes (`tools/graph-mcp/extractors/`)
- `audio.py`
- `baseline_graph.py`
- `chem.py`
- `chem_legacy.py`
- `code_symbols.py`
- `codegraph.py`
- `context_cells.py`
- `corpus_index.py`
- `dna.py`
- `dna_legacy.py`
- `eeg_trials.py`
- `evidence_review.py`
- `expr_graph.py`
- `geo.py`
- `geo_legacy.py`
- `grid.py`
- `grid_legacy.py`
- `grn_graph.py`
- `grn_graph_legacy.py`
- `hue.py`
- `identity_hub.py`
- `kin.py`
- `kin_legacy.py`
- `lexicon_timing.py`
- `lines.py`
- `mathdoc.py`
- `mesh.py`
- `net.py`
- `net_legacy.py`
- `pcb.py`
- `pcb_legacy.py`
- `phone_profile.py`
- `phylo_graph.py`
- `phylo_graph_legacy.py`
- `profile.py`
- `protein.py`
- `protein_legacy.py`
- `protein_structure.py`
- `radar_graph.py`
- `run_record.py`
- `sigseries.py`
- `sigseries_legacy.py`
- `span_events.py`
- `speech_corpus.py`
- `speech_links.py`
- `text.py`
- `text_legacy.py`
- `video.py`

## Readers worth writing next (suggestions)
Proprietary CAD kernels need a licensed library (export STEP instead). Open, documented formats with no reader yet: GeoTIFF, HDF5 / HDF4, SigMF (states its own radio parameters),
XTF / JSF / S7K / GSF (sonar), BAM / BigWig (binary genomics), MJCF, GraphML / GEXF / DOT / Pajek (currently read as plain text), xlsx, archives (unpack, then link members).
