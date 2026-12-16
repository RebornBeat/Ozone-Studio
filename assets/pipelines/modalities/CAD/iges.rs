//! C3 — NATIVE IGES READER (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). IGES 5.x: 80-column records, column 73 = section letter (S G D P T). Directory (D) = two
//! lines per entity (type, parameter pointer, …, form); Parameter (P) = free-format values (delimiter ',' and record end ';' — the defaults; a file declaring others in G is
//! reported) with the owning DE pointer in columns 66–72. Every entity is parsed (counts by type returned). Topology when the file has it: 186 manifold solid → 514 shell →
//! 510 face (surface pointer + loops) → 508 loop (edge-list pointer + index per edge) → 504 edge list (curve, start/end vertex-list pointer + index) → 502 vertex list.
//! Face adjacency = faces sharing an (edge list, index). Surface-only files (144 trimmed surfaces) give faces with their base-surface type and NO adjacency (stated).
//! Surface types: 190 plane, 192 cylinder, 194 cone, 196 sphere, 198 torus, 128 B-spline, 120 revolution, 122 tabulated cylinder (extrusion); others "type N".
//! Units from the G section unit flag (1 inch, 2 mm, 4 ft, 6 m, 10 cm; others reported, treated as mm).
use std::collections::{BTreeMap, HashMap};
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct IFace { pub de: u64, pub surface: String, pub edges: Vec<(u64, usize)>, pub adjacent: Vec<u64>, pub shell: Option<u64>, /// 2026-12-16: the surface's point (mm) and unit axis / normal, where the surface entity states them and carries no transformation matrix
    pub placement: Option<([f64; 3], [f64; 3])> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Iges { pub type_counts: BTreeMap<u32, usize>, pub faces: Vec<IFace>, pub vertices: Vec<[f64; 3]>, pub solids: usize, pub unit_to_mm: f64, pub notes: Vec<String> }
fn sec(l: &str) -> char { l.chars().nth(72).unwrap_or(' ') }
/// Global-section fields in order: `nH…` strings are taken whole, so delimiters inside them (and the declared delimiters themselves) do not split.
fn global_fields(g: &str) -> Vec<String> {
    let c: Vec<char> = g.chars().collect();
    let (mut out, mut cur, mut i) = (Vec::new(), String::new(), 0);
    while i < c.len() {
        if c[i] == 'H' && !cur.trim().is_empty() && cur.trim().chars().all(|d| d.is_ascii_digit()) {
            let n: usize = cur.trim().parse().unwrap_or(0);
            cur = c[i + 1..c.len().min(i + 1 + n)].iter().collect();
            i += 1 + n;
            continue;
        }
        match c[i] {
            ',' => out.push(std::mem::take(&mut cur)),
            ';' => break,
            ch => cur.push(ch),
        }
        i += 1;
    }
    out.push(cur);
    out
}
pub fn read(text: &str) -> Iges {
    let lines: Vec<&str> = text.lines().filter(|l| l.len() >= 73).collect();
    let g: String = lines.iter().filter(|l| sec(l) == 'G').map(|l| &l[..72]).collect();
    let mut out = Iges { unit_to_mm: 1.0, ..Default::default() };
    if !g.starts_with("1H,") && !g.starts_with(",") { out.notes.push("the G section may declare non-default delimiters — parsed with ',' and ';' (stated)".into()); }
    let gp = global_fields(&g);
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
    // the surface entities that carry a transformation matrix (D field 7): their stated point and axis are NOT in the global frame, so none is taken
    let transformed: std::collections::HashSet<u64> = (0..d.len()).step_by(2).filter(|k| d[*k].get(48..56).and_then(|x| x.trim().parse::<u64>().ok()).unwrap_or(0) != 0).map(|k| k as u64 + 1).collect();
    let k_mm = out.unit_to_mm;
    let tri = |de: u64| -> Option<[f64; 3]> { let v = params(de); Some([num(&v, 1)?, num(&v, 2)?, num(&v, 3)?]) };
    let placement_of = |sp: u64| -> Option<([f64; 3], [f64; 3])> {
        let kind = ent.get(&sp).map(|x| x.0)?;
        if !matches!(kind, 190 | 192 | 194 | 196 | 198) || transformed.contains(&sp) { return None; }
        let p = params(sp);
        let o = tri(ptr(&p, 1)?)?;
        let axis_at = match kind { 190 | 192 | 194 => 2, 196 => 3, _ => 2 };
        // an omitted axis pointer is the Z direction
        let a = match ptr(&p, axis_at) { Some(d) if d != 0 => tri(d)?, _ => [0.0, 0.0, 1.0] };
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        (n.is_finite() && n > 1e-12).then(|| ([o[0] * k_mm, o[1] * k_mm, o[2] * k_mm], [a[0] / n, a[1] / n, a[2] / n]))
    };
    let mut shell_of: HashMap<u64, u64> = HashMap::new();
    for (de, _) in ent.iter().filter(|(_, x)| x.0 == 514) { let v = params(*de); let n = num(&v, 1).unwrap_or(0.0) as usize; for i in 0..n { if let Some(f) = ptr(&v, 2 + 2 * i) { shell_of.insert(f, *de); } } }
    out.solids = ent.values().filter(|x| x.0 == 186).count();
    for (de, _) in ent.iter().filter(|(_, x)| x.0 == 510) {
        let v = params(*de); let surf = ptr(&v, 1).map(stype).unwrap_or_else(|| "missing".into()); let nl = num(&v, 2).unwrap_or(0.0) as usize; let mut edges = Vec::new();
        for li in 0..nl { if let Some(lp) = ptr(&v, 4 + li) { let lv = params(lp); let ne = num(&lv, 1).unwrap_or(0.0) as usize; let mut k = 2; for _ in 0..ne { let typ = num(&lv, k).unwrap_or(0.0); let el = ptr(&lv, k + 1); let ndx = num(&lv, k + 2).unwrap_or(0.0) as usize; let kk = num(&lv, k + 4).unwrap_or(0.0) as usize; if typ == 0.0 { if let Some(e) = el { edges.push((e, ndx)); } } k += 5 + 2 * kk; } } }
        let placement = ptr(&v, 1).and_then(placement_of); out.faces.push(IFace { de: *de, surface: surf, edges, adjacent: vec![], shell: shell_of.get(de).copied(), placement });
    }
    if out.faces.is_empty() { for (de, _) in ent.iter().filter(|(_, x)| x.0 == 144) { let v = params(*de); out.faces.push(IFace { de: *de, surface: ptr(&v, 1).map(stype).unwrap_or_else(|| "missing".into()), placement: ptr(&v, 1).and_then(placement_of), ..Default::default() }); } if !out.faces.is_empty() { out.notes.push("surface-only IGES (144 trimmed surfaces): faces carry their base-surface type; NO topology / adjacency in the file".into()); } }
    let mut by_edge: HashMap<(u64, usize), Vec<u64>> = HashMap::new(); for f in &out.faces { for e in &f.edges { by_edge.entry(*e).or_default().push(f.de); } }
    for f in out.faces.iter_mut() { let mut a: Vec<u64> = f.edges.iter().flat_map(|e| by_edge.get(e).cloned().unwrap_or_default()).filter(|x| *x != f.de).collect(); a.sort(); a.dedup(); f.adjacent = a; }
    let _ = vl_off; out
}

// ── solid volume (2026-12-13): the B-rep handed to the native integrator ────────────────────────────────────────────
// 186 solid → 514 shells → 510 faces on 190/192/194/196/198 surfaces, bounded by 110 lines and 100 arcs (with their 124 matrix).
// The loop orientation convention is taken from the file itself: the one under which every shared edge is walked both ways.

use super::solid::{self, Face, Frame, Loop, Surface, P};

struct Records { ent: HashMap<u64, (u32, u64)>, pd: HashMap<u64, Vec<String>>, k: f64 }

impl Records {
    fn new(text: &str) -> Records {
        let lines: Vec<&str> = text.lines().filter(|l| l.len() >= 73).collect();
        let d: Vec<&str> = lines.iter().filter(|l| sec(l) == 'D').copied().collect();
        // DE number → (type, transformation matrix DE)
        let ent = d.chunks(2).enumerate().map(|(i, c)| (2 * i as u64 + 1, (c[0].get(0..8).and_then(|x| x.trim().parse().ok()).unwrap_or(0), c[0].get(48..56).and_then(|x| x.trim().parse().ok()).unwrap_or(0)))).collect();
        let mut raw: HashMap<u64, String> = HashMap::new();
        for l in lines.iter().filter(|l| sec(l) == 'P') { raw.entry(l.get(64..72).and_then(|x| x.trim().parse().ok()).unwrap_or(0)).or_default().push_str(&l[..64]); }
        let pd = raw.into_iter().map(|(de, s)| (de, s.split(';').next().unwrap_or("").split(',').map(|x| x.trim().to_string()).collect())).collect();
        Records { ent, pd, k: read(text).unit_to_mm }
    }
    fn num(&self, de: u64, i: usize) -> Result<f64, String> { self.pd.get(&de).and_then(|v| v.get(i)).and_then(|x| x.replace('D', "E").parse().ok()).ok_or_else(|| format!("entity {de}: value {i} is missing")) }
    fn ptr(&self, de: u64, i: usize) -> Result<u64, String> { Ok(self.num(de, i)?.abs() as u64) }
    fn kind(&self, de: u64) -> u32 { self.ent.get(&de).map_or(0, |e| e.0) }
    fn triple(&self, de: u64, from: usize) -> Result<P, String> { Ok([self.num(de, from)?, self.num(de, from + 1)?, self.num(de, from + 2)?]) }

    fn surface(&self, de: u64) -> Result<Surface, String> {
        let kind = self.kind(de);
        if kind == 128 { return Ok(Surface::Free(std::rc::Rc::new(self.spline_surface(de)?))); }
        if !matches!(kind, 190 | 192 | 194 | 196 | 198) { return Err(format!("surface type {kind} is not built")); }
        let origin = self.triple(self.ptr(de, 1)?, 1)?.map(|c| c * self.k);
        // the direction entity at parameter `i`, or the given default when it is absent
        let dir = |i: usize, default: P| -> Result<P, String> { match self.ptr(de, i) { Ok(p) if p != 0 => self.triple(p, 1), _ => Ok(default) } };
        let (axis_at, ref_at) = match kind { 190 => (2, 3), 192 => (2, 4), 194 => (2, 5), 196 => (3, 4), _ => (2, 5) };
        let z = dir(axis_at, [0.0, 0.0, 1.0])?;
        let x = dir(ref_at, if z[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] })?;
        let f = Frame::new(origin, z, x).ok_or("a surface with no direction")?;
        let len = |i: usize| -> Result<f64, String> { Ok(self.num(de, i)? * self.k) };
        Ok(match kind {
            190 => Surface::Plane(f),
            192 => Surface::Cylinder(f, len(3)?),
            194 => Surface::Cone(f, len(3)?, self.num(de, 4)?.to_radians()),
            196 => Surface::Sphere(f, len(2)?),
            _ => Surface::Torus(f, len(3)?, len(4)?),
        })
    }

    fn curve(&self, de: u64) -> Result<Loop, String> {
        let m: [f64; 12] = match self.ent.get(&de).map_or(0, |e| e.1) {
            0 => [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            t => { let mut m = [0.0; 12]; for (i, v) in m.iter_mut().enumerate() { *v = self.num(t, i + 1)?; } m }
        };
        let turn = |p: P| [0, 1, 2].map(|r| m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2]);
        let place = |p: P| { let q = turn(p); [0, 1, 2].map(|r| (q[r] + m[4 * r + 3]) * self.k) };
        match self.kind(de) {
            110 => {
                let (a, b) = (place(self.triple(de, 1)?), place(self.triple(de, 4)?));
                Ok((0..=64).map(|i| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / 64.0)).collect())
            }
            100 => {
                let z = self.num(de, 1)?;
                let (cx, cy) = (self.num(de, 2)?, self.num(de, 3)?);
                let at = |i: usize| -> Result<P, String> { Ok(place([self.num(de, i)?, self.num(de, i + 1)?, z])) };
                let radius = ((self.num(de, 4)? - cx).powi(2) + (self.num(de, 5)? - cy).powi(2)).sqrt() * self.k;
                let f = Frame::new(place([cx, cy, z]), turn([0.0, 0.0, 1.0]), turn([1.0, 0.0, 0.0])).ok_or("an arc with no plane")?;
                Ok(solid::arc(&f, radius, at(4)?, at(6)?))
            }
            126 => {
                // between its own parameter limits; the matrix applies to the control points
                let (curve, range) = self.spline_curve(de)?;
                let Curve::Spline { degree, ctrl, weights, knots } = curve else { return Err("not a spline".to_string()) };
                let curve = Curve::Spline { degree, ctrl: ctrl.into_iter().map(place).collect(), weights, knots };
                Ok((0..=180).map(|i| curve.at(range.0 + (range.1 - range.0) * i as f64 / 180.0)).collect())
            }
            other => Err(format!("curve type {other} is not built")),
        }
    }

    /// a face's loops as written, with the edge uses (edge list, index, forwards) of each
    fn face(&self, de: u64) -> Result<(Surface, Vec<Loop>, Vec<(u64, u64, bool)>), String> {
        let surface = self.surface(self.ptr(de, 1)?)?;
        let (mut loops, mut uses) = (Vec::new(), Vec::new());
        for li in 0..self.num(de, 2)? as usize {
            let lp = self.ptr(de, 4 + li)?;
            let mut pts: Loop = Vec::new();
            let mut at = 2;
            for _ in 0..self.num(lp, 1)? as usize {
                let (vertex, list, index, forwards) = (self.num(lp, at)? != 0.0, self.ptr(lp, at + 1)?, self.ptr(lp, at + 2)?, self.num(lp, at + 3)? != 0.0);
                at += 5 + 2 * self.num(lp, at + 4)? as usize;
                if vertex { continue; }
                let mut edge = self.curve(self.ptr(list, 2 + 5 * (index as usize - 1))?)?;
                if !forwards { edge.reverse(); }
                if !pts.is_empty() && !edge.is_empty() { edge.remove(0); }
                pts.extend(edge);
                uses.push((list, index, forwards));
            }
            pts.pop();
            loops.push(pts);
        }
        Ok((surface, loops, uses))
    }

    fn solid_properties(&self, de: u64) -> Result<solid::Properties, String> {
        let mut shells = vec![(self.ptr(de, 1)?, self.num(de, 2)? != 0.0)];
        for i in 0..self.num(de, 3).unwrap_or(0.0) as usize { shells.push((self.ptr(de, 4 + 2 * i)?, self.num(de, 5 + 2 * i)? != 0.0)); }
        let mut raw = Vec::new();
        let mut ids = Vec::new();
        for (shell, shell_same) in shells {
            for i in 0..self.num(shell, 1)? as usize {
                let (face, same) = (self.ptr(shell, 2 + 2 * i)?, self.num(shell, 3 + 2 * i)? != 0.0);
                ids.push(face);
                raw.push((self.face(face).map_err(|w| format!("face {face}: {w}"))?, same != shell_same));
            }
        }
        // flip = true: loops are written about the surface normal and reversed faces walk them backwards
        let consistent = |flip: bool| {
            let mut seen: HashMap<(u64, u64), (i32, u32)> = HashMap::new();
            for ((_, _, uses), reversed) in &raw {
                for &(l, i, forwards) in uses {
                    let e = seen.entry((l, i)).or_default();
                    e.0 += if forwards != (flip && *reversed) { 1 } else { -1 };
                    e.1 += 1;
                }
            }
            seen.values().all(|&(sum, n)| n == 2 && sum == 0)
        };
        let flip = if consistent(false) { false } else if consistent(true) { true } else { return Err("the shell is not closed (some edge is not walked once each way)".to_string()) };
        let faces: Vec<Face> = raw.into_iter().map(|((surface, mut loops, _), reversed)| {
            if flip && reversed { for l in loops.iter_mut() { l.reverse(); if !l.is_empty() { l.rotate_right(1); } } }
            Face { surface, loops, reversed }
        }).collect();
        let mut p = solid::properties(&faces)?;
        p.face_ids = ids;
        Ok(p)
    }
}

