//! FILE READER — the ONE place that turns a file on disk into the input its modality pipeline takes (operator 2026-11-11: "create readers for all modals
//! with acceptable file extensions we have for each … following what we have in text … without the overengineering").
//!
//! Used by BOTH the walk's attached-file step (`graphs.rs::graph_attached_file`) and `graph_on_link.rs`, so they can no longer disagree.
//!
//! HOW EACH MODALITY TAKES A FILE (read from the pipelines, not assumed):
//!   * text 100 / code 101 / math 105 — the WHOLE file as text (`Prepared::Text`); chunking to the reading model's window happens downstream, never here.
//!   * image 102 / audio 103 / video 104 / eeg 108 / dna 107 — the pipeline opens the file BY PATH (`{"FilePath": path}`), streaming it itself.
//!     Nothing is loaded here, so there is no size ceiling and nothing to chunk in the host.
//!   * chemistry 106 — takes the molecule as text content (`MolFile` / `PDB` / `XYZ` / `SMILES` / `InChI`): read whole, tagged by extension.
//!   * 3d 109 / cad 120 / kinematics 121 / control 122 / proteomics 112 / geospatial 117 / thermal 114 / depth 115 — a typed data-source
//!     variant that names the file path and the format; the format comes from the extension (and, for depth, the file's own header).
//!   * 2026-11-26 REVERSAL: linking is NOT extraction (operator). Any existing file LINKS; this reader serves the HOST-pipeline route of the one routing table
//!     (`modality_ext::route`); graph-tool formats go to graph-mcp, formats with no extractor yet are a visible `awaiting_extractor` gap, and a malformed file
//!     is a visible `malformed` row (graph_on_link). The paragraph below is the retired rule, kept as history (it was recorded as the operator's; it was not).
//!   * (RETIRED) ACCEPTANCE == READABILITY (operator 2026-11-11): only extensions in the one table (`assets/pipelines/shared/modality_ext.rs`) link at all, and the
//!     table holds ONLY extensions this reader can prepare. A sensor modality whose files do not state their own parameters (imu, haptic, radar, sonar,
//!     em, hyperspectral, bci, biology, network) has no accepted extension: the link rejects it up front with the reason (`modality_ext::accept`) — a
//!     reader never invents a parameter, and there is no "unreadable" state in the worker. A malformed file of an accepted type (bad LAS signature,
//!     non-UTF8 text, PCD without DATA) is rejected at link time too; if one reaches the worker (changed after link) `prepare` returns Err — a real failure
//!     the worker pauses and retries.
//!
//! TWO PIPELINE INPUT/OUTPUT SHAPES exist and are kept explicit (`Shape`):
//!   Wrapped — `{"action": {"type": …}}`, analysis under the output's `result`, graph id under `result.graph_id` (image audio video chemistry dna eeg math).
//!   Bare    — the action IS the input (`{"type": …, "data": …}`), analysis under `analysis`, graph id at the top level `graph_id` (every 109–127 pipeline).
//!   Text/code are Wrapped-in-`action` too but name their fields differently (`analysis_result`, top-level `graph_id`, `link_to_existing`).
//!
//! HONESTY: never an invented parameter. Only a parameter the pipeline itself documents a default for (STL unit Meters) is passed, as that default.

use serde_json::{json, Value};
use std::io::Read;

/// What a file turned into for its modality pipeline.
pub enum Prepared {
    /// The whole file as text (text / code / math). The caller builds the pipeline action with `text_analyze_input`. EMPTY for a binary document
    /// (pdf / docx / …): the text pipeline then extracts the text itself from `file_path` through the document tool.
    Text(String),
    /// A complete executor input (the `Analyze` action) — the pipeline reads the file itself from the path inside it.
    Action(Value),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// text 100 / code 101: `{"action":{"type":"Analyze", text|code …}}` → `analysis` / top-level `graph_id`
    TextLike,
    /// math 105: `AnalyzeContent` → `analysis` (the content as one expression and, when it holds more than one line, as a proof) / `result.graph_id`
    Math,
    /// `{"action":{…}}` in, `result` out
    Wrapped,
    /// the action is the input; `analysis` / `graph_id` at the top level
    Bare,
}

pub fn shape_of(pipeline_id: u64) -> Shape {
    match pipeline_id {
        100 | 101 => Shape::TextLike,
        105 => Shape::Math,
        102 | 103 | 104 | 106 | 107 | 108 => Shape::Wrapped,
        _ => Shape::Bare,
    }
}

fn ext_of(path: &str) -> String {
    std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// The first `n` bytes of a file (a header probe — never the whole file).
fn head(path: &str, n: usize) -> Result<Vec<u8>, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; n];
    let got = f.read(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(got);
    Ok(buf)
}

// ── text-shaped modalities (the walk's existing payloads, moved here unchanged) ───────────────────────────────────────────────

