//! Glue between the real readers/geometry (readers.rs, spatial.rs) and the
//! pipeline's own types (main.rs). Child module: `use super::*` reaches them.
//!
//! HONESTY RULE applied: values come from the file; unknown things are listed
//! in `processing_notes` (and `MeshInfo.metrics_absent`), never defaulted to a
//! plausible constant. compiles since 2026-12-14 (built locally; was marked pending the build gate, modality fork B).

use super::*;
use crate::readers::{self, GScene, Mesh, M4, V3};
use crate::spatial::{self, Item, Method};

/// 2026-12-01: WAS a fixed 256 MiB refusal. The readers parse the whole file from memory, so what is physically possible depends on the
/// machine: the bound is now DERIVED — a third of the memory available right now (`/proc/meminfo` MemAvailable), never below 256 MiB, with
/// `OZONE_3D_MAX_FILE_BYTES` as an explicit operator override. A file over it is still refused HONESTLY (the message names the derived bound and why);
/// a streaming reader per format (no whole-file read) is the real fix and stays an open edit (MASTER_OPEN_ITEMS).
fn max_file_bytes() -> u64 {
    if let Some(v) = std::env::var("OZONE_3D_MAX_FILE_BYTES").ok().and_then(|v| v.parse::<u64>().ok()) { return v; }
    let avail_kib = std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.lines().find(|l| l.starts_with("MemAvailable:")).and_then(|l| l.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()))).unwrap_or(0);
    (avail_kib * 1024 / 3).max(256 * 1024 * 1024)
}

fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("cannot stat '{}': {}", path, e))?;
    if !meta.is_file() {
        return Err(format!("'{}' is not a regular file", path));
    }
    let limit = max_file_bytes();
    if meta.len() > limit {
        return Err(format!("'{}' is {} bytes, over the {} byte bound derived from this machine's available memory (the readers parse the whole file; a streaming reader is an open edit; OZONE_3D_MAX_FILE_BYTES overrides)", path, meta.len(), limit));
    }
    std::fs::read(path).map_err(|e| format!("cannot read '{}': {}", path, e))
}

fn bbox3d(mn: V3, mx: V3) -> BoundingBox3D {
    BoundingBox3D {
        min: mn,
        max: mx,
        center: [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5],
        size: [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]],
    }
}

fn m4_to_transform(m: &M4) -> Transform4x4 {
    Transform4x4 { matrix: *m }
}

pub fn mesh_info(mesh: &Mesh, mesh_id: u64) -> MeshInfo {
    let m = readers::metrics(mesh);
    let mut absent: Vec<String> = mesh.absent.clone();
    if m.from_hint_only {
        absent.push("edge/face counts, surface area, volume and manifold status absent: vertex data was not readable (counts and bounds are the file's declared accessor values)".to_string());
    }
    if m.volume.is_none() && !m.from_hint_only {
        absent.push(if !m.closed {
            "volume absent: mesh is not closed (boundary or non-manifold edges present)".to_string()
        } else {
            "volume absent: closed but face winding is inconsistent".to_string()
        });
    }
    if m.invalid_faces > 0 {
        absent.push(format!("{} face(s) skipped: fewer than 3 vertices or an out-of-range index", m.invalid_faces));
    }
    if !mesh.has_normals {
        absent.push("no normals in the file; none were synthesized".to_string());
    }
    MeshInfo {
        mesh_id,
        name: mesh.name.clone(),
        vertex_count: m.vertex_count as u32,
        edge_count: m.edge_count as u32,
        face_count: m.face_count as u32,
        loop_count: m.loop_count as u32,
        has_uvs: mesh.has_uvs,
        uv_layer_count: if mesh.has_uvs { 1 } else { 0 },
        has_normals: mesh.has_normals,
        is_manifold: m.closed,
        has_non_manifold_edges: m.nonmanifold_edges > 0,
        polygon_type: match m.polygon {
            "triangles" => PolygonType::Triangles,
            "quads" => PolygonType::Quads,
            "ngons" => PolygonType::NGons,
            _ => PolygonType::Mixed,
        },
        bounding_box: m.aabb.map(|(a, b)| bbox3d(a, b)).unwrap_or_default(),
        surface_area: m.surface_area.unwrap_or(0.0),
        volume: m.volume,
        metrics_absent: absent,
        ..Default::default()
    }
}

