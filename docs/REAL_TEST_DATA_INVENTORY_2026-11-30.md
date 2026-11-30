# Real test data: inventory and acquisition (2026-11-30)

Operator 2026-11-30: get real files (small datasets) for EVERY modality and accepted format, including the awaiting ones, for the live surgery and the pipeline tests.

**Source of truth:** `modality_ext` (255 host extensions, 7 graph-tool, 93 awaiting) against the files in `~/ozone-data` and the git repo.

**Rules:**
- **Web path (operator 2026-11-30: "Ozone has a native indexer for web — ensure it is used properly"):** every source goes through Ozone's own web stack:
  1. find it with `web_search` (web-mcp → pipeline 56), not from memory;
  2. LINK the source URL through the URLLinkPipeline (#31), so it is indexed in ZSEI (GetURLContext) with its provenance on the graph;
  3. only then fetch the bytes.
  - Batch 1 (EEG) gave the URLs directly and skips steps 1–2. Its source URLs are to be linked through pipeline 31 once its downloads finish (recorded, not dropped).
- Every download goes through security-mcp `download_check` (HTTPS only, 0700 quarantine, magic bytes / active content / archive listing; released only if every check passes).
- Downloads are run as Ozone walks (graphed), never as my own scripts with the internal token.
- Small files only. Each file is recorded with its source, licence and sha256 in `~/ozone-data/real/MANIFEST_SOURCES.tsv`.
- A converted file (e.g. ffmpeg from our real mp4) is a SECONDARY dialect test and is labelled as such, never counted as an original.

## Covered vs missing (by extension, per route / modality)

| route | modality | missing extensions | candidate real sources (UNVERIFIED until download_check passes) |
|---|---|---|---|
| awaiting | awaiting | 90: 2bit 3ds 7z all asc bag bam bcilab bigwig bil bip blend bsq bw bz2 c4d ccp4 cdx cf32 cphd cram cs16 csq dae dbf dem dh dx e57 f3d fbx fmi fmu force grd gsf h4 h5 haptic hdf4 hdf5 img imu iq ir2 jsf kin ma mae maegz map mb mcap mrc mzml mzxml nc nitf ntf prj pts rar rf rs2 s7k sat seq shx sicd sigmf sldasm sldprt tar usd usda usdc usdz wcd wiff world x_b x_t xdf xls xlsx xplor xse xtf xz zdf | per format: HDF5 / NetCDF (public science datasets), E57 / LAZ (scanner samples), BAM / CRAM / bigWig (UCSC / ENCODE small test files), MRC / CCP4 maps (EMDB), ROS bag / MCAP (sample bags), FMU (Modelica reference FMUs), Blender / FBX / DAE / USD (open asset samples), IQ / SigMF recordings — needed BEFORE their extractors are written |
| graph_tool | pcb | 0:  |  |
| graph_tool | phylogeny | 3: newick tre tree | Open Tree of Life / TreeBASE trees with .tre / .tree / .newick extensions |
| graph_tool | protein_structure | 1: cif | RCSB mmCIF (same source) |
| graph_tool | signal | 0:  |  |
| host | audio | 10: aac aif aiff m4a mid midi opus ra ram wma | public-domain recordings in each format (Wikimedia Commons; MIDI from public-domain scores) |
| host | chemistry | 4: inchi mol smi smiles | PubChem downloads (SDF / MOL / SMILES / InChI of small molecules) |
| host | code | 60: ada awk bash bat c cc cfg clj cmake cmd conf cpp cs d dockerfile elm erl ex exs fish fs go graphql h hpp hs htm ini java jl jsx kt less makefile ml nim pas php pl pm ps1 r rb sass scala scss sed sql svelte svg swift tcl v vue xhtml xml yaml yml zig zsh | real source files from public open-source repositories, one per language |
| host | control_systems | 3: mdl simulink slx | open Simulink models (.slx / .mdl) published in public repositories |
| host | depth | 3: las laz pcd | PointCloudLibrary/data (.pcd), laspy / PDAL test data (.las / .laz) |
| host | dna | 9: fa faa fastq ffn fna fq frn gbk genbank | NCBI E-utilities efetch (GenBank .gb / FASTA of a small genome, e.g. phage phiX174); a small FASTQ from SRA test reads |
| host | eeg | 19: avg bdf cnt edf eeg fif gdf mff ncs nev ns2 ns3 ns4 ns5 ns6 plx set vhdr vmrk | MNE testing data (github mne-tools/mne-testing-data: small real EDF/BDF/GDF/BrainVision/EEGLAB/FIF/CNT/MFF files); PhysioNet EEG Motor Movement/Imagery (EDF); Blackrock/Neuralynx/Plexon samples (NEO test files, G-Node gin) for ncs/nev/ns*/plx |
| host | geospatial | 6: gpx kml kmz osm pbf shp | OpenStreetMap small extract (.osm XML / .pbf), Natural Earth (.shp), public GPX / KML samples |
| host | hyperspectral | 1: hdr | ENVI .hdr + data (Spectral Python test data; AVIRIS samples) |
| host | image | 17: ai arw bmp cr2 dng eps gif heic heif ico jpeg nef psd raw tif tiff webp | Wikimedia Commons originals in each format (TIFF, WebP, GIF, BMP, HEIC, DNG and camera RAW samples from raw.pixls.us) |
| host | kinematics | 4: bvh c3d mjcf osim | CMU motion capture (.bvh conversions), c3d.org sample files (.c3d), MuJoCo model files (MJCF .xml), OpenSim models (.osim) |
| host | math | 13: ipynb latex m maple mpl mw nb qmd rmd sage tex wxm wxmx | Jupyter notebooks (.ipynb), arXiv LaTeX sources (.tex), R Markdown / Quarto samples, Octave/MATLAB .m |
| host | parametric_cad | 6: brep brp iges igs occ stp | open STEP / IGES / BREP samples (e.g. FreeCAD and OpenCASCADE test data) |
| host | proteomics | 3: ent mmcif pdb | RCSB PDB entries (files.rcsb.org: .pdb and .cif of small proteins, e.g. 1CRN); .ent = PDB format |
| host | text | 46: adoc aln bed biopax cdxml cif cml ct cyjs doc dockerignore docx dot editorconfig env gexf gff gff3 graphml gtf hmdb kegg markdown mol2 net nex nexus obo odp ods odt org owl pajek phy phylip ppt pptx rst rtf rxn rxnml sam sbml vcf wig | format-specific real samples: SBML (BioModels), OBO / OWL (OBO Foundry), GFF / GTF / BED / VCF / SAM (Ensembl / UCSC small slices), NEXUS / PHYLIP (TreeBASE), GraphML / GEXF / Pajek (network repositories), office documents (public-domain docx / odt / pptx) |
| host | thermal | 2: fff rjpeg | FLIR radiometric JPEG samples (thermal parser / flirpy test images) |
| host | video | 13: 3gp avi flv m2ts m4v mkv mov mpeg mpg mts ogv webm wmv | public-domain clips in each container (Wikimedia Commons webm/ogv; Blender open movies) — conversion of our real mp4 only as a secondary dialect test |

## Order (smallest set that unblocks the most tests first)
1. EEG (19 / 19 missing; the native readers are not real-data-verified): MNE testing data + PhysioNet EDF.
2. Proteomics + mmCIF, DNA (GenBank / FASTQ), chemistry (PubChem): tiny, authoritative sources.
3. Depth, kinematics, CAD, thermal, hyperspectral, geospatial: one or two samples per format.
4. Math, image, video, audio, text-family scientific formats, code.
5. Awaiting formats: samples first, so each extractor is written against a real file.

## Status
- INVENTORY: done (this file).
- DOWNLOADS: NOT STARTED. They need security-mcp running, which the on-call start (register M1) provides after the host restart.

## Status update 2026-11-30 23:20 UTC
- **Batch 1 (EEG, 6 files):**
  - first walk run-1796067352753784331 stalled on the OpenRouter key (L15);
  - re-submitted with model claude-code (run-1796071470980160331): PAUSED by the watchdog in its text step (task 899) before any download.
  - **Nothing downloaded yet.** Resume after the restart, with M2 live.
- **Batches 2+:** not started; each via web_search → URL link (pipeline 31, ZSEI) → download_check.