/// The `Analyze` input for text (100), code (101) and math (105) from the file's text.
pub fn text_analyze_input(pipeline_id: u64, text: &str, available_modalities: &[String], path: &str) -> Value {
    if pipeline_id == 105 {
        // math has no `Analyze`: its analysis of raw content is `AnalyzeContent` (2026-12-26, master prompt 0.14, W1.3e). It was `ParseExpression` on the WHOLE text —
        // a document read as one expression, and no proof analysis at all, so a proof's steps, assumptions and scopes never reached a graph from the host.
        return json!({"action": {"type": "AnalyzeContent", "content": text, "format": "LaTeX"}});
    }
    let mut action = json!({
        "type": "Analyze", "depth": "Standard", "extract_entities": true, "extract_topics": true, "extract_structure": false,
        "available_modalities": available_modalities,
    });
    action[if pipeline_id == 101 { "code" } else { "text" }] = json!(text);
    if pipeline_id == 100 && text.is_empty() {
        // a binary document: empty `text` + `file_path` makes the text pipeline extract the real text (document tool); never empty text analysed as the document
        action["file_path"] = json!(path);
    }
    if pipeline_id == 101 {
        // the keys are required even as null (CodeModalityAction::Analyze has no serde default); the path lets code detect the language by extension
        action["language"] = Value::Null;
        action["file_path"] = json!(path);
    }
    json!({"action": action})
}

// ── CreateGraph input and graph id, per shape ─────────────────────────────────────────────────────────────────────────────────

/// The `CreateGraph` input built from the `Analyze` output. `link_to_existing` exists only on the text / code / math actions.
/// 2026-11-30: a pipeline that exits cleanly but REPORTS failure (`"success": false`) — the executor returns it as Ok. Its own error, so no caller
/// goes on to CreateGraph with a null analysis (found live: the text pipeline's designed "call site produced no sentences" failure reached text
/// CreateGraph as `analysis_result: null` and panicked; the same rule the walk's typed arm got on walk B4). None = the output did not report failure.
pub fn analysis_failure(output: &Value) -> Option<String> {
    (output.get("success").and_then(|v| v.as_bool()) == Some(false))
        .then(|| output.get("error").and_then(|e| e.as_str()).unwrap_or("the pipeline reported failure without a reason").to_string())
}

/// An honest stub's failure ("… not implemented …") is a MISSING CAPABILITY, not a retryable fault (Stubs Fail and Never Fabricate; walk B4).
pub fn is_missing_capability(err: &str) -> bool {
    err.contains("not implemented")
}

/// 2026-12-30 (master prompt W1.3c, the host half): whether a creation judges inside itself. A two-pass pipeline (`adapters::TWO_PASS_GRAPH_PIPELINES`) states
/// `judge: false`: its `CreateGraph` returns the structural graph at once and its judged pass is queued by the adapter; every other pipeline judges inside its creation.
fn creation_judges_inline(pipeline_id: u64) -> bool {
    !crate::orchestrator::adapters::TWO_PASS_GRAPH_PIPELINES.contains(&pipeline_id)
}

pub fn create_graph_input(pipeline_id: u64, analysis_output: &Value, project_id: u64) -> Value {
    match shape_of(pipeline_id) {
        // 2026-12-03: an output that carries `analysis` (an analysis action's result, typed by the action) is graphed from it; `result` is the older shape
        Shape::Math if analysis_output.get("analysis").map_or(false, |a| !a.is_null()) => json!({"action": {"type": "CreateGraph",
            "analysis": analysis_output["analysis"], "project_id": project_id, "link_to_existing": true, "judge": creation_judges_inline(pipeline_id)}}),
        Shape::Math => {
            let parse_result = analysis_output.get("result").cloned();
            // 2026-11-27: MathAnalysisResult no longer declares `confidence` (removed crate-wide), so none is sent
            json!({"action": {"type": "CreateGraph",
                "analysis": {"analysis_type": "Expression", "parse_result": parse_result, "proof_analysis": null},
                "project_id": project_id, "link_to_existing": true, "judge": creation_judges_inline(pipeline_id)}})
        }
        Shape::TextLike => json!({"action": {"type": "CreateGraph",
            "analysis_result": analysis_output.get("analysis").cloned().unwrap_or_default(),
            // 2026-12-18 (master prompt 0.13 A): the text pipeline's OWN chunks go with their analysis, exactly as it returned them. `CreateGraph` builds its Sentence, Paragraph,
            // grammar, coreference, Chunk and TrueTextSpan nodes from them; the host used to forward only `analysis`, so none of those reached a stored graph.
            "chunks": text_chunks_of(analysis_output),
            // `judge` (2026-12-18, master prompt 0.13 B; 2026-12-30, W1.3c): text (100) and code (101) build their graphs in two passes. This payload states `judge: false` for
            // them, so `CreateGraph` returns the structural graph with no vote and the judged pass is queued by the adapter for the enrichment worker (`EnrichGraph`).
            "project_id": project_id, "link_to_existing": true, "judge": creation_judges_inline(pipeline_id)}}),
        Shape::Wrapped => json!({"action": {"type": "CreateGraph",
            "analysis": analysis_output.get("analysis").filter(|a| !a.is_null()).or_else(|| analysis_output.get("result")).cloned().unwrap_or_default(), "project_id": project_id, "judge": creation_judges_inline(pipeline_id)}}),
        Shape::Bare => json!({"type": "CreateGraph",
            "analysis": analysis_output.get("analysis").cloned().unwrap_or_default(), "project_id": project_id, "judge": creation_judges_inline(pipeline_id)}),
    }
}