// ── trimmed-surface files (144 on 128): handed to iges_skin.rs ──────────────────────────────────────────────────────

use super::freeform::{Curve, Free};
use super::iges_skin::{self, Skin};

impl Records {
    /// matrix of an entity, identity without one
    fn matrix(&self, de: u64) -> Result<[f64; 12], String> {
        let mut m = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let t = self.ent.get(&de).map_or(0, |e| e.1);
        if t != 0 { for (i, v) in m.iter_mut().enumerate() { *v = self.num(t, i + 1)?; } }
        Ok(m)
    }

    fn spline_surface(&self, de: u64) -> Result<Free, String> {
        if self.kind(de) != 128 { return Err(format!("trimmed surface on type {} is not built", self.kind(de))); }
        let int = |i: usize| -> Result<usize, String> { Ok(self.num(de, i)? as usize) };
        let (k1, k2, m1, m2) = (int(1)?, int(2)?, int(3)?, int(4)?);
        let (nu, nv) = (k1 + 1, k2 + 1);
        let mut at = 10;
        let mut take = |n: usize| -> Result<Vec<f64>, String> { let v = (at..at + n).map(|i| self.num(de, i)).collect(); at += n; v };
        let (ku, kv) = (take(k1 + m1 + 2)?, take(k2 + m2 + 2)?);
        let w = take(nu * nv)?;
        let pts = take(3 * nu * nv)?;
        let m = self.matrix(de)?;
        // the first index runs fastest in the file
        let control = (0..nu).map(|i| (0..nv).map(|j| { let p = 3 * (j * nu + i); [0, 1, 2].map(|r| (m[4 * r] * pts[p] + m[4 * r + 1] * pts[p + 1] + m[4 * r + 2] * pts[p + 2] + m[4 * r + 3]) * self.k) }).collect()).collect();
        let weights = (0..nu).map(|i| (0..nv).map(|j| w[j * nu + i]).collect()).collect();
        Ok(Free::Spline { du: m1, dv: m2, control, weights, ku, kv })
    }