fn object_from(
    id: u64,
    name: String,
    parent: Option<u64>,
    world: &M4,
    local: &M4,
    mesh_id: Option<u64>,
    world_aabb: Option<(V3, V3)>,
    object_type: ObjectType,
) -> ObjectInfo {
    let (loc, scale, euler) = readers::decompose(local);
    let mut custom = HashMap::new();
    custom.insert("local_matrix".to_string(), serde_json::json!(local));
    custom.insert("matrix_convention".to_string(), serde_json::json!("row-major, column-vector (p' = M p), translation in column 3"));
    ObjectInfo {
        object_id: id,
        name,
        object_type,
        parent_id: parent,
        data_id: mesh_id,
        // `transform` is the WORLD matrix; `location/rotation_euler/scale` decompose the LOCAL one.
        transform: m4_to_transform(world),
        location: loc,
        rotation_euler: euler,
        scale,
        dimensions: world_aabb.map(|(a, b)| [b[0] - a[0], b[1] - a[1], b[2] - a[2]]).unwrap_or([0.0; 3]),
        world_bbox: world_aabb.map(|(a, b)| bbox3d(a, b)),
        visible: true,
        custom_properties: custom,
        ..Default::default()
    }
}

fn finish(mut res: ThreeDAnalysisResult, objs: &[ObjectInfo]) -> ThreeDAnalysisResult {
    for o in objs {
        if let Some(b) = &o.world_bbox {
            res.bounding_boxes.insert(o.name.clone(), b.clone());
        }
    }
    res
}

