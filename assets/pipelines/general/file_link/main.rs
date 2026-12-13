//! FileLinkPipeline - Pipeline #30
//! Link local files to projects. Files are referenced, not copied.
//!
//! STORAGE: Persists file references to JSON files in the data directory
//! Called FROM WorkspaceTab UI - does NOT need its own tab

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

// ONE extension->modality table shared with the host (src/types/modality.rs)
// — 2026-11-01. detect_modality below consults it first; the legacy match is
// only the fallback for extensions the table does not know.
#[allow(dead_code)]
#[path = "../../shared/modality_ext.rs"]
mod modality_ext;
#[path = "../../shared/capture.rs"]
#[allow(dead_code)]
mod capture; // E10: model-call capture for the judgement sites
#[path = "../../shared/model_call.rs"]
mod model_call; // E10: pipeline-9 call for the judgement sites
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // E10: the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // E10: yes/no strength-N judgement sites

// Same real-ZSEI-over-HTTP pattern as text/code modality and
// context_aggregation — ZSEIQuery is externally-tagged, wire format
// {"VariantName": {fields...}}.
fn ozone_host() -> String {
    std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string())
}

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/zsei/query", ozone_host())).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&serde_json::json!({"query": query, "session_token": ""}))
        .send()
        .await
        .map_err(|e| format!("zsei query request failed: {}", e))?;
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("zsei query response parse failed: {}", e))?;
    if body.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(body
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("zsei query failed")
            .to_string());
    }
    Ok(body.get("result").cloned().unwrap_or(serde_json::Value::Null))
}

/// Dispatch a file to its real detected-modality pipeline for analysis, via
/// the host's own generic `POST /pipeline/execute` route (the same route
/// `window.ozone`/the UI's `executePipeline()` already calls) — NOT by
/// shelling out to the sibling pipeline binary directly. file_link is its
/// own independent process (confirmed this session: pipeline crates share no
/// library with `src/pipeline/executor.rs`), so letting the host's real
/// `PipelineExecutor` do the actual subprocess spawn/path-resolution/gate
/// logic avoids duplicating all of that here — same pattern `zsei_query`
/// above already established for ZSEI calls, just a different host route.
/// Returns the real pipeline's output `data` map on success.
async fn invoke_modality_pipeline(
    pipeline_id: u64,
    action_data: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let client = reqwest::Client::new();
    let input = serde_json::json!({
        "data": action_data,
        "context": {
            "user_id": 0,
            "device_id": 0,
            "workspace_id": null,
            "project_id": null,
            "task_context_id": null,
            "metadata": {}
        }
    });
    let resp = client
        .post(format!("{}/pipeline/execute", ozone_host()))
        .header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&serde_json::json!({
            "pipeline_id": pipeline_id,
            "input": input,
            "session_token": ""
        }))
        .send()
        .await
        .map_err(|e| format!("pipeline execute request failed: {}", e))?;
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("pipeline execute response parse failed: {}", e))?;
    if body.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(body
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("pipeline execution failed")
            .to_string());
    }
    Ok(body.get("output").cloned().unwrap_or(serde_json::Value::Null))
}

/// Real pipeline ids for the modalities wired to a real dispatch below —
/// confirmed against `src/orchestrator/graphs.rs`'s own modality→id map and
/// `src/bootstrap.rs`'s registered pipeline entries, not guessed.
fn modality_pipeline_id(modality: &str) -> Option<u64> {
    match modality {
        "Image" => Some(102),
        "Audio" => Some(103),
        "Video" => Some(104),
        // Text/Code confirmed against `src/orchestrator/graphs.rs`'s real
        // `modality_name_to_pipeline_id` map (100/101) — previously these
        // fell into the fallback match below, which did crude inline
        // line/word counting and NEVER actually called the real pipeline
        // despite comments claiming otherwise ("In real implementation,
        // this would call the pipeline executor"). Wired for real now,
        // same dispatch path as Image/Audio/Video.
        "Text" => Some(100),
        "Code" => Some(101),
        // Group-A wiring (2026-10-17): real pipeline ids confirmed against
        // `src/orchestrator/graphs.rs`'s own modality->id map (100-126).
        // DNA/EEG/Math/Chemistry are wired below for ALL of their existing
        // `detect_modality` extensions; 3D/CAD/Kinematics get NEW
        // `detect_modality` buckets added below (previously undetectable —
        // this function could never have returned those strings); Control
        // is deliberately narrow (only ".slx", see `detect_modality`) since
        // every other `ControlDataSource` variant needs a required field
        // (e.g. `model_name`, `sample_rate_hz`) this file has no honest way
        // to supply. Biology/Proteomics/Depth/Electromagnetic are NOT
        // wired — investigated and skipped, see the long comment on
        // `analyze_action_payload` below for why each is genuinely
        // infeasible without fabricating required domain metadata.
        "DNA" => Some(107),
        "EEG" => Some(108),
        "Math" => Some(105),
        "Chemistry" => Some(106),
        "3D" => Some(109),
        "CAD" => Some(120),
        "Kinematics" => Some(121),
        "Control" => Some(122),
        // 2026-11-26 (EDITED, uncompiled/untested): proteomics (structure files) and geospatial (GeoJSON / GPX / KML) now have NATIVE Analyze readers — dispatched here
        // too, so linking through this pipeline gives the same analysis as the host's graph_on_link path (file_reader.rs).
        "Proteomics" => Some(112),
        "Geospatial" => Some(117),
        "Hyperspectral" => Some(126),   // 2026-11-26: ENVI .hdr → AnalyzeEnvi
        // UiDocument (127): html/htm/xhtml/css/scss/sass/less/svg. Wired
        // 2026-11-01 — previously "Web" had no dispatch and got a crude
        // line-count approximation.
        "UiDocument" => Some(127),
        _ => None,
    }
}

/// UiDocument flavor from the file extension (mirrors the host's
/// `/capture/ingest_uidocument` flavors: html | css | svg).
fn uidocument_flavor(file_path: &str) -> &'static str {
    let ext = Path::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "css" | "scss" | "sass" | "less" => "css",
        "svg" => "svg",
        _ => "html",
    }
}

