# Remaining edits, per modality and component (2026-12-14)
Sources: state capture §3 / §9–§13, MODALITY_ACTION_INVENTORY (stated refusals), measurements. 'Held' = the sample is on disk.

| modality | edits / measurements left | actions that state a refusal |
|---|---|---|
| 3D | measure rig / animation readers; physics and armature-from-graph sources; camera and material values; component extraction; export formats; mesh booleans against trimesh | ReadMesh, AnalyzeScene, StudyMesh, AnalyzeAnimation, AnalyzePhysics, RunSimulation, BakePhysics |
| audio | speaker and event models absent; music fields absent (tempo / key only with enough signal); one WAV decoder with sound (channels kept); transcription needs the host | Analyze, CreateGraph, LinkToModality, TriggerSemanticHook, ExtractSegment |
| BCI | re-measure left/right and fists/feet on subjects 1-10 (now held); P300 / SSVEP on data with labels (none held); FNIRS / invasive sources declared, unread | Analyze |
| biology | measure the pathway-file Analyze path; single-cell (pbmc3k held), expression matrix, ChIP / ATAC, metabolomics readers | Analyze, BuildRegulatoryNetwork, ExportProduct |
| CAD | bounding box, tessellation, sewing, booleans; faces / edges as graph nodes; more vendor files | AnalyzePart, AnalyzeAssembly, AnalyzeDrawing, ExportPart, HeadlessProcess |
| chemistry | wider molecule set against RDKit; InChI / CAS / name sources; no-SMILES-writer limit | AnalyzeMolecule, AnalyzeReaction, CompareMolecules, CreateGraph, LinkToModality, TriggerSemanticHook |
| code | Java / Go / Kotlin parameter types and data flow; C / C++ and TypeScript by pattern still; wire graph editing per file | — |
| control | measure the MATLAB / transfer-function / time-series readers; Simulink, FMU, ROS bag, robot description | Analyze, TunePID, DesignMPC, ExportProduct |
| depth | measure depth image and stereo against Middlebury (cones, teddy held); E57 reader (samples held); PCD compressed coordinates; meshing | Analyze, ReconstructMesh, FuseFrames, ComputeNormals, ExtractPlanes |
| dna | measure FilePath input; alignment tools against a reference; structure prediction refused | AnalyzeSequence, Annotate, Align, FindMotifs, TranslateFrame, FindVariants, CreateGraph, LinkToModality, TriggerSemanticHook |
| eeg | the BrainVision event difference; BrainVision Analyzer files; more formats; ten actions state a refusal | Analyze, DetectEvents, ExtractBands, ComputeConnectivity, StageSleep, ExtractEpochs, ComputeERP, CreateGraph, LinkToModality, TriggerSemanticHook |
| electromagnetic | array / TDOA / antenna-pattern sources; live SDR; environment as a judged choice for P.528 / P.1546 | Analyze, ExportProduct |
| geospatial | reconcile KML / OSM / GeoPackage counts with OGR; NetCDF, GeoTIFF / DEM measures (GDAL files held), WKT in GeoPackage; projected CRS | Analyze |
| haptic | measure FSR / piezo / tactile / inline sources; slip and compliance on real data | Analyze, HeadlessProcess |
| hyperspectral | unmixing: mixtures not linear (finding); make second derivative a judged / stated choice; ENVI streaming; QUAC without library (B2) | Analyze, UnmixPixel, AtmosphericCorrection |
| image | own detect_objects flag vs visual-mcp (one owner); wire detector into the image graph by default via affinity; OCR; art measures have no reference | Analyze, CreateGraph, LinkToModality, TriggerSemanticHook, Compare, ExtractRegion |
| IMU | measure other sources; step threshold from the recording; multi-IMU fusion; classification needs a model | Analyze, EstimateJointAngle, ExportProduct |
| kinematics | humanoid extra joints (25 vs 22 named); muscle forces; OpenSim motion reading | AnalyzeChain, AnalyzeGait, AnalyzeBiomechanics, HeadlessProcess |
| math | proofs; equivalence between lines as its own output; ten actions state a refusal | ParseExpression, AnalyzeProof, VerifyStep, BuildScopeTree, Evaluate, CreateGraph, FindVariableUses, TraceDerivation, LinkToModality, TriggerSemanticHook |
| network | routing table entries for pcap / MRT / Nmap; NetFlow v9 templates on more captures; topology from cloud / SDN sources | Analyze, DiscoverNetwork |
| proteomics | mzIdentML reader (samples held); pI scale named in output; structure prediction absent | Analyze, AnalyzeMassSpec, MapPathways, StructuralAlignment, ExportProduct, HeadlessProcess |
| radar | movement gate misses rocking; walking gives three subjects from one (path echoes); range / Doppler products; SAR; weather | Analyze, CreateGraph, UpdateGraph, ProcessPulse, FormSARImage, TrackTargets, BeamformArray, ProcessWeather, ExportProduct, HeadlessProcess |
| sonar | EK80 constant level offset per channel (29.3 / 37.5 dB): apply the missing calibration term; KMALL / XTF / SEG-Y / PD0 readers (samples held) | Analyze, HeadlessProcess |
| sound | whistle tracker: too many contours, 0-66 % coverage; detectors and identification (ESC-50 sample held); array localisation | Analyze |
| text | nominators against WNUT17 (held); structure judged fields need the host; grammar graph live | Analyze, CreateGraph, ExtractKeywords, DetectModalities, CreateChunkGraph, TriggerSemanticHook, LinkToModality |
| thermal | measure raw-count and temperature-log readers; video / satellite / simulation sources | Analyze |
| uidocument | Android dumps need a device; accessibility trees; layout engine absent | — |
| video | object tracking (YOLO track mode; MOT17 two sequences held); scene / action understanding needs a model | Analyze, CreateGraph, ExtractFrame, ExtractClip, LinkToModality, TriggerSemanticHook |

## Host, consciousness, general, UI, tools
- host: content-file hashes (one write function); blueprint types as Consumes / Produces edges; relative data folder (two stores); export every data variable to children; agg keyword scope is done; B11 relation edges.
- consciousness: decision gate standalone literals (row 146/147); self-awareness measured parts (144); I-loop question by context (142); attention metric (143).
- general: recency ring (cross-walk mechanism 2); `run_modality_refinement` and `run_deduplication` are empty stubs; reconcile the two question lists; blueprint / methodology routes for new readers.
- tools: visual-mcp `confidence` (operator decision); video tracking; routing table (server.mjs) for new extensions; graph-mcp autotool mesh / geo checks vs native.
- alignment: one owner for spectra / numeric tables / WAV / FASTA / percentile.
- all: reader outputs as stored graph records; graph editing per modality; call-site rows 140–160.