/// AnalyzeScene: real readers for GLTF/GLB/OBJ/STL/PLY/Procedural; every other
/// source is an honest error (no placeholder analysis is returned).
/// Armatures and bones of a rigged file: glTF skins (joint world positions) or a BVH hierarchy (rest pose from the offsets). A bone's tail
/// is stated only where the file states one (a single child, or a BVH end site).
pub fn analyze_rig(analysis_id: u64, path: &str, wanted: Option<&str>) -> Result<ThreeDAnalysisResult, String> {
    let mut res = ThreeDAnalysisResult { analysis_id, source_path: Some(path.to_string()), ..Default::default() };
    let lower = path.to_lowercase();
    let dist = |a: [f64; 3], b: [f64; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    // (name, joints) per armature; a joint = (name, parent index, head, stated end)
    type Joint = (String, Option<usize>, [f64; 3], Option<[f64; 3]>, Option<M4>);
    let mut rigs: Vec<(String, Vec<Joint>)> = Vec::new();
    if lower.ends_with(".bvh") {
        let text = String::from_utf8_lossy(&read_file(path)?).into_owned();
        let b = crate::bvh::read(&text).map_err(|e| format!("{path}: {e}"))?;
        res.source_format = "BVH".into();
        let v3 = |v: &serde_json::Value| -> [f64; 3] { [v[0].as_f64().unwrap_or(0.0), v[1].as_f64().unwrap_or(0.0), v[2].as_f64().unwrap_or(0.0)] };
        let mut joints: Vec<Joint> = Vec::new();
        for j in b["joints"].as_array().into_iter().flatten() {
            let parent = j["parent"].as_u64().map(|x| x as usize);
            let base = parent.and_then(|p| joints.get(p)).map(|p| p.2).unwrap_or([0.0; 3]);
            let o = v3(&j["offset"]);
            let head = [base[0] + o[0], base[1] + o[1], base[2] + o[2]];
            let end = j["end_sites"].as_array().and_then(|e| e.first()).map(|e| { let e = v3(e); [head[0] + e[0], head[1] + e[1], head[2] + e[2]] });
            joints.push((j["name"].as_str().unwrap_or("").to_string(), parent, head, end, None));
        }
        let frames = b["frames"].as_u64().unwrap_or(0);
        let channels = b["series"].as_array().map_or(0, |a| a.len());
        res.actions.push(ActionInfo { action_id: 1, name: "motion".into(), fcurve_count: channels as u32, frame_range: (0.0, frames.saturating_sub(1) as f32), id_root: "ARMATURE".into(), ..Default::default() });
        res.processing_notes.push(format!("BVH: {frames} frames, frame time {:?} s; positions in file units; every channel value is in bvh_motion", b["frame_time_s"].as_f64()));
        res.bvh_motion = Some(b);
        rigs.push(("skeleton".into(), joints));
    } else {
        let bytes = read_file(path)?;
        let dir = std::path::Path::new(path).parent().map(|p| p.to_path_buf());
        let sc: GScene = readers::parse_gltf(&bytes, dir.as_deref())?;
        res.source_format = if bytes.starts_with(b"glTF") { "GLB".into() } else { "GLTF".into() };
        res.unit_system = LengthUnit::Meters;
        res.up_axis = Axis::Y;
        for (name, nodes) in &sc.skins {
            let index: std::collections::HashMap<usize, usize> = nodes.iter().enumerate().map(|(i, &n)| (n, i)).collect();
            let joints = nodes.iter().map(|&n| {
                // the parent joint is the nearest ancestor node that belongs to this skin
                let mut p = sc.nodes[n].parent;
                while let Some(x) = p { if index.contains_key(&x) { break; } p = sc.nodes[x].parent; }
                let w = sc.nodes[n].world;
                (sc.nodes[n].name.clone(), p.map(|x| index[&x]), [w[0][3], w[1][3], w[2][3]], None, Some(w))
            }).collect();
            rigs.push((name.clone(), joints));
        }
        if rigs.is_empty() { return Err(format!("{path}: the file declares no skin, so it has no armature")); }
        res.processing_notes.push("glTF joints: head = the node's world position; skin weights are not extracted".to_string());
    }
    let mut next = 1u64;
    for (name, joints) in rigs.into_iter().filter(|r| wanted.is_none_or(|w| r.0 == w)) {
        let ids: Vec<u64> = (0..joints.len() as u64).map(|i| next + i).collect();
        next += joints.len() as u64;
        for (i, (bone, parent, head, end, world)) in joints.iter().enumerate() {
            let children: Vec<usize> = joints.iter().enumerate().filter(|(_, c)| c.1 == Some(i)).map(|(k, _)| k).collect();
            let tail = match children[..] { [only] => Some(joints[only].2), [] => *end, _ => None };
            res.bones.push(BoneInfo { bone_id: ids[i], name: bone.clone(), parent_bone_id: parent.map(|p| ids[p]), children_ids: children.iter().map(|&c| ids[c]).collect(),
                head: *head, tail, roll_rad: None, length: tail.map(|t| dist(*head, t)), is_deform: true, use_connect: false,
                bone_matrix: world.map(|matrix| Transform4x4 { matrix }).unwrap_or_default(), ..Default::default() });
        }
        res.armatures.push(ArmatureInfo { armature_id: res.armatures.len() as u64 + 1, name, bone_count: ids.len() as u32, bone_ids: ids, ..Default::default() });
    }
    if res.armatures.is_empty() { return Err(format!("{path}: no armature named {:?}", wanted.unwrap_or(""))); }
    Ok(res)
}

/// The animations of a glTF file (target channels and key times; key values are not read), one action per animation.
pub fn analyze_animation(analysis_id: u64, path: &str, wanted: Option<&str>) -> Result<ThreeDAnalysisResult, String> {
    let bytes = read_file(path)?;
    let dir = std::path::Path::new(path).parent().map(|p| p.to_path_buf());
    let sc: GScene = readers::parse_gltf(&bytes, dir.as_deref())?;
    let mut res = ThreeDAnalysisResult { analysis_id, source_path: Some(path.to_string()), source_format: if bytes.starts_with(b"glTF") { "GLB".into() } else { "GLTF".into() }, ..Default::default() };
    for (a, (name, channels)) in sc.animations.iter().enumerate() {
        if wanted.is_some_and(|w| w != name) { continue; }
        let times = sc.animation_key_times.get(a);
        res.gltf_animations.push(serde_json::json!({ "name": name, "channels": channels.iter().enumerate().map(|(c, (n, p))| serde_json::json!({ "object": sc.nodes.get(*n).map(|x| x.name.clone()), "object_id": *n as u64 + 1, "path": p, "key_times_s": times.and_then(|t| t.get(c)) })).collect::<Vec<_>>() }));
    }
    if res.gltf_animations.is_empty() { return Err(format!("{path}: no animation{}", wanted.map(|w| format!(" named '{w}'")).unwrap_or_default())); }
    res.processing_notes.push("glTF animation times are seconds (no frame rate is defined); key values and interpolation are not extracted".to_string());
    Ok(res)
}

pub fn analyze_scene(
    analysis_id: u64,
    data: &SceneDataSource,
    extract_materials: bool,
    extract_animation: bool,
) -> Result<ThreeDAnalysisResult, String> {
    let mut res = ThreeDAnalysisResult { analysis_id, ..Default::default() };
    match data {
        SceneDataSource::GLTF { file_path, .. } | SceneDataSource::GLB { file_path } => {
            let bytes = read_file(file_path)?;
            let dir = std::path::Path::new(file_path).parent().map(|p| p.to_path_buf());
            let sc: GScene = readers::parse_gltf(&bytes, dir.as_deref())?;
            res.source_format = if bytes.starts_with(b"glTF") { "GLB".into() } else { "GLTF".into() };
            res.source_path = Some(file_path.clone());
            res.up_axis = Axis::Y;
            res.unit_system = LengthUnit::Meters;
            res.processing_notes.push("up axis Y and unit metres are defined by the glTF 2.0 specification".to_string());
            res.processing_notes.push("scene frame range and fps are not defined by glTF scenes: left 0 (absent)".to_string());
            res.processing_notes.extend(sc.notes.iter().cloned());
            if let Some(g) = &sc.generator {
                res.processing_notes.push(format!("asset.generator: {}", g));
            }
            // meshes
            for (mi, mesh) in sc.meshes.iter().enumerate() {
                res.meshes.push(mesh_info(mesh, (mi + 1) as u64));
            }
            // objects (one per node)
            let mut objs: Vec<ObjectInfo> = Vec::new();
            // metrics once per mesh (instances share it)
            let mesh_boxes: Vec<Option<(V3, V3)>> = sc.meshes.iter().map(|m| readers::metrics(m).aabb).collect();
            for (ni, n) in sc.nodes.iter().enumerate() {
                let aabb = n.mesh.and_then(|mi| mesh_boxes[mi].map(|bb| readers::aabb_transform(&n.world, bb)));
                let ot = if n.mesh.is_some() { ObjectType::Mesh } else if n.camera { ObjectType::Camera } else { ObjectType::Empty };
                let mut o = object_from(
                    (ni + 1) as u64,
                    n.name.clone(),
                    n.parent.map(|p| (p + 1) as u64),
                    &n.world,
                    &n.local,
                    n.mesh.map(|m| (m + 1) as u64),
                    aabb,
                    ot,
                );
                o.children_ids = n.children.iter().map(|c| (*c + 1) as u64).collect();
                objs.push(o);
            }
            res.scenes.push(SceneInfo { scene_id: 1, name: sc.scene_name.clone(), ..Default::default() });
            if extract_materials {
                for (i, name) in sc.material_names.iter().enumerate() {
                    res.materials.push(MaterialInfo { material_id: (i + 1) as u64, name: name.clone(), ..Default::default() });
                }
                if !sc.material_names.is_empty() {
                    res.processing_notes.push("materials: names only; parameter values (roughness, metallic, textures) were not extracted".to_string());
                }
            }
            // object ids are node index + 1 (see above)
            if extract_animation && sc.animation_count > 0 {
                res.gltf_animations = sc.animations.iter().enumerate().map(|(a, (name, ch))| serde_json::json!({ "name": name, "channels": ch.iter().enumerate().map(|(c, (n, path))| serde_json::json!({ "object_id": *n as u64 + 1, "path": path, "key_times_s": sc.animation_key_times.get(a).and_then(|x| x.get(c)).cloned().unwrap_or_default() })).collect::<Vec<_>>() })).collect();
                res.processing_notes.push(format!("{} animation(s): target channels and key TIMES (seconds) are read; key values and interpolation are not", sc.animation_count));
            }
            if sc.skin_count > 0 {
                res.gltf_skins = sc.skinned.iter().map(|&(mesh_node, s)| serde_json::json!({ "object_id": mesh_node as u64 + 1, "skin": sc.skins[s].0, "joint_object_ids": sc.skins[s].1.iter().map(|j| *j as u64 + 1).collect::<Vec<_>>() })).collect();
                res.processing_notes.push(format!("{} skin(s): mesh → joint bindings are read; armature rest data and weights are not extracted by this reader", sc.skin_count));
            }
            if sc.camera_count > 0 {
                res.processing_notes.push(format!("{} camera definition(s) declared; camera parameters not extracted", sc.camera_count));
            }
            // UV sets and morph targets (2026-12-03): one UVMapInfo per declared set of a mesh; one shape key per morph target, listed on every object that uses the mesh
            let mut keys_of_mesh: Vec<Vec<u64>> = vec![Vec::new(); sc.meshes.len()];
            for (mi, mesh) in sc.meshes.iter().enumerate() {
                for (layer, set) in mesh.uv_sets.iter().enumerate() {
                    res.uv_maps.push(UVMapInfo { uv_id: res.uv_maps.len() as u64 + 1, name: set.clone(), mesh_id: (mi + 1) as u64, layer_index: layer as u32, is_active_render: false, is_active: false });
                }
                for (name, weight, vertices) in &mesh.morph_targets {
                    let id = res.shape_keys.len() as u64 + 1;
                    res.shape_keys.push(ShapeKeyInfo { shapekey_id: id, name: name.clone(), value: *weight as f32, vertex_count: *vertices as u32, ..Default::default() });
                    keys_of_mesh[mi].push(id);
                }
            }
            for (ni, n) in sc.nodes.iter().enumerate() {
                if let (Some(mi), Some(o)) = (n.mesh, objs.get_mut(ni)) { o.shape_key_ids = keys_of_mesh.get(mi).cloned().unwrap_or_default(); }
            }
            res.objects = objs.clone();
            Ok(finish(res, &objs))
        }
        SceneDataSource::OBJ { file_path, .. } => {
            let text = String::from_utf8_lossy(&read_file(file_path)?).to_string();
            let meshes = readers::parse_obj(&text)?;
            res.source_format = "OBJ".into();
            res.source_path = Some(file_path.clone());
            raw_mesh_scene(&mut res, meshes, "OBJ");
            let objs = res.objects.clone();
            Ok(finish(res, &objs))
        }
        SceneDataSource::STL { file_path, unit } => {
            let mesh = readers::parse_stl(&read_file(file_path)?)?;
            res.source_format = "STL".into();
            res.source_path = Some(file_path.clone());
            res.unit_system = unit.clone();
            raw_mesh_scene(&mut res, vec![mesh], "STL");
            let objs = res.objects.clone();
            Ok(finish(res, &objs))
        }
        SceneDataSource::PLY { file_path } => {
            let mesh = readers::parse_ply(&read_file(file_path)?)?;
            res.source_format = "PLY".into();
            res.source_path = Some(file_path.clone());
            raw_mesh_scene(&mut res, vec![mesh], "PLY");
            let objs = res.objects.clone();
            Ok(finish(res, &objs))
        }
        SceneDataSource::Procedural { nodes } => {
            res.source_format = "Procedural".into();
            res.up_axis = Axis::Z;
            res.processing_notes.push("up axis not stated by procedural input: Z assumed".to_string());
            let mut objs = Vec::new();
            for (i, n) in nodes.iter().enumerate() {
                let aabb = n
                    .parameters
                    .get("bounding_box")
                    .and_then(|b| {
                        let mn = b.get("min")?.as_array()?;
                        let mx = b.get("max")?.as_array()?;
                        let g = |a: &Vec<serde_json::Value>| -> Option<V3> { Some([a.get(0)?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?]) };
                        Some((g(mn)?, g(mx)?))
                    })
                    .map(|bb| readers::aabb_transform(&n.transform.matrix, bb));
                if aabb.is_none() {
                    res.processing_notes.push(format!("node '{}': no parameters.bounding_box, extent absent", n.name));
                }
                let ot = match n.node_type.to_lowercase().as_str() {
                    "mesh" => ObjectType::Mesh,
                    "light" => ObjectType::Light,
                    "camera" => ObjectType::Camera,
                    _ => ObjectType::Empty,
                };
                objs.push(object_from((i + 1) as u64, n.name.clone(), None, &n.transform.matrix, &n.transform.matrix, None, aabb, ot));
            }
            res.objects = objs.clone();
            Ok(finish(res, &objs))
        }
        SceneDataSource::URDF { .. } | SceneDataSource::MJCF { .. } | SceneDataSource::SDF { .. } | SceneDataSource::World { .. } => Err(
            "URDF/MJCF/SDF/world robot descriptions are owned by the kinematics modality (121); use its ImportURDF/ImportMJCF actions".to_string(),
        ),
        other => {
            let name = serde_json::to_value(other)
                .ok()
                .and_then(|v| v.as_object().and_then(|o| o.keys().next().cloned()))
                .unwrap_or_else(|| "unknown".to_string());
            Err(format!(
                "no reader for source '{}' in this pipeline (supported: GLTF, GLB, OBJ, STL, PLY, Procedural); nothing was fabricated",
                name
            ))
        }
    }
}

fn raw_mesh_scene(res: &mut ThreeDAnalysisResult, meshes: Vec<Mesh>, fmt: &str) {
    res.up_axis = Axis::Z;
    res.processing_notes.push(format!("{} does not define an up axis: Z assumed (CAD convention), not read from the file", fmt));
    if fmt != "STL" {
        res.processing_notes.push(format!("{} does not define a length unit: unit_system left at its default and NOT asserted", fmt));
    }
    res.processing_notes.push("scene frame range and fps are not defined by this format: left 0 (absent)".to_string());
    let mut objs = Vec::new();
    for (i, mesh) in meshes.iter().enumerate() {
        let info = mesh_info(mesh, (i + 1) as u64);
        let aabb = readers::metrics(mesh).aabb;
        objs.push(object_from((i + 1) as u64, mesh.name.clone(), None, &readers::IDENTITY, &readers::IDENTITY, Some((i + 1) as u64), aabb, ObjectType::Mesh));
        res.meshes.push(info);
    }
    res.scenes.push(SceneInfo { scene_id: 1, name: fmt.to_lowercase(), ..Default::default() });
    res.objects = objs;
}

/// AnalyzeMesh: FromFile (obj/stl/ply/glTF by extension or magic) and RawArrays.
pub fn analyze_mesh(analysis_id: u64, data: &MeshDataSource) -> Result<ThreeDAnalysisResult, String> {
    let mut res = ThreeDAnalysisResult { analysis_id, ..Default::default() };
    let meshes: Vec<Mesh> = match data {
        MeshDataSource::RawArrays { vertices, faces, normals, uvs } => {
            let mesh = Mesh {
                name: "raw_mesh".to_string(),
                positions: vertices.iter().map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]).collect(),
                faces: faces.iter().map(|f| vec![f[0], f[1], f[2]]).collect(),
                has_normals: normals.is_some(),
                has_uvs: uvs.is_some(),
                uv_count: if uvs.is_some() { 1 } else { 0 },
                ..Default::default()
            };
            res.source_format = "RawArrays".into();
            vec![mesh]
        }
        MeshDataSource::FromFile { file_path, object_name } => {
            let bytes = read_file(file_path)?;
            let lower = file_path.to_lowercase();
            let mut ms: Vec<Mesh> = if lower.ends_with(".obj") {
                res.source_format = "OBJ".into();
                readers::parse_obj(&String::from_utf8_lossy(&bytes))?
            } else if lower.ends_with(".stl") {
                res.source_format = "STL".into();
                vec![readers::parse_stl(&bytes)?]
            } else if lower.ends_with(".ply") {
                res.source_format = "PLY".into();
                vec![readers::parse_ply(&bytes)?]
            } else if lower.ends_with(".gltf") || lower.ends_with(".glb") {
                res.source_format = "glTF".into();
                let dir = std::path::Path::new(file_path).parent().map(|p| p.to_path_buf());
                readers::parse_gltf(&bytes, dir.as_deref())?.meshes
            } else {
                return Err(format!("no mesh reader for '{}' (supported: .obj .stl .ply .gltf .glb)", file_path));
            };
            if let Some(name) = object_name {
                ms.retain(|m| &m.name == name);
                if ms.is_empty() {
                    return Err(format!("no mesh named '{}' in '{}'", name, file_path));
                }
            }
            res.source_path = Some(file_path.clone());
            ms
        }
        MeshDataSource::FromGraph { .. } => {
            return Err("MeshDataSource::FromGraph is not supported by AnalyzeMesh: graph meshes carry metrics already (use GetGraph)".to_string());
        }
    };
    for (i, m) in meshes.iter().enumerate() {
        res.meshes.push(mesh_info(m, (i + 1) as u64));
    }
    Ok(res)
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH-LEVEL SPATIAL (replaces the LLM inference)
// ─────────────────────────────────────────────────────────────────────────────

