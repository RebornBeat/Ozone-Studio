//! StudyMesh — the 3D modality's measurements of what modeling guides teach a person to check (operator 2026-11-18: look up beginner-to-expert guides, capture what they
//! teach, expand the modality, test it). Everything is computed from the vertices and faces; nothing is guessed.
//!
//! Sources (web, 2026-11-18): CG Cookie "the art of good topology", Squeaky Clean Topology in Blender (O'Reilly), FlippedNormals 3D dictionary, Ray's Blender retopology lesson,
//! Cursa "why clean quads matter" — they agree on: clean topology = evenly spaced quads following the form; avoid n-gons (or convert before UV unwrapping); poles (vertices
//! with valence other than 4 on quad meshes) are placed deliberately; normals must be consistent; printing needs watertight/manifold meshes. The guides said little about
//! polygon budgets, silhouette and proportions, so those are measured generically (bounding-box proportions, symmetry) and the budgets are NOT judged.
//!
//! guide concept -> measurement:
//!   quads vs tris vs n-gons                 -> face-type shares (+ n-gon count)
//!   poles / edge-flow regularity            -> vertex valence histogram; pole share against the regular valence (4 for quad meshes, 6 for tri meshes), interior vertices only
//!   evenly spaced / even density            -> edge-length mean and coefficient of variation (std / mean)
//!   element quality                         -> tri: mean minimum angle + share under 15 degrees; quad: mean deviation from 90 degrees
//!   degenerate geometry                     -> zero-area face count
//!   symmetry (modelling half, mirroring)    -> per-axis share of vertices with a mirror partner across the bounding-box centre plane
//!   proportions                             -> bounding-box dimensions, sorted ratios, longest axis
//!   watertight / manifold / normals         -> from readers::metrics: closed, oriented (consistent winding), boundary + non-manifold edges, volume
//!   UV unwrapping (distortion, density, seams)  -> [ADDED in the review pass; OBJ only: the reader now keeps UV coordinates] per-triangle UV/3D area ratio = TEXEL DENSITY (mean + coefficient of variation: uniform density = low CV),
//!                                                  STRETCH = ratio of the singular values of the 2-D UV->surface Jacobian (1 = conformal/undistorted), FLIPPED triangles (UV winding opposite to the dominant one), share outside the 0-1 square
//! NOT computed: edge flow along features (needs curvature), UV OVERLAP and seam placement, silhouette, polycount budgets; UVs from glTF / PLY (their readers do not keep UV coordinates yet).

