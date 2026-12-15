// ── 2026-11-26 MODEL CHANGE (operator) ── THE FILE LINKER AND THE GRAPH EXTRACTOR ARE TWO DIFFERENT THINGS.
//   * LINKING attaches a file to a workspace (registers it, hashes it, watches it). It is NEVER blocked by extraction: any existing regular file links (`linkable`).
//   * EXTRACTION turns the content into a graph. ONE routing table (`route`) picks the extractor: a host modality pipeline (the table below), or a graph-mcp
//     extractor (`graph_extractor_for_extension`), or NONE YET — recorded as a visible `awaiting_extractor` gap with the reason, never a rejection.
//   * The old "ACCEPTANCE == READABILITY … reject at link time" rule below was recorded (2026-11-11) as an operator rule. The operator stated on 2026-11-26 that it
//     was NOT their rule, and it is REVERTED. Its text is kept below as history; `accept()` survives only as the host-pipeline readiness check used by extraction.
//   * Well-formedness (`validate_file`) is an EXTRACTION check now: a malformed file stays linked and its extraction fails visibly (and is retried), it is not refused.
// THE one extension -> modality table (2026-11-01, review doc §13 / §17 P1.12).
//
// ACCEPTANCE == READABILITY (operator 2026-11-11: "there should be NO unreadable files, because only accepted modalities/extensions link at
// all"). An extension is in this table ONLY if src/orchestrator/file_reader.rs can turn it into its modality pipeline's input without inventing
// a parameter the file does not state. Everything else is NOT ACCEPTED: `accept()` rejects it AT LINK TIME with the exact reason, and the graph
// worker never sees it. The unit test in file_reader.rs asserts every extension below prepares without error. Extensions that were in the old
// table but have no reader are listed (with the reason) in `rejection_reason`; extensions whose files are plain text with no dedicated reader
// (cif mol2 cml rxn, gff vcf bed, graphml dot, sbml owl, csv env …) are accepted AS TEXT — structure-agnostic, nothing invented.
//
// Shared by BOTH the host (src/types/modality.rs, via include!) and file_link
// (via #[path]) so the two can no longer disagree. Pure std, no dependencies,
// no inner doc comments (`//!`) so it can be include!'d into a module.
//
// Return values are the host's `ModalityType::path_name()` strings:
//   text code image audio video math chemistry dna eeg 3d proteomics thermal depth
//   geospatial parametric_cad kinematics control_systems
// (sound biology haptic imu electromagnetic bci network_topology radar sonar hyperspectral uidocument have NO accepted extension: their files
// need parameters they do not state, or are read as text/code — see `rejection_reason`.)
//
// COLLISION DECISIONS (first column wins everywhere):
//   ts          -> code   (MPEG-TS video is unreachable by extension on purpose: .ts is overwhelmingly TypeScript)
//   svg html htm xhtml css scss sass less -> code (read as source text; the pipeline-127 library has no binary)
//   sdf         -> chemistry, UNLESS the path says urdf/robot/gazebo/sim/world -> kinematics
//   raw         -> image (camera RAW)      tif tiff -> image
//   m           -> math   (MATLAB/Octave scripts)
//   json jsonl yaml yml toml xml ini conf cfg -> code
//   csv tsv env gitignore dockerignore editorconfig -> text
//   pdf doc docx rtf odt ods odp pptx ppt -> text (extracted by the document tool through the text pipeline; a missing tool is a real failure
//                          that pauses and retries, never empty text)
//   tex latex   -> math