/// World-space boxes of the graph's Object nodes. Nodes without a box are
/// counted in the returned skip list, never given a guessed one.
pub fn graph_items(graph: &ThreeDGraph) -> (Vec<Item>, Vec<String>) {
    let mut items = Vec::new();
    let mut skipped = Vec::new();
    for n in graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::Object)) {
        match &n.bounding_box {
            Some(b) => items.push(Item { id: n.node_id, name: n.content.clone(), min: b.min, max: b.max }),
            None => skipped.push(format!("node {} has no world bounding box (extent unknown)", n.node_id)),
        }
    }
    (items, skipped)
}

pub fn edge_type_for(kind: &str) -> ThreeDEdgeType {
    match kind {
        "Above" => ThreeDEdgeType::Above,
        "Below" => ThreeDEdgeType::Below,
        "LeftOf" => ThreeDEdgeType::LeftOf,
        "RightOf" => ThreeDEdgeType::RightOf,
        "InFrontOf" => ThreeDEdgeType::InFrontOf,
        "Behind" => ThreeDEdgeType::Behind,
        "Intersects" => ThreeDEdgeType::Intersects,
        "Supports" => ThreeDEdgeType::Supports,
        _ => ThreeDEdgeType::NearTo,
    }
}

pub fn up_name(a: &Axis) -> &'static str {
    match a {
        Axis::X => "X",
        Axis::Y => "Y",
        Axis::Z => "Z",
    }
}

