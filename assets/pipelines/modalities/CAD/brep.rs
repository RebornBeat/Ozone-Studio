//! C2b — NATIVE OpenCASCADE `.brp` (BRep text) READER (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). The shape files inside an .FCStd zip.
//! Sections in order: Locations, Curve2ds, Curves, Polygon3D, PolygonOnTriangulations, Surfaces, Triangulations, TShapes. Read here:
//!  * SURFACES — every entry parsed by type with the full recursive grammar (1 plane, 2 cylinder, 3 cone, 4 sphere, 5 torus, 6 linear extrusion + basis curve,
//!    7 revolution + basis curve, 8 Bézier, 9 B-spline, 10 rectangular-trimmed + basis surface, 11 offset + basis surface); the cylinder/sphere radius and torus radii kept.
//!  * TRIANGULATIONS — the STORED tessellation (nodes, triangles; UV and normals skipped when present).
//!  * TSHAPES — counted by kind (Ve Ed Wi Fa Sh So CS Co); each FACE's surface index and, when present, its triangulation index.
//! Per-face AREA = area of the face's stored triangulation: a tessellated APPROXIMATION at the file's own deflection (stated as such; exact areas need the C5 kernel).
//! C6/C7 (EDITED 2026-11-26): VOLUME and CENTROID of each closed shell from the stored triangulations (`shells()`): vertices welded at 1e-7 × the bounding-box diagonal (stated),
//! closed = every edge used by exactly two triangles, orientation made consistent by propagation across shared edges (geometry, not OCC orientation flags), then the
//! divergence theorem. Not computed (stated): a file with Locations (nodes may be in local frames — C8), a face without a triangulation, an open or non-orientable shell.
//! Several shells are listed one by one; nesting (a cavity inside a solid) is not resolved, so no total is claimed. An entry the grammar cannot parse stops the section with a note; nothing is guessed.
use std::collections::BTreeMap;
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct BSurf { pub kind: String, pub radii: Vec<f64>, /// 2026-12-16: the surface placement as stated (OCC writes location, Z direction, X direction, Y direction): point and unit Z direction, for plane / cylinder / cone / sphere / torus
    pub origin: Option<[f64; 3]>, pub axis: Option<[f64; 3]> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct BFace { pub index: usize, pub surface: Option<usize>, pub triangulation: Option<usize>, pub area_mm2_tessellated: Option<f64> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Brep { pub surfaces: Vec<BSurf>, pub tri_areas: Vec<f64>, pub shape_counts: BTreeMap<String, usize>, pub faces: Vec<BFace>, pub notes: Vec<String>,
    /// C6: stored triangulations (nodes, 0-based triangles) kept for the shell volume
    #[serde(skip)] pub tris: Vec<(Vec<[f64; 3]>, Vec<[usize; 3]>)>,
    /// C8: number of entries in the Locations section (0 = every node is in the global frame)
    pub locations: usize }
/// C6/C7: one closed, consistently oriented shell — enclosed volume (mm³, tessellated) and centroid (mm)
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Shell { pub triangles: usize, pub volume_mm3_tessellated: f64, pub centroid_mm: [f64; 3], pub bbox_min_mm: [f64; 3], pub bbox_max_mm: [f64; 3] }
struct Tk<'a> { t: Vec<&'a str>, i: usize }
impl<'a> Tk<'a> {
    fn f(&mut self) -> Option<f64> { let x = self.t.get(self.i)?.parse::<f64>().ok()?; self.i += 1; Some(x) }
    fn u(&mut self) -> Option<usize> { self.f().map(|x| x as usize) }
    fn skip(&mut self, n: usize) -> Option<()> { for _ in 0..n { self.f()?; } Some(()) }
}
fn curve3d(k: &mut Tk) -> Option<()> {
    match k.u()? {
        1 => k.skip(6), 2 => k.skip(13), 3 => k.skip(14), 4 => k.skip(13), 5 => k.skip(14),
        6 => { let r = k.u()?; let d = k.u()?; k.skip((d + 1) * if r == 1 { 4 } else { 3 }) }
        7 => { let r = k.u()?; let _per = k.u()?; let _deg = k.u()?; let np = k.u()?; let nk = k.u()?; k.skip(np * if r == 1 { 4 } else { 3 })?; k.skip(nk * 2) }
        8 => { k.skip(2)?; curve3d(k) }
        9 => { k.skip(4)?; curve3d(k) }
        _ => None,
    }
}
fn placement(k: &mut Tk, s: &mut BSurf) -> Option<()> {
    let mut v = [0.0f64; 12];
    for x in v.iter_mut() { *x = k.f()?; }
    let n = (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt();
    if n.is_finite() && n > 1e-12 { s.origin = Some([v[0], v[1], v[2]]); s.axis = Some([v[3] / n, v[4] / n, v[5] / n]); }
    Some(())
}
fn surface(k: &mut Tk) -> Option<BSurf> {
    let t = k.u()?;
    let mut s = BSurf::default();
    match t {
        1 => { s.kind = "PLANE".into(); placement(k, &mut s)?; }
        2 => { s.kind = "CYLINDRICAL_SURFACE".into(); placement(k, &mut s)?; s.radii.push(k.f()?); }
        3 => { s.kind = "CONICAL_SURFACE".into(); placement(k, &mut s)?; s.radii.push(k.f()?); k.skip(1)?; }
        4 => { s.kind = "SPHERICAL_SURFACE".into(); placement(k, &mut s)?; s.radii.push(k.f()?); }
        5 => { s.kind = "TOROIDAL_SURFACE".into(); placement(k, &mut s)?; s.radii.push(k.f()?); s.radii.push(k.f()?); }
        6 => { s.kind = "SURFACE_OF_LINEAR_EXTRUSION".into(); k.skip(3)?; curve3d(k)?; }
        7 => { s.kind = "SURFACE_OF_REVOLUTION".into(); k.skip(6)?; curve3d(k)?; }
        8 => { s.kind = "BEZIER_SURFACE".into(); let ur = k.u()?; let vr = k.u()?; let ud = k.u()?; let vd = k.u()?; k.skip((ud + 1) * (vd + 1) * if ur == 1 || vr == 1 { 4 } else { 3 })?; }
        9 => { s.kind = "B_SPLINE_SURFACE".into(); let ur = k.u()?; let vr = k.u()?; k.skip(4)?; let nu = k.u()?; let nv = k.u()?; let nuk = k.u()?; let nvk = k.u()?; k.skip(nu * nv * if ur == 1 || vr == 1 { 4 } else { 3 })?; k.skip(2 * (nuk + nvk))?; }
        10 => { k.skip(4)?; let b = surface(k)?; s.kind = format!("TRIMMED({})", b.kind); s.radii = b.radii; }
        11 => { k.skip(1)?; let b = surface(k)?; s.kind = format!("OFFSET({})", b.kind); }
        _ => return None,
    }
    Some(s)
}
fn section<'a>(lines: &[&'a str], name: &str) -> Option<(usize, usize)> { lines.iter().position(|l| l.trim_start().starts_with(name)).and_then(|p| lines[p].split_whitespace().nth(1)?.parse().ok().map(|n| (p + 1, n))) }
pub fn read(text: &str) -> Brep {
    let lines: Vec<&str> = text.lines().collect(); let mut out = Brep::default();
    let v3 = text.contains("CASCADE Topology V3");
    out.locations = section(&lines, "Locations").map(|(_, n)| n).unwrap_or(0);
    if let Some((p, n)) = section(&lines, "Surfaces") {
        let toks: Vec<&str> = lines[p..].iter().take_while(|l| !l.trim_start().starts_with("Triangulations") && !l.trim_start().starts_with("TShapes")).flat_map(|l| l.split_whitespace()).collect();
        let mut k = Tk { t: toks, i: 0 };
        for e in 0..n { match surface(&mut k) { Some(s) => out.surfaces.push(s), None => { out.notes.push(format!("surface entry {} not parsed by the grammar — section stopped there ({} of {} read)", e + 1, e, n)); break; } } }
    }
    if let Some((p, n)) = section(&lines, "Triangulations") {
        let toks: Vec<&str> = lines[p..].iter().take_while(|l| !l.trim_start().starts_with("TShapes")).flat_map(|l| l.split_whitespace()).collect();
        let mut k = Tk { t: toks, i: 0 };
        for e in 0..n {
            let r = (|| -> Option<(f64, Vec<[f64; 3]>, Vec<[usize; 3]>)> {
                let nn = k.u()?; let nt = k.u()?; let uv = k.u()?; let nrm = if v3 { k.u()? } else { 0 }; k.skip(1)?;
                let mut pts = Vec::with_capacity(nn); for _ in 0..nn { pts.push([k.f()?, k.f()?, k.f()?]); }
                if uv == 1 { k.skip(2 * nn)?; }
                let mut a = 0.0; let mut tri: Vec<[usize; 3]> = Vec::with_capacity(nt); for _ in 0..nt { let (i, j, l) = (k.u()?.checked_sub(1)?, k.u()?.checked_sub(1)?, k.u()?.checked_sub(1)?); let (p0, p1, p2) = (pts.get(i)?, pts.get(j)?, pts.get(l)?); tri.push([i, j, l]);
                    let (u, w) = ([p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]], [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]]); let c = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]; a += 0.5 * (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(); }
                if nrm == 1 { k.skip(3 * nn)?; }
                Some((a, pts, tri))
            })();
            match r { Some((a, pts, tri)) => { out.tri_areas.push(a); out.tris.push((pts, tri)); } None => { out.notes.push(format!("triangulation {} not parsed — stopped ({} of {} read)", e + 1, e, n)); break; } }
        }
    }
    if let Some((p, _)) = section(&lines, "TShapes") {
        let mut i = p;
        while i < lines.len() {
            let t = lines[i].trim();
            if matches!(t, "Ve" | "Ed" | "Wi" | "Fa" | "Sh" | "So" | "CS" | "Co") {
                *out.shape_counts.entry(t.to_string()).or_insert(0) += 1;
                if t == "Fa" {
                    let geo: Vec<&str> = lines.get(i + 1).map(|l| l.split_whitespace().collect()).unwrap_or_default();
                    let surf = geo.get(2).and_then(|x| x.parse::<usize>().ok()).filter(|x| *x > 0);
                    let tri = lines.get(i + 2).and_then(|l| { let w: Vec<&str> = l.split_whitespace().collect(); if w.first() == Some(&"2") { w.get(1)?.parse::<usize>().ok() } else { None } });
                    let area = tri.and_then(|ti| out.tri_areas.get(ti.checked_sub(1)?).copied());
                    out.faces.push(BFace { index: out.faces.len() + 1, surface: surf, triangulation: tri, area_mm2_tessellated: area });
                }
            }
            i += 1;
        }
    }
    if out.tri_areas.is_empty() { out.notes.push("no stored triangulation in this .brp — face areas absent (exact areas need the C5 kernel)".into()); }
    out
}