// Map a file extension (case-insensitive, leading dot optional) to a modality
// key. None = NOT ACCEPTED (see `rejection_reason`).
pub fn modality_for_extension(ext: &str) -> Option<&'static str> {
    let lower = ext.to_lowercase();
    let e = lower.trim_start_matches('.');
    Some(match e {
        // ── text: documents (binary ones are extracted by the document tool through the text pipeline), plain text, and text formats with no dedicated reader
        "txt" | "md" | "markdown" | "rst" | "adoc" | "org" | "pdf" | "doc" | "docx" | "rtf"
        | "odt" | "ods" | "odp" | "pptx" | "ppt"
        | "csv" | "tsv" | "env" | "gitignore" | "dockerignore" | "editorconfig"
        | "cif" | "mol2" | "cml" | "cdxml" | "rxn" | "ct"
        | "gff" | "gff3" | "gtf" | "vcf" | "sam" | "bed" | "wig" | "nex" | "nexus" | "phy" | "phylip" | "aln"
        | "graphml" | "gexf" | "dot" | "net" | "pajek" | "cyjs"   // .gml → graph tool `network` (T3 2026-12-01, below)
        | "sbml" | "owl" | "obo" | "biopax" | "rxnml" | "hmdb" | "kegg" | "orthoxml" | "grn" => "text",   // .grn → biology `ReadRegulatoryNetwork` (additive specialist, 2026-12-05, below)

        // ── code (incl. structured text the host treats as code, and ui documents read as source text)
        "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx" | "go" | "java" | "c" | "cpp"
        | "cc" | "h" | "hpp" | "cs" | "rb" | "php" | "swift" | "kt" | "scala" | "r" | "jl"
        | "lua" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" | "sql" | "graphql"
        | "vue" | "svelte" | "elm" | "clj" | "ex" | "exs" | "erl" | "hs" | "ml" | "fs" | "nim"
        | "zig" | "v" | "d" | "ada" | "pas" | "pl" | "pm" | "tcl" | "awk" | "sed" | "makefile"
        | "cmake" | "dockerfile" | "yaml" | "yml" | "toml" | "ini" | "conf" | "cfg" | "json"
        | "jsonl" | "xml"
        | "html" | "htm" | "xhtml" | "css" | "scss" | "sass" | "less" | "svg" => "code",

        // ── image / audio / video: the pipeline opens the file by path
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "tif" | "ico" | "heic"
        | "heif" | "raw" | "cr2" | "nef" | "arw" | "dng" | "psd" | "ai" | "eps" => "image",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "aiff" | "aif" | "opus"
        | "mid" | "midi" | "ra" | "ram" => "audio",
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "wmv" | "flv" | "m4v" | "mpeg" | "mpg" | "3gp"
        | "ogv" | "mts" | "m2ts" => "video",

        // ── math
        "tex" | "latex" | "nb" | "m" | "mpl" | "maple" | "mw" | "wxm" | "wxmx" | "sage"
        | "ipynb" | "rmd" | "qmd" => "math",

        // ── chemistry (MolFile / PDB / XYZ / SMILES / InChI content)
        "mol" | "sdf" | "xyz" | "smi" | "smiles" | "inchi" => "chemistry",   // 2026-11-26 (operator): .pdb moved to proteomics

        // ── dna (sequence files the pipeline reads by path)
        "fasta" | "fa" | "fna" | "ffn" | "faa" | "frn" | "fastq" | "fq" | "gbk" | "gb"
        | "genbank" => "dna",

        // ── eeg (the pipeline opens the file by path and sniffs the format)
        "edf" | "bdf" | "gdf" | "set" | "fif" | "vhdr" | "vmrk" | "eeg" | "cnt" | "avg" | "mff"
        | "ncs" | "nev" | "ns2" | "ns3" | "ns4" | "ns5" | "ns6" | "plx" => "eeg",

        // ── 3d: the five formats the 3D pipeline reads
        "obj" | "glb" | "gltf" | "stl" | "ply" => "3d",

        // ── parametric cad / kinematics / control / thermal / depth / geospatial / proteomics: self-describing sources only
        // 2026-11-26 (operator): proprietary kernels (f3d sat x_t x_b sldprt sldasm) are NOT host-routed — they link and wait for an extractor (rejection_reason)
        "step" | "stp" | "iges" | "igs" | "brep" | "brp" | "occ" | "fcstd" => "parametric_cad",
        "urdf" | "mjcf" | "bvh" | "c3d" | "osim" => "kinematics",
        "slx" | "mdl" | "simulink" => "control_systems",
        "rjpeg" | "fff" => "thermal",
        "pcd" | "las" | "laz" => "depth",
        "geojson" | "kml" | "kmz" | "shp" | "gpx" | "osm" | "pbf" => "geospatial",
        "pdb" | "mmcif" | "ent" => "proteomics",   // 2026-11-26 (operator): .pdb → proteomics (native structure.rs: every model, chain, residue, contact)
        "hdr" => "hyperspectral",   // 2026-11-26: an ENVI header states samples / lines / bands / interleave / data type / wavelengths — self-describing (AnalyzeEnvi)   // 2026-11-26: .ent = PDB-format protein entry (the native structure reader); .brp (OCC text BRep, FreeCAD's shape file) added to CAD above

        _ => return None,
    })
}

