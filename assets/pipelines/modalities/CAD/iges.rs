//! C3 — NATIVE IGES READER (written 2026-11-25; EDITED, not compiled, not tested). IGES 5.x: 80-column records, column 73 = section letter (S G D P T). Directory (D) = two
//! lines per entity (type, parameter pointer, …, form); Parameter (P) = free-format values (delimiter ',' and record end ';' — the defaults; a file declaring others in G is
//! reported) with the owning DE pointer in columns 66–72. Every entity is parsed (counts by type returned). Topology when the file has it: 186 manifold solid → 514 shell →
//! 510 face (surface pointer + loops) → 508 loop (edge-list pointer + index per edge) → 504 edge list (curve, start/end vertex-list pointer + index) → 502 vertex list.
//! Face adjacency = faces sharing an (edge list, index). Surface-only files (144 trimmed surfaces) give faces with their base-surface type and NO adjacency (stated).
//! Surface types: 190 plane, 192 cylinder, 194 cone, 196 sphere, 198 torus, 128 B-spline, 120 revolution, 122 tabulated cylinder (extrusion); others "type N".
//! Units from the G section unit flag (1 inch, 2 mm, 4 ft, 6 m, 10 cm; others reported, treated as mm).
use std::collections::{BTreeMap, HashMap};
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct IFace { pub de: u64, pub surface: String, pub edges: Vec<(u64, usize)>, pub adjacent: Vec<u64>, pub shell: Option<u64> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Iges { pub type_counts: BTreeMap<u32, usize>, pub faces: Vec<IFace>, pub vertices: Vec<[f64; 3]>, pub solids: usize, pub unit_to_mm: f64, pub notes: Vec<String> }
fn sec(l: &str) -> char { l.chars().nth(72).unwrap_or(' ') }
pub fn read(text: &str) -> Iges {
    let lines: Vec<&str> = text.lines().filter(|l| l.len() >= 73).collect();
    let g: String = lines.iter().filter(|l| sec(l) == 'G').map(|l| &l[..72]).collect();
    let mut out = Iges { unit_to_mm: 1.0, ..Default::default() };
    if !g.starts_with("1H,") && !g.starts_with(",") { out.notes.push("the G section may declare non-default delimiters — parsed with ',' and ';' (stated)".into()); }
    let gp: Vec<&str> = g.split(',').collect();
    match gp.get(13).map(|x| x.trim()) { Some("1") => out.unit_to_mm = 25.4, Some("2") | None => {}, Some("4") => out.unit_to_mm = 304.8, Some("6") => out.unit_to_mm = 1000.0, Some("10") => out.unit_to_mm = 10.0, Some(o) => out.notes.push(format!("unit flag {o} not mapped — values treated as mm")) }
    let d: Vec<&str> = lines.iter().filter(|l| sec(l) == 'D').copied().collect();
    let mut ent: HashMap<u64, (u32, u32)> = HashMap::new();   // DE number → (type, form)
    for k in (0..d.len()).step_by(2) { if k + 1 >= d.len() { break; } let t: u32 = d[k][0..8].trim().parse().unwrap_or(0); let form: u32 = d[k + 1].get(32..40).and_then(|x| x.trim().parse().ok()).unwrap_or(0); ent.insert(k as u64 + 1, (t, form)); *out.type_counts.entry(t).or_insert(0) += 1; }
    let mut pd: BTreeMap<u64, String> = BTreeMap::new();
    for l in lines.iter().filter(|l| sec(l) == 'P') { let de: u64 = l.get(64..72).and_then(|x| x.trim().parse().ok()).unwrap_or(0); pd.entry(de).or_default().push_str(&l[..64]); }
    let params = |de: u64| -> Vec<String> { pd.get(&de).map(|s| s.split(';').next().unwrap_or("").split(',').map(|x| x.trim().to_string()).collect()).unwrap_or_default() };
    let num = |v: &[String], i: usize| -> Option<f64> { v.get(i).and_then(|x| x.replace('D', "E").parse::<f64>().ok()) };
    let ptr = |v: &[String], i: usize| -> Option<u64> { v.get(i).and_then(|x| x.parse::<i64>().ok()).map(|x| x.unsigned_abs()) };
    let stype = |de: u64| -> String { match ent.get(&de).map(|x| x.0) { Some(190) => "PLANE".into(), Some(192) => "CYLINDRICAL_SURFACE".into(), Some(194) => "CONICAL_SURFACE".into(), Some(196) => "SPHERICAL_SURFACE".into(), Some(198) => "TOROIDAL_SURFACE".into(), Some(128) => "B_SPLINE_SURFACE".into(), Some(120) => "SURFACE_OF_REVOLUTION".into(), Some(122) => "SURFACE_OF_LINEAR_EXTRUSION".into(), Some(t) => format!("type {t}"), None => "missing".into() } };
    let mut vl_off: HashMap<u64, usize> = HashMap::new();
    for (de, (t, _)) in ent.iter().filter(|(_, x)| x.0 == 502) { let _ = t; let v = params(*de); let n = num(&v, 1).unwrap_or(0.0) as usize; vl_off.insert(*de, out.vertices.len()); for i in 0..n { if let (Some(x), Some(y), Some(z)) = (num(&v, 2 + 3 * i), num(&v, 3 + 3 * i), num(&v, 4 + 3 * i)) { out.vertices.push([x * out.unit_to_mm, y * out.unit_to_mm, z * out.unit_to_mm]); } } }
    let mut shell_of: HashMap<u64, u64> = HashMap::new();
    for (de, _) in ent.iter().filter(|(_, x)| x.0 == 514) { let v = params(*de); let n = num(&v, 1).unwrap_or(0.0) as usize; for i in 0..n { if let Some(f) = ptr(&v, 2 + 2 * i) { shell_of.insert(f, *de); } } }
    out.solids = ent.values().filter(|x| x.0 == 186).count();
    for (de, _) in ent.iter().filter(|(_, x)| x.0 == 510) {
        let v = params(*de); let surf = ptr(&v, 1).map(stype).unwrap_or_else(|| "missing".into()); let nl = num(&v, 2).unwrap_or(0.0) as usize; let mut edges = Vec::new();
        for li in 0..nl { if let Some(lp) = ptr(&v, 4 + li) { let lv = params(lp); let ne = num(&lv, 1).unwrap_or(0.0) as usize; let mut k = 2; for _ in 0..ne { let typ = num(&lv, k).unwrap_or(0.0); let el = ptr(&lv, k + 1); let ndx = num(&lv, k + 2).unwrap_or(0.0) as usize; let kk = num(&lv, k + 4).unwrap_or(0.0) as usize; if typ == 0.0 { if let Some(e) = el { edges.push((e, ndx)); } } k += 5 + 2 * kk; } } }
        out.faces.push(IFace { de: *de, surface: surf, edges, adjacent: vec![], shell: shell_of.get(de).copied() });
    }
    if out.faces.is_empty() { for (de, _) in ent.iter().filter(|(_, x)| x.0 == 144) { let v = params(*de); out.faces.push(IFace { de: *de, surface: ptr(&v, 1).map(stype).unwrap_or_else(|| "missing".into()), ..Default::default() }); } if !out.faces.is_empty() { out.notes.push("surface-only IGES (144 trimmed surfaces): faces carry their base-surface type; NO topology / adjacency in the file".into()); } }
    let mut by_edge: HashMap<(u64, usize), Vec<u64>> = HashMap::new(); for f in &out.faces { for e in &f.edges { by_edge.entry(*e).or_default().push(f.de); } }
    for f in out.faces.iter_mut() { let mut a: Vec<u64> = f.edges.iter().flat_map(|e| by_edge.get(e).cloned().unwrap_or_default()).filter(|x| *x != f.de).collect(); a.sort(); a.dedup(); f.adjacent = a; }
    let _ = vl_off; out
}