use crate::readers::{self, Mesh};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UvStudy {
    pub faces_with_uv: usize,
    pub faces_without_uv: usize,
    /// UV area / surface area per triangle: mean and coefficient of variation (std / mean)
    pub texel_density_mean: f64,
    pub texel_density_cv: f64,
    /// sigma_max / sigma_min of the UV->surface Jacobian per triangle: mean and max (1 = no distortion)
    pub stretch_mean: f64,
    pub stretch_max: f64,
    pub flipped_share: f64,
    pub out_of_unit_square_share: f64,
    pub uv_area_total: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WeldedTopology {
    pub vertices: usize,
    /// vertices removed by welding (positions shared by several stored vertices: UV / normal seams, hard edges)
    pub seam_vertices_merged: usize,
    pub boundary_edges: usize,
    pub nonmanifold_edges: usize,
    pub closed: bool,
    pub oriented: bool,
    pub volume: Option<f64>,
}

/// Weld vertices by position (tolerance 1e-6 of the bounding-box diagonal) and return the welded mesh.
fn weld(mesh: &Mesh) -> Mesh {
    let p = &mesh.positions;
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for v in p { for a in 0..3 { lo[a] = lo[a].min(v[a]); hi[a] = hi[a].max(v[a]); } }
    let diag = if p.is_empty() { 1.0 } else { len([hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]).max(1e-12) };
    let tol = (diag * 1e-6).max(1e-12);
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut out = Mesh { name: mesh.name.clone(), ..Default::default() };
    let mut remap = vec![0u32; p.len()];
    for (i, v) in p.iter().enumerate() {
        let k = ((v[0] / tol).round() as i64, (v[1] / tol).round() as i64, (v[2] / tol).round() as i64);
        let id = *map.entry(k).or_insert_with(|| { out.positions.push(*v); (out.positions.len() - 1) as u32 });
        remap[i] = id;
    }
    for f in &mesh.faces {
        if f.iter().any(|&i| (i as usize) >= p.len()) { continue; }
        let mut nf: Vec<u32> = Vec::with_capacity(f.len());
        for &i in f { let r = remap[i as usize]; if nf.last() != Some(&r) { nf.push(r); } }
        if nf.len() > 1 && nf.first() == nf.last() { nf.pop(); }
        if nf.len() >= 3 { out.faces.push(nf); }
    }
    out
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeshStudyResult {
    /// true when the node's WORLD transform was applied (glTF scenes): dimensions are in scene units, not the mesh's local units (the real Khronos Duck measured 165.5 wide in local
    /// space and 1.655 in the scene)
    #[serde(default)]
    pub world_space: bool,
    /// how many scene nodes instance this mesh (only the first instance is studied)
    #[serde(default)]
    pub instances: usize,
    pub uv: Option<UvStudy>,
    /// topology AFTER welding vertices that share a position (REAL-DATA ADDITION: glTF splits vertices at UV / normal seams, so the real Khronos Duck read as OPEN with 576 boundary edges although Blender
    /// confirms 0 after merging doubles; the as-stored fields above are kept unchanged)
    #[serde(default)]
    pub welded: Option<WeldedTopology>,
    pub name: String,
    pub vertices: usize,
    pub faces: usize,
    pub tri_share: f64,
    pub quad_share: f64,
    pub ngon_share: f64,
    pub ngon_count: usize,
    pub degenerate_faces: usize,
    /// valence -> vertex count, interior vertices only (every incident edge has two faces)
    pub valence_histogram: Vec<(usize, usize)>,
    pub regular_valence: usize,
    pub pole_share: f64,
    pub edge_length_mean: f64,
    pub edge_length_cv: f64,
    pub tri_min_angle_mean_deg: Option<f64>,
    /// share of triangles whose SMALLEST angle is under 15 degrees (the cut-off of this measure)
    pub tri_skinny_share: Option<f64>,
    pub quad_angle_dev_mean_deg: Option<f64>,
    /// symmetry share about the bounding-box centre plane for x, y, z
    pub symmetry: [f64; 3],
    pub dimensions: [f64; 3],
    pub longest_axis: char,
    /// dimensions sorted largest-first, divided by the largest
    pub proportion_ratios: [f64; 3],
    pub closed: bool,
    pub oriented: bool,
    pub boundary_edges: usize,
    pub nonmanifold_edges: usize,
    pub volume: Option<f64>,
    /// 2026-11-25 (ported from the removed trimesh path; EDITED; compiles 2026-12-14): total surface area (fan triangulation of every face), Euler characteristic V − E + F of the
    /// WELDED mesh, connected components (bodies) over shared welded vertices, genus per closed single-body mesh = (2 − χ) / 2 (None otherwise — stated)
    pub surface_area: f64,
    pub euler_number: Option<i64>,
    pub components: Option<usize>,
    pub genus: Option<i64>,
    /// 2026-11-25: native convex hull volume and volume / hull volume (closed meshes only; trimesh's field)
    pub convex_hull_volume: Option<f64>,
    pub convex_hull_volume_ratio: Option<f64>,
    pub not_computed: Vec<String>,
}

type V3 = [f64; 3];
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn len(a: V3) -> f64 { dot(a, a).sqrt() }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn angle_deg(a: V3, b: V3) -> f64 {
    let d = (len(a) * len(b)).max(1e-300);
    (dot(a, b) / d).clamp(-1.0, 1.0).acos().to_degrees()
}

fn uv_study(mesh: &Mesh) -> Option<UvStudy> {
    if mesh.uv_coords.is_empty() || mesh.face_uvs.len() != mesh.faces.len() { return None; }
    let p = &mesh.positions;
    let (mut with, mut without) = (0usize, 0usize);
    let (mut dens, mut stretch): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    let mut signed: Vec<f64> = vec![];
    let (mut out_faces, mut uv_area) = (0usize, 0f64);
    for (fi, f) in mesh.faces.iter().enumerate() {
        let fu = &mesh.face_uvs[fi];
        if fu.len() != f.len() || f.len() < 3 || fu.iter().any(|&i| (i as usize) >= mesh.uv_coords.len()) || f.iter().any(|&i| (i as usize) >= p.len()) { without += 1; continue; }
        with += 1;
        if fu.iter().any(|&i| { let c = mesh.uv_coords[i as usize]; !(0.0..=1.0).contains(&c[0]) || !(0.0..=1.0).contains(&c[1]) }) { out_faces += 1; }
        for k in 1..f.len() - 1 {
            let (a, b, c) = (p[f[0] as usize], p[f[k] as usize], p[f[k + 1] as usize]);
            let (ua, ub, uc) = (mesh.uv_coords[fu[0] as usize], mesh.uv_coords[fu[k] as usize], mesh.uv_coords[fu[k + 1] as usize]);
            let (e1, e2) = (sub(b, a), sub(c, a));
            let n = cross(e1, e2); let a3 = len(n) / 2.0;
            let a2 = 0.5 * ((ub[0] - ua[0]) * (uc[1] - ua[1]) - (uc[0] - ua[0]) * (ub[1] - ua[1]));
            uv_area += a2.abs();
            if a3 < 1e-12 { continue; }
            signed.push(a2);
            dens.push(a2.abs() / a3);
            // local orthonormal frame of the triangle: b1 along e1, b2 in-plane perpendicular
            let l1 = len(e1); let b1 = [e1[0] / l1, e1[1] / l1, e1[2] / l1];
            let nb = cross(n, b1); let lb = len(nb); let b2 = [nb[0] / lb, nb[1] / lb, nb[2] / lb];
            let (x2, y2) = (dot(e2, b1), dot(e2, b2));
            let (u1, u2) = ([ub[0] - ua[0], ub[1] - ua[1]], [uc[0] - ua[0], uc[1] - ua[1]]);
            let inv = 1.0 / (l1 * y2);
            let (ja, jb, jc, jd) = (u1[0] * y2 * inv, (-u1[0] * x2 + u2[0] * l1) * inv, u1[1] * y2 * inv, (-u1[1] * x2 + u2[1] * l1) * inv);
            let pp = ja * ja + jb * jb + jc * jc + jd * jd; let q = (ja * jd - jb * jc).powi(2);
            let disc = (pp * pp - 4.0 * q).max(0.0).sqrt();
            let (s1, s2) = (((pp + disc) / 2.0).sqrt(), ((pp - disc) / 2.0).max(0.0).sqrt());
            if s2 > 1e-12 { stretch.push(s1 / s2); }
        }
    }
    if dens.is_empty() { return Some(UvStudy { faces_with_uv: with, faces_without_uv: without, texel_density_mean: 0.0, texel_density_cv: 0.0, stretch_mean: 0.0, stretch_max: 0.0, flipped_share: 0.0, out_of_unit_square_share: 0.0, uv_area_total: uv_area }); }
    let dm = dens.iter().sum::<f64>() / dens.len() as f64;
    let dv = dens.iter().map(|d| (d - dm) * (d - dm)).sum::<f64>() / dens.len() as f64;
    let dominant = if signed.iter().sum::<f64>() >= 0.0 { 1.0 } else { -1.0 };
    let flipped = signed.iter().filter(|a| **a * dominant < 0.0).count() as f64 / signed.len() as f64;
    Some(UvStudy {
        faces_with_uv: with, faces_without_uv: without, texel_density_mean: dm, texel_density_cv: if dm > 0.0 { dv.sqrt() / dm } else { 0.0 },
        stretch_mean: if stretch.is_empty() { 0.0 } else { stretch.iter().sum::<f64>() / stretch.len() as f64 }, stretch_max: stretch.iter().cloned().fold(0.0, f64::max),
        flipped_share: flipped, out_of_unit_square_share: if with > 0 { out_faces as f64 / with as f64 } else { 0.0 }, uv_area_total: uv_area,
    })
}

/// A copy of `mesh` placed by a node's WORLD matrix. A transform with a negative determinant (a mirror) reverses face winding so orientation and volume stay correct.
pub fn to_world(mesh: &Mesh, m: &readers::M4) -> Mesh {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let mut out = mesh.clone();
    out.positions = mesh.positions.iter().map(|&p| readers::mat_point(m, p)).collect();
    if det < 0.0 {
        for f in out.faces.iter_mut() { f.reverse(); }
    }
    out
}

pub fn study(mesh: &Mesh) -> MeshStudyResult {
    let p = &mesh.positions;
    let faces: Vec<&Vec<u32>> = mesh.faces.iter().filter(|f| f.len() >= 3 && f.iter().all(|&i| (i as usize) < p.len())).collect();
    let nf = faces.len().max(1) as f64;
    let tri = faces.iter().filter(|f| f.len() == 3).count();
    let quad = faces.iter().filter(|f| f.len() == 4).count();
    let ngon = faces.iter().filter(|f| f.len() > 4).count();

    // edges: undirected (min,max) -> number of faces using it
    let mut edge_faces: HashMap<(u32, u32), u32> = HashMap::new();
    let mut degenerate = 0usize;
    let (mut tri_min_sum, mut tri_n, mut tri_skinny) = (0f64, 0usize, 0usize);
    let (mut quad_dev_sum, mut quad_n) = (0f64, 0usize);
    for f in &faces {
        // fan area for degeneracy
        let mut area = [0f64; 3];
        for k in 1..f.len() - 1 {
            let c = cross(sub(p[f[k] as usize], p[f[0] as usize]), sub(p[f[k + 1] as usize], p[f[0] as usize]));
            area = [area[0] + c[0], area[1] + c[1], area[2] + c[2]];
        }
        if len(area) < 1e-12 { degenerate += 1; }
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            *edge_faces.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
        if f.len() == 3 {
            let (a, b, c) = (p[f[0] as usize], p[f[1] as usize], p[f[2] as usize]);
            let angs = [angle_deg(sub(b, a), sub(c, a)), angle_deg(sub(a, b), sub(c, b)), angle_deg(sub(a, c), sub(b, c))];
            let mn = angs.iter().cloned().fold(f64::MAX, f64::min);
            if mn.is_finite() { tri_min_sum += mn; tri_n += 1; if mn < 15.0 { tri_skinny += 1; } }
        } else if f.len() == 4 {
            let mut dev = 0.0;
            for k in 0..4 {
                let (a, b, c) = (p[f[(k + 3) % 4] as usize], p[f[k] as usize], p[f[(k + 1) % 4] as usize]);
                dev += (angle_deg(sub(a, b), sub(c, b)) - 90.0).abs();
            }
            quad_dev_sum += dev / 4.0; quad_n += 1;
        }
    }

    // edge length statistics
    let lens: Vec<f64> = edge_faces.keys().map(|&(a, b)| len(sub(p[a as usize], p[b as usize]))).collect();
    let mean = if lens.is_empty() { 0.0 } else { lens.iter().sum::<f64>() / lens.len() as f64 };
    let var = if lens.is_empty() { 0.0 } else { lens.iter().map(|l| (l - mean) * (l - mean)).sum::<f64>() / lens.len() as f64 };
    let cv = if mean > 0.0 { var.sqrt() / mean } else { 0.0 };

    // valence of interior vertices
    let mut nbrs: HashMap<u32, HashSet<u32>> = HashMap::new();
    let mut boundary_vert: HashSet<u32> = HashSet::new();
    for (&(a, b), &c) in &edge_faces {
        nbrs.entry(a).or_default().insert(b);
        nbrs.entry(b).or_default().insert(a);
        if c != 2 { boundary_vert.insert(a); boundary_vert.insert(b); }
    }
    let mut vh: HashMap<usize, usize> = HashMap::new();
    for (v, n) in &nbrs { if !boundary_vert.contains(v) { *vh.entry(n.len()).or_insert(0) += 1; } }
    let regular = if tri > quad + ngon { 6 } else { 4 };
    let interior: usize = vh.values().sum();
    let poles: usize = vh.iter().filter(|(&k, _)| k != regular).map(|(_, &c)| c).sum();
    let mut valence_histogram: Vec<(usize, usize)> = vh.into_iter().collect();
    valence_histogram.sort();

    // bounding box, proportions
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for v in p { for a in 0..3 { lo[a] = lo[a].min(v[a]); hi[a] = hi[a].max(v[a]); } }
    let dims = if p.is_empty() { [0.0; 3] } else { [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]] };
    let diag = len(dims).max(1e-12);
    let mut order = [0usize, 1, 2];
    order.sort_by(|&a, &b| dims[b].partial_cmp(&dims[a]).unwrap());
    let big = dims[order[0]].max(1e-300);
    let ratios = [dims[order[0]] / big, dims[order[1]] / big, dims[order[2]] / big];

    // symmetry: share of vertices with a partner across the bbox-centre plane, within a tolerance of 0.1% of the diagonal
    let tol = diag * 1e-3;
    let key = |v: V3| -> (i64, i64, i64) { ((v[0] / tol).round() as i64, (v[1] / tol).round() as i64, (v[2] / tol).round() as i64) };
    let cells: HashSet<(i64, i64, i64)> = p.iter().map(|&v| key(v)).collect();
    let mut sym = [0f64; 3];
    if !p.is_empty() {
        for a in 0..3 {
            let centre = (lo[a] + hi[a]) / 2.0;
            let mut hit = 0usize;
            for &v in p {
                let mut m = v; m[a] = 2.0 * centre - v[a];
                let k = key(m);
                'n: for dx in -1..=1 { for dy in -1..=1 { for dz in -1..=1 {
                    if cells.contains(&(k.0 + dx, k.1 + dy, k.2 + dz)) { hit += 1; break 'n; }
                } } }
            }
            sym[a] = hit as f64 / p.len() as f64;
        }
    }

    let m = readers::metrics(mesh);
    let welded = if p.is_empty() { None } else {
        let w = weld(mesh);
        let wm = readers::metrics(&w);
        Some(WeldedTopology { vertices: w.positions.len(), seam_vertices_merged: p.len() - w.positions.len(), boundary_edges: wm.boundary_edges, nonmanifold_edges: wm.nonmanifold_edges, closed: wm.closed, oriented: wm.oriented, volume: wm.volume })
    };
    // 2026-11-25: Euler characteristic and connected components on the WELDED mesh (positions only — the same rebuild trimesh did)
    let topo: Option<(i64, usize)> = if p.is_empty() { None } else {
        let w = weld(mesh); let nv = w.positions.len();
        let mut edges: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
        let mut parent: Vec<usize> = (0..nv).collect();
        fn find(p: &mut Vec<usize>, x: usize) -> usize { let mut r = x; while p[r] != r { r = p[r]; } let mut y = x; while p[y] != r { let n = p[y]; p[y] = r; y = n; } r }
        for f in &w.faces { for k in 0..f.len() { let (a, c) = (f[k] as usize, f[(k + 1) % f.len()] as usize); edges.insert((a.min(c), a.max(c))); let (ra, rc) = (find(&mut parent, a), find(&mut parent, c)); if ra != rc { parent[ra] = rc; } } }
        let used: std::collections::HashSet<usize> = w.faces.iter().flatten().map(|&v| v as usize).collect();
        let roots: std::collections::HashSet<usize> = used.iter().map(|&v| find(&mut parent, v)).collect();
        Some((used.len() as i64 - edges.len() as i64 + w.faces.len() as i64, roots.len()))
    };
    let hull = convex_hull_volume(p);
    MeshStudyResult {
        world_space: false,
        instances: 0,
        uv: uv_study(mesh),
        welded,
        name: mesh.name.clone(),
        vertices: p.len(),
        faces: faces.len(),
        tri_share: tri as f64 / nf,
        quad_share: quad as f64 / nf,
        ngon_share: ngon as f64 / nf,
        ngon_count: ngon,
        degenerate_faces: degenerate,
        valence_histogram,
        regular_valence: regular,
        pole_share: if interior > 0 { poles as f64 / interior as f64 } else { 0.0 },
        edge_length_mean: mean,
        edge_length_cv: cv,
        tri_min_angle_mean_deg: if tri_n > 0 { Some(tri_min_sum / tri_n as f64) } else { None },
        tri_skinny_share: if tri_n > 0 { Some(tri_skinny as f64 / tri_n as f64) } else { None },
        quad_angle_dev_mean_deg: if quad_n > 0 { Some(quad_dev_sum / quad_n as f64) } else { None },
        symmetry: sym,
        dimensions: dims,
        longest_axis: ['x', 'y', 'z'][order[0]],
        proportion_ratios: ratios,
        closed: m.closed,
        oriented: m.oriented,
        boundary_edges: m.boundary_edges,
        nonmanifold_edges: m.nonmanifold_edges,
        volume: m.volume,
        surface_area: faces.iter().map(|f| { let mut a = 0f64; for k in 1..f.len().saturating_sub(1) { let (x, y, z) = (p[f[0] as usize], p[f[k] as usize], p[f[k + 1] as usize]); a += 0.5 * len(cross(sub(y, x), sub(z, x))); } a }).sum(),
        euler_number: topo.map(|t| t.0),
        components: topo.map(|t| t.1),
        genus: topo.and_then(|t| if m.closed && t.1 == 1 { Some((2 - t.0) / 2) } else { None }),
        convex_hull_volume: hull,
        convex_hull_volume_ratio: match (m.volume, hull) { (Some(v), Some(h)) if h > 0.0 && m.closed => Some(v.abs() / h), _ => None },
        not_computed: vec![
            "edge flow along features (needs curvature)".into(),
            "UV overlap and seam placement; UVs from glTF / PLY (readers do not keep UV coordinates yet)".into(),
            "silhouette and polygon-budget judgement (budgets are project-specific)".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(skew: bool) -> Mesh {
        let mut p: Vec<V3> = vec![[0.,0.,0.],[1.,0.,0.],[1.,1.,0.],[0.,1.,0.],[0.,0.,1.],[1.,0.,1.],[1.,1.,1.],[0.,1.,1.]];
        if skew { p[6] = [1.0, 1.0, 1.7]; }
        let f = vec![vec![0,3,2,1], vec![4,5,6,7], vec![0,1,5,4], vec![2,3,7,6], vec![1,2,6,5], vec![3,0,4,7]];
        Mesh { name: "cube".into(), positions: p, faces: f, ..Default::default() }
    }

    #[test]
    fn world_transform_scales_the_dimensions_and_a_mirror_keeps_orientation() {
        let c = cube(false);
        let scale = |sx: f64| -> readers::M4 { [[sx, 0.0, 0.0, 5.0], [0.0, 0.01, 0.0, 0.0], [0.0, 0.0, 0.01, 0.0], [0.0, 0.0, 0.0, 1.0]] };
        let r = study(&to_world(&c, &scale(0.01)));
        assert!((r.dimensions[0] - 0.01).abs() < 1e-12 && (r.dimensions[1] - 0.01).abs() < 1e-12, "{:?}", r.dimensions);
        let local = study(&c);
        assert!((local.dimensions[0] - 1.0).abs() < 1e-12, "local space is unchanged");
        let m = study(&to_world(&c, &scale(-0.01)));
        assert!(m.closed && m.oriented, "a mirrored mesh stays consistently wound");
        assert!(m.volume.unwrap() > 0.0 && (m.volume.unwrap() - r.volume.unwrap()).abs() < 1e-18, "volume is positive and equal");
    }

    #[test]
    fn a_cube_is_all_quads_watertight_and_symmetric() {
        let r = study(&cube(false));
        assert_eq!(r.quad_share, 1.0);
        assert!(r.closed && r.oriented && r.boundary_edges == 0);
        assert!(r.symmetry.iter().all(|&s| s > 0.99), "{:?}", r.symmetry);
        assert!(r.quad_angle_dev_mean_deg.unwrap() < 1e-6);
        assert_eq!(r.degenerate_faces, 0);
        assert!((r.edge_length_cv).abs() < 1e-9);
    }

    #[test]
    fn moving_one_corner_breaks_symmetry_and_uniformity() {
        let r = study(&cube(true));
        assert!(r.symmetry.iter().any(|&s| s < 0.95), "{:?}", r.symmetry);
        assert!(r.edge_length_cv > 0.01);
    }

    #[test]
    fn a_triangulated_grid_has_regular_valence_six_inside() {
        // 6x6 vertex grid, each cell split in two triangles
        let n = 6u32;
        let mut p = vec![]; for y in 0..n { for x in 0..n { p.push([x as f64, y as f64, 0.0]); } }
        let mut f = vec![];
        for y in 0..n - 1 { for x in 0..n - 1 {
            let (a, b, c, d) = (y * n + x, y * n + x + 1, (y + 1) * n + x + 1, (y + 1) * n + x);
            f.push(vec![a, b, c]); f.push(vec![a, c, d]);
        } }
        let r = study(&Mesh { name: "grid".into(), positions: p, faces: f, ..Default::default() });
        assert_eq!(r.tri_share, 1.0);
        assert_eq!(r.regular_valence, 6);
        assert!(r.boundary_edges > 0 && !r.closed, "an open grid is not watertight");
        assert!(r.tri_min_angle_mean_deg.unwrap() > 40.0);
    }

    fn quad_with_uv(uvs: Vec<[f64; 2]>) -> Mesh {
        Mesh { name: "q".into(), positions: vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]], faces: vec![vec![0, 1, 2, 3]], uv_coords: uvs, face_uvs: vec![vec![0, 1, 2, 3]], has_uvs: true, ..Default::default() }
    }

    #[test]
    fn uv_density_stretch_flip_and_bounds() {
        let ok = study(&quad_with_uv(vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]])).uv.unwrap();
        assert!((ok.texel_density_mean - 1.0).abs() < 1e-9 && (ok.stretch_mean - 1.0).abs() < 1e-9 && ok.flipped_share == 0.0 && ok.out_of_unit_square_share == 0.0, "{:?}", ok);
        let wide = study(&quad_with_uv(vec![[0., 0.], [2., 0.], [2., 1.], [0., 1.]])).uv.unwrap();      // U doubled: density 2, stretch 2, and outside the unit square
        assert!((wide.texel_density_mean - 2.0).abs() < 1e-9 && (wide.stretch_mean - 2.0).abs() < 1e-9 && wide.out_of_unit_square_share == 1.0, "{:?}", wide);
        // two quads side by side, the second with mirrored UV winding -> half the triangles flipped
        let m = Mesh { name: "m".into(), positions: vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.], [2., 0., 0.], [2., 1., 0.]], faces: vec![vec![0, 1, 2, 3], vec![1, 4, 5, 2]],
            uv_coords: vec![[0., 0.], [0.5, 0.], [0.5, 1.], [0., 1.], [1., 0.], [1., 1.]], face_uvs: vec![vec![0, 1, 2, 3], vec![4, 1, 2, 5]], has_uvs: true, ..Default::default() };
        let r = study(&m).uv.unwrap();
        assert!(r.flipped_share > 0.4 && r.flipped_share < 0.6, "{:?}", r);
        assert!(study(&cube(false)).uv.is_none(), "no UVs, no UV study");
    }

    #[test]
    fn a_zero_area_face_is_counted_and_ngons_are_reported() {
        let p: Vec<V3> = vec![[0.,0.,0.],[1.,0.,0.],[2.,0.,0.],[0.,1.,0.],[1.,1.,0.],[1.5,2.0,0.]];
        let r = study(&Mesh { name: "m".into(), positions: p, faces: vec![vec![0,1,2], vec![0,1,4,5,3]], ..Default::default() });
        assert_eq!(r.degenerate_faces, 1);
        assert_eq!(r.ngon_count, 1);
    }
}