/// C6/C7 (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): closed shells of the stored tessellation with their enclosed volume and centroid. Err = the reason none is computed.
pub fn shells(b: &Brep) -> Result<Vec<Shell>, String> {
    use std::collections::HashMap;
    if b.locations > 0 { return Err(format!("{} Locations in the file — triangulation nodes may be in local frames, which this reader does not apply yet (C8); volume not computed", b.locations)); }
    if b.faces.is_empty() { return Err("no faces".into()); }
    let mut tri_pts: Vec<[[f64; 3]; 3]> = Vec::new();
    for f in &b.faces {
        let Some((pts, tris)) = f.triangulation.and_then(|t| b.tris.get(t.checked_sub(1)?)) else { return Err(format!("face {} has no stored triangulation — the shell cannot be closed; volume not computed", f.index)) };
        for t in tris { tri_pts.push([pts[t[0]], pts[t[1]], pts[t[2]]]); }
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); for t in &tri_pts { for p in t { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } } }
    let diag = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt(); if !(diag > 0.0) { return Err("degenerate extent".into()); }
    let q = 1e-7 * diag; let mut ids: HashMap<[i64; 3], usize> = HashMap::new(); let mut vpos: Vec<[f64; 3]> = Vec::new();
    let mut vid = |p: &[f64; 3]| -> usize { let key = [(p[0] / q).round() as i64, (p[1] / q).round() as i64, (p[2] / q).round() as i64]; *ids.entry(key).or_insert_with(|| { vpos.push(*p); vpos.len() - 1 }) };
    let mut tv: Vec<[usize; 3]> = Vec::new(); let mut degenerate = 0usize;
    for t in &tri_pts { let v = [vid(&t[0]), vid(&t[1]), vid(&t[2])]; if v[0] == v[1] || v[1] == v[2] || v[0] == v[2] { degenerate += 1; } else { tv.push(v); } }
    // edge → [(triangle, +1 if the triangle runs min→max)]
    let mut em: HashMap<(usize, usize), Vec<(usize, i8)>> = HashMap::new();
    for (ti, v) in tv.iter().enumerate() { for k in 0..3 { let (a, c) = (v[k], v[(k + 1) % 3]); em.entry((a.min(c), a.max(c))).or_default().push((ti, if a < c { 1 } else { -1 })); } }
    if let Some((e, u)) = em.iter().find(|(_, u)| u.len() != 2) { return Err(format!("not a closed manifold shell at the weld tolerance (edge {:?} used by {} triangle(s); {} degenerate triangles skipped) — volume not computed", e, u.len(), degenerate)); }
    let mut nb: Vec<Vec<(usize, i8, i8)>> = vec![Vec::new(); tv.len()];   // (other triangle, my direction, its direction) across each edge
    for u in em.values() { let ((t1, d1), (t2, d2)) = (u[0], u[1]); nb[t1].push((t2, d1, d2)); nb[t2].push((t1, d2, d1)); }
    let mut flip: Vec<Option<i8>> = vec![None; tv.len()]; let mut out = Vec::new();
    for seed in 0..tv.len() {
        if flip[seed].is_some() { continue; }
        flip[seed] = Some(1); let mut stack = vec![seed]; let mut comp = vec![seed];
        while let Some(t) = stack.pop() { let ft = flip[t].unwrap();
            for &(o, dm, dother) in &nb[t] { let need = -(dm * ft) * dother;   // across a shared edge the two oriented traversals must be opposite
                match flip[o] { None => { flip[o] = Some(need); stack.push(o); comp.push(o); } Some(f) if f != need => return Err("non-orientable shell (orientation propagation conflict) — volume not computed".into()), _ => {} } } }
        let (mut v6, mut c) = (0.0f64, [0.0f64; 3]); let (mut clo, mut chi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &t in &comp { let mut v = tv[t]; if flip[t] == Some(-1) { v.swap(1, 2); } let (a, bb, cc) = (vpos[v[0]], vpos[v[1]], vpos[v[2]]);
            let d = a[0] * (bb[1] * cc[2] - bb[2] * cc[1]) - a[1] * (bb[0] * cc[2] - bb[2] * cc[0]) + a[2] * (bb[0] * cc[1] - bb[1] * cc[0]); v6 += d;
            for k in 0..3 { c[k] += d * (a[k] + bb[k] + cc[k]); clo[k] = clo[k].min(a[k]).min(bb[k]).min(cc[k]); chi[k] = chi[k].max(a[k]).max(bb[k]).max(cc[k]); } }
        if v6 == 0.0 { return Err("a shell encloses zero volume (flat) — not computed".into()); }
        out.push(Shell { triangles: comp.len(), volume_mm3_tessellated: (v6 / 6.0).abs(), centroid_mm: [c[0] / (4.0 * v6), c[1] / (4.0 * v6), c[2] / (4.0 * v6)], bbox_min_mm: clo, bbox_max_mm: chi });
    }
    Ok(out)
}