    /// a 126 spline as written (no matrix, no units) and its parameter limits
    fn spline_curve(&self, de: u64) -> Result<(Curve, (f64, f64)), String> {
        let (k, deg) = (self.num(de, 1)? as usize, self.num(de, 2)? as usize);
        let mut at = 7;
        let mut take = |n: usize| -> Result<Vec<f64>, String> { let v = (at..at + n).map(|i| self.num(de, i)).collect(); at += n; v };
        let knots = take(k + deg + 2)?;
        let weights = take(k + 1)?;
        let pts = take(3 * (k + 1))?;
        let range = take(2)?;
        let ctrl = pts.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
        Ok((Curve::Spline { degree: deg, ctrl, weights, knots }, (range[0], range[1])))
    }

    /// a parameter-space curve as (u, v) samples, one list per boundary curve (model units are NOT applied: these are parameters)
    fn parameter_pieces(&self, de: u64, out: &mut Vec<Vec<(f64, f64)>>) -> Result<(), String> {
        match self.kind(de) {
            102 => for i in 0..self.num(de, 1)? as usize { self.parameter_pieces(self.ptr(de, 2 + i)?, out)?; },
            110 => {
                let (a, b) = (self.triple(de, 1)?, self.triple(de, 4)?);
                out.push((0..=64).map(|i| { let t = i as f64 / 64.0; (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) }).collect());
            }
            126 => {
                let (curve, range) = self.spline_curve(de)?;
                out.push(iges_skin::sample(&curve, range.0, range.1));
            }
            100 => {
                let (cx, cy) = (self.num(de, 2)?, self.num(de, 3)?);
                let angle = |i: usize| -> Result<f64, String> { Ok((self.num(de, i + 1)? - cy).atan2(self.num(de, i)? - cx)) };
                let r = (self.num(de, 4)? - cx).hypot(self.num(de, 5)? - cy);
                let from = angle(4)?;
                let mut sweep = (angle(6)? - from).rem_euclid(std::f64::consts::TAU);
                if sweep < 1e-9 { sweep = std::f64::consts::TAU; }
                out.push((0..=128).map(|i| { let t = from + sweep * i as f64 / 128.0; (cx + r * t.cos(), cy + r * t.sin()) }).collect());
            }
            other => return Err(format!("boundary curve type {other} is not built")),
        }
        Ok(())
    }