/// The text pipeline's processed chunks as it returned them beside its own analysis (`updated_chunks`, else `processed_chunks`), never re-read through a smaller struct: the sentence
/// nodes carry the positions and grammar trees the graph builder reads. An empty array when the output carries none (code 101; an analysis with no sentences), which `CreateGraph` treats
/// exactly as a call without chunks. Used by every place the host builds a text `CreateGraph`: the file reader, the walk's prompt graph and the chat store.
pub fn text_chunks_of(analysis_output: &Value) -> Value {
    analysis_output
        .get("updated_chunks")
        .or_else(|| analysis_output.get("processed_chunks"))
        .filter(|c| c.is_array())
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()))
}

/// A text CreateGraph is told which file its text came from (the graph's FileReference node). Other pipelines' payloads are returned as they are.
pub fn with_source_file(pipeline_id: u64, mut input: Value, path: &str) -> Value {
    if pipeline_id == 100 {
        if let Some(action) = input.get_mut("action").and_then(Value::as_object_mut) {
            action.insert("source_file".to_string(), json!(path));
        }
    }
    input
}

/// The persisted graph id the pipeline returned — never a minted stand-in; an absent id is a failure the caller records.
// NOTE (2026-12-01; 2026-12-30): the graph-creation payloads of the host route carry `"judge"` as `creation_judges_inline` says: `true` for a single-pass pipeline (its
// judgement sites — IMU near-tie dominant axes … — run inside the creation, on the host route, which has model access), `false` for a two-pass one (its judged pass is queued by
// the adapter and runs in `EnrichGraph`); a crate whose CreateGraph has no `judge` field ignores it (no deny_unknown_fields).
pub fn graph_id_of(pipeline_id: u64, created: &Value) -> Option<u64> {
    match shape_of(pipeline_id) {
        Shape::Math | Shape::Wrapped => created.get("result").and_then(|r| r.get("graph_id")).and_then(|g| g.as_u64()),
        Shape::TextLike | Shape::Bare => created.get("graph_id").and_then(|g| g.as_u64()),
    }
}

// ── the readers ───────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Prepare `path` for its modality pipeline. `pipeline_id` is the modality's pipeline (0 → already mapped to text by the caller).
/// Err = a REAL failure (the file cannot be read now, or is malformed, or — impossible for an accepted extension — has no reader): the caller pauses
/// and retries; nothing is recorded-and-skipped and nothing is invented.
pub async fn prepare(path: &str, pipeline_id: u64) -> Result<Prepared, String> {
    let ext = ext_of(path);
    match pipeline_id {
        100 | 101 | 105 => {
            if pipeline_id == 100 && matches!(ext.as_str(), "pdf" | "doc" | "docx" | "rtf" | "odt" | "ods" | "odp" | "pptx" | "ppt") {
                return Ok(Prepared::Text(String::new()));
            }
            tokio::fs::read_to_string(path).await.map(Prepared::Text).map_err(|e| format!("{path}: not readable as UTF-8 text: {e}"))
        }
        106 => chemistry(path, &ext).await,
        _ => path_based(path, &ext, pipeline_id),
    }
}

fn wrapped(action: Value) -> Result<Prepared, String> {
    Ok(Prepared::Action(json!({ "action": action })))
}

fn bare(action: Value) -> Result<Prepared, String> {
    Ok(Prepared::Action(action))
}

fn no_reader(path: &str, pipeline_id: u64, ext: &str) -> Result<Prepared, String> {
    // an accepted extension always has a reader (modality_ext + the consistency test below): reaching this is a table/reader mismatch — a real defect, surfaced
    Err(format!("{path}: no reader for .{ext} in pipeline {pipeline_id} — the extension table and file_reader disagree"))
}

async fn chemistry(path: &str, ext: &str) -> Result<Prepared, String> {
    let variant = match ext {
        "mol" | "sdf" => "MolFile",
        "pdb" => "PDB",
        "xyz" => "XYZ",
        "smi" | "smiles" => "SMILES",
        "inchi" => "InChI",
        _ => return no_reader(path, 106, ext),
    };
    match tokio::fs::read_to_string(path).await {
        Ok(text) => wrapped(json!({"type": "AnalyzeMolecule", "molecule": { variant: text }, "compute_properties": true, "find_functional_groups": true, "generate_3d": false, "judge": true})),
        Err(e) => Err(format!("{path}: not readable as text ({e}); .{ext} is read as {variant} content")),
    }
}