// The four old metadata-only buckets no longer exist (csv/tsv/env/… are read as text; archives and spreadsheets are not accepted). Kept so the
// host's `from_extension` / `from_path` call sites keep compiling; always false.
pub fn is_metadata_only_bucket(_key: &str) -> bool {
    false
}

// 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): extensions NO host pipeline reads but a graph-mcp extractor DOES (tools/graph-mcp/extractors/*.py; MODS in server.mjs).
// The workspace link can record these through the graph tool (`graph_build {modality, path}`) instead of rejecting them. Only UNAMBIGUOUS extensions are listed:
// .npy (signal vs grid), .json, .csv, .txt (many extractors) are not — those need the modality named explicitly. The host hook (graph_on_link: when the table
// rejects but this returns Some → call graph_build through the MCP registry) is the open EDIT recorded in WORKSPACE_EXTENSION_MATRIX.
pub fn graph_extractor_for_extension(ext: &str) -> Option<&'static str> {
    let lower = ext.to_lowercase();
    Some(match lower.trim_start_matches('.') {
        "kicad_pcb" => "pcb",
        "nwk" | "newick" | "tre" | "tree" => "phylogeny",
        "npz" => "signal",   // (route() checks the members first: only the signal layout goes to the graph tool)
        // T3 (2026-12-01): a generic graph file (GML) → the graph tool's `network` extractor, which reads it with the NATIVE network engine
        // (`ReadEdgeList`, network/edgelist.rs; verified on karate.gml: 34 nodes, 78 edges, max degree 17). NOT the network_topology host
        // pipeline (IT hosts / subnets / zones: a different meaning). Only .gml moves: graphml / gexf / dot / net / pajek / cyjs stay text
        // until a native reader exists for each (checked per format, not assumed).
        "gml" => "network",
        "cif" => "protein_structure",   // only when explicitly asked: .cif is accepted as TEXT by the table (collision rule); this names the structure route
        _ => return None,
    })
}

// WHY a file's extension is not accepted (the exact reason shown to the caller / UI / MCP at link time).
pub fn rejection_reason(ext: &str) -> String {
    let lower = ext.to_lowercase();
    let e = lower.trim_start_matches('.');
    let why = match e {
        "zip" | "tar" | "gz" | "rar" | "7z" | "bz2" | "xz" => "an archive has no reader: its contents would have to be unpacked first, and nothing unpacks it",
        "xls" | "xlsx" => "spreadsheet cells are numeric and no tool extracts them",
        "bam" | "cram" | "bigwig" | "bw" | "2bit" => "a binary genomics container: no reader takes it (text formats like fasta / fastq / genbank are accepted)",
        "cdx" | "mae" | "maegz" => "a binary chemistry container: the chemistry pipeline takes MolFile / PDB / XYZ / SMILES / InChI content",
        "f3d" | "sat" | "x_t" | "x_b" | "sldprt" | "sldasm" => "a proprietary CAD kernel format (Fusion 360 / ACIS / Parasolid / SolidWorks): no native reader exists — the file links and awaits an extractor (export STEP or IGES for a full read now)",
        "xdf" | "bcilab" => "BCI streams need parameters the file does not state (marker channel, paradigm, sample rate); a reader would have to invent them",
        "blend" | "fbx" | "dae" | "usd" | "usda" | "usdc" | "usdz" | "3ds" | "c4d" | "ma" | "mb" | "world" => "the 3D pipeline reads glTF / GLB / OBJ / STL / PLY only",
        "kin" | "dh" => "a DH table is a parameter list, not a chain file; the kinematics pipeline takes URDF / MJCF / BVH / C3D / OSIM (and SDF)",
        "fmu" | "fmi" => "a control model needs the model name or system variable, which the file does not state; only Simulink models are self-describing",
        "seq" | "csq" | "ir2" => "thermal video needs frame rate and radiometric coefficients the file does not state; only radiometric FLIR stills (rjpeg / fff) are self-describing",
        "pts" | "e57" | "zdf" => "depth scans need scan count, delimiter / columns or camera intrinsics the file does not state; only LAS / LAZ / PCD carry their own header",
        "dbf" | "shx" | "prj" => "a shapefile sidecar: link the .shp, which carries it",
        "asc" => "an ESRI ASCII grid states no vertical datum or measure to compute: run geospatial TerrainAnalysis with params.dem_path naming it",
        "dem" | "grd" | "nc" => "a raster / grid needs a vertical datum, CRS or variable name the file does not state",
        "mzml" => "linking does not read it: run proteomics AnalyzeMassSpec on it (its declared spectra are listed; nothing is identified)",
        "mrc" | "map" | "dx" | "ccp4" | "xplor" | "mzxml" | "wiff" => "proteomics data needs the mass-spec format and experiment type or the map / density metadata, which the file does not state",
        "imu" | "bag" | "mcap" => "IMU data needs a column map and units, the ROS topic, or the sample rate, which the file does not state",
        "iq" | "rf" | "sigmf" | "cf32" | "cs16" => "electromagnetic captures need sample rate, centre frequency and gain, which the file does not state",
        "cphd" | "sicd" | "nitf" | "ntf" | "rs2" => "radar data needs sample rate / carrier frequency or the SAR format, polarization and orbit, which the file does not state",
        "xtf" | "jsf" | "s7k" | "gsf" | "all" | "wcd" | "xse" => "sonar data needs format, frequency, beam count and swath, which the file does not state",
        "bil" | "bip" | "bsq" | "img" => "a raw ENVI data file: link its .hdr header, which describes it (the data file is found next to it)",
        "h4" | "hdf4" => "HDF4 has no native reader yet",
        "hdf5" | "h5" | "haptic" | "force" | "mat" => "haptic data needs sensor model, array geometry and sample rate, which the file does not state",
        "" => "the file has no extension, so no reader can be chosen",
        _ => "no reader exists for this extension",
    };
    match graph_extractor_for_extension(e) {
        Some(m) if modality_for_extension(e).is_none() => format!(".{e}: no host pipeline reads it ({why}); extracted by the graph tool's `{m}` extractor"),
        _ => format!(".{e}: no extractor yet — {why}"),
    }
}