    fn trimmed(&self, de: u64) -> Result<Skin, String> {
        let surface = self.spline_surface(self.ptr(de, 1)?)?;
        let (own_outer, inner) = (self.num(de, 2)? != 0.0, self.num(de, 3)? as usize);
        let boundary = |curve_on_surface: u64| -> Result<Vec<Vec<(f64, f64)>>, String> {
            let parameter = self.ptr(curve_on_surface, 3)?;
            if parameter == 0 { return Err("a boundary without its parameter-space curve".to_string()); }
            let mut pieces = Vec::new();
            self.parameter_pieces(parameter, &mut pieces)?;
            Ok(pieces)
        };
        let outer = if own_outer {
            boundary(self.ptr(de, 4)?)?
        } else {
            // the whole parameter rectangle
            let ((u0, u1), (v0, v1)) = surface.domain();
            let side = |a: (f64, f64), b: (f64, f64)| (0..=64).map(|i| { let t = i as f64 / 64.0; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }).collect();
            vec![side((u0, v0), (u1, v0)), side((u1, v0), (u1, v1)), side((u1, v1), (u0, v1)), side((u0, v1), (u0, v0))]
        };
        let mut loops = vec![outer];
        for i in 0..inner { loops.push(boundary(self.ptr(de, 5 + i)?)?); }
        Ok(Skin { surface, loops })
    }
}

