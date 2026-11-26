//! C2b — NATIVE OpenCASCADE `.brp` (BRep text) READER (written 2026-11-25; EDITED, not compiled, not tested). The shape files inside an .FCStd zip.
//! Sections in order: Locations, Curve2ds, Curves, Polygon3D, PolygonOnTriangulations, Surfaces, Triangulations, TShapes. Read here:
//!  * SURFACES — every entry parsed by type with the full recursive grammar (1 plane, 2 cylinder, 3 cone, 4 sphere, 5 torus, 6 linear extrusion + basis curve,
//!    7 revolution + basis curve, 8 Bézier, 9 B-spline, 10 rectangular-trimmed + basis surface, 11 offset + basis surface); the cylinder/sphere radius and torus radii kept.
//!  * TRIANGULATIONS — the STORED tessellation (nodes, triangles; UV and normals skipped when present).
//!  * TSHAPES — counted by kind (Ve Ed Wi Fa Sh So CS Co); each FACE's surface index and, when present, its triangulation index.
//! Per-face AREA = area of the face's stored triangulation: a tessellated APPROXIMATION at the file's own deflection (stated as such; exact areas need the C5 kernel).
//! Volume is NOT computed (needs shell orientation and Locations — stated). An entry the grammar cannot parse stops the section with a note; nothing is guessed.
use std::collections::BTreeMap;
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct BSurf { pub kind: String, pub radii: Vec<f64> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct BFace { pub index: usize, pub surface: Option<usize>, pub triangulation: Option<usize>, pub area_mm2_tessellated: Option<f64> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Brep { pub surfaces: Vec<BSurf>, pub tri_areas: Vec<f64>, pub shape_counts: BTreeMap<String, usize>, pub faces: Vec<BFace>, pub notes: Vec<String> }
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
fn surface(k: &mut Tk) -> Option<BSurf> {
    let t = k.u()?;
    let mut s = BSurf::default();
    match t {
        1 => { s.kind = "PLANE".into(); k.skip(12)?; }
        2 => { s.kind = "CYLINDRICAL_SURFACE".into(); k.skip(12)?; s.radii.push(k.f()?); }
        3 => { s.kind = "CONICAL_SURFACE".into(); k.skip(12)?; s.radii.push(k.f()?); k.skip(1)?; }
        4 => { s.kind = "SPHERICAL_SURFACE".into(); k.skip(12)?; s.radii.push(k.f()?); }
        5 => { s.kind = "TOROIDAL_SURFACE".into(); k.skip(12)?; s.radii.push(k.f()?); s.radii.push(k.f()?); }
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
    if let Some((p, n)) = section(&lines, "Surfaces") {
        let toks: Vec<&str> = lines[p..].iter().take_while(|l| !l.trim_start().starts_with("Triangulations") && !l.trim_start().starts_with("TShapes")).flat_map(|l| l.split_whitespace()).collect();
        let mut k = Tk { t: toks, i: 0 };
        for e in 0..n { match surface(&mut k) { Some(s) => out.surfaces.push(s), None => { out.notes.push(format!("surface entry {} not parsed by the grammar — section stopped there ({} of {} read)", e + 1, e, n)); break; } } }
    }
    if let Some((p, n)) = section(&lines, "Triangulations") {
        let toks: Vec<&str> = lines[p..].iter().take_while(|l| !l.trim_start().starts_with("TShapes")).flat_map(|l| l.split_whitespace()).collect();
        let mut k = Tk { t: toks, i: 0 };
        for e in 0..n {
            let r = (|| -> Option<f64> {
                let nn = k.u()?; let nt = k.u()?; let uv = k.u()?; let nrm = if v3 { k.u()? } else { 0 }; k.skip(1)?;
                let mut pts = Vec::with_capacity(nn); for _ in 0..nn { pts.push([k.f()?, k.f()?, k.f()?]); }
                if uv == 1 { k.skip(2 * nn)?; }
                let mut a = 0.0; for _ in 0..nt { let (i, j, l) = (k.u()?.checked_sub(1)?, k.u()?.checked_sub(1)?, k.u()?.checked_sub(1)?); let (p0, p1, p2) = (pts.get(i)?, pts.get(j)?, pts.get(l)?);
                    let (u, w) = ([p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]], [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]]); let c = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]; a += 0.5 * (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(); }
                if nrm == 1 { k.skip(3 * nn)?; }
                Some(a)
            })();
            match r { Some(a) => out.tri_areas.push(a), None => { out.notes.push(format!("triangulation {} not parsed — stopped ({} of {} read)", e + 1, e, n)); break; } }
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