// Full resolution: the extension table, then the sdf rule (sdf is chemistry by default; robot / sim style paths make it kinematics).
// PATH HINTS no longer pick a modality: every hinted modality (radar sonar imu hyperspectral thermal-video) is one whose files need parameters
// the file does not state, so a hint could only route a file to a pipeline that has no reader for it. A hint is applied only when the table
// itself already accepts that extension for the hinted modality (i.e. never changes the result).
pub fn resolve_modality(path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("");
    let base = modality_for_extension(ext);
    if let Some(h) = modality_hint_for_path(path) {
        if base == Some(h) {
            return base;
        }
    }
    if ext.eq_ignore_ascii_case("sdf") && sdf_is_kinematics(path) {
        return Some("kinematics");
    }
    // §A 40 / 41 (2026-12-01): a CONTENT SNIFF (measurement: which record types and residue names the file holds) refines the extension
    // rule for structure files. .pdb / .ent holding only HETATM records (a ligand / small molecule, no polymer chain) → chemistry; a .cif
    // holding macromolecular `_atom_site.` rows with standard residues → proteomics (else it stays text, the collision rule). AMBIGUOUS
    // content keeps the extension's route and is JUDGED at link time (file_link: `structure_needs_judgement`).
    let low = ext.to_ascii_lowercase();
    if matches!(low.as_str(), "pdb" | "ent") && structure_content_kind(path) == Some("small_molecule") {
        return Some("chemistry");
    }
    if low == "cif" && structure_content_kind(path) == Some("protein") {
        return Some("proteomics");
    }
    base
}

/// Standard amino-acid residue names (+ the common modified MSE / SEC / PYL) — a LEXICON for the sniff (measurement of names, not a judgement).
const AMINO_ACIDS: &[&str] = &[
    "ALA", "ARG", "ASN", "ASP", "CYS", "GLN", "GLU", "GLY", "HIS", "ILE", "LEU", "LYS", "MET", "PHE", "PRO", "SER", "THR", "TRP", "TYR", "VAL",
    "MSE", "SEC", "PYL",
];