/// Volumes of the closed pieces of a trimmed-surface file (no solid entity), in mm³.
pub fn skin_volumes(text: &str) -> Vec<Result<f64, String>> {
    let r = Records::new(text);
    let mut ids: Vec<u64> = r.ent.iter().filter(|(_, e)| e.0 == 144).map(|(de, _)| *de).collect();
    ids.sort_unstable();
    match ids.into_iter().map(|de| r.trimmed(de).map_err(|w| format!("face {de}: {w}"))).collect::<Result<Vec<Skin>, String>>() {
        Ok(faces) => iges_skin::volumes(&faces),
        Err(why) => vec![Err(why)],
    }
}

/// (solid DE, its volume in mm³ or why there is none)
pub fn solid_properties(text: &str) -> Vec<(u64, Result<solid::Properties, String>)> {
    let r = Records::new(text);
    let mut solids: Vec<u64> = r.ent.iter().filter(|(_, e)| e.0 == 186).map(|(de, _)| *de).collect();
    solids.sort_unstable();
    solids.into_iter().map(|de| (de, r.solid_properties(de))).collect()
}

#[cfg(test)]
mod volume_tests {
    use super::*;

    /// 80-column IGES from (type, parameters) in order; entity n gets DE 2n−1
    fn file(entities: &[(u32, String)]) -> String {
        let card = |body: String, s: char, n: usize| format!("{body:<72}{s}{n:>7}\n");
        let mut out = card("1H,,1H;,4Htest,4Htest,1Ha,1Ha,32,38,6,308,15,1Ha,1.0,2,2HMM;".to_string(), 'G', 1);
        for (i, (t, _)) in entities.iter().enumerate() {
            out += &card(format!("{t:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}", i + 1, 0, 0, 0, 0, 0, 0, 0), 'D', 2 * i + 1);
            out += &card(format!("{t:>8}{:>8}{:>8}{:>8}{:>8}", 0, 0, 1, 0), 'D', 2 * i + 2);
        }
        let mut line = 0;
        for (i, (t, p)) in entities.iter().enumerate() {
            // fields are split only at commas, over as many 64-column lines as they need
            let mut rest = format!("{t},{p};");
            while !rest.is_empty() {
                let cut = if rest.len() <= 64 { rest.len() } else { rest[..64].rfind(',').map_or(64, |c| c + 1) };
                line += 1;
                out += &card(format!("{:<64}{:>8}", &rest[..cut], 2 * i + 1), 'P', line);
                rest = rest[cut..].to_string();
            }
        }
        out
    }