#[cfg(test)]
mod real_data_tests {
    use super::*;

    fn home(rel: &str) -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rel) }

    #[test]
    fn a_cube_with_split_seam_vertices_is_open_as_stored_but_closed_after_welding() {
        // 8 corner positions duplicated per face (24 vertices), like a glTF with hard edges / UV seams
        let corners: [V3; 8] = [[0.,0.,0.],[1.,0.,0.],[1.,1.,0.],[0.,1.,0.],[0.,0.,1.],[1.,0.,1.],[1.,1.,1.],[0.,1.,1.]];
        let quads = [[0usize,3,2,1],[4,5,6,7],[0,1,5,4],[2,3,7,6],[1,2,6,5],[3,0,4,7]];
        let mut m = Mesh { name: "split".into(), ..Default::default() };
        for q in quads { let b = m.positions.len() as u32; for &i in &q { m.positions.push(corners[i]); } m.faces.push(vec![b, b + 1, b + 2, b + 3]); }
        let r = study(&m);
        assert!(!r.closed && r.boundary_edges > 0, "as stored: every face is its own island");
        let w = r.welded.expect("welded topology");
        assert_eq!(w.vertices, 8);
        assert_eq!(w.seam_vertices_merged, 16);
        assert!(w.closed && w.oriented && w.boundary_edges == 0);
    }

    #[test]
    fn real_duck_gltf_is_watertight_after_welding_and_has_uvs() {
        let p = home("ozone-data/real/mesh/Duck.glb");
        let Ok(bytes) = std::fs::read(&p) else { return }; // real file absent: skip
        let sc = readers::parse_gltf(&bytes, None).expect("duck parses");
        let m = &sc.meshes[0];
        let r = study(m);
        // independent truth: Blender import = 2399 stored vertices, 576 boundary edges as stored, 2108 vertices and 0 boundary edges after Merge by Distance
        assert_eq!((r.vertices, r.boundary_edges), (2399, 576));
        let w = r.welded.expect("welded");
        assert_eq!((w.vertices, w.boundary_edges, w.nonmanifold_edges), (2108, 0, 0));
        assert!(w.closed);
        let uv = r.uv.expect("glTF UVs are read now");
        assert_eq!(uv.faces_with_uv, 4212);
    }
}

/// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): NATIVE 3-D CONVEX HULL volume (incremental hull: start from an extreme tetrahedron, add each point by removing the faces it sees
/// and closing the horizon with new faces; tolerance relative to the model size). Returns None for fewer than 4 non-coplanar points. Replaces trimesh's convex_hull for the
/// `convex_hull_volume_ratio` the removed path reported.
pub fn convex_hull_volume(pts: &[[f64; 3]]) -> Option<f64> {
    if pts.len() < 4 { return None; }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); for p in pts { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } }
    let eps = 1e-9 * (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-12);
    let (i0, i1) = { let mut best = (0, 0, -1.0); for k in 0..3 { let a = (0..pts.len()).min_by(|&x, &y| pts[x][k].partial_cmp(&pts[y][k]).unwrap()).unwrap(); let b = (0..pts.len()).max_by(|&x, &y| pts[x][k].partial_cmp(&pts[y][k]).unwrap()).unwrap(); let d = len(sub(pts[a], pts[b])); if d > best.2 { best = (a, b, d); } } (best.0, best.1) };
    let line_d = |p: [f64; 3]| len(cross(sub(pts[i1], pts[i0]), sub(p, pts[i0])));
    let i2 = (0..pts.len()).max_by(|&x, &y| line_d(pts[x]).partial_cmp(&line_d(pts[y])).unwrap())?; if line_d(pts[i2]) <= eps { return None; }
    let nrm = cross(sub(pts[i1], pts[i0]), sub(pts[i2], pts[i0]));
    let pl = |p: [f64; 3]| dot(nrm, sub(p, pts[i0]));
    let i3 = (0..pts.len()).max_by(|&x, &y| pl(pts[x]).abs().partial_cmp(&pl(pts[y]).abs()).unwrap())?; if pl(pts[i3]).abs() <= eps * len(nrm) { return None; }
    let centroid = [(pts[i0][0] + pts[i1][0] + pts[i2][0] + pts[i3][0]) / 4.0, (pts[i0][1] + pts[i1][1] + pts[i2][1] + pts[i3][1]) / 4.0, (pts[i0][2] + pts[i1][2] + pts[i2][2] + pts[i3][2]) / 4.0];
    let orient = |f: [usize; 3]| -> [usize; 3] { let n = cross(sub(pts[f[1]], pts[f[0]]), sub(pts[f[2]], pts[f[0]])); if dot(n, sub(pts[f[0]], centroid)) < 0.0 { [f[0], f[2], f[1]] } else { f } };
    let mut faces: Vec<[usize; 3]> = vec![orient([i0, i1, i2]), orient([i0, i1, i3]), orient([i0, i2, i3]), orient([i1, i2, i3])];
    let sees = |f: &[usize; 3], p: [f64; 3]| { let n = cross(sub(pts[f[1]], pts[f[0]]), sub(pts[f[2]], pts[f[0]])); dot(n, sub(p, pts[f[0]])) > eps * len(n) };
    for (pi, p) in pts.iter().enumerate() {
        if [i0, i1, i2, i3].contains(&pi) { continue; }
        let vis: Vec<usize> = (0..faces.len()).filter(|&k| sees(&faces[k], *p)).collect(); if vis.is_empty() { continue; }
        let mut edge_count: std::collections::HashMap<(usize, usize), usize> = std::collections::HashMap::new();
        for &k in &vis { let f = faces[k]; for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] { *edge_count.entry((a, b)).or_insert(0) += 1; } }
        let horizon: Vec<(usize, usize)> = edge_count.keys().filter(|(a, b)| !edge_count.contains_key(&(*b, *a))).copied().collect();
        let visset: std::collections::HashSet<usize> = vis.into_iter().collect();
        faces = faces.into_iter().enumerate().filter(|(k, _)| !visset.contains(k)).map(|(_, f)| f).collect();
        for (a, b) in horizon { faces.push([a, b, pi]); }
    }
    // volume = Σ signed tetrahedra (face, centroid)
    Some(faces.iter().map(|f| dot(sub(pts[f[0]], centroid), cross(sub(pts[f[1]], centroid), sub(pts[f[2]], centroid))) / 6.0).sum::<f64>().abs())
}