/// Geometric relations for a graph. `method`: BoundingBox | CenterOfMass; the
/// mesh-based methods (ConvexHull, MeshDistance) need vertex data the graph
/// does not carry, so they are REFUSED rather than approximated.
pub fn relations_for_graph(
    graph: &ThreeDGraph,
    up: &Axis,
    method: &SpatialMethod,
) -> Result<(Vec<(u64, u64, ThreeDEdgeType, serde_json::Value)>, Vec<String>), String> {
    let m = match method {
        SpatialMethod::BoundingBox => Method::BoundingBox,
        SpatialMethod::CenterOfMass => Method::CenterOfMass,
        SpatialMethod::ConvexHull | SpatialMethod::MeshDistance => {
            return Err("SpatialMethod ConvexHull/MeshDistance need vertex data that the graph does not store; use BoundingBox or CenterOfMass".to_string())
        }
    };
    let (items, skipped) = graph_items(graph);
    let mut notes = skipped;
    if items.len() < 2 {
        notes.push("fewer than two objects with a bounding box: no relations".to_string());
        return Ok((Vec::new(), notes));
    }
    // scale-aware tolerances
    let mut diag = 0.0f64;
    for it in &items {
        let d = ((it.max[0] - it.min[0]).powi(2) + (it.max[1] - it.min[1]).powi(2) + (it.max[2] - it.min[2]).powi(2)).sqrt();
        diag = diag.max(d);
    }
    let eps = (diag * 1e-6).max(1e-9);
    let near = (diag * 0.5).max(eps);
    let upi = spatial::up_index(up_name(up));
    let (rels, n2) = spatial::compute_relations(&items, upi, m, eps, near, 5000);
    notes.extend(n2);
    let conv = match upi {
        2 => "up=Z, right=+X, front=-Y",
        1 => "up=Y, right=+X, front=+Z",
        _ => "up=X, right=+X; front/behind and left/right not defined",
    };
    let out = rels
        .into_iter()
        .map(|r| {
            let props = serde_json::json!({
                "confidence": "derived",
                "method": format!("{:?}", method),
                "convention": conv,
                "gap": r.gap,
                "overlap_volume": r.overlap_volume,
            });
            (r.a, r.b, edge_type_for(r.kind), props)
        })
        .collect();
    Ok((out, notes))
}