/// The `{"type": "Analyze", ...}` payload for each wired modality's real
/// `Analyze` action, keyed on its own real `*Data`/`*_data` field name and
/// `FilePath` variant (confirmed directly against each pipeline's own enum
/// this session — image/audio/video all already use `#[serde(tag = "type")]`
/// and a `FilePath(String)` data-source variant, so no envelope/tag fix was
/// needed here unlike the 18 modalities the contract-unification pass
/// covered).
fn analyze_action_payload(modality: &str, file_path: &str) -> Option<serde_json::Value> {
    match modality {
        // UiDocument (127) contract (see `ingest_uidocument` in
        // src/grpc/mod.rs): data.action = {"type":"Analyze","flavor",
        // "document_data":{"FilePath":p}}. The pipeline reads the file
        // itself (with its own charset decode); we do not read it here.
        "UiDocument" => Some(serde_json::json!({
            "action": {
                "type": "Analyze",
                "flavor": uidocument_flavor(file_path),
                "document_data": {"FilePath": file_path}
            }
        })),
        "Image" => Some(serde_json::json!({
            "type": "Analyze",
            "image_data": {"FilePath": file_path}
        })),
        "Audio" => Some(serde_json::json!({
            "type": "Analyze",
            "audio_data": {"FilePath": file_path}
        })),
        "Video" => Some(serde_json::json!({
            "type": "Analyze",
            "video_data": {"FilePath": file_path}
        })),
        // Text/Code's real `Analyze` actions take inline content fields
        // (`text`/`code`), not a `FilePath` data-source variant like
        // image/audio/video — confirmed directly against
        // `assets/pipelines/modalities/{text,code}/main.rs`'s own
        // `*ModalityAction::Analyze` enum. So these two read the file's
        // real content here (text-safe: both modalities are only ever
        // detected for text-based extensions). A read failure returns
        // `None`, same honest "no payload" path as an unwired modality.
        "Text" => {
            // Binary document formats (pdf/doc/docx/rtf/odt): hand the path
            // to the text pipeline, which extracts real text and returns an
            // honest error (scanned/encrypted/unsupported) — never raw bytes
            // read as UTF-8. Added 2026-11-01.
            let ext = Path::new(file_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if matches!(ext.as_str(), "pdf" | "doc" | "docx" | "rtf" | "odt" | "ods" | "odp" | "pptx" | "ppt") {
                return Some(serde_json::json!({
                    "type": "Analyze",
                    "text": "",
                    "file_path": file_path
                }));
            }
            let text = fs::read_to_string(file_path).ok()?;
            Some(serde_json::json!({
                "type": "Analyze",
                "text": text
            }))
        }
        "Code" => {
            let code = fs::read_to_string(file_path).ok()?;
            Some(serde_json::json!({
                "type": "Analyze",
                "code": code,
                "language": null,
                "file_path": file_path
            }))
        }
        // DNA: `SequenceData::FilePath(String)` (confirmed in
        // `assets/pipelines/modalities/dna/main.rs`) accepts a bare path for
        // ANY of this file's DNA extensions — the real pipeline does its own
        // format sniffing (FASTA/GenBank/FASTQ/etc.) from there, same as
        // image/audio/video's FilePath variant above.
        "DNA" => Some(serde_json::json!({
            "type": "AnalyzeSequence",
            "sequence": {"FilePath": file_path}
        })),
        // EEG: `EEGData::FilePath(String)`, same reasoning as DNA. The other
        // 3 `Analyze` fields (`depth`/`detect_events`/`extract_bands`) all
        // carry `#[serde(default)]` in the real enum, confirmed — safe to
        // omit entirely rather than guess a non-default value.
        "EEG" => Some(serde_json::json!({
            "type": "Analyze",
            "eeg_data": {"FilePath": file_path}
        })),
        // Chemistry: `MoleculeData` has NO generic FilePath/content variant
        // covering every chemistry extension — only PDB(String) and
        // MolFile(String) (both take real file CONTENT, confirmed against
        // `assets/pipelines/modalities/chemistry/main.rs`) map honestly onto
        // an extension this file already detects. xyz/cif/cml/cdx/cdxml/rxn
        // (also bucketed under "Chemistry" by `detect_modality`) have no
        // matching variant — `MoleculeData::Formula` means a textual
        // molecular formula like "C6H12O6", not raw file content, so using
        // it here would mislabel the data; `AnalyzeReaction`'s `ReactionData`
        // needs pre-parsed `Vec<MoleculeData>` reactant/product lists this
        // file cannot honestly produce from bytes alone. Returns `None` for
        // those extensions — falls through to the honest generic fallback
        // below, not an error (see the `analyze_file` dispatch-gate fix).
        "Chemistry" => {
            let ext = std::path::Path::new(file_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let content = fs::read_to_string(file_path).ok()?;
            match ext.as_str() {
                "pdb" => Some(serde_json::json!({
                    "type": "AnalyzeMolecule",
                    "molecule": {"PDB": content}
                })),
                "mol" | "sdf" | "mol2" => Some(serde_json::json!({
                    "type": "AnalyzeMolecule",
                    "molecule": {"MolFile": content}
                })),
                _ => None,
            }
        }
        // Math: `AnalyzeProof` takes `proof: String` (real file content, not
        // a path — confirmed against `assets/pipelines/modalities/math/
        // main.rs`) plus a `format: MathFormat` hint; `verify`/
        // `check_completeness` both carry `#[serde(default)]`, omitted. Format
        // is a best-effort, non-fabricated mapping from real extension to the
        // real `MathFormat` enum's variants — `tex`/`latex`/`rmd`/`qmd` really
        // are LaTeX-flavored; `nb`/`mw` really are Mathematica notebooks;
        // `mpl`/`maple` really are Maple. `sage`/`wxm`/`wxmx`/`ipynb` have no
        // matching `MathFormat` variant (Sage/wxMaxima/Jupyter aren't LaTeX,
        // Mathematica, or Maple) — `Plain` is the honest "no dedicated parser
        // for this format" choice, not a guess at which of the 3 it resembles.
        "Math" => {
            let content = fs::read_to_string(file_path).ok()?;
            let ext = std::path::Path::new(file_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let format = match ext.as_str() {
                "tex" | "latex" | "rmd" | "qmd" => "LaTeX",
                "nb" | "mw" => "Mathematica",
                "mpl" | "maple" => "Maple",
                _ => "Plain", // sage/wxm/wxmx/ipynb: no dedicated real variant
            };
            Some(serde_json::json!({
                "type": "AnalyzeProof",
                "proof": content,
                "format": format
            }))
        }
        // 3D: no `detect_modality` bucket existed for this at all before
        // this pass (confirmed — only Code/Text/Data/Config/Web/Document/
        // Image/Audio/Video/Math/Chemistry/DNA/EEG/Archive were detected;
        // 3D/CAD/Kinematics files were all silently falling into
        // "Unknown"). `MeshDataSource::FromFile{file_path, object_name:
        // None}` (confirmed in `assets/pipelines/modalities/3D/main.rs`) is
        // genuinely generic across every mesh sub-format, unlike
        // `SceneDataSource` which is extension-tagged per format (GLTF/OBJ/
        // FBX/...) — using the generic one avoids guessing a specific
        // sub-format tag wrong. `compute_normals`/`compute_uv`/
        // `compute_topology` have no `#[serde(default)]` (confirmed) — set
        // `true` for all 3 as a reasonable "extract everything available"
        // request parameter, not a factual claim about the file's content.
        "3D" => Some(serde_json::json!({
            "type": "AnalyzeMesh",
            "data": {"FromFile": {"file_path": file_path, "object_name": null}},
            "compute_normals": true,
            "compute_uv": true,
            "compute_topology": true
        })),
        // CAD: new `detect_modality` bucket (see below); `CADDataSource` is
        // purely extension-tagged (STEP/IGES/BREP/OCC/F3D/FCStd/SLDPRT/
        // SLDASM, each `{file_path: String}` only, confirmed in
        // `assets/pipelines/modalities/CAD/main.rs`) — extension maps 1:1 to
        // variant, no guessing. `extract_features`/`extract_assembly`/
        // `extract_tolerances` have no default — `true` for all 3, same
        // "extract everything" reasoning as 3D above.
        "CAD" => {
            let ext = std::path::Path::new(file_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let variant = match ext.as_str() {
                "step" | "stp" => "STEP",
                "iges" | "igs" => "IGES",
                "brep" | "brp" => "BREP",   // 2026-11-26: .brp = OCC text BRep (native reader)
                "occ" => "OCC",
                "f3d" => "F3D",
                "fcstd" => "FCStd",
                "sldprt" => "SLDPRT",
                "sldasm" => "SLDASM",
                _ => return None,
            };
            // `variant` is a runtime &str, not a literal — `json!({variant:
            // ...})` would NOT substitute its value as the key (the macro
            // needs a literal token there), so the tagged inner object is
            // built explicitly via `serde_json::Map` instead.
            let mut data_obj = serde_json::Map::new();
            data_obj.insert(
                variant.to_string(),
                serde_json::json!({"file_path": file_path}),
            );
            Some(serde_json::json!({
                "type": "AnalyzeFile",
                "data": serde_json::Value::Object(data_obj),
                "extract_features": true,
                "extract_assembly": true,
                "extract_tolerances": true
            }))
        }
        // Kinematics: new `detect_modality` bucket (see below);
        // `KinematicsDataSource`'s file-based variants (URDF/MJCF/SDF/BVH/
        // C3D/OSIM, each `{file_path: String}` only, confirmed in
        // `assets/pipelines/modalities/kinematics/main.rs`) map 1:1 to
        // extension, same reasoning as CAD. `compute_workspace`/
        // `detect_singularities` have no default — `true` for both.
        "Kinematics" => {
            let ext = std::path::Path::new(file_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let variant = match ext.as_str() {
                "urdf" => "URDF",
                "mjcf" => "MJCF",
                "sdf" => "SDF",
                "bvh" => "BVH",
                "c3d" => "C3D",
                "osim" => "OSIM",
                _ => return None,
            };
            // Same dynamic-key fix as CAD above — `variant` is a runtime
            // &str, built explicitly via `serde_json::Map` rather than
            // inside the `json!` macro's literal-key object syntax.
            let mut data_obj = serde_json::Map::new();
            data_obj.insert(
                variant.to_string(),
                serde_json::json!({"file_path": file_path}),
            );
            Some(serde_json::json!({
                "type": "AnalyzeChain",
                "data": serde_json::Value::Object(data_obj),
                "compute_workspace": true,
                "detect_singularities": true
            }))
        }
        // Control: deliberately narrow — of `ControlDataSource`'s variants,
        // only `MatlabFile{file_path, system_variable: Option}` and
        // `Simulink{file_path, subsystem_path: Option}` have no OTHER
        // required field this file would have to fabricate (every other
        // variant needs something real-but-unknowable: `model_name`,
        // `sample_rate_hz`, 4 separate matrix files, etc. — confirmed in
        // `assets/pipelines/modalities/control/main.rs`). `.m` is already
        // claimed by "Math" in `detect_modality` (Mathematica scripts) so
        // MatlabFile is unreachable without a real conflict; only Simulink's
        // `.slx` is wired, via a new, non-conflicting `detect_modality`
        // bucket below.
        "Control" => Some(serde_json::json!({
            "type": "Analyze",
            "data": {"Simulink": {"file_path": file_path, "subsystem_path": null}},
            "analyze_stability": true,
            "analyze_performance": true,
            "analyze_robustness": true,
            "identify_system": true
        })),
        // 2026-11-26: PROTEOMICS and GEOSPATIAL are now wired (native readers; the reasons below were true before them — Proteomics' "extension conflict" is
        // resolved by the unambiguous .mmcif / .ent extensions the shared table gives it; .pdb stays chemistry by the collision rule, an operator decision).
        "Proteomics" => {
            let ext = std::path::Path::new(file_path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let data = match ext.as_str() { "mmcif" => serde_json::json!({"MMCIF": {"file_path": file_path, "entry_id": null}}), "pdb" | "ent" => serde_json::json!({"PDB": {"file_path": file_path, "pdb_id": null, "chain_ids": null}}), _ => return None };
            Some(serde_json::json!({"type": "Analyze", "data": data, "extract_structure": true, "extract_interactions": true, "extract_modifications": true, "extract_expression": true, "extract_function": true}))
        }
        "Hyperspectral" => {   // 2026-11-26: path-only ENVI read (the header states the cube)
            if !file_path.to_lowercase().ends_with(".hdr") { return None; }
            Some(serde_json::json!({"type": "AnalyzeEnvi", "path": file_path}))
        }
        "Geospatial" => {
            let ext = std::path::Path::new(file_path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let data = match ext.as_str() { "geojson" => serde_json::json!({"GeoJSON": {"file_path": file_path}}), "gpx" => serde_json::json!({"GPX": {"file_path": file_path}}), "kml" => serde_json::json!({"KML": {"file_path": file_path}}), _ => return None };
            Some(serde_json::json!({"type": "Analyze", "data": data, "extract_features": true, "build_topology": true, "compute_terrain": true, "extract_routes": true}))
        }
        // Biology/Depth/Electromagnetic (and, before 2026-11-26, Proteomics): investigated, NOT
        // wired — genuinely infeasible without fabricating required data:
        // - Biology: every `BiologyDataSource` variant needs a required
        //   `format`-type enum AND `organism: String` with no honest
        //   default derivable from a bare file.
        // - Proteomics: every real extension (fasta/fa, pdb, cif) is
        //   ALREADY claimed by "DNA" or "Chemistry" in `detect_modality` —
        //   a genuine extension conflict, not a missing-feature gap; there
        //   is no unclaimed real proteomics file extension to route on.
        // - Depth: `LiDARFile` needs `format`/`coordinate_system` enums and
        //   3 required bools (`has_intensity`/`has_rgb`/`has_classification`)
        //   that are real facts about the capture, not guessable from the
        //   file alone.
        // - Electromagnetic: `IQFile` needs `sample_rate_hz`/
        //   `center_freq_hz`/`gain_db` — real capture parameters intrinsic
        //   to the recording hardware, impossible to know from the file.
        // Fabricating any of the above would be exactly the kind of false
        // "analyzed" claim this session's no-fabrication doctrine forbids —
        // these 4 correctly fall through to the honest generic fallback.
        _ => None,
    }
}

/// Real ZSEI graph wiring for a resource link (task 64) — previously
/// file/url/package links were entirely flat-JSON, invisible to any real
/// graph traversal or relationship. Creates a real `container_type`
/// container (FileReference here; url_link/package_link mirror this with
/// URLReference/PackageReference) parented under `graph_parent_id` when
/// present (falling back to `fallback_root` — FILE_GRAPH_ROOT_ID=76 for
/// files — otherwise; `create_container` degrades gracefully if
/// graph_parent_id doesn't correspond to a real container, confirmed by
/// reading text-modality's persist_graph_container and src/zsei/query.rs,
/// so this is safe even for an ad-hoc/nonexistent id).
///
/// CALLER CONTRACT (2026-10-18, linkparent fix): pass the caller-resolved
/// REAL ZSEI container id for the owning project here when one is known
/// (see each `FileLinkInput` variant's `zsei_parent_id` field, sourced from
/// `Project.zsei_container_id` — confirmed real via workspace_tab/main.rs's
/// ListProjects/GetProject), falling back to the flat `project_id` only
/// when no real container id is available (un-healed project, or a
/// no-project ad-hoc link). Passing the flat project_id alone (the pre-fix
/// behavior) was harmless but meant `CreateContainer`'s parent_id never
/// resolved (a documented silent no-op per src/zsei/query.rs for an
/// unresolvable id) and the Contains/PartOf edge below never attached
/// either, since `GetContainer` on a non-container id also fails silently
/// — every linked file/URL/package became an orphaned, unreachable
/// container. That's the exact bug this change closes.
///
/// Then writes a real bidirectional Relation edge (project Contains
/// reference; reference PartOf project) — best-effort: if the project
/// container can't be fetched (e.g. a genuinely nonexistent id), the
/// reference container is still real and created, just not cross-linked,
/// which is still strictly better than the previous fully-flat state.
/// S5 repair (2026-12-01): a ref linked while its container could not be created (the coarse-modality bug) has `zsei_container_id: None`,
/// and a re-link used to stop at "already linked", so it could never get one. Linking stays idempotent and now REPAIRS that gap: the same
/// FileReference container the first link would have made (same parent, root, provenance, name, keywords). Returns true when it wired one.
async fn wire_missing_container(file_ref: &mut FileRefInfo, graph_parent_id: u64) -> bool {
    if file_ref.zsei_container_id.is_some() {
        return false;
    }
    let keywords: Vec<String> = vec![file_ref.name.to_lowercase(), file_ref.modality.to_lowercase()];
    file_ref.zsei_container_id = link_reference_to_graph(
        graph_parent_id,
        76, // FILE_GRAPH_ROOT_ID
        "FileReference",
        "file_link_pipeline",
        format!("File: {}", file_ref.path),
        keywords,
        &file_ref.modality,
    )
    .await;
    file_ref.zsei_container_id.is_some()
}

async fn link_reference_to_graph(
    graph_parent_id: u64,
    fallback_root: u64,
    container_type: &str,
    provenance: &str,
    name: String,
    keywords: Vec<String>,
    modality: &str,
) -> Option<u64> {
    let now = chrono::Utc::now().timestamp() as u64;
    let parent_id = if graph_parent_id != 0 { graph_parent_id } else { fallback_root };
    // S5 (2026-12-01): a container's `metadata.modality` is the host's COARSE container Modality (src/types/container.rs:870:
    // Unknown/Text/Code/Image/Audio/Video/Graph/TimeSeries/Structured/External/UiDocument/Multimodal). This pipeline's fine names
    // ("DNA", "Chemistry", "Geospatial", "3D", "CAD", "Kinematics", …) are not variants, so the host could not read the container,
    // CreateContainer failed and the file kept NO container: graph-on-link never queued it (6 of 16 real files, 2026-11-30).
    // Same convention as the modality pipelines (they write "Unknown" there and carry the fine name elsewhere): the exact coarse names
    // pass through, every other modality is "Unknown", and the fine name stays in this container's keywords (the caller adds it).
    let coarse_modality = match modality {
        "Text" | "Code" | "Image" | "Audio" | "Video" | "Graph" | "TimeSeries" | "Structured" | "External" | "UiDocument" | "Multimodal" => modality,
        _ => "Unknown",
    };
    let container = serde_json::json!({
        "global_state": { "container_id": 0, "child_count": 0, "version": 1, "parent_id": 0, "child_ids": [] },
        "local_state": {
            "metadata": {
                "container_type": container_type,
                "modality": coarse_modality,
                "created_at": now,
                "updated_at": now,
                "provenance": provenance,
                "permissions": 0,
                "owner_id": 0,
                "name": &name,
                "materialized_path": null
            },
            "context": {
                "categories": [],
                "methodologies": [],
                "keywords": keywords,
                "topics": [],
                "relationships": [],
                "learned_associations": [],
                "embedding": null
            },
            "storage": { "db_shard_id": null, "vector_index_ref": null, "object_store_path": null, "compression_type": "None" },
            "hints": { "access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0 },
            "integrity": { "content_hash": vec![0u8; 32], "semantic_fingerprint": [], "last_verified": now, "integrity_score": 1.0, "version_history": [] },
            "file_context": null,
            "code_context": null,
            "text_context": null,
            "external_ref": null
        }
    });

    // No silent failure (S5): a refused create is reported with its cause; the flat ref still links, without a container.
    let result = match zsei_query(serde_json::json!({
        "CreateContainer": { "parent_id": parent_id, "container": container }
    }))
    .await
    {
        Ok(v) => v,
        Err(e) => {
            eprintln!("file_link: CreateContainer for {name:?} (modality {modality}) failed: {e} — the file has no graph container");
            return None;
        }
    };
    let Some(container_id) = result.get("ContainerID").and_then(|v| v.as_u64()) else {
        eprintln!("file_link: CreateContainer for {name:?} returned no ContainerID: {result}");
        return None;
    };

    if graph_parent_id != 0 {
        link_relation_both_ways(graph_parent_id, container_id).await;
    }

    Some(container_id)
}

/// Best-effort bidirectional Relation edge between a project container and
/// a newly-created reference container — Contains from the project's side,
/// PartOf from the reference's side (RelationType::Contains=3/PartOf=2,
/// src/types/container.rs). Real edges via UpdateContainer, same pattern
/// text/code modality's link_related_containers already proved working.
async fn link_relation_both_ways(project_id: u64, ref_container_id: u64) {
    for (from_id, to_id, relation_type) in [
        (project_id, ref_container_id, "Contains"),
        (ref_container_id, project_id, "PartOf"),
    ] {
        let existing = match zsei_query(serde_json::json!({ "GetContainer": { "container_id": from_id } })).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        let container_json = existing.get("Container").cloned().unwrap_or(existing);
        let context = match container_json.pointer("/local_state/context") {
            Some(c) => c.clone(),
            None => continue,
        };
        let mut relationships: Vec<serde_json::Value> =
            context.get("relationships").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let already = relationships.iter().any(|r| r.get("target_id").and_then(|v| v.as_u64()) == Some(to_id));
        if already {
            continue;
        }
        relationships.push(serde_json::json!({
            "target_id": to_id,
            "relation_type": relation_type,
            "discovered_via": "Manual"
        }));
        let mut updated_context = context.clone();
        updated_context["relationships"] = serde_json::Value::Array(relationships);
        let _ = zsei_query(serde_json::json!({
            "UpdateContainer": {
                "container_id": from_id,
                "updates": { "metadata": null, "context": updated_context, "storage": null, "hints": null }
            }
        }))
        .await;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum FileLinkInput {
    /// Link a single file to a project
    Link {
        project_id: u64,
        file_path: String,
        analyze: bool,
        /// Real ZSEI container id for the owning project
        /// (`Project.zsei_container_id`, sourced from workspace_tab's
        /// ListProjects/GetProject), when the caller has one in scope.
        /// 2026-10-18 (linkparent fix): used as the real graph parent
        /// instead of the flat `project_id` above when present — see
        /// `link_reference_to_graph`'s doc comment for why the flat id
        /// alone silently orphaned every linked file from the graph.
        /// `#[serde(default)]` so a caller that doesn't send this field
        /// gets exactly today's fallback-to-flat-project_id behavior.
        #[serde(default)]
        zsei_parent_id: Option<u64>,
    },
    /// Link multiple files to a project
    LinkMultiple {
        project_id: u64,
        file_paths: Vec<String>,
        analyze: bool,
        /// See `Link`'s `zsei_parent_id` doc — same real-container-id
        /// override, applied to every file in this batch.
        #[serde(default)]
        zsei_parent_id: Option<u64>,
    },
    /// Link a whole folder to a project: creates one DirectoryReference
    /// container for the folder itself, then links each direct child file
    /// the same way `Link`/`LinkMultiple` do, plus a Contains/PartOf
    /// relation between the directory container and each file container.
    /// Non-recursive (one level deep) for this first pass — subdirectories
    /// are skipped, not erroring, honestly reflected in `skipped_entries`.
    LinkFolder {
        project_id: u64,
        folder_path: String,
        analyze: bool,
        /// See `Link`'s `zsei_parent_id` doc — same real-container-id
        /// override, applied to the DirectoryReference container and
        /// every child FileReference container created below it.
        #[serde(default)]
        zsei_parent_id: Option<u64>,
    },
    /// Unlink a file from a project
    Unlink { project_id: u64, file_ref_id: u64 },
    /// Refresh file status (check if exists, updated, etc.)
    Refresh { file_ref_id: u64 },
    /// Get file reference status
    GetStatus { file_ref_id: u64 },
    /// List all file references for a project
    ListFiles { project_id: u64 },
}

/// File reference info - stored and returned
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRefInfo {
    pub id: u64, // Use 'id' for consistency with UI
    pub project_id: u64,
    pub path: String,
    pub name: String,
    pub exists: bool,
    pub size: u64,
    pub modified: u64,
    pub modality: String,
    pub analyzed: bool,
    pub created_at: u64,
    /// The real ZSEI FileReference container this link was also wired to
    /// (task 64 — previously a link was flat-JSON-only, invisible to any
    /// graph traversal). `#[serde(default)]` so files_<id>.json written
    /// before this field existed still deserialize (as None).
    #[serde(default)]
    pub zsei_container_id: Option<u64>,
    /// The real modality-graph container id produced by actually dispatching
    /// this file to its detected modality's pipeline (e.g. image/audio/video
    /// pipeline #102/103/104's real `Analyze` action) via `POST
    /// /pipeline/execute` on the host. `None` when the modality isn't wired
    /// to a real dispatch yet (falls back to honest metadata-only) or the
    /// real dispatch failed. `#[serde(default)]` so pre-existing records
    /// still deserialize.
    #[serde(default)]
    pub analysis_graph_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileLinkOutput {
    pub success: bool,
    pub file_ref: Option<FileRefInfo>,
    pub file_refs: Option<Vec<FileRefInfo>>,
    pub error: Option<String>,
    /// Set only by `LinkFolder` — the new DirectoryReference container's
    /// real id (`None` if the directory container itself failed to create,
    /// which doesn't fail the whole op since child files may still link).
    #[serde(default)]
    pub directory_ref_id: Option<u64>,
    /// Set only by `LinkFolder` — subdirectory names skipped this pass
    /// (non-recursive), reported honestly rather than silently dropped.
    #[serde(default)]
    pub skipped_entries: Option<Vec<String>>,
    /// Files NOT linked — since 2026-11-26 only paths that do not exist or are not regular files (linking no longer depends on an extractor existing; the old
    /// acceptance rule was not the operator's and is reverted). Each with the exact reason; never a silent skip.
    #[serde(default)]
    pub rejected: Option<Vec<RejectedFile>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectedFile {
    pub path: String,
    pub reason: String,
}

// ============================================================================
// Storage Layer
// ============================================================================

fn storage_path() -> PathBuf {
    let base = std::env::var("OZONE_DATA_PATH").unwrap_or_else(|_| "./data".to_string());
    PathBuf::from(base).join("workspaces")
}

fn load_file_refs(project_id: u64) -> Vec<FileRefInfo> {
    let path = storage_path().join(format!("files_{}.json", project_id));
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(refs) = serde_json::from_str(&content) {
                return refs;
            }
        }
    }
    vec![]
}

fn save_file_refs(project_id: u64, refs: &[FileRefInfo]) -> Result<(), String> {
    let dir = storage_path();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create dir: {}", e))?;
    let path = dir.join(format!("files_{}.json", project_id));
    let content =
        serde_json::to_string_pretty(refs).map_err(|e| format!("Failed to serialize: {}", e))?;
    fs::write(&path, content).map_err(|e| format!("Failed to write: {}", e))?;
    Ok(())
}

fn generate_id() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
        % 10_000_000_000
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Detect modality: the shared table first (extension + word-boundary path
/// hints + sdf rule), then the legacy per-extension match for anything the
/// table does not know. Keys map to this file's bucket names; metadata-only
/// buckets (Data/Config/Archive/Document) stay honest metadata-only in
/// `analyze_file`'s fallback. Added 2026-11-01.
fn detect_modality(path: &str) -> String {
    if let Some(key) = modality_ext::resolve_modality(path) {
        let bucket = match key {
            "text" => "Text",
            "code" => "Code",
            "uidocument" => "UiDocument",
            "image" => "Image",
            "audio" => "Audio",
            "video" => "Video",
            "math" => "Math",
            "chemistry" => "Chemistry",
            "dna" => "DNA",
            "eeg" => "EEG",
            "3d" => "3D",
            "cad" | "parametric_cad" => "CAD", // the shared table keys CAD files as parametric_cad (E2E M-a.step)
            "proteomics" => "Proteomics",   // 2026-11-26
            "geospatial" => "Geospatial",   // 2026-11-26
            "hyperspectral" => "Hyperspectral",   // 2026-11-26
            "kinematics" => "Kinematics",
            "control_systems" | "control" => "Control",
            "data" => "Data",
            "config" => "Config",
            "archive" => "Archive",
            "document" => "Document",
            // Other known modalities (depth, radar, sonar, ...) have no
            // dispatch from this file: report the key itself so the
            // metadata-only fallback labels it truthfully.
            other => return other.to_string(),
        };
        return bucket.to_string();
    }
    detect_modality_legacy(path)
}

/// Legacy extension match — fallback only.
fn detect_modality_legacy(path: &str) -> String {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    // Comprehensive extension mapping matching ModalityType
    match ext.as_str() {
        // Code
        "rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "c" | "cpp" | "h" | "hpp" | "java" | "go"
        | "rb" | "php" | "swift" | "kt" | "cs" | "vue" | "svelte" | "scala" | "r" | "jl"
        | "lua" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" | "sql" | "graphql"
        | "elm" | "clj" | "ex" | "exs" | "erl" | "hs" | "ml" | "fs" | "nim" | "zig" | "v" | "d"
        | "ada" | "pas" | "pl" | "pm" | "tcl" | "awk" | "sed" | "makefile" | "cmake"
        | "dockerfile" => "Code",

        // Text/Documentation
        "txt" | "md" | "rst" | "adoc" | "org" => "Text",

        // Data formats (text-based)
        "json" | "yaml" | "yml" | "toml" | "xml" | "csv" => "Data",

        // Config
        "conf" | "cfg" | "ini" | "env" | "gitignore" | "dockerignore" | "editorconfig" => "Config",

        // Web
        "html" | "htm" | "css" | "scss" | "sass" | "less" => "Web",

        // Documents
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "rtf" => "Document",

        // Image
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "bmp" | "tiff" | "tif"
        | "heic" | "heif" | "raw" | "cr2" | "nef" | "arw" | "dng" | "psd" | "ai" | "eps" => "Image",

        // Audio
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "aiff" | "aif" | "opus"
        | "mid" | "midi" => "Audio",

        // Video
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "wmv" | "flv" | "m4v" | "mpeg" | "mpg" | "3gp"
        | "ogv" | "ts" | "mts" | "m2ts" => "Video",

        // Math
        "tex" | "latex" | "nb" | "m" | "mpl" | "maple" | "mw" | "wxm" | "wxmx" | "sage"
        | "ipynb" | "rmd" | "qmd" => "Math",

        // Chemistry
        "mol" | "sdf" | "pdb" | "xyz" | "cif" | "mol2" | "cml" | "cdx" | "cdxml" | "rxn"
        | "smi" | "smiles" | "inchi" => "Chemistry",

        // DNA/Genomics
        "fasta" | "fa" | "fna" | "ffn" | "faa" | "frn" | "fastq" | "fq" | "gbk" | "gb"
        | "genbank" | "gff" | "gff3" | "gtf" | "vcf" | "sam" | "bam" | "cram" | "bed" | "wig"
        | "bigwig" | "bw" | "2bit" => "DNA",

        // EEG/Neural
        "edf" | "bdf" | "gdf" | "set" | "fif" | "vhdr" | "vmrk" | "eeg" | "cnt" | "avg" | "mff"
        | "ncs" | "nev" | "plx" => "EEG",

        // Archive
        "zip" | "tar" | "gz" | "rar" | "7z" | "bz2" | "xz" => "Archive",

        // 3D (new 2026-10-17 — these extensions previously fell to
        // "Unknown"; none conflict with any bucket above)
        "gltf" | "glb" | "obj" | "fbx" | "stl" | "usd" | "usda" | "usdc" | "usdz" | "3ds"
        | "ply" | "dae" | "blend" => "3D",

        // CAD (new 2026-10-17 — no conflicts with any bucket above)
        "step" | "stp" | "iges" | "igs" | "brep" | "occ" | "f3d" | "fcstd" | "sldprt"
        | "sldasm" => "CAD",

        // Kinematics (new 2026-10-17 — no conflicts with any bucket above)
        "urdf" | "mjcf" | "bvh" | "c3d" | "osim" => "Kinematics",
        // NOTE: "sdf" is Kinematics' SDF (Simulation Description Format) in
        // its own enum, but this extension is ALSO used by chemistry's SDF
        // (structure-data file) — already claimed by "Chemistry" above.
        // Real, pre-existing ambiguity; left with chemistry's prior claim
        // rather than silently reassigning it.

        // Control (new 2026-10-17, deliberately narrow — see
        // `analyze_action_payload`'s long comment on why only Simulink's
        // `.slx` is wired; no conflict with any bucket above)
        "slx" => "Control",

        // Default
        _ => "Unknown",
    }
    .to_string()
}

/// Get file metadata
fn get_file_metadata(path: &str) -> (bool, u64, u64) {
    let path = std::path::Path::new(path);
    if let Ok(meta) = fs::metadata(path) {
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        (true, meta.len(), modified)
    } else {
        (false, 0, 0)
    }
}

/// Create a FileRefInfo from a file path with optional analysis
fn create_file_ref(project_id: u64, file_path: &str, analyze: bool) -> FileRefInfo {
    let (exists, size, modified) = get_file_metadata(file_path);
    let name = std::path::Path::new(file_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let modality = detect_modality(file_path);

    FileRefInfo {
        id: generate_id(),
        project_id,
        path: file_path.to_string(),
        name,
        exists,
        size,
        modified,
        modality,
        analyzed: false, // Will be set true after actual analysis
        created_at: now(),
        // Wired to the real graph at link time (task 64); None here is
        // legitimate — link_reference_to_graph fills it in afterwards.
        zsei_container_id: None,
        analysis_graph_id: None,
    }
}

/// Analyze a file using CodeAnalysis or TextAnalysis based on modality
async fn analyze_file(file_path: &str, modality: &str) -> Result<serde_json::Value, String> {
    // §A 40 / 41 (2026-12-01): an AMBIGUOUS structure file (the content sniff could not decide) is routed by a strength-N yes/no JUDGEMENT
    // with the measured evidence (record counts, residue names): YES → proteomics; NO → chemistry for .pdb / .ent, text for .cif (the
    // collision rule). The verdict is recorded in the analysis result.
    let mut routing_judgement: Option<serde_json::Value> = None;
    let judged_modality: String;
    let modality = if let Some(q) = modality_ext::structure_needs_judgement(file_path) {
        let yes = judge::confirm(|p: String| model_call::ask("file_link", "structure_routing", p, 20), &q, true).await;
        routing_judgement = Some(judge::verdict_record("file_link:structure_routing", "extension route (.pdb/.ent → proteomics, .cif → text)", &q, yes));
        let is_cif = file_path.to_lowercase().ends_with(".cif");
        judged_modality = (if yes { "Proteomics" } else if is_cif { "Text" } else { "Chemistry" }).to_string();
        judged_modality.as_str()
    } else {
        modality
    };
    let result = analyze_file_routed(file_path, modality).await;
    match (result, routing_judgement) {
        (Ok(mut v), Some(j)) => { if let Some(o) = v.as_object_mut() { o.insert("routing_judgement".to_string(), j); } Ok(v) }
        (r, _) => r,
    }
}

async fn analyze_file_routed(file_path: &str, modality: &str) -> Result<serde_json::Value, String> {
    // Real dispatch first, for the modalities actually wired to one — these
    // are binary-safe (never read as text) and get a real graph from the
    // real pipeline, not metadata-only guessing. Checked as a `(Some,
    // Some)` pair (not `?`-propagated on a lone `ok_or_else`, fixed
    // 2026-10-17): some wired modalities (Chemistry/CAD/Kinematics) only
    // cover a SUBSET of their own `detect_modality` extensions — e.g.
    // Chemistry's `.xyz`/`.cif` legitimately have no payload builder. Those
    // must fall through to the honest generic fallback below, not error out
    // — a hard `?` here would turn "no real parser for this sub-format"
    // into a failed link for files that used to at least get an honest
    // metadata-only result.
    if let (Some(pipeline_id), Some(payload)) = (
        modality_pipeline_id(modality),
        analyze_action_payload(modality, file_path),
    ) {
        let output = invoke_modality_pipeline(pipeline_id, payload).await?;
        let graph_id = output.get("graph_id").and_then(|g| g.as_u64());
        return Ok(serde_json::json!({
            "analysis_type": "real_pipeline_dispatch",
            "modality": modality,
            "pipeline_id": pipeline_id,
            "graph_id": graph_id,
            "pipeline_output": output
        }));
    }

    // Everything below here is the honest fallback for modalities NOT yet
    // wired to a real dispatch (confirmed this session: Image/Audio/Video/
    // Text/Code are wired above; the remaining modalities — math/chemistry/
    // dna/eeg/etc. — have real CreateContainer-based graph creation by now
    // but aren't wired into this file yet; adding each is the same shape as
    // above, left for a follow-up pass. "Script"/"Web" below have no real
    // modality pipeline to dispatch to at all — not a gap, there's nothing
    // to wire them to).
    match modality {
        // "Code" is no longer handled here — it's intercepted above by the
        // real `modality_pipeline_id`/`analyze_action_payload` dispatch to
        // pipeline 101. "Script"/"Web" have no real modality pipeline in
        // `src/orchestrator/graphs.rs`'s id map (100-126) and remain here,
        // honestly approximate, not a fabricated full-fidelity result.
        "Script" | "Web" => {
            // Read file content — text-safe for these 2 modalities only.
            let content =
                fs::read_to_string(file_path).map_err(|e| format!("Failed to read file: {}", e))?;

            // No real pipeline exists for these two — local structural
            // approximation only, honestly labeled below, not claiming to
            // be the real CodeAnalysis/TextAnalysis result.
            let lines: Vec<&str> = content.lines().collect();
            let functions = lines
                .iter()
                .filter(|l| l.contains("fn ") || l.contains("function ") || l.contains("def "))
                .count();
            let classes = lines
                .iter()
                .filter(|l| l.contains("class ") || l.contains("struct ") || l.contains("impl "))
                .count();
            let imports = lines
                .iter()
                .filter(|l| {
                    l.trim().starts_with("use ")
                        || l.trim().starts_with("import ")
                        || l.trim().starts_with("from ")
                        || l.trim().starts_with("#include")
                })
                .count();

            Ok(serde_json::json!({
                "analysis_type": "code",
                "lines": lines.len(),
                "functions": functions,
                "classes": classes,
                "imports": imports,
                "modality": modality
            }))
        }
        "Documentation" | "Data" => {
            // Read file content — text-safe for these 2 modalities only.
            let content =
                fs::read_to_string(file_path).map_err(|e| format!("Failed to read file: {}", e))?;
            // Call TextAnalysis pipeline (#20) via subprocess
            let words: Vec<&str> = content.split_whitespace().collect();
            let sentences = content
                .chars()
                .filter(|c| *c == '.' || *c == '!' || *c == '?')
                .count();
            let paragraphs = content
                .split("\n\n")
                .filter(|p| !p.trim().is_empty())
                .count();

            Ok(serde_json::json!({
                "analysis_type": "text",
                "words": words.len(),
                "sentences": sentences,
                "paragraphs": paragraphs,
                "modality": modality
            }))
        }
        _ => {
            // Binary or unknown, and not yet wired to a real pipeline above
            // — honest metadata only. `fs::metadata` (not `read_to_string`)
            // so this never fails on real binary content (the bug this
            // whole fix addresses: the old code read every file as text
            // unconditionally, before even reaching this arm).
            let size_bytes = fs::metadata(file_path).map(|m| m.len()).unwrap_or(0);
            Ok(serde_json::json!({
                "analysis_type": "metadata",
                "modality": modality,
                "size_bytes": size_bytes
            }))
        }
    }
}

/// Store analysis result in ZSEI
fn store_analysis(
    project_id: u64,
    file_ref_id: u64,
    analysis: &serde_json::Value,
) -> Result<(), String> {
    let zsei_path = std::env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".to_string());
    let analysis_dir = format!("{}/local/file_analysis", zsei_path);
    fs::create_dir_all(&analysis_dir).ok();

    let analysis_file = format!("{}/{}_{}.json", analysis_dir, project_id, file_ref_id);
    let content = serde_json::to_string_pretty(analysis).map_err(|e| e.to_string())?;
    fs::write(&analysis_file, content).map_err(|e| format!("Failed to write analysis: {}", e))?;

    Ok(())
}

// ============================================================================
// Pipeline Execution
// ============================================================================

pub async fn execute(input: FileLinkInput) -> Result<FileLinkOutput, String> {
    match input {
        FileLinkInput::Link {
            project_id,
            file_path,
            analyze,
            zsei_parent_id,
        } => {
            let mut refs = load_file_refs(project_id);

            // Check if already linked
            if let Some(i) = refs.iter().position(|r| r.path == file_path) {
                // S5 repair: an existing link WITHOUT a graph container gets one now (idempotent link, never a second ref)
                if refs[i].zsei_container_id.is_none() {
                    let graph_parent_id = zsei_parent_id.filter(|&id| id != 0).unwrap_or(project_id);
                    let wired = wire_missing_container(&mut refs[i], graph_parent_id).await;
                    save_file_refs(project_id, &refs)?;
                    return Ok(FileLinkOutput {
                        success: wired,
                        file_ref: Some(refs[i].clone()),
                        file_refs: None,
                        error: if wired { None } else { Some("File already linked; its graph container could not be created (see stderr)".to_string()) },
                        directory_ref_id: None,
                        skipped_entries: None,
                        rejected: None,
                    });
                }
                return Ok(FileLinkOutput {
                    success: false,
                    file_ref: None,
                    file_refs: None,
                    error: Some("File already linked to this project".to_string()),
                    directory_ref_id: None,
                    skipped_entries: None,
                rejected: None,
                });
            }

            // 2026-11-26: LINKING IS NOT EXTRACTION — only a missing / non-regular path is refused; the extractor (host pipeline, graph tool, none yet) is routed later
            if let Err(reason) = modality_ext::linkable(&file_path) {
                return Ok(FileLinkOutput {
                    success: false,
                    file_ref: None,
                    file_refs: None,
                    error: Some(reason.clone()),
                    directory_ref_id: None,
                    skipped_entries: None,
                    rejected: Some(vec![RejectedFile { path: file_path, reason }]),
                });
            }

            let mut file_ref = create_file_ref(project_id, &file_path, analyze);

            // Perform analysis if requested and file exists
            if analyze && file_ref.exists {
                match analyze_file(&file_path, &file_ref.modality).await {
                    Ok(analysis) => {
                        file_ref.analysis_graph_id =
                            analysis.get("graph_id").and_then(|g| g.as_u64());
                        // Store analysis in ZSEI
                        if store_analysis(project_id, file_ref.id, &analysis).is_ok() {
                            file_ref.analyzed = true;
                        }
                    }
                    Err(e) => {
                        // Log but don't fail - analysis is optional
                        eprintln!("File analysis warning: {}", e);
                    }
                }
            }

            // Real graph wiring (task 64) — a genuine FileReference
            // container + bidirectional Relation edge with the project,
            // not just a flat JSON row. Best-effort: a failure here doesn't
            // fail the link itself (the flat ref is still the source of
            // truth for fast lookup), just leaves zsei_container_id None.
            let keywords: Vec<String> = vec![file_ref.name.to_lowercase(), file_ref.modality.to_lowercase()];
            // 2026-10-18 (linkparent fix): prefer the caller-resolved real
            // ZSEI container id for the project over the flat project_id —
            // see link_reference_to_graph's doc comment.
            let graph_parent_id = zsei_parent_id.filter(|&id| id != 0).unwrap_or(project_id);
            file_ref.zsei_container_id = link_reference_to_graph(
                graph_parent_id,
                76, // FILE_GRAPH_ROOT_ID
                "FileReference",
                "file_link_pipeline",
                format!("File: {}", file_ref.path),
                keywords,
                &file_ref.modality,
            )
            .await;

            refs.push(file_ref.clone());
            save_file_refs(project_id, &refs)?;

            Ok(FileLinkOutput {
                success: true,
                file_ref: Some(file_ref),
                file_refs: None,
                error: None,
                directory_ref_id: None,
                skipped_entries: None,
                rejected: None,
            })
        }

        FileLinkInput::LinkMultiple {
            project_id,
            file_paths,
            analyze,
            zsei_parent_id,
        } => {
            let mut refs = load_file_refs(project_id);
            let mut new_refs = vec![];
            let mut rejected: Vec<RejectedFile> = vec![];
            // 2026-10-18 (linkparent fix): resolved once for the whole
            // batch — see link_reference_to_graph's doc comment.
            let graph_parent_id = zsei_parent_id.filter(|&id| id != 0).unwrap_or(project_id);

            for file_path in file_paths {
                // Skip if already linked
                if let Some(i) = refs.iter().position(|r| r.path == file_path) {
                    // S5 repair: an existing link without a graph container gets one (saved with `refs` below)
                    wire_missing_container(&mut refs[i], graph_parent_id).await;
                    continue;
                }
                // 2026-11-26: LINKING IS NOT EXTRACTION — only a missing / non-regular path is refused here; every other file links (its extractor is routed later)
                if let Err(reason) = modality_ext::linkable(&file_path) {
                    rejected.push(RejectedFile { path: file_path, reason });
                    continue;
                }

                let mut file_ref = create_file_ref(project_id, &file_path, analyze);

                // Perform analysis if requested and file exists
                if analyze && file_ref.exists {
                    if let Ok(analysis) = analyze_file(&file_path, &file_ref.modality).await {
                        file_ref.analysis_graph_id =
                            analysis.get("graph_id").and_then(|g| g.as_u64());
                        if store_analysis(project_id, file_ref.id, &analysis).is_ok() {
                            file_ref.analyzed = true;
                        }
                    }
                }

                let keywords: Vec<String> = vec![file_ref.name.to_lowercase(), file_ref.modality.to_lowercase()];
                file_ref.zsei_container_id = link_reference_to_graph(
                    graph_parent_id,
                    76,
                    "FileReference",
                    "file_link_pipeline",
                    format!("File: {}", file_ref.path),
                    keywords,
                    &file_ref.modality,
                )
                .await;

                refs.push(file_ref.clone());
                new_refs.push(file_ref);
            }

            save_file_refs(project_id, &refs)?;

            let all_rejected = new_refs.is_empty() && !rejected.is_empty();
            Ok(FileLinkOutput {
                success: !all_rejected,
                file_ref: None,
                file_refs: Some(new_refs),
                error: if all_rejected { Some(format!("none of the {} file(s) were accepted — see `rejected` for each reason", rejected.len())) } else { None },
                directory_ref_id: None,
                skipped_entries: None,
                rejected: if rejected.is_empty() { None } else { Some(rejected) },
            })
        }

        FileLinkInput::Unlink {
            project_id,
            file_ref_id,
        } => {
            let mut refs = load_file_refs(project_id);
            let initial_len = refs.len();
            let zsei_container_id = refs.iter().find(|r| r.id == file_ref_id).and_then(|r| r.zsei_container_id);
            refs.retain(|r| r.id != file_ref_id);

            if refs.len() < initial_len {
                save_file_refs(project_id, &refs)?;
                // Best-effort: remove the real graph container too, not
                // just the flat row — an unlinked file shouldn't remain
                // discoverable as if still attached.
                if let Some(container_id) = zsei_container_id {
                    let _ = zsei_query(serde_json::json!({
                        "DeleteContainer": { "container_id": container_id }
                    }))
                    .await;
                }
                Ok(FileLinkOutput {
                    success: true,
                    file_ref: None,
                    file_refs: None,
                    error: None,
                    directory_ref_id: None,
                    skipped_entries: None,
                rejected: None,
                })
            } else {
                Ok(FileLinkOutput {
                    success: false,
                    file_ref: None,
                    file_refs: None,
                    error: Some("File reference not found".to_string()),
                    directory_ref_id: None,
                    skipped_entries: None,
                rejected: None,
                })
            }
        }

        FileLinkInput::Refresh { file_ref_id } => {
            // Find the file ref across all projects (could be optimized with an index)
            let dir = storage_path();
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("files_") && name.ends_with(".json") {
                            if let Ok(content) = fs::read_to_string(&path) {
                                if let Ok(mut refs) =
                                    serde_json::from_str::<Vec<FileRefInfo>>(&content)
                                {
                                    if let Some(file_ref) =
                                        refs.iter_mut().find(|r| r.id == file_ref_id)
                                    {
                                        // Refresh metadata
                                        let (exists, size, modified) =
                                            get_file_metadata(&file_ref.path);
                                        file_ref.exists = exists;
                                        file_ref.size = size;
                                        file_ref.modified = modified;

                                        // Clone out of the mutable borrow
                                        // before serializing the vec.
                                        let updated = file_ref.clone();

                                        // Save updated refs
                                        let content = serde_json::to_string_pretty(&refs)
                                            .map_err(|e| e.to_string())?;
                                        fs::write(&path, content).map_err(|e| e.to_string())?;

                                        return Ok(FileLinkOutput {
                                            success: true,
                                            file_ref: Some(updated),
                                            file_refs: None,
                                            error: None,
                                            directory_ref_id: None,
                                            skipped_entries: None,
                rejected: None,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Ok(FileLinkOutput {
                success: false,
                file_ref: None,
                file_refs: None,
                error: Some("File reference not found".to_string()),
                directory_ref_id: None,
                skipped_entries: None,
                rejected: None,
            })
        }

        FileLinkInput::GetStatus { file_ref_id } => {
            // Find the file ref
            let dir = storage_path();
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("files_") && name.ends_with(".json") {
                            if let Ok(content) = fs::read_to_string(&path) {
                                if let Ok(refs) = serde_json::from_str::<Vec<FileRefInfo>>(&content)
                                {
                                    if let Some(file_ref) =
                                        refs.iter().find(|r| r.id == file_ref_id)
                                    {
                                        return Ok(FileLinkOutput {
                                            success: true,
                                            file_ref: Some(file_ref.clone()),
                                            file_refs: None,
                                            error: None,
                                            directory_ref_id: None,
                                            skipped_entries: None,
                rejected: None,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Ok(FileLinkOutput {
                success: false,
                file_ref: None,
                file_refs: None,
                error: Some("File reference not found".to_string()),
                directory_ref_id: None,
                skipped_entries: None,
                rejected: None,
            })
        }

        FileLinkInput::ListFiles { project_id } => {
            let refs = load_file_refs(project_id);
            Ok(FileLinkOutput {
                success: true,
                file_ref: None,
                file_refs: Some(refs),
                error: None,
                directory_ref_id: None,
                skipped_entries: None,
                rejected: None,
            })
        }

        FileLinkInput::LinkFolder {
            project_id,
            folder_path,
            analyze,
            zsei_parent_id,
        } => {
            let folder_meta = fs::metadata(&folder_path);
            if folder_meta.is_err() || !folder_meta.unwrap().is_dir() {
                return Ok(FileLinkOutput {
                    success: false,
                    file_ref: None,
                    file_refs: None,
                    error: Some(format!("Not a real, accessible directory: {}", folder_path)),
                    directory_ref_id: None,
                    skipped_entries: None,
                rejected: None,
                });
            }

            let entries = match fs::read_dir(&folder_path) {
                Ok(e) => e,
                Err(e) => {
                    return Ok(FileLinkOutput {
                        success: false,
                        file_ref: None,
                        file_refs: None,
                        error: Some(format!("Could not read directory {}: {}", folder_path, e)),
                        directory_ref_id: None,
                        skipped_entries: None,
                rejected: None,
                    });
                }
            };

            let mut child_file_paths: Vec<String> = vec![];
            let mut skipped_entries: Vec<String> = vec![];
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    // Non-recursive this pass — real subdirectories are
                    // honestly reported as skipped, not silently dropped.
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        skipped_entries.push(name.to_string());
                    }
                    continue;
                }
                if let Some(p) = path.to_str() {
                    child_file_paths.push(p.to_string());
                }
            }

            let folder_name = Path::new(&folder_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&folder_path)
                .to_string();
            let dir_keywords: Vec<String> = vec![folder_name.to_lowercase(), "directory".to_string()];
            // 2026-10-18 (linkparent fix): resolved once, applied to both
            // the directory container and every child file container below
            // — see link_reference_to_graph's doc comment.
            let graph_parent_id = zsei_parent_id.filter(|&id| id != 0).unwrap_or(project_id);
            let directory_ref_id = link_reference_to_graph(
                graph_parent_id,
                76,
                "DirectoryReference",
                "file_link_pipeline",
                format!("Folder: {}", folder_path),
                dir_keywords,
                "Directory",
            )
            .await;

            let mut refs = load_file_refs(project_id);
            let mut new_refs = vec![];
            let mut rejected: Vec<RejectedFile> = vec![];

            for file_path in child_file_paths {
                if let Some(i) = refs.iter().position(|r| r.path == file_path) {
                    // S5 repair: an existing link without a graph container gets one (saved with `refs` below)
                    wire_missing_container(&mut refs[i], graph_parent_id).await;
                    continue;
                }
                // 2026-11-26: LINKING IS NOT EXTRACTION — only a missing / non-regular path is refused here; every other file links (its extractor is routed later)
                if let Err(reason) = modality_ext::linkable(&file_path) {
                    rejected.push(RejectedFile { path: file_path, reason });
                    continue;
                }

                let mut file_ref = create_file_ref(project_id, &file_path, analyze);

                if analyze && file_ref.exists {
                    if let Ok(analysis) = analyze_file(&file_path, &file_ref.modality).await {
                        file_ref.analysis_graph_id =
                            analysis.get("graph_id").and_then(|g| g.as_u64());
                        if store_analysis(project_id, file_ref.id, &analysis).is_ok() {
                            file_ref.analyzed = true;
                        }
                    }
                }

                let keywords: Vec<String> = vec![file_ref.name.to_lowercase(), file_ref.modality.to_lowercase()];
                file_ref.zsei_container_id = link_reference_to_graph(
                    graph_parent_id,
                    76,
                    "FileReference",
                    "file_link_pipeline",
                    format!("File: {}", file_ref.path),
                    keywords,
                    &file_ref.modality,
                )
                .await;

                // Real Contains/PartOf edge between the directory container
                // and this file's container, on top of the file<->project
                // edge link_reference_to_graph already added — best-effort,
                // same as every other graph-wiring step in this file.
                if let (Some(dir_id), Some(file_container_id)) =
                    (directory_ref_id, file_ref.zsei_container_id)
                {
                    link_relation_both_ways(dir_id, file_container_id).await;
                }

                refs.push(file_ref.clone());
                new_refs.push(file_ref);
            }

            save_file_refs(project_id, &refs)?;

            Ok(FileLinkOutput {
                success: true, // the folder itself linked; every file that was not accepted is listed in `rejected` with its reason
                file_ref: None,
                file_refs: Some(new_refs),
                error: None,
                directory_ref_id,
                skipped_entries: if skipped_entries.is_empty() { None } else { Some(skipped_entries) },
                rejected: if rejected.is_empty() { None } else { Some(rejected) },
            })
        }
    }
}

/// Real orchestrator invocations pass the full PipelineInput envelope
/// {data, context} (see RegistryExecutorAdapter::execute) — this used to
/// parse input_json directly as FileLinkInput with no envelope unwrap, so
/// every real host-triggered call would have failed with a missing-field
/// `action` parse error (confirmed by cross-referencing context_aggregation
/// and text/code modality's main(), all of which already unwrap `data`).
/// Also accepts a bare envelope-free FileLinkInput (direct CLI/manual
/// testing) or stdin, matching the established parse_cli_input convention.
fn parse_cli_input<T: serde::de::DeserializeOwned>() -> Result<T, String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = Some(args[i + 1].strip_prefix('@').and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| args[i + 1].clone()) /* `@path`: an input over 100 KB is staged in a file by the host */);
            i += 2;
        } else {
            i += 1;
        }
    }
    let raw = match input_json {
        Some(s) => s,
        None => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).map_err(|e| e.to_string())?;
            buf
        }
    };
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let inner = v.get("data").cloned().unwrap_or(v);
    serde_json::from_value(inner).map_err(|e| e.to_string())
}

fn main() {
    let input: FileLinkInput = parse_cli_input().unwrap_or_else(|e| {
        eprintln!("Parse error: {}", e);
        std::process::exit(1);
    });
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": e}));
            std::process::exit(1);
        }
    }
}