fn path_based(path: &str, ext: &str, pipeline_id: u64) -> Result<Prepared, String> {
    match pipeline_id {
        102 => wrapped(json!({"type": "Analyze", "image_data": {"FilePath": path}})),
        103 => wrapped(json!({"type": "Analyze", "audio_data": {"FilePath": path}})),
        104 => wrapped(json!({"type": "Analyze", "video_data": {"FilePath": path}})),
        108 => wrapped(json!({"type": "Analyze", "eeg_data": {"FilePath": path}, "detect_events": true, "extract_bands": true, "detect_artifacts": true, "judge": true})),
        107 => match ext {
            "fasta" | "fa" | "fna" | "ffn" | "faa" | "frn" | "fastq" | "fq" | "gbk" | "gb" | "genbank" => {
                wrapped(json!({"type": "AnalyzeSequence", "sequence": {"FilePath": path}, "compute_statistics": true}))
            }
            _ => no_reader(path, pipeline_id, ext),
        },
        109 => scene_3d(path, ext),
        112 => match ext {
            "mmcif" => bare(proteomics(json!({"MMCIF": {"file_path": path, "entry_id": null}}))),
            "pdb" | "ent" => bare(proteomics(json!({"PDB": {"file_path": path, "pdb_id": null, "chain_ids": null}}))),   // 2026-11-26: .ent; .pdb moved here from chemistry (operator)
            _ => no_reader(path, pipeline_id, ext),
        },
        126 => match ext {
            "hdr" => bare(json!({"type": "AnalyzeEnvi", "path": path, "judge": true})),   // 2026-11-26: ENVI cube, path-only native read
            _ => no_reader(path, pipeline_id, ext),
        },
        114 => match ext {
            "rjpeg" | "fff" => bare(json!({"type": "Analyze", "data": {"FLIRRadiometric": {"file_path": path, "extract_embedded_metadata": true}},
                "detect_hotspots": true, "detect_coldspots": true, "compute_gradients": true, "classify_materials": true, "detect_anomalies": true})),
            _ => no_reader(path, pipeline_id, ext),
        },
        115 => depth(path, ext),
        117 => geospatial(path, ext),
        120 => cad(path, ext),
        121 => kinematics(path, ext),
        122 => match ext {
            "slx" | "mdl" | "simulink" => bare(json!({"type": "Analyze", "data": {"Simulink": {"file_path": path, "subsystem_path": null}},
                "analyze_stability": true, "analyze_performance": true, "analyze_robustness": true, "identify_system": true})),
            _ => no_reader(path, pipeline_id, ext),
        },
        _ => no_reader(path, pipeline_id, ext),
    }
}

fn scene_3d(path: &str, ext: &str) -> Result<Prepared, String> {
    let src = match ext {
        "gltf" => json!({"GLTF": {"file_path": path, "load_animations": true, "load_materials": true}}),
        "glb" => json!({"GLB": {"file_path": path}}),
        "obj" => json!({"OBJ": {"file_path": path, "mtl_path": null}}),
        // an STL carries no unit; Meters is the pipeline's own documented default (`LengthUnit` #[default])
        "stl" => json!({"STL": {"file_path": path, "unit": "Meters"}}),
        "ply" => json!({"PLY": {"file_path": path}}),
        _ => return no_reader(path, 109, ext),
    };
    bare(json!({"type": "AnalyzeScene", "data": src, "extract_hierarchy": true, "extract_physics": false, "extract_animation": true, "extract_materials": true}))
}

fn cad(path: &str, ext: &str) -> Result<Prepared, String> {
    let variant = match ext {
        "step" | "stp" => "STEP",
        "iges" | "igs" => "IGES",
        "brep" | "brp" => "BREP",   // 2026-11-26: .brp = OCC text BRep (native reader)
        "occ" => "OCC",
        "f3d" => "F3D",
        "fcstd" => "FCStd",
        "sldprt" => "SLDPRT",
        "sldasm" => "SLDASM",
        "x_t" => "X_T",
        "x_b" => "X_B",
        "sat" => "SAT",
        _ => return no_reader(path, 120, ext),
    };
    bare(json!({"type": "AnalyzeFile", "data": { variant: {"file_path": path} }, "extract_features": true, "extract_assembly": true, "extract_tolerances": true, "judge": true}))
}

fn kinematics(path: &str, ext: &str) -> Result<Prepared, String> {
    let variant = match ext {
        "urdf" => "URDF",
        "mjcf" => "MJCF",
        "sdf" => "SDF",
        "bvh" => "BVH",
        "c3d" => "C3D",
        "osim" => "OSIM",
        _ => return no_reader(path, 121, ext),
    };
    bare(json!({"type": "AnalyzeChain", "data": { variant: {"file_path": path} }, "compute_workspace": true, "detect_singularities": true}))
}

