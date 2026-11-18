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
//! NOT computed: edge flow along features (needs curvature), UV distortion / texel density (needs UV coordinates, only counts are kept), silhouette, polycount budgets.

use crate::readers::{self, Mesh};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeshStudyResult {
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
    MeshStudyResult {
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
        not_computed: vec![
            "edge flow along features (needs curvature)".into(),
            "UV distortion / texel density (UV coordinates are not stored, only counts)".into(),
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

    #[test]
    fn a_zero_area_face_is_counted_and_ngons_are_reported() {
        let p: Vec<V3> = vec![[0.,0.,0.],[1.,0.,0.],[2.,0.,0.],[0.,1.,0.],[1.,1.,0.],[1.5,2.0,0.]];
        let r = study(&Mesh { name: "m".into(), positions: p, faces: vec![vec![0,1,2], vec![0,1,4,5,3]], ..Default::default() });
        assert_eq!(r.degenerate_faces, 1);
        assert_eq!(r.ngon_count, 1);
    }
}