/// BuildSpatialIndex: a real BVH over object boxes. Octree/KDTree are not
/// built (honest refusal); persisted next to the graph file.
pub fn build_index(graph: &ThreeDGraph, index_type: &SpatialIndexType) -> Result<(serde_json::Value, Vec<String>), String> {
    match index_type {
        SpatialIndexType::BVH => {}
        SpatialIndexType::Octree | SpatialIndexType::KDTree => {
            return Err("only the BVH index is implemented; Octree/KDTree were not built (nothing was faked)".to_string())
        }
    }
    let (items, skipped) = graph_items(graph);
    if items.is_empty() {
        return Err("no object has a bounding box: a spatial index over nothing was not built".to_string());
    }
    let bvh = spatial::build_bvh(&items, 4);
    Ok((bvh.to_json(&items, 2000), skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_arrays_metrics_are_computed_not_defaulted() {
        let d = MeshDataSource::RawArrays {
            vertices: vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
            faces: vec![[0, 1, 2]],
            normals: None,
            uvs: None,
        };
        let r = analyze_mesh(1, &d).unwrap();
        let m = &r.meshes[0];
        assert_eq!(m.vertex_count, 3);
        assert_eq!(m.edge_count, 3);
        assert!((m.surface_area - 2.0).abs() < 1e-9);
        assert!(m.volume.is_none());
        assert!(!m.metrics_absent.is_empty()); // open mesh: volume absent with a reason; no normals
    }

    #[test]
    fn unsupported_scene_source_is_an_error_not_a_canned_result() {
        let e = analyze_scene(1, &SceneDataSource::FBX { file_path: "x.fbx".into() }, false, false).unwrap_err();
        assert!(e.contains("FBX") && e.contains("nothing was fabricated"));
        let e2 = analyze_scene(1, &SceneDataSource::URDF { file_path: "r.urdf".into(), mesh_dir: None }, false, false).unwrap_err();
        assert!(e2.contains("kinematics"));
    }

    #[test]
    fn procedural_node_without_box_has_no_extent() {
        let n = ProceduralNode { node_type: "mesh".into(), name: "a".into(), transform: Transform4x4::default(), parameters: HashMap::new() };
        let r = analyze_scene(1, &SceneDataSource::Procedural { nodes: vec![n] }, false, false).unwrap();
        assert!(r.objects[0].world_bbox.is_none());
        assert!(r.processing_notes.iter().any(|x| x.contains("extent absent")));
        assert_eq!(r.fps, 0.0);
        assert_eq!(r.frame_end, 0);
    }

    #[test]
    fn procedural_box_is_transformed_to_world() {
        let mut params = HashMap::new();
        params.insert("bounding_box".to_string(), serde_json::json!({"min": [0, 0, 0], "max": [1, 1, 1]}));
        let mut t = Transform4x4::default();
        t.matrix[0][3] = 10.0;
        let n = ProceduralNode { node_type: "mesh".into(), name: "a".into(), transform: t, parameters: params };
        let r = analyze_scene(1, &SceneDataSource::Procedural { nodes: vec![n] }, false, false).unwrap();
        let b = r.objects[0].world_bbox.clone().unwrap();
        assert_eq!(b.min[0], 10.0);
        assert_eq!(b.max[0], 11.0);
    }

    #[test]
    fn mesh_based_spatial_methods_are_refused() {
        let g = ThreeDGraph {
            graph_id: 1, project_id: 1, source_description: String::new(), nodes: vec![], edges: vec![], root_node_id: 0,
            up_axis: Some("Z".into()), state: GraphStateType::Created, state_history: vec![], created_at: String::new(),
            updated_at: String::new(), version: 1, version_notes: vec![], zero_shot_relations: vec![], zero_shot_rejected: vec![],
        };
        assert!(relations_for_graph(&g, &Axis::Z, &SpatialMethod::ConvexHull).is_err());
        assert!(build_index(&g, &SpatialIndexType::Octree).is_err());
        assert!(build_index(&g, &SpatialIndexType::BVH).is_err()); // no boxes: nothing built
    }
}