fn proteomics(data: Value) -> Value {
    json!({"type": "Analyze", "data": data, "extract_structure": true, "extract_interactions": true, "extract_modifications": true, "extract_expression": true, "extract_function": true})
}

fn geospatial(path: &str, ext: &str) -> Result<Prepared, String> {
    let data = match ext {
        "geojson" => json!({"GeoJSON": {"file_path": path}}),
        "kml" | "kmz" => json!({"KML": {"file_path": path}}),
        "gpx" => json!({"GPX": {"file_path": path}}),
        "shp" => json!({"Shapefile": {"file_path": path, "crs": null}}),
        "osm" | "pbf" => json!({"OSM": {"file_path": path, "extract_features": []}}),
        _ => return no_reader(path, 117, ext),
    };
    bare(json!({"type": "Analyze", "data": data, "extract_features": true, "build_topology": true, "compute_terrain": true, "extract_routes": true}))
}

/// Depth: the LiDAR / PCD flags are properties of the file, so they are read from its own header, never guessed. (Link time already rejected a bad signature /
/// missing DATA line; a file that changed since is a real failure here.)
fn depth(path: &str, ext: &str) -> Result<Prepared, String> {
    let data = match ext {
        "las" | "laz" => {
            let h = head(path, 256).map_err(|e| format!("{path}: LAS header not readable: {e}"))?;
            if h.len() < 105 || &h[0..4] != b"LASF" {
                return Err(format!("{path}: not a LAS/LAZ file: the LASF signature is missing"));
            }
            // point data record format (byte 104; bit 7 / 6 are LAZ compression markers); every format carries intensity and classification
            let fmt = h[104] & 0x3f;
            let has_rgb = matches!(fmt, 2 | 3 | 5 | 7 | 8 | 10);
            json!({"LiDARFile": {"file_path": path, "format": if ext == "laz" { "LAZ" } else { "LAS" },
                "has_intensity": true, "has_rgb": has_rgb, "has_classification": true, "coordinate_system": "SensorLocal"}})
        }
        "pcd" => {
            let h = head(path, 4096).map_err(|e| format!("{path}: PCD header not readable: {e}"))?;
            let text = String::from_utf8_lossy(&h).to_string();
            let mut fields = String::new();
            let mut data_kind: Option<String> = None;
            for line in text.lines() {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("FIELDS") {
                    fields = rest.to_ascii_lowercase();
                } else if let Some(rest) = l.strip_prefix("DATA") {
                    data_kind = Some(rest.trim().to_ascii_lowercase());
                    break;
                }
            }
            let Some(kind) = data_kind else { return Err(format!("{path}: malformed PCD: the header has no DATA line")) };
            json!({"PCDFile": {"file_path": path, "binary": kind != "ascii",
                "has_normals": fields.contains("normal_x"), "has_rgb": fields.split_whitespace().any(|f| f == "rgb" || f == "rgba")}})
        }
        _ => return no_reader(path, 115, ext),
    };
    bare(json!({"type": "Analyze", "data": data, "extract_surfaces": true, "extract_objects": true, "extract_normals": true, "compute_topology": true, "compute_occlusion": false}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_cover_every_pipeline() {
        assert_eq!(shape_of(100), Shape::TextLike);
        assert_eq!(shape_of(105), Shape::Math);
        assert_eq!(shape_of(102), Shape::Wrapped);
        assert_eq!(shape_of(109), Shape::Bare);
        assert_eq!(shape_of(127), Shape::Bare);
    }

    #[test]
    fn create_graph_and_graph_id_follow_the_pipeline_shape() {
        let wrapped = create_graph_input(102, &json!({"result": {"width": 3}}), 5);
        assert_eq!(wrapped["action"]["analysis"]["width"], 3);
        assert!(wrapped["action"].get("link_to_existing").is_none());
        let bare = create_graph_input(109, &json!({"analysis": {"nodes": 1}}), 5);
        assert_eq!(bare["type"], "CreateGraph");
        assert_eq!(bare["analysis"]["nodes"], 1);
        assert_eq!(graph_id_of(102, &json!({"result": {"graph_id": 4}})), Some(4));
        assert_eq!(graph_id_of(109, &json!({"graph_id": 8})), Some(8));
        // 2026-11-30: a pipeline that REPORTS failure is surfaced with its own error (never a null analysis passed on to CreateGraph)
        let text_fail = json!({"success": false, "error": "text Analyze: the call site produced no sentences (text_sentence_list) for non-empty text"});
        assert_eq!(analysis_failure(&text_fail).as_deref(), Some("text Analyze: the call site produced no sentences (text_sentence_list) for non-empty text"));
        assert!(!is_missing_capability(&analysis_failure(&text_fail).unwrap()));
        assert_eq!(analysis_failure(&json!({"success": false})).as_deref(), Some("the pipeline reported failure without a reason"));
        assert!(is_missing_capability("CAD analysis is not implemented in this pipeline"));
        assert_eq!(analysis_failure(&json!({"success": true, "analysis": {}})), None);
        assert_eq!(analysis_failure(&json!({"result": {"width": 3}})), None);
        assert_eq!(graph_id_of(109, &json!({})), None);
    }

    /// 2026-12-18 (master prompt 0.13 A / 0.14 W1.1): the chunks the text pipeline returns beside its analysis reach its `CreateGraph` unchanged, through the HOST
    /// payload builder. Before this, every text graph the host made carried no sentences, paragraphs, grammar or coreference.
    #[test]
    fn text_create_graph_carries_the_pipelines_own_chunks() {
        let chunk = json!({"index": 0, "cleaned_text": "Ada built the engine.",
            "sentence_nodes": [{"node_id": 7, "content": "Ada built the engine.", "position": {"start_offset": 0, "end_offset": 23}, "grammar_nodes": []}]});
        let output = json!({"success": true, "analysis": {"word_count": 4}, "updated_chunks": [chunk.clone()], "processed_chunks": [json!({"index": 0})]});
        let input = create_graph_input(100, &output, 5);
        assert_eq!(input["action"]["chunks"], json!([chunk.clone()]), "the pipeline's own updated chunks, unchanged");
        assert_eq!(input["action"]["chunks"][0]["sentence_nodes"][0]["grammar_nodes"], json!([]), "nothing is re-read through a smaller struct");
        assert_eq!(input["action"]["analysis_result"]["word_count"], 4);
        // `updated_chunks` is preferred; `processed_chunks` serves a call that returns only those; none gives an empty array (a CreateGraph without chunks, as before)
        assert_eq!(text_chunks_of(&json!({"processed_chunks": [chunk.clone()]})), json!([chunk.clone()]));
        assert_eq!(text_chunks_of(&json!({"analysis": {}})), json!([]));
        assert_eq!(text_chunks_of(&json!({"updated_chunks": null, "processed_chunks": null})), json!([]));
        assert_eq!(text_chunks_of(&json!({"updated_chunks": "not a list"})), json!([]));
        // code (101) shares the shape: its output carries no chunks, so its payload carries an empty list; the other shapes are untouched
        assert_eq!(create_graph_input(101, &json!({"analysis": {"files": 1}}), 5)["action"]["chunks"], json!([]));
        // 2026-12-18 (master prompt 0.13 B): text's creation states `judge: false` (the structural graph; its judged pass is queued once that graph exists). 2026-12-30 (W1.3c): so does
        // every pipeline of `TWO_PASS_GRAPH_PIPELINES` (code, math, chemistry and 3D as examples, one per shape); a single-pass pipeline (image, control) still judges inside its creation
        assert_eq!(input["action"]["judge"], json!(false));
        assert_eq!(create_graph_input(101, &json!({"analysis": {"files": 1}}), 5)["action"]["judge"], json!(false));
        assert_eq!(create_graph_input(105, &json!({"analysis": {"analysis_type": "Expression"}}), 5)["action"]["judge"], json!(false));
        assert_eq!(create_graph_input(106, &json!({"analysis": {}}), 5)["action"]["judge"], json!(false));
        assert_eq!(create_graph_input(109, &json!({"analysis": {}}), 5)["judge"], json!(false));
        assert_eq!(create_graph_input(102, &json!({"result": {"width": 3}}), 5)["action"]["judge"], json!(true));
        assert_eq!(create_graph_input(122, &json!({"analysis": {}}), 5)["judge"], json!(true));
        assert!(create_graph_input(102, &json!({"result": {"width": 3}}), 5)["action"].get("chunks").is_none());
        assert!(chunk.is_object());
    }

    /// 2026-12-30 (W1.3c): the creation payload of every pipeline states `judge: false` when its pipeline is two-pass (its judged pass is queued) and `true` when it is not,
    /// whatever the payload's shape (wrapped, bare or the math form).
    #[test]
    fn every_creation_payload_states_judge_by_whether_its_pipeline_is_two_pass() {
        for pid in 100u64..=127 {
            let input = create_graph_input(pid, &json!({"analysis": {"analysis_type": "Expression"}, "result": {}}), 5);
            let judge = input.get("action").and_then(|a| a.get("judge")).or_else(|| input.get("judge")).cloned();
            let two_pass = crate::orchestrator::adapters::TWO_PASS_GRAPH_PIPELINES.contains(&pid);
            assert_eq!(judge, Some(json!(!two_pass)), "pipeline {pid}");
        }
    }

    #[test]
    fn path_readers_name_the_file_and_never_invent_parameters() {
        let Ok(Prepared::Action(a)) = path_based("/x/a.png", "png", 102) else { panic!("image") };
        assert_eq!(a["action"]["image_data"]["FilePath"], "/x/a.png");
        let Ok(Prepared::Action(a)) = path_based("/x/m.obj", "obj", 109) else { panic!("3d") };
        assert_eq!(a["type"], "AnalyzeScene");
        assert_eq!(a["data"]["OBJ"]["file_path"], "/x/m.obj");
    }

    /// HOST-ROUTE COMPLETENESS (renamed 2026-11-26 from the retired "acceptance == readability"): every extension the host table routes must have a reader. (A representative file name per extension is prepared; a
    /// "no reader" Err here means the table and this module disagree.) The table is probed through the same pipeline mapping the walk uses.
    #[tokio::test]
    async fn every_accepted_extension_has_a_reader() {
        use crate::types::modality::modality_ext;
        let exts = [
            "txt", "pdf", "csv", "cif", "gff", "graphml", "sbml", "grn", "rs", "html", "svg", "png", "mp3", "mp4", "tex", "mol", "pdb", "fasta", "gb", "edf", "obj", "glb", "gltf",
            "stl", "ply", "step", "stp", "iges", "brep", "occ", "fcstd", "urdf", "mjcf", "bvh", "c3d", "osim", "slx", "mdl", "simulink",
            "rjpeg", "fff", "geojson", "kml", "kmz", "gpx", "shp", "osm", "pbf", "mmcif", "ent", "brp", "hdr",   // 2026-11-26: ent, brp, hdr added
        ];
        for e in exts {
            let key = modality_ext::modality_for_extension(e).unwrap_or_else(|| panic!(".{e} must be accepted"));
            let pid = crate::orchestrator::graphs::pipeline_id_for_modality(key);
            let pid = if pid == 0 { 100 } else { pid };
            // text-shaped + chemistry need real files; the path-typed ones do not
            if matches!(pid, 100 | 101 | 105 | 106) {
                continue;
            }
            let r = path_based(&format!("/x/a.{e}"), e, pid);
            // depth reads its header from disk: a missing file is the only acceptable Err there
            if pid == 115 {
                continue;
            }
            assert!(r.is_ok(), ".{e} is accepted (modality {key}) but has no reader: {:?}", r.err());
        }
        // 2026-11-26: no host pipeline for these (.hdr is host-read now) — they still LINK; the route says graph tool or no extractor yet, with the reason
        for no_host in ["zip", "xlsx", "iq", "imu", "xtf", "h5", "xdf", "fbx", "dae", "bam", "pts", "dbf", "f3d", "sat", "x_t", "x_b", "sldprt", "sldasm"] {
            assert!(modality_ext::modality_for_extension(no_host).is_none(), ".{no_host} has no host pipeline");
            assert!(modality_ext::rejection_reason(no_host).contains("no extractor yet"));
        }
        assert!(matches!(modality_ext::route("/x/a.kicad_pcb"), modality_ext::Route::GraphTool("pcb")));
        assert!(matches!(modality_ext::route("/x/a.iq"), modality_ext::Route::NoExtractorYet(_)));
    }

    /// Specialist readers (2026-12-02): additive — the ordinary route of each file is unchanged.
    #[test]
    fn specialist_readers_are_additive_and_signature_based() {
        use crate::types::modality::modality_ext;
        let dir = std::env::temp_dir().join(format!("oz_sp_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let put = |name: &str, bytes: &[u8]| { let p = dir.join(name); std::fs::write(&p, bytes).unwrap(); p.to_string_lossy().to_string() };
        let one = |p: &str| modality_ext::specialist_readers(p).first().map(|s| (s.modality, s.action, s.format));
        let dir = std::env::temp_dir().join(format!("ozone_route_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let at = |name: &str, body: &str| { let p = dir.join(name); let _ = std::fs::write(&p, body); p.to_string_lossy().to_string() };
        assert_eq!(one(&at("v.vcf", "##fileformat=VCFv4.2\n")), Some(("dna", "ReadVcf", None)));
        assert_eq!(one(&at("u.dat", "ID   TEST_HUMAN\nAC   P00001;\n")), Some(("proteomics", "ReadUniProt", None)));
        assert_eq!(one(&at("sw.cfg", "monitor session 1 source interface Gi0/1\n")), Some(("network_topology", "ReadNetworkConfig", Some("cisco_monitor"))));
        let gff = put("a.gff3", b"##gff-version 3\n");
        assert_eq!(one(&gff), Some(("dna", "ReadGff", None)));
        assert_eq!(modality_ext::route(&gff), modality_ext::Route::Host("text"), "the ordinary route is kept");
        assert_eq!(one(&put("a.gtf", b"chr1\t.\tgene\n")), Some(("dna", "ReadGff", None)), "GTF has its own attribute reader behind the same action");
        assert_eq!(one(&put("m.sbml", b"<sbml/>")), Some(("biology", "ReadSbml", None)));
        assert_eq!(one(&put("m2.xml", b"<?xml version=\"1.0\"?>\n<sbml level=\"3\"/>")), Some(("biology", "ReadSbml", None)));
        assert_eq!(one(&put("p.xml", b"<?xml version=\"1.0\"?>\n<!DOCTYPE pathway SYSTEM \"k.dtd\">\n<pathway name=\"path:hsa00010\"/>")), Some(("biology", "ReadKgml", None)));
        assert_eq!(one(&put("c.xml", b"<robot/>")), None);
        assert_eq!(one(&put("n.sif", b"A inhibits B\n")), Some(("proteomics", "ReadInteractions", None)));
        assert_eq!(one(&put("img.sif", b"#!/usr/bin/env run-singularity\n\0\0\0")), None, "a binary image is not an interaction list");
        assert_eq!(one(&put("fw.txt", b"# Generated by iptables-save v1.8\n*filter\nCOMMIT\n")), Some(("network_topology", "ReadNetworkConfig", Some("iptables_save"))));
        assert_eq!(one(&put("resolv.conf", b"nameserver 10.0.0.1\n")), Some(("network_topology", "ReadNetworkConfig", Some("resolv_conf"))));
        assert_eq!(one(&put("r.out", b"default via 10.0.0.1 dev eth0\n")), Some(("network_topology", "ReadNetworkConfig", Some("ip_route"))));
        assert_eq!(one(&put("notes.txt", b"just some notes\n")), None);
        // 2026-12-03: readers that return an analysis (the host then sends it to CreateGraph)
        assert_eq!(one(&put("c.pcap", b"\xd4\xc3\xb2\xa1\0\0")), Some(("network_topology", "AnalyzeCapture", None)));
        assert_eq!(one(&put("c.pcapng", b"\x0a\x0d\x0d\x0a")), Some(("network_topology", "AnalyzeCapture", None)));
        assert_eq!(one(&put("bgp.txt", b"BGP table version is 5\n   Network          Next Hop            Metric LocPrf Weight Path\n")), Some(("network_topology", "AnalyzeRoutingTopology", None)));
        assert_eq!(one(&put("bgp2.log", b"   Network          Next Hop            Metric LocPrf Weight Path\n")), Some(("network_topology", "AnalyzeRoutingTopology", None)));
        assert_eq!(one(&put("o.orthoxml", b"<orthoXML/>")), Some(("dna", "ReadOrthoXml", None)));
        assert_eq!(one(&put("p.owl", b"<rdf:RDF xmlns:bp=\"http://www.biopax.org/release/biopax-level3.owl#\"/>")), Some(("biology", "ReadBioPax", None)));
        assert_eq!(one(&put("o.owl", b"<rdf:RDF/>")), None, "an ontology that is not BioPAX gets no pathway reader");
        // 2026-12-05: a regulatory-network list (regulator, target, optional sign) reaches the biology reader that graphs it (regulator → target, `Transcribes`);
        // its ordinary route (text) is kept. The reader existed since 2026-12-03 but no file could reach it.
        let grn = put("n.grn", b"# regulator\ttarget\tsign\nTF1\tGENE_A\t1\nTF2\tGENE_B\t-1\n");
        assert_eq!(one(&grn), Some(("biology", "ReadRegulatoryNetwork", None)));
        assert_eq!(modality_ext::route(&grn), modality_ext::Route::Host("text"), "the ordinary route is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_files_fail_the_host_readiness_check_with_the_reason() {
        use crate::types::modality::modality_ext;
        let dir = std::env::temp_dir().join(format!("oz_fr_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bad_las = dir.join("a.las");
        std::fs::write(&bad_las, vec![0u8; 200]).unwrap();
        let e = modality_ext::accept(bad_las.to_str().unwrap()).unwrap_err();
        assert!(e.contains("LASF"), "{e}");
        let bad_txt = dir.join("b.txt");
        std::fs::write(&bad_txt, [0xffu8, 0xfe, 0x00, 0x80]).unwrap();
        assert!(modality_ext::accept(bad_txt.to_str().unwrap()).unwrap_err().contains("UTF-8"));
        let ok_txt = dir.join("c.txt");
        std::fs::write(&ok_txt, "héllo wörld").unwrap();
        assert_eq!(modality_ext::accept(ok_txt.to_str().unwrap()).unwrap(), "text");
        assert!(modality_ext::accept(dir.join("d.iq").to_str().unwrap()).unwrap_err().contains("no extractor yet"));
        // linking never depends on an extractor: an existing .iq links; a missing path does not
        std::fs::write(dir.join("e.iq"), [1u8, 2, 3]).unwrap();
        assert!(modality_ext::linkable(dir.join("e.iq").to_str().unwrap()).is_ok());
        assert!(modality_ext::linkable(dir.join("missing.iq").to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