/// What a structure file holds (streamed whole, no cap): "protein" (polymer atom records with standard amino-acid residues), "small_molecule"
/// (only heteroatom records: no polymer chain), or None (ambiguous — e.g. nucleic-acid-only or non-standard residues — or not a structure).
/// PDB: ATOM / HETATM records, residue name in columns 18–20. CIF: mmCIF `_atom_site.` loop (group_PDB ATOM / HETATM, label_comp_id) vs the
/// small-molecule core dictionary's `_atom_site_` items.
pub fn structure_content_kind(path: &str) -> Option<&'static str> {
    use std::io::BufRead;
    let f = std::fs::File::open(path).ok()?;
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (mut std_atom, mut other_atom, mut het, mut mm_loop, mut small_core) = (0usize, 0usize, 0usize, false, false);
    for line in std::io::BufReader::new(f).lines().map_while(Result::ok) {
        if ext == "cif" {
            let t = line.trim_start();
            if t.starts_with("_atom_site.") { mm_loop = true; continue; }
            if t.starts_with("_atom_site_") { small_core = true; continue; }
            if mm_loop && (t.starts_with("ATOM") || t.starts_with("HETATM")) {
                let is_atom = t.starts_with("ATOM");
                let std = t.split_whitespace().any(|tok| AMINO_ACIDS.contains(&tok));
                if is_atom && std { std_atom += 1 } else if is_atom { other_atom += 1 } else { het += 1 }
            }
        } else {
            let rec = line.get(0..6).unwrap_or("").trim_end();
            let res = line.get(17..20).unwrap_or("").trim();
            match rec {
                "ATOM" => { if AMINO_ACIDS.contains(&res) { std_atom += 1 } else { other_atom += 1 } }
                "HETATM" => het += 1,
                _ => {}
            }
        }
    }
    if std_atom > 0 { return Some("protein"); }
    if ext == "cif" && small_core && !mm_loop { return Some("small_molecule"); }
    if other_atom == 0 && het > 0 { return Some("small_molecule"); }
    None
}

/// §A 40 / 41: the yes/no question for an AMBIGUOUS structure file (None when the sniff decided or the file is not a structure file). The
/// question carries the measured evidence: record counts and the distinct residue names seen.
pub fn structure_needs_judgement(path: &str) -> Option<String> {
    use std::io::BufRead;
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "pdb" | "ent" | "cif") || structure_content_kind(path).is_some() { return None; }
    let f = std::fs::File::open(path).ok()?;
    let (mut atom, mut het) = (0usize, 0usize);
    let mut residues: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for line in std::io::BufReader::new(f).lines().map_while(Result::ok) {
        if ext == "cif" {
            let t = line.trim_start();
            if t.starts_with("ATOM") || t.starts_with("HETATM") {
                if t.starts_with("ATOM") { atom += 1 } else { het += 1 }
                if let Some(tok) = t.split_whitespace().nth(5) { residues.insert(tok.to_string()); }
            }
        } else {
            let rec = line.get(0..6).unwrap_or("").trim_end();
            if rec == "ATOM" || rec == "HETATM" {
                if rec == "ATOM" { atom += 1 } else { het += 1 }
                if let Some(r) = line.get(17..20) { residues.insert(r.trim().to_string()); }
            }
        }
    }
    if atom + het == 0 { return None; }
    let names: Vec<String> = residues.into_iter().collect();
    Some(format!(
        "A molecular structure file ({}) has {} ATOM records and {} HETATM records; residue names present: {}. None is a standard amino acid. \
         Is this a PROTEIN (polypeptide chain) structure, as opposed to a small molecule, ligand set or nucleic acid?",
        ext, atom, het, names.join(", ")))
}

// Path hints for the genuinely ambiguous extensions (whole-token match; directory names count).
pub fn modality_hint_for_path(path: &str) -> Option<&'static str> {
    let lower = path.to_lowercase();
    let toks: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).collect();
    let has = |w: &str| toks.iter().any(|t| *t == w);
    if has("radar") || has("sar") {
        return Some("radar");
    }
    if has("sonar") || has("bathymetry") || has("bathymetric") {
        return Some("sonar");
    }
    if has("thermal") || has("infrared") || has("flir") {
        return Some("thermal");
    }
    if has("hyperspectral") || has("multispectral") {
        return Some("hyperspectral");
    }
    if has("imu") || has("accelerometer") || has("gyroscope") {
        return Some("imu");
    }
    None
}

pub fn sdf_is_kinematics(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|t| matches!(t, "urdf" | "robot" | "robots" | "gazebo" | "mjcf" | "sim" | "world"))
}