    #[test]
    fn the_unit_flag_is_field_14_with_or_without_declared_delimiters() {
        for g in ["1H,,1H;,3Ha,b,3Hf.i,1Hs,1Hp,32,38,6,308,15,1Hr,1.0,1,4HINCH;", ",,3Ha,b,3Hf.i,1Hs,1Hp,32,38,6,308,15,1Hr,1.0,1,4HINCH;"] {
            assert_eq!(read(&format!("{g:<72}G      1\n")).unit_to_mm, 25.4, "{g}");
        }
    }

    /// a 2 × 3 × 4 box as six flat 128 surfaces trimmed by nothing (N1 = 0), three of them facing inwards
    #[test]
    fn a_box_of_trimmed_surfaces_has_its_volume() {
        let face = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| {
            let p: Vec<String> = [a, b, c, d].iter().flat_map(|q| q.iter().map(|x| x.to_string())).collect();
            format!("1,1,1,1,0,0,1,0,0,0,0,1,1,0,0,1,1,1,1,1,1,{},0,1,0,1", p.join(","))
        };
        // corners in the file's order: (u0,v0), (u1,v0), (u0,v1), (u1,v1)
        let quads = [
            face([0., 0., 0.], [2., 0., 0.], [0., 3., 0.], [2., 3., 0.]),
            face([0., 0., 4.], [2., 0., 4.], [0., 3., 4.], [2., 3., 4.]),
            face([0., 0., 0.], [2., 0., 0.], [0., 0., 4.], [2., 0., 4.]),
            face([0., 3., 0.], [2., 3., 0.], [0., 3., 4.], [2., 3., 4.]),
            face([0., 0., 0.], [0., 3., 0.], [0., 0., 4.], [0., 3., 4.]),
            face([2., 0., 0.], [2., 3., 0.], [2., 0., 4.], [2., 3., 4.]),
        ];
        let mut ent: Vec<(u32, String)> = Vec::new();
        for (i, q) in quads.into_iter().enumerate() {
            ent.push((128, q));
            ent.push((144, format!("{},0,0,0", 4 * i + 1)));
        }
        let v = skin_volumes(&file(&ent));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].clone().unwrap() - 24.0).abs() < 1e-6, "{v:?}");
        assert!(skin_volumes(&file(&ent[..10]))[0].is_err(), "one face missing: no volume");
    }

    #[test]
    fn a_cylinder_solid_has_its_volume() {
        // radius 2, height 5: two circles, a side face between them and two discs
        let ent: Vec<(u32, String)> = vec![
            (116, "0,0,0".into()),             // 1: origin
            (116, "0,0,5".into()),             // 3: top centre
            (123, "0,0,1".into()),             // 5: +z
            (192, "1,5,2".into()),             // 7: cylinder
            (190, "1,5".into()),               // 9: bottom plane
            (190, "3,5".into()),               // 11: top plane
            (100, "0,0,0,2,0,2,0".into()),     // 13: bottom circle
            (100, "5,0,0,2,0,2,0".into()),     // 15: top circle
            (504, "2,13,0,1,0,1,15,0,1,0,1".into()), // 17: edge list
            (508, "1,0,17,1,1,0".into()),      // 19: side, bottom rim forwards
            (508, "1,0,17,2,0,0".into()),      // 21: side, top rim backwards
            (508, "1,0,17,1,0,0".into()),      // 23: bottom disc (outward -z)
            (508, "1,0,17,2,1,0".into()),      // 25: top disc
            (510, "7,2,1,19,21".into()),       // 27
            (510, "9,1,1,23".into()),          // 29
            (510, "11,1,1,25".into()),         // 31
            (514, "3,27,1,29,0,31,1".into()),  // 33
            (186, "33,1,0".into()),            // 35
        ];
        let v = solid_properties(&file(&ent));
        assert_eq!(v.len(), 1);
        let got = v[0].1.clone().unwrap().volume;
        assert!((got - 20.0 * std::f64::consts::PI).abs() < 1e-6, "{got}");
    }
}