// LINK-TIME ACCEPTANCE (the one gate; FileLink and /orchestrate attached files call it). Ok(modality key) = the file is accepted AND well-formed
// for that modality. Err(reason) = rejected up front with the exact reason — never a silent skip, never a later worker-side "unreadable".
/// Where a linked file's content is extracted (2026-11-26).
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// a host modality pipeline (the key is the modality `path_name`)
    Host(&'static str),
    /// a graph-mcp extractor (the key is its modality name in tools/graph-mcp)
    GraphTool(&'static str),
    /// no extractor reads this format yet — the reason (a recorded gap, not a rejection)
    NoExtractorYet(String),
}

/// SPECIALIST READERS (2026-12-02): a file keeps the route above (its modality graph as before — text, code, … — or none); where a NATIVE structured reader also understands it, that
/// reader builds a SECOND graph from the same file, cross-referenced to the first (multi-modality cross-ref). ADDITIVE by design: nothing an existing route did is replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct Specialist {
    /// modality `path_name` of the pipeline that reads it
    pub modality: &'static str,
    /// the pipeline action (`path` + `project_id`, plus `format` when set)
    pub action: &'static str,
    pub format: Option<&'static str>,
}

/// Which specialist readers apply to this file. The extension names the format where it is distinctive (`.gff` / `.gff3` / `.gtf`, `.kgml`, `.sbml`, `.gmt`, `.biopax`, `.grn`); otherwise the file's own SIGNATURE does (a
/// measurement of its first 4 KiB — a KGML doctype, an `<sbml` root in an `.xml`, the BioPAX namespace in an `.owl`, the `iptables-save` header, `lldpctl` keys, a `default via` route line, a tunnel line, the `resolv.conf` name). A `.sif`
/// must be text (a Singularity image of the same extension is binary and gets none). The reader itself still reports what it cannot read.
pub fn specialist_readers(path: &str) -> Vec<Specialist> {
    use std::io::Read;
    let p = std::path::Path::new(path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    let one = |modality: &'static str, action: &'static str, format: Option<&'static str>| vec![Specialist { modality, action, format }];
    if ext == "gff" || ext == "gff3" || ext == "gtf" {
        return one("dna", "ReadGff", None);
    }
    // MRT routing-table dumps are binary and named by extension (`.mrt`); the reader reports a file that is not one
    if ext == "mrt" {
        return one("network_topology", "ReadNetworkConfig", Some("mrt"));
    }
    if ext == "vcf" {
        return one("dna", "ReadVcf", None);
    }
    if ext == "sbml" {
        return one("biology", "ReadSbml", None);
    }
    if ext == "gmt" {
        return one("biology", "ReadGmt", None);
    }
    if ext == "biopax" {
        return one("biology", "ReadBioPax", None);
    }
    if ext == "kgml" {
        return one("biology", "ReadKgml", None);
    }
    // a regulatory-network list (regulator, target, optional sign): named by extension (2026-12-05 — the reader existed but no file could reach it); the
    // reader itself reports a file that is not one
    if ext == "grn" {
        return one("biology", "ReadRegulatoryNetwork", None);
    }
    if ext == "orthoxml" {
        return one("dna", "ReadOrthoXml", None);
    }
    // packet captures are binary, so they are named by extension (the reader checks the magic number and reports a file that is neither format)
    if ext == "pcap" || ext == "pcapng" {
        return one("network_topology", "AnalyzeCapture", None);
    }
    if !matches!(ext.as_str(), "" | "xml" | "owl" | "sif" | "txt" | "conf" | "cfg" | "rules" | "out" | "log" | "dat") {
        return Vec::new();
    }
    let mut head = vec![0u8; 4096];
    let n = match std::fs::File::open(p).and_then(|mut f| f.read(&mut head)) { Ok(n) => n, Err(_) => return Vec::new() };
    head.truncate(n);
    if head.contains(&0) {
        return Vec::new(); // binary
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let first = lines.iter().copied().find(|l| !l.starts_with('#')).unwrap_or("");
    if ext == "xml" {
        if text.contains("<!DOCTYPE pathway") || text.contains("<pathway name=\"path:") {
            return one("biology", "ReadKgml", None);
        }
        if text.contains("<orthoXML") {
            return one("dna", "ReadOrthoXml", None);
        }
        return if text.contains("<sbml") { one("biology", "ReadSbml", None) } else { Vec::new() };
    }
    // `.owl` is any ontology; only one that declares the BioPAX namespace is a pathway file
    if ext == "owl" {
        return if text.contains("biopax.org/release") { one("biology", "ReadBioPax", None) } else { Vec::new() };
    }
    if ext == "sif" {
        let rows = lines.iter().filter(|l| !l.starts_with('#')).any(|l| l.split_whitespace().count() >= 3);
        return if rows { one("proteomics", "ReadInteractions", None) } else { Vec::new() };
    }
    let net = |f: &'static str| one("network_topology", "ReadNetworkConfig", Some(f));
    if lines.iter().any(|l| l.starts_with("# Generated by iptables-save") || l.starts_with("# Generated by ip6tables-save")) {
        return net("iptables_save");
    }
    if first.starts_with("lldp.") && first.contains('=') {
        return net("lldp_keyvalue");
    }
    if name == "resolv.conf" {
        return net("resolv_conf");
    }
    // MaxQuant's fixed output name, with its header's id column
    if name == "proteingroups.txt" && first.split('\t').any(|c| c.trim() == "Protein IDs" || c.trim() == "Majority protein IDs") {
        return one("proteomics", "ReadProteinGroups", None);
    }
    // HAProxy: a `.cfg` with a front end (or `listen` section) and at least one `server` row
    if ext == "cfg" && lines.iter().any(|l| l.starts_with("frontend ") || l.starts_with("listen ")) && lines.iter().any(|l| l.starts_with("server ")) {
        return net("haproxy");
    }
    if (first.starts_with("TABLE_DUMP") || first.starts_with("BGP4MP")) && first.split('|').count() >= 6 {
        return net("bgpdump");
    }
    // `show ip bgp` screen output: the router's own first line, or its column header
    if first.starts_with("BGP table version is") || lines.iter().any(|l| l.starts_with("Network ") && l.contains("Next Hop") && l.contains("LocPrf") && l.ends_with("Path")) {
        return one("network_topology", "AnalyzeRoutingTopology", None);
    }
    // UniProtKB flat file: its first record line is `ID   `, and records carry `AC   ` lines
    if first.starts_with("ID ") && lines.iter().any(|l| l.starts_with("AC ")) {
        return one("proteomics", "ReadUniProt", None);
    }
    // Cisco port-mirroring configuration rows
    if lines.iter().any(|l| l.starts_with("monitor session ")) {
        return net("cisco_monitor");
    }
    if first.starts_with("default via ") {
        return net("ip_route");
    }
    if first.contains(": ") && first.contains("/ip remote ") {
        return net("ip_tunnel");
    }
    Vec::new()
}

/// The ONE extraction routing table: host pipeline first, then a graph-mcp extractor, else a named gap.
pub fn route(path: &str) -> Route {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("");
    if let Some(k) = resolve_modality(path) { return Route::Host(k); }
    // 2026-11-30: .npz is a CONTAINER of named arrays, not one format (a signal, a hyperspectral cube, control data …). Only the SIGNAL layout
    // (a `data` member) goes to the graph tool's signal extractor; any other layout is a visible awaiting-extractor gap with its member list —
    // never routed to an extractor that fails on it and is retried forever (found: indian_pines.npz [cube, gt, class_names], ced_train1.npz [u, y, ts]).
    if ext.eq_ignore_ascii_case("npz") {
        if npz_members(path).map_or(false, |m| m.iter().any(|x| x == "data")) { return Route::GraphTool("signal"); }
        return Route::NoExtractorYet(match npz_members(path) {
            Some(m) => format!("an .npz of arrays [{}]: only the SIGNAL layout (`data` channels × samples, `fs`, optional `names`) has an extractor (graph tool `signal`); no reader takes this layout yet", m.join(", ")),
            None => "an .npz whose member list could not be read (not a readable zip)".to_string(),
        });
    }
    if let Some(g) = graph_extractor_for_extension(ext) { return Route::GraphTool(g); }
    Route::NoExtractorYet(rejection_reason(ext))
}

/// LINKING check (2026-11-26): only that the path is an existing regular file. Linking never depends on whether an extractor exists.
pub fn linkable(path: &str) -> Result<Route, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{path}: cannot be read: {e}"))?;
    if !meta.is_file() { return Err(format!("{path}: not a regular file")); }
    Ok(route(path))
}

/// HOST-PIPELINE READINESS (extraction side, kept from the old acceptance check): the host modality key if a host pipeline reads this file and it is well-formed.
pub fn accept(path: &str) -> Result<&'static str, String> {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("");
    let Some(key) = resolve_modality(path) else { return Err(rejection_reason(ext)) };
    validate_file(path, key, &ext.to_ascii_lowercase())?;
    Ok(key)
}

// Well-formedness of an ACCEPTED file, checked from the bytes (streamed — no size ceiling, nothing loaded whole).
pub fn validate_file(path: &str, key: &str, ext: &str) -> Result<(), String> {
    use std::io::Read;
    let meta = std::fs::metadata(path).map_err(|e| format!("{path}: cannot be read: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{path}: not a regular file"));
    }
    let mut f = std::fs::File::open(path).map_err(|e| format!("{path}: cannot be opened: {e}"))?;
    let binary_document = matches!(ext, "pdf" | "doc" | "docx" | "rtf" | "odt" | "ods" | "odp" | "pptx" | "ppt");
    let text_shaped = !binary_document && matches!(key, "text" | "code" | "math" | "chemistry");
    if text_shaped {
        // streamed UTF-8 validation: a chunk boundary may split a multi-byte character, so the incomplete tail is carried into the next read
        let mut buf = vec![0u8; 64 * 1024];
        let mut carry: Vec<u8> = Vec::new();
        let mut offset: u64 = 0;
        loop {
            let n = f.read(&mut buf).map_err(|e| format!("{path}: read failed at byte {offset}: {e}"))?;
            if n == 0 {
                if !carry.is_empty() {
                    return Err(format!("{path}: not valid UTF-8 text (truncated character at the end of the file)"));
                }
                return Ok(());
            }
            let mut data = std::mem::take(&mut carry);
            data.extend_from_slice(&buf[..n]);
            match std::str::from_utf8(&data) {
                Ok(_) => {}
                Err(e) if e.error_len().is_none() => carry = data[e.valid_up_to()..].to_vec(),
                Err(e) => return Err(format!("{path}: not valid UTF-8 text (invalid byte near offset {})", offset + e.valid_up_to() as u64)),
            }
            offset += n as u64;
        }
    }
    if key == "depth" {
        let mut head = vec![0u8; 4096];
        let n = f.read(&mut head).map_err(|e| format!("{path}: header not readable: {e}"))?;
        head.truncate(n);
        return match ext {
            "las" | "laz" if head.len() < 105 || &head[0..4] != b"LASF" => Err(format!("{path}: not a LAS/LAZ file — the LASF signature is missing")),
            "pcd" if !String::from_utf8_lossy(&head).lines().any(|l| l.trim().starts_with("DATA")) => Err(format!("{path}: malformed PCD — the header has no DATA line")),
            _ => Ok(()),
        };
    }
    Ok(())
}


/// 2026-11-30: the array names in an .npz (zip central directory only — std, no decompression): `data.npy` → "data". None = not a readable zip.
pub fn npz_members(path: &str) -> Option<Vec<String>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let tail = len.min(65_557);
    f.seek(SeekFrom::Start(len - tail)).ok()?;
    let mut buf = vec![0u8; tail as usize]; f.read_exact(&mut buf).ok()?;
    let eocd = (0..buf.len().saturating_sub(21)).rev().find(|&i| buf[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])?;
    let le16 = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let le32 = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as u64;
    let (entries, cd_size, cd_off) = (le16(&buf, eocd + 10), le32(&buf, eocd + 12), le32(&buf, eocd + 16));
    // ZIP64 archives keep 0xFFFFFFFF here; their member list needs the zip64 record (not read: None = "could not be read", stated by the caller)
    if cd_off == 0xFFFF_FFFF || cd_size == 0xFFFF_FFFF { return None; }
    f.seek(SeekFrom::Start(cd_off)).ok()?;
    let mut cd = vec![0u8; cd_size as usize]; f.read_exact(&mut cd).ok()?;
    let (mut o, mut out) = (0usize, Vec::new());
    for _ in 0..entries {
        if o + 46 > cd.len() || cd[o..o + 4] != [0x50, 0x4b, 0x01, 0x02] { return None; }
        let (n, x, c) = (le16(&cd, o + 28), le16(&cd, o + 30), le16(&cd, o + 32));
        let name = String::from_utf8_lossy(cd.get(o + 46..o + 46 + n)?).to_string();
        out.push(name.trim_end_matches(".npy").to_string());
        o += 46 + n + x + c;
    }
    Some(out)
}
