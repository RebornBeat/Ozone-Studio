//! C1 — NATIVE STEP (ISO 10303-21, AP203/AP214/AP242) READER → B-REP (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). Replaces FreeCAD for READING and GRAPHING
//! STEP files (FreeCAD stays only for Tier 3 regeneration). A Part-21 file IS a graph: every DATA instance is `#id = ENTITY(args…)` whose args reference other
//! instances by `#id`. This module (1) parses EVERY instance (simple and complex `( A(..) B(..) )` instances; strings, enumerations `.X.`, numbers, references, lists,
//! `$` and `*`), (2) walks the topology MANIFOLD_SOLID_BREP / BREP_WITH_VOIDS / SHELL_BASED_SURFACE_MODEL → CLOSED_SHELL / OPEN_SHELL → ADVANCED_FACE → FACE(_OUTER)_BOUND →
//! EDGE_LOOP → ORIENTED_EDGE → EDGE_CURVE → VERTEX_POINT → CARTESIAN_POINT, and (3) returns bodies / faces / edges / vertices with EXACT topology (face adjacency through
//! shared EDGE_CURVEs), exact surface / curve TYPES, exact plane normals (AXIS2_PLACEMENT_3D axis), exact LINE edge lengths, vertex positions in the file's length unit
//! (converted to mm when the unit is SI metre with a prefix, or a conversion-based inch). NOT measured here (Tier 2, stated in `notes`, never filled with a placeholder):
//! face areas, true surface centroids (solid volume: solid.rs), lengths of non-line edges.
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone)]
pub enum Val { Ref(u64), Str(String), Enum(String), Num(f64), List(Vec<Val>), Typed(String, Vec<Val>), Null, Star }
#[derive(Debug, Clone)]
pub struct Ent { pub name: String, pub args: Vec<Val>, pub parts: Vec<(String, Vec<Val>)> }

fn tokenize_value(s: &[u8], i: &mut usize) -> Result<Val, String> {
    let ws = |i: &mut usize| { while *i < s.len() && (s[*i] as char).is_whitespace() { *i += 1; } };
    ws(i);
    if *i >= s.len() { return Err("unexpected end of value".into()); }
    let c = s[*i] as char;
    match c {
        '#' => { *i += 1; let st = *i; while *i < s.len() && (s[*i] as char).is_ascii_digit() { *i += 1; } std::str::from_utf8(&s[st..*i]).ok().and_then(|x| x.parse().ok()).map(Val::Ref).ok_or_else(|| "bad reference".into()) }
        '\'' => { *i += 1; let mut out = String::new(); while *i < s.len() { if s[*i] == b'\'' { if *i + 1 < s.len() && s[*i + 1] == b'\'' { out.push('\''); *i += 2; continue; } *i += 1; break; } out.push(s[*i] as char); *i += 1; } Ok(Val::Str(out)) }
        '.' => { *i += 1; let st = *i; while *i < s.len() && s[*i] != b'.' { *i += 1; } let e = String::from_utf8_lossy(&s[st..*i]).to_string(); *i += 1; Ok(Val::Enum(e)) }
        '$' => { *i += 1; Ok(Val::Null) }
        '*' => { *i += 1; Ok(Val::Star) }
        '(' => { *i += 1; let mut v = Vec::new(); loop { ws(i); if *i < s.len() && s[*i] == b')' { *i += 1; break; } v.push(tokenize_value(s, i)?); ws(i); if *i < s.len() && s[*i] == b',' { *i += 1; } } Ok(Val::List(v)) }
        c if c == '-' || c == '+' || c.is_ascii_digit() => { let st = *i; *i += 1; while *i < s.len() && { let d = s[*i] as char; d.is_ascii_digit() || d == '.' || d == 'E' || d == 'e' || d == '-' || d == '+' } { *i += 1; } std::str::from_utf8(&s[st..*i]).ok().and_then(|x| x.parse().ok()).map(Val::Num).ok_or_else(|| "bad number".into()) }
        c if c.is_ascii_alphabetic() || c == '_' => { let st = *i; while *i < s.len() && ((s[*i] as char).is_ascii_alphanumeric() || s[*i] == b'_') { *i += 1; } let name = String::from_utf8_lossy(&s[st..*i]).to_uppercase(); ws(i); if *i < s.len() && s[*i] == b'(' { if let Val::List(v) = tokenize_value(s, i)? { return Ok(Val::Typed(name, v)); } } Ok(Val::Enum(name)) }
        _ => Err(format!("unexpected character '{c}'")),
    }
}

/// Parse the DATA section: every instance, keyed by id. Errors are collected per instance (the file is not rejected for one bad line — the bad ones are returned).
pub fn parse(text: &str) -> (BTreeMap<u64, Ent>, Vec<String>) {
    let mut out = BTreeMap::new(); let mut errs = Vec::new();
    let up = text.to_string();
    let Some(ds) = up.find("DATA;") else { errs.push("no DATA; section".into()); return (out, errs) };
    let body = &up[ds + 5..up[ds..].find("ENDSEC;").map(|e| ds + e).unwrap_or(up.len())];
    // split instances at top-level ';' (strings may contain ';')
    let b = body.as_bytes(); let (mut st, mut instr, mut depth) = (0usize, false, 0i32);
    let mut chunks = Vec::new();
    for (k, &ch) in b.iter().enumerate() { match ch { b'\'' => instr = !instr, b'(' if !instr => depth += 1, b')' if !instr => depth -= 1, b';' if !instr && depth == 0 => { chunks.push(&body[st..k]); st = k + 1; } _ => {} } }
    for ch in chunks {
        let t = ch.trim(); if t.is_empty() { continue; }
        let Some(eq) = t.find('=') else { errs.push(format!("no '=' in instance: {}", &t[..t.len().min(80)])); continue };
        let id: u64 = match t[..eq].trim().trim_start_matches('#').parse() { Ok(v) => v, Err(_) => { errs.push(format!("bad id: {}", &t[..eq.min(40)])); continue } };
        let rhs = t[eq + 1..].trim().as_bytes(); let mut i = 0usize;
        match tokenize_value(rhs, &mut i) {
            Ok(Val::Typed(name, args)) => { out.insert(id, Ent { name, args, parts: vec![] }); }
            Ok(Val::List(items)) => { let parts: Vec<(String, Vec<Val>)> = items.into_iter().filter_map(|v| if let Val::Typed(n, a) = v { Some((n, a)) } else { None }).collect(); out.insert(id, Ent { name: "COMPLEX".into(), args: vec![], parts }); }
            Ok(_) => errs.push(format!("#{id}: not an entity instance")),
            Err(e) => errs.push(format!("#{id}: {e}")),
        }
    }
    (out, errs)
}

fn r(v: &Val) -> Option<u64> { if let Val::Ref(x) = v { Some(*x) } else { None } }
fn refs(v: &Val) -> Vec<u64> { if let Val::List(l) = v { l.iter().filter_map(r).collect() } else { vec![] } }
fn nums(v: &Val) -> Vec<f64> { if let Val::List(l) = v { l.iter().filter_map(|x| if let Val::Num(n) = x { Some(*n) } else { None }).collect() } else { vec![] } }
fn names(e: &Ent) -> Vec<String> { if e.name == "COMPLEX" { e.parts.iter().map(|p| p.0.clone()).collect() } else { vec![e.name.clone()] } }

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct StepFace { /// 2026-12-16: the axis (point in mm, unit direction) of a cylindrical, conical or toroidal face, from its AXIS2_PLACEMENT_3D
    pub axis: Option<([f64; 3], [f64; 3])>, pub reversed: bool, pub cylinder_radius_mm: Option<f64>, pub id: u64, pub body: u64, pub surface: String, pub normal: Option<[f64; 3]>, pub edges: Vec<u64>, pub outer_edges: Vec<u64>, pub adjacent: Vec<u64>, /// C4 (2026-11-25): each bound's vertex ids in loop order (orientation applied) + whether it is the outer bound + whether every edge of it is a LINE
    pub loops: Vec<(bool, Vec<u64>, bool)>, /// exact area for a PLANE face bounded only by LINE edges (Newell, outer − holes); None otherwise
    pub area_mm2: Option<f64>, /// centroid of the face's own area
    pub centroid_mm: Option<[f64; 3]> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct StepEdge { pub id: u64, pub v1: u64, pub v2: u64, pub curve: String, pub length: Option<f64>, pub faces: Vec<u64>, /// how many times face loops run along it (a seam: twice by one face)
    pub uses: usize }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct StepBody { pub id: u64, pub name: String, pub closed: bool, pub faces: Vec<u64>, pub volume_mm3: Option<f64>,
    /// area, centre of mass and moments of inertia at unit density, from the same integration as the volume
    pub area_mm2: Option<f64>, pub centroid_mm: Option<[f64; 3]>, pub inertia_mm5: Option<[f64; 3]> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Brep { pub bodies: Vec<StepBody>, pub faces: Vec<StepFace>, pub edges: Vec<StepEdge>, pub vertices: BTreeMap<u64, [f64; 3]>, pub unit_to_mm: f64, pub unit: String, pub entity_count: usize, pub entity_types: BTreeMap<String, usize>, pub parse_errors: Vec<String>, pub notes: Vec<String> }

/// Length unit → mm factor from the file's unit entities (SI_UNIT with a prefix on METRE; CONVERSION_BASED_UNIT 'INCH'). Unknown → 1.0 and a note.
fn unit_factor(ents: &BTreeMap<u64, Ent>) -> (f64, String) {
    for e in ents.values() { for (n, a) in if e.name == "COMPLEX" { e.parts.clone() } else { vec![(e.name.clone(), e.args.clone())] } {
        if n == "CONVERSION_BASED_UNIT" { if let Some(Val::Str(s)) = a.first() { if s.to_uppercase().contains("INCH") { return (25.4, "inch".into()); } } }
        if n == "SI_UNIT" && a.iter().any(|x| matches!(x, Val::Enum(m) if m == "METRE")) {
            let pre = a.iter().find_map(|x| if let Val::Enum(p) = x { if p != "METRE" { Some(p.clone()) } else { None } } else { None });
            return match pre.as_deref() { Some("MILLI") => (1.0, "mm".into()), Some("CENTI") => (10.0, "cm".into()), None => (1000.0, "m".into()), Some("MICRO") => (0.001, "µm".into()), Some(p) => (1.0, format!("{p}METRE (unrecognised prefix, treated as mm)")) };
        }
    } }
    (1.0, "unknown (no length unit found — values treated as mm)".into())
}

/// Exact volume (mm³) of a closed body bounded by planar faces (line or full-circle loops) and full cylinder bands, by the divergence
/// theorem: V = ⅓ Σ ∫ r·n dA. A plane gives (p·n)A/3; a full cylinder of radius R gives ±R·A/3 (its centre's part cancels round the
/// turn). A body with any other face, or a void, has no value here — the reason names it.
pub fn body_volume_mm3(b: &Brep, body: &StepBody) -> Result<f64, String> {
    if !body.closed { return Err("the body is not closed".to_string()); }
    let mut six = 0.0; // 3·V
    for id in &body.faces {
        let f = b.faces.iter().find(|f| f.id == *id).ok_or_else(|| format!("face #{id} was not read"))?;
        let area = f.area_mm2.ok_or_else(|| format!("face #{id} ({}) has no exact area", f.surface))?;
        let sense = if f.reversed { -1.0 } else { 1.0 };
        if f.surface == "PLANE" {
            let n = f.normal.ok_or_else(|| format!("face #{id}: no plane normal"))?;
            let p = f.loops.iter().flat_map(|l| l.1.iter()).find_map(|v| b.vertices.get(v)).ok_or_else(|| format!("face #{id}: no vertex on the plane"))?;
            six += sense * (p[0] * n[0] + p[1] * n[1] + p[2] * n[2]) * area;
        } else if let Some(r) = f.cylinder_radius_mm {
            six += sense * r * area;
        } else {
            return Err(format!("face #{id} is a {}: volume of such a surface is not built", f.surface));
        }
    }
    Ok((six / 3.0).abs())
}

#[cfg(test)]
mod volume_tests {
    use super::*;
    /// a tube along z: outer radius 3, bore radius 1, length 5 — volume π(9-1)·5
    #[test]
    fn a_tube_has_its_exact_volume() {
        let mut b = Brep::default();
        let pi = std::f64::consts::PI;
        b.vertices = [(1u64, [3.0, 0.0, 0.0]), (2, [3.0, 0.0, 5.0])].into_iter().collect();
        let plane = |id: u64, nz: f64, v: u64| StepFace { id, surface: "PLANE".into(), normal: Some([0.0, 0.0, nz]), loops: vec![(true, vec![v], false)], area_mm2: Some(8.0 * pi), ..Default::default() };
        let cyl = |id: u64, r: f64, reversed: bool| StepFace { id, surface: "CYLINDRICAL_SURFACE".into(), reversed, cylinder_radius_mm: Some(r), area_mm2: Some(2.0 * pi * r * 5.0), ..Default::default() };
        b.faces = vec![plane(10, -1.0, 1), plane(11, 1.0, 2), cyl(12, 3.0, false), cyl(13, 1.0, true)];
        let body = StepBody { id: 1, name: "tube".into(), closed: true, faces: vec![10, 11, 12, 13], volume_mm3: None, area_mm2: None, centroid_mm: None, inertia_mm5: None };
        assert!((body_volume_mm3(&b, &body).unwrap() - 40.0 * pi).abs() < 1e-9);
        b.faces[2].cylinder_radius_mm = None;
        assert!(body_volume_mm3(&b, &body).is_err());
    }
}

/// The HEADER's FILE_NAME: time stamp, authors, organisations, preprocessor, originating system (2026-12-14: these were in the file and returned empty).
pub fn header_file_name(text: &str) -> Option<Vec<Val>> {
    let head = &text[..text.find("DATA;").unwrap_or(text.len())];
    let at = head.find("FILE_NAME")? + "FILE_NAME".len();
    let mut i = 0usize;
    match tokenize_value(head[at..].trim_start().as_bytes(), &mut i) { Ok(Val::List(l)) => Some(l), _ => None }
}

/// The texts of a header value: a string, or the non-empty strings of a list.
pub fn header_text(v: &Val) -> Option<String> {
    let s = match v { Val::Str(s) => s.clone(), Val::List(l) => l.iter().filter_map(|x| if let Val::Str(s) = x { (!s.is_empty()).then(|| s.clone()) } else { None }).collect::<Vec<_>>().join(", "), _ => String::new() };
    (!s.is_empty()).then_some(s)
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn len3(a: [f64; 3]) -> f64 { dot3(a, a).sqrt() }

/// Point of a (rational) B-spline at `t` (de Boor in homogeneous coordinates).
fn de_boor(p: usize, knots: &[f64], cps: &[[f64; 4]], t: f64) -> [f64; 3] {
    let mut k = p;
    while k + 1 < cps.len() && t >= knots[k + 1] { k += 1; }
    let mut d: Vec<[f64; 4]> = (0..=p).map(|j| cps[k - p + j]).collect();
    for r in 1..=p { for j in (r..=p).rev() {
        let (lo, hi) = (knots[j + k - p], knots[j + 1 + k - r]);
        let a = if hi > lo { (t - lo) / (hi - lo) } else { 0.0 };
        for c in 0..4 { d[j][c] = (1.0 - a) * d[j - 1][c] + a * d[j][c]; }
    } }
    let w = d[p][3];
    [d[p][0] / w, d[p][1] / w, d[p][2] / w]
}

/// Length of a curve given as a function of its parameter: chords, halving until the sum stops changing (1 part in 10⁹).
fn refine_length(f: impl Fn(f64) -> [f64; 3], a: f64, b: f64) -> f64 {
    let sum = |n: usize| { let mut last = f(a); let mut s = 0.0; for i in 1..=n { let p = f(a + (b - a) * i as f64 / n as f64); s += len3(sub3(p, last)); last = p; } s };
    let (mut n, mut s) = (64usize, sum(64));
    while n < (1 << 22) { n *= 2; let next = sum(n); if (next - s).abs() <= 1e-9 * next.max(1e-12) { return next; } s = next; }
    s
}

/// Length of the part of an edge's curve between its two vertices: LINE, CIRCLE, ELLIPSE, (rational) B-spline, and the 3D curve under
/// SURFACE_CURVE / SEAM_CURVE. None = a curve form that is not evaluated, or a spline whose ends are not the edge's vertices.
fn edge_length(ents: &BTreeMap<u64, Ent>, curve_id: u64, a: [f64; 3], b: [f64; 3], same_vertex: bool, same_sense: bool, k: f64) -> Option<f64> {
    let get = |id: u64| ents.get(&id);
    let c = get(curve_id)?;
    let point = |id: u64| -> Option<[f64; 3]> { let v = nums(get(id)?.args.get(1)?); (v.len() == 3).then(|| [v[0] * k, v[1] * k, v[2] * k]) };
    let num = |v: Option<&Val>| if let Some(Val::Num(x)) = v { Some(*x) } else { None };
    if c.name == "SURFACE_CURVE" || c.name == "SEAM_CURVE" { return edge_length(ents, r(c.args.get(1)?)?, a, b, same_vertex, same_sense, k); }
    if c.name == "LINE" { return Some(len3(sub3(b, a))); }
    if c.name == "CIRCLE" || c.name == "ELLIPSE" {
        let ax = get(r(c.args.get(1)?)?)?;
        let dirv = |id: u64| -> Option<[f64; 3]> { let v = nums(get(id)?.args.get(1)?); if v.len() != 3 { return None; } let n = len3([v[0], v[1], v[2]]); (n > 0.0).then(|| [v[0] / n, v[1] / n, v[2] / n]) };
        let o = point(r(ax.args.get(1)?)?)?;
        let z = ax.args.get(2).and_then(r).and_then(dirv).unwrap_or([0.0, 0.0, 1.0]);
        let mut x = ax.args.get(3).and_then(r).and_then(dirv).unwrap_or(if z[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
        let along = dot3(x, z); for i in 0..3 { x[i] -= along * z[i]; } let n = len3(x); if n == 0.0 { return None; } for v in x.iter_mut() { *v /= n; }
        let y = [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]];
        let ra = num(c.args.get(2))? * k; let rb = if c.name == "ELLIPSE" { num(c.args.get(3))? * k } else { ra };
        let angle = |p: [f64; 3]| { let d = sub3(p, o); (dot3(d, y) / rb).atan2(dot3(d, x) / ra) };
        let tau = std::f64::consts::TAU;
        let (from, to) = if same_sense { (angle(a), angle(b)) } else { (angle(b), angle(a)) };
        let mut sweep = (to - from).rem_euclid(tau); if same_vertex || sweep == 0.0 { sweep = tau; }
        if c.name == "CIRCLE" { return Some(ra * sweep); }
        return Some(refine_length(|t| [o[0] + ra * t.cos() * x[0] + rb * t.sin() * y[0], o[1] + ra * t.cos() * x[1] + rb * t.sin() * y[1], o[2] + ra * t.cos() * x[2] + rb * t.sin() * y[2]], from, from + sweep));
    }
    // B-spline: one instance (B_SPLINE_CURVE_WITH_KNOTS) or a complex one (curve + knots + rational weights)
    let part = |n: &str| c.parts.iter().find(|p| p.0 == n).map(|p| p.1.as_slice());
    let (degree, ctrl, mults, knot_values, weights) = if c.name == "B_SPLINE_CURVE_WITH_KNOTS" {
        (num(c.args.get(1))?, refs(c.args.get(2)?), nums(c.args.get(6)?), nums(c.args.get(7)?), None)
    } else {
        let base = part("B_SPLINE_CURVE")?; let kn = part("B_SPLINE_CURVE_WITH_KNOTS")?;
        (num(base.first())?, refs(base.get(1)?), nums(kn.first()?), nums(kn.get(1)?), part("RATIONAL_B_SPLINE_CURVE").and_then(|w| w.first()).map(nums))
    };
    let p = degree as usize;
    let knots: Vec<f64> = knot_values.iter().zip(&mults).flat_map(|(v, m)| std::iter::repeat(*v).take(*m as usize)).collect();
    let cps: Vec<[f64; 4]> = ctrl.iter().enumerate().map(|(i, id)| point(*id).map(|q| { let w = weights.as_ref().and_then(|w| w.get(i).copied()).unwrap_or(1.0); [q[0] * w, q[1] * w, q[2] * w, w] })).collect::<Option<Vec<_>>>()?;
    if p == 0 || cps.len() <= p || knots.len() != cps.len() + p + 1 { return None; }
    let (t0, t1) = (knots[p], knots[cps.len()]);
    let (start, end) = (de_boor(p, &knots, &cps, t0), de_boor(p, &knots, &cps, t1));
    let tol = 1e-6 * (1.0 + len3(sub3(b, a)));
    let whole = (len3(sub3(start, a)) <= tol && len3(sub3(end, b)) <= tol) || (len3(sub3(start, b)) <= tol && len3(sub3(end, a)) <= tol);
    if !whole { return None; }
    Some(refine_length(|t| de_boor(p, &knots, &cps, t), t0, t1))
}

pub fn brep(text: &str) -> Brep {
    let (ents, parse_errors) = parse(text);
    let (k, unit) = unit_factor(&ents);
    let mut b = Brep { unit_to_mm: k, unit, entity_count: ents.len(), parse_errors, ..Default::default() };
    for e in ents.values() { for n in names(e) { *b.entity_types.entry(n).or_insert(0) += 1; } }
    let get = |id: u64| ents.get(&id);
    let point = |id: u64| -> Option<[f64; 3]> { let e = get(id)?; if e.name != "CARTESIAN_POINT" { return None; } let c = nums(e.args.get(1)?); if c.len() >= 3 { Some([c[0] * k, c[1] * k, c[2] * k]) } else if c.len() == 2 { Some([c[0] * k, c[1] * k, 0.0]) } else { None } };
    let dir = |id: u64| -> Option<[f64; 3]> { let e = get(id)?; let c = nums(e.args.get(1)?); if c.len() == 3 { let n = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(); if n > 0.0 { return Some([c[0] / n, c[1] / n, c[2] / n]); } } None };
    let surface_of = |id: u64| -> (String, Option<[f64; 3]>) {
        let Some(e) = get(id) else { return ("Unrecognised".into(), None) };
        let ns = names(e); let n = ns.iter().find(|x| x.ends_with("SURFACE") || *x == "PLANE").cloned().unwrap_or_else(|| ns.join("+"));
        let normal = if e.name == "PLANE" { e.args.get(1).and_then(r).and_then(get).and_then(|ax| ax.args.get(2).and_then(r)).and_then(dir) } else { None };
        (n, normal)
    };
    let axis_of = |id: u64| -> Option<([f64; 3], [f64; 3])> {
        let e = get(id)?;
        if !matches!(e.name.as_str(), "CYLINDRICAL_SURFACE" | "CONICAL_SURFACE" | "TOROIDAL_SURFACE") { return None; }
        let ax = get(e.args.get(1).and_then(r)?)?;
        if ax.name != "AXIS2_PLACEMENT_3D" { return None; }
        let origin = point(ax.args.get(1).and_then(r)?)?;
        // ISO 10303-42: an omitted axis is (0, 0, 1); a stated one that cannot be read is no axis at all
        let direction = match ax.args.get(2) { Some(Val::Null) | None => [0.0, 0.0, 1.0], Some(v) => dir(r(v)?)? };
        Some((origin, direction))
    };
    let mut edge_faces: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut edges: BTreeMap<u64, StepEdge> = BTreeMap::new();
    let mut face_body: HashMap<u64, u64> = HashMap::new();
    for (id, e) in &ents {
        let (closed, shells) = match e.name.as_str() {
            "MANIFOLD_SOLID_BREP" => (true, e.args.get(1).and_then(r).into_iter().collect::<Vec<_>>()),
            "BREP_WITH_VOIDS" => (true, { let mut v: Vec<u64> = e.args.get(1).and_then(r).into_iter().collect(); v.extend(e.args.get(2).map(refs).unwrap_or_default()); v }),
            "SHELL_BASED_SURFACE_MODEL" => (false, e.args.get(1).map(refs).unwrap_or_default()),
            _ => continue,
        };
        let mut body = StepBody { id: *id, name: match e.args.first() { Some(Val::Str(s)) => s.clone(), _ => String::new() }, closed, faces: vec![], volume_mm3: None, area_mm2: None, centroid_mm: None, inertia_mm5: None };
        for sh in shells { if let Some(s) = get(sh) { if s.name == "CLOSED_SHELL" || s.name == "OPEN_SHELL" || s.name == "ORIENTED_CLOSED_SHELL" { for f in s.args.get(1).map(refs).unwrap_or_default() { body.faces.push(f); face_body.insert(f, *id); } } } }
        b.bodies.push(body);
    }
    for (fid, e) in &ents {
        if e.name != "ADVANCED_FACE" && e.name != "FACE_SURFACE" { continue; }
        let (surface, normal) = e.args.get(2).and_then(r).map(surface_of).unwrap_or(("Unrecognised".into(), None));
        let reversed = matches!(e.args.get(3), Some(Val::Enum(s)) if s == "F"); // ADVANCED_FACE same_sense
        let axis = e.args.get(2).and_then(r).and_then(axis_of);
        let mut f = StepFace { axis, reversed, id: *fid, body: face_body.get(fid).copied().unwrap_or(0), surface, normal, ..Default::default() };
        for bound in e.args.get(1).map(refs).unwrap_or_default() {
            let Some(bd) = get(bound) else { continue }; let outer = bd.name == "FACE_OUTER_BOUND";
            let Some(lp) = bd.args.get(1).and_then(r).and_then(get) else { continue };
            let mut lverts: Vec<u64> = Vec::new(); let mut all_lines = true;
            for oe in lp.args.get(1).map(refs).unwrap_or_default() {
                let Some(o) = get(oe) else { continue }; let Some(ec_id) = o.args.get(3).and_then(r) else { continue }; let Some(ec) = get(ec_id) else { continue };
                f.edges.push(ec_id); if outer { f.outer_edges.push(ec_id); }
                // loop order: an ORIENTED_EDGE with orientation .T. runs v1 → v2 of its EDGE_CURVE, .F. runs v2 → v1
                let fwd = !matches!(o.args.get(4), Some(Val::Enum(e)) if e == "F");
                let (v1, v2) = (ec.args.get(1).and_then(r).unwrap_or(0), ec.args.get(2).and_then(r).unwrap_or(0));
                lverts.push(if fwd { v1 } else { v2 }); let _ = v2;
                let cname = ec.args.get(3).and_then(r).and_then(get).map(|c| c.name.clone()).unwrap_or_default(); if cname != "LINE" { all_lines = false; }
                edge_faces.entry(ec_id).or_default().push(*fid);
                edges.entry(ec_id).or_insert_with(|| {
                    let vp = |v: Option<&Val>| v.and_then(r).and_then(get).and_then(|vx| vx.args.get(1).and_then(r)).and_then(point);
                    let (v1, v2) = (ec.args.get(1).and_then(r).unwrap_or(0), ec.args.get(2).and_then(r).unwrap_or(0));
                    // the curve's own type: a SURFACE_CURVE / SEAM_CURVE only wraps the 3D curve (2026-12-14: every wrapped edge was typed "Other")
                    let mut curve = ec.args.get(3).and_then(r);
                    while let Some(inner) = curve.and_then(get).filter(|c| c.name == "SURFACE_CURVE" || c.name == "SEAM_CURVE").and_then(|c| c.args.get(1).and_then(r)) { curve = Some(inner); }
                    let cn = curve.and_then(get).map(|c| names(c).into_iter().find(|n| n.ends_with("CURVE") || matches!(n.as_str(), "LINE" | "CIRCLE" | "ELLIPSE" | "PARABOLA" | "HYPERBOLA")).unwrap_or_else(|| names(c).join("+"))).unwrap_or_else(|| "Unrecognised".into());
                    let sense = !matches!(ec.args.get(4), Some(Val::Enum(e)) if e == "F");
                    let length = match (vp(ec.args.get(1)), vp(ec.args.get(2)), ec.args.get(3).and_then(r)) { (Some(a), Some(c), Some(cid)) => edge_length(&ents, cid, a, c, v1 == v2, sense, k), _ => None };
                    StepEdge { id: ec_id, v1, v2, curve: cn, length, faces: vec![], uses: 0 }
                });
            }
            f.loops.push((outer, lverts, all_lines));
        }
        b.faces.push(f);
    }
    for (eid, fs) in &edge_faces { if let Some(ed) = edges.get_mut(eid) { ed.uses = fs.len(); let mut v = fs.clone(); v.sort(); v.dedup(); ed.faces = v; } }
    let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
    for fs in edge_faces.values() { for a in fs { for c in fs { if a != c { adj.entry(*a).or_default().push(*c); } } } }
    for f in b.faces.iter_mut() { let mut v = adj.remove(&f.id).unwrap_or_default(); v.sort(); v.dedup(); f.adjacent = v; f.edges.sort(); f.edges.dedup(); }
    for ed in edges.values() { for vid in [ed.v1, ed.v2] { if let Some(p) = get(vid).and_then(|vx| vx.args.get(1).and_then(r)).and_then(point) { b.vertices.insert(vid, p); } } }
    b.edges = edges.into_values().collect();
    // C4 (EDITED 2026-11-25): EXACT area of PLANE faces bounded only by LINE edges — Newell's polygon area of each loop (vertex positions in mm), outer minus holes
    let newell = |ids: &[u64]| -> Option<f64> { let p: Vec<[f64; 3]> = ids.iter().map(|v| b.vertices.get(v).copied()).collect::<Option<Vec<_>>>()?; if p.len() < 3 { return None; } let mut n = [0f64; 3]; for i in 0..p.len() { let (a, c) = (p[i], p[(i + 1) % p.len()]); n[0] += (a[1] - c[1]) * (a[2] + c[2]); n[1] += (a[2] - c[2]) * (a[0] + c[0]); n[2] += (a[0] - c[0]) * (a[1] + c[1]); } Some(0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()) };
    // a cylinder's radius is stated on its surface whatever bounds the face (2026-12-14: it was kept only for a full band, so partial
    // cylinders had no curvature)
    for f in b.faces.iter_mut().filter(|f| f.surface == "CYLINDRICAL_SURFACE") {
        f.cylinder_radius_mm = get(f.id).and_then(|e| e.args.get(2).and_then(r)).and_then(get).and_then(|s| if let Some(Val::Num(x)) = s.args.get(2) { Some(x * k) } else { None });
    }
    for f in b.faces.iter_mut() {
        if f.surface != "PLANE" || f.loops.is_empty() || !f.loops.iter().all(|l| l.2) { continue; }
        let mut a = 0.0; let mut ok = true;
        for (outer, ids, _) in &f.loops { match newell(ids) { Some(x) => a += if *outer { x } else { -x }, None => ok = false } }
        if ok { f.area_mm2 = Some(a.abs()); }
    }
    // C5 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): EXACT ANALYTIC areas for two common curved/circular cases (no tessellation needed):
    //  (a) PLANE face whose every loop is ONE full CIRCLE (start vertex = end vertex): π r² outer − π r² per hole (discs, washers);
    //  (b) CYLINDRICAL_SURFACE face bounded by exactly TWO full CIRCLE edges (+ optional LINE seam edges): 2 π r · h, h = |(c₂ − c₁) · axis| (a full cylinder band).
    // Partial arcs, cones, spheres, tori and B-splines stay absent (C5 tessellation). Full-circle edge lengths 2πr are recorded on the edge.
    let num = |v: Option<&Val>| -> Option<f64> { if let Some(Val::Num(x)) = v { Some(*x) } else { None } };
    let circle = |eid: u64| -> Option<([f64; 3], [f64; 3], f64, bool)> {
        let ec = get(eid)?; let c = get(ec.args.get(3).and_then(r)?)?; if c.name != "CIRCLE" { return None; }
        let ax = get(c.args.get(1).and_then(r)?)?; let centre = point(ax.args.get(1).and_then(r)?)?; let axis = ax.args.get(2).and_then(r).and_then(dir).unwrap_or([0.0, 0.0, 1.0]);
        let rad = num(c.args.get(2))? * k; let full = ec.args.get(1).and_then(r).is_some() && ec.args.get(1).and_then(r) == ec.args.get(2).and_then(r);
        Some((centre, axis, rad, full))
    };
    for ed in b.edges.iter_mut() { if ed.length.is_none() { if let Some((_, _, rad, true)) = circle(ed.id) { ed.length = Some(2.0 * std::f64::consts::PI * rad); } } }
    let mut c5 = 0usize;
    for f in b.faces.iter_mut() {
        if f.area_mm2.is_some() { continue; }
        if f.surface == "PLANE" && !f.loops.is_empty() && f.loops.iter().all(|l| l.1.len() == 1) {
            // one-edge loops: the loop's single edge must be a full circle — recover it from the face's edge list by matching the loop vertex
            let mut a = 0.0; let mut ok = true;
            for (outer, vs, _) in &f.loops { let e = f.edges.iter().find_map(|&eid| circle(eid).filter(|c| c.3).filter(|_| get(eid).and_then(|ec| ec.args.get(1).and_then(r)) == Some(vs[0]))); match e { Some((_, _, rad, _)) => a += (if *outer { 1.0 } else { -1.0 }) * std::f64::consts::PI * rad * rad, None => ok = false } }
            if ok { f.area_mm2 = Some(a.abs()); c5 += 1; }
        } else if f.surface == "CYLINDRICAL_SURFACE" {
            let circ: Vec<_> = f.edges.iter().filter_map(|&eid| circle(eid)).collect();
            let others_are_lines = f.edges.iter().all(|&eid| circle(eid).is_some() || get(eid).and_then(|ec| get(ec.args.get(3).and_then(r)?)).map_or(false, |c| c.name == "LINE"));
            if circ.len() == 2 && circ.iter().all(|c| c.3) && others_are_lines && (circ[0].2 - circ[1].2).abs() <= 1e-6 * circ[0].2.max(1.0) {
                let (c1, c2, ax) = (circ[0].0, circ[1].0, circ[0].1); let h = ((c2[0] - c1[0]) * ax[0] + (c2[1] - c1[1]) * ax[1] + (c2[2] - c1[2]) * ax[2]).abs();
                if h > 0.0 { f.area_mm2 = Some(2.0 * std::f64::consts::PI * circ[0].2 * h); f.cylinder_radius_mm = Some(circ[0].2); c5 += 1; }
            }
        }
    }
    b.notes.push(format!("C5 analytic: {c5} faces got exact areas (full-circle discs/washers, full cylinder bands); the areas of other curved faces and all centroids are absent"));
    for body in b.bodies.clone() {
        // the general integral (any trim); the earlier closed form for planes and full bands stays as the volume's fallback
        match super::solid::step_properties(&ents, &body.faces, k) {
            Ok(p) => {
                for (&face, &(area, centroid)) in body.faces.iter().zip(&p.faces) {
                    if let Some(f) = b.faces.iter_mut().find(|f| f.id == face) { f.area_mm2 = Some(area); f.centroid_mm = Some(centroid); }
                }
                if let Some(held) = b.bodies.iter_mut().find(|x| x.id == body.id) {
                    held.area_mm2 = Some(p.area);
                    if body.closed { held.volume_mm3 = Some(p.volume); held.centroid_mm = Some(p.centroid); held.inertia_mm5 = Some(p.inertia); }
                }
                if body.closed { b.notes.push(format!("body #{}: volume {:.3} mm³, area {:.3} mm², centre of mass [{:.4}, {:.4}, {:.4}] mm, moments of inertia at unit density [{:.3}, {:.3}, {:.3}] mm⁵", body.id, p.volume, p.area, p.centroid[0], p.centroid[1], p.centroid[2], p.inertia[0], p.inertia[1], p.inertia[2])); }
                else { b.notes.push(format!("body #{}: area {:.3} mm²; no volume — the body is not closed", body.id, p.area)); }
            }
            Err(why) => match body_volume_mm3(&b, &body) {
                Ok(v) if body.closed => { if let Some(held) = b.bodies.iter_mut().find(|x| x.id == body.id) { held.volume_mm3 = Some(v); } b.notes.push(format!("body #{}: volume {v:.3} mm³ (planes and full bands)", body.id)); }
                _ => b.notes.push(format!("body #{}: no volume — {why}", body.id)),
            },
        }
    }
    b.notes.push("Tier 1 (read + topology): arc/spline edge lengths are NOT measured here — left absent".into());
    b
}

// ─────────────────────────────────────────────────────────────────────────────
// PMI: datums and geometric tolerances (AP242 / AP214), 2026-12-03 — EDITED; compiles and unit tests pass, 2026-12-14.
// Only what the file states: a datum's faces are those its shape aspects identify (GEOMETRIC_ITEM_SPECIFIC_USAGE / ITEM_IDENTIFIED_REPRESENTATION_USAGE, followed through
// SHAPE_ASPECT_RELATIONSHIP); a tolerance's faces and datum letters are those it references. A tolerance whose magnitude or length unit cannot be read is LISTED, not given a value.
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct StepDatumRef { pub label: String, pub faces: Vec<u64> }
#[derive(Debug, Clone, PartialEq)]
pub struct StepTolerance { pub id: u64, pub kind: String, pub value_mm: f64, pub faces: Vec<u64>, pub datums: Vec<StepDatumRef>, pub modifier: Option<String> }

fn part<'a>(e: &'a Ent, name: &str) -> Option<&'a [Val]> {
    if e.name == name { return Some(&e.args); }
    e.parts.iter().find(|p| p.0 == name).map(|p| p.1.as_slice())
}
fn all_names(e: &Ent) -> Vec<&str> { if e.parts.is_empty() { vec![e.name.as_str()] } else { e.parts.iter().map(|p| p.0.as_str()).collect() } }
fn deep_refs(v: &Val, out: &mut Vec<u64>) {
    match v { Val::Ref(x) => out.push(*x), Val::List(l) => for x in l { deep_refs(x, out) }, Val::Typed(_, l) => for x in l { deep_refs(x, out) }, _ => {} }
}
fn deep_num(v: &Val) -> Option<f64> {
    match v { Val::Num(n) => Some(*n), Val::List(l) | Val::Typed(_, l) => l.iter().find_map(deep_num), _ => None }
}

/// Millimetres per unit of a length unit entity; None when it is not a unit this reader knows.
fn mm_per_unit(ents: &BTreeMap<u64, Ent>, unit: u64) -> Option<f64> {
    let e = ents.get(&unit)?;
    if let Some(si) = part(e, "SI_UNIT") {
        let enums: Vec<&str> = si.iter().filter_map(|v| if let Val::Enum(x) = v { Some(x.as_str()) } else { None }).collect();
        if !enums.contains(&"METRE") { return None; }
        return match si.iter().find_map(|v| if let Val::Enum(x) = v { (x != "METRE").then_some(x.as_str()) } else { None }) { None => Some(1000.0), Some("MILLI") => Some(1.0), Some("CENTI") => Some(10.0), Some("MICRO") => Some(0.001), _ => None };
    }
    if let Some(c) = part(e, "CONVERSION_BASED_UNIT") {
        if let Some(Val::Str(n)) = c.first() { if n.eq_ignore_ascii_case("INCH") { return Some(25.4); } }
    }
    None
}

/// The value in millimetres of a (length) measure-with-unit entity.
fn measure_mm(ents: &BTreeMap<u64, Ent>, id: u64) -> Option<f64> {
    let e = ents.get(&id)?;
    let args = part(e, "MEASURE_WITH_UNIT").or_else(|| part(e, "LENGTH_MEASURE_WITH_UNIT").filter(|a| !a.is_empty())).unwrap_or(&e.args);
    let value = args.first().and_then(deep_num)?;
    let unit = args.get(1).and_then(r)?;
    Some(value * mm_per_unit(ents, unit)?)
}

pub fn pmi(text: &str) -> (Vec<StepTolerance>, Vec<String>) {
    let (ents, _) = parse(text);
    // shape aspect → faces it identifies; aspect → related aspects
    let mut faces_of: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut related: HashMap<u64, Vec<u64>> = HashMap::new();
    for e in ents.values() {
        if let Some(a) = part(e, "GEOMETRIC_ITEM_SPECIFIC_USAGE").or_else(|| part(e, "ITEM_IDENTIFIED_REPRESENTATION_USAGE")) {
            if let (Some(aspect), Some(item)) = (a.get(2).and_then(r), a.get(4)) {
                let mut items = Vec::new();
                deep_refs(item, &mut items);
                faces_of.entry(aspect).or_default().extend(items.into_iter().filter(|i| ents.get(i).map_or(false, |f| f.name.ends_with("FACE") || part(f, "ADVANCED_FACE").is_some())));
            }
        }
        if let Some(a) = part(e, "SHAPE_ASPECT_RELATIONSHIP") {
            if let (Some(x), Some(y)) = (a.get(2).and_then(r), a.get(3).and_then(r)) { related.entry(x).or_default().push(y); related.entry(y).or_default().push(x); }
        }
    }
    let is_datum = |id: u64| ents.get(&id).map_or(false, |e| part(e, "DATUM").is_some());
    // faces of an aspect: its own, plus those of related aspects (composite members, datum features of a datum); never through another datum
    let faces = |start: u64| -> Vec<u64> {
        let mut seen = std::collections::BTreeSet::from([start]);
        let mut queue = vec![start];
        let mut out = std::collections::BTreeSet::new();
        while let Some(x) = queue.pop() {
            out.extend(faces_of.get(&x).cloned().unwrap_or_default());
            for &y in related.get(&x).map(|v| v.as_slice()).unwrap_or(&[]) { if !is_datum(y) && seen.insert(y) { queue.push(y); } }
        }
        out.into_iter().collect()
    };
    // the datum letter: the last string of the DATUM entity's own attributes
    let datum_label = |e: &Ent| -> Option<String> { part(e, "DATUM").and_then(|a| a.iter().rev().find_map(|v| if let Val::Str(s) = v { (!s.is_empty()).then(|| s.clone()) } else { None })) };
    let mut out = Vec::new();
    let mut unread = Vec::new();
    for (&id, e) in &ents {
        let names = all_names(e);
        let Some(kind) = names.iter().find(|n| n.ends_with("_TOLERANCE") && **n != "GEOMETRIC_TOLERANCE" && **n != "PLUS_MINUS_TOLERANCE") else { continue };
        let kind = kind.to_string();
        let base: &[Val] = part(e, "GEOMETRIC_TOLERANCE").filter(|a| a.len() >= 4).unwrap_or(&e.args);
        let (Some(magnitude), Some(aspect)) = (base.get(2).and_then(r), base.get(3).and_then(r)) else { unread.push(format!("#{id} {kind}: no magnitude / toleranced aspect")); continue };
        let Some(value_mm) = measure_mm(&ents, magnitude) else { unread.push(format!("#{id} {kind}: magnitude or its length unit could not be read")); continue };
        // datum references, in the stated precedence order
        let mut roots = Vec::new();
        if let Some(a) = part(e, "GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE") { for v in a { deep_refs(v, &mut roots); } }
        if e.parts.is_empty() { if let Some(v) = e.args.get(4) { deep_refs(v, &mut roots); } }
        let mut datums = Vec::new();
        let mut visited = std::collections::BTreeSet::new();
        let mut stack: Vec<u64> = roots.into_iter().rev().collect();
        while let Some(x) = stack.pop() {
            if !visited.insert(x) { continue; }
            let Some(d) = ents.get(&x) else { continue };
            if is_datum(x) {
                match datum_label(d) { Some(label) => datums.push(StepDatumRef { label, faces: faces(x) }), None => unread.push(format!("#{x} DATUM: no identification letter")) }
            } else if all_names(d).iter().any(|n| *n == "DATUM_SYSTEM" || n.starts_with("DATUM_REFERENCE") || *n == "GENERAL_DATUM_REFERENCE") {
                let mut next = Vec::new();
                if d.parts.is_empty() { for v in d.args.iter() { deep_refs(v, &mut next); } } else { for p in &d.parts { for v in &p.1 { deep_refs(v, &mut next); } } }
                stack.extend(next.into_iter().rev());
            }
        }
        let modifier = part(e, "GEOMETRIC_TOLERANCE_WITH_MODIFIERS").and_then(|a| a.iter().find_map(|v| match v { Val::List(l) => l.iter().find_map(|x| if let Val::Enum(s) = x { Some(s.clone()) } else { None }), Val::Enum(s) => Some(s.clone()), _ => None }));
        out.push(StepTolerance { id, kind, value_mm, faces: faces(aspect), datums, modifier });
    }
    (out, unread)
}

#[cfg(test)]
mod pmi_tests {
    #[test]
    fn a_flatness_and_a_perpendicularity_to_datum_a_with_their_faces() {
        let step = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=ADVANCED_FACE('',(),$,.T.);\n#2=ADVANCED_FACE('',(),$,.T.);\n#3=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n#4=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.05),#3);\n#10=SHAPE_ASPECT('','',$,.T.);\n#11=DATUM_FEATURE('','',$,.T.);\n#12=DATUM('','',$,.F.,'A');\n#13=SHAPE_ASPECT_RELATIONSHIP('','',#11,#12);\n#14=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#10,$,#1);\n#15=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#11,$,#2);\n#20=FLATNESS_TOLERANCE('','',#4,#10);\n#21=DATUM_SYSTEM('','',$,.F.,(#22));\n#22=DATUM_REFERENCE_COMPARTMENT('','',$,.F.,#12,$);\n#23=PERPENDICULARITY_TOLERANCE('','',#4,#10,(#21));\nENDSEC;\nEND-ISO-10303-21;\n";
        let (t, unread) = super::pmi(step);
        assert!(unread.is_empty(), "{unread:?}");
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].kind.as_str(), t[0].value_mm, t[0].faces.clone(), t[0].datums.len()), ("FLATNESS_TOLERANCE", 0.05, vec![1], 0));
        assert_eq!(t[1].datums, vec![super::StepDatumRef { label: "A".to_string(), faces: vec![2] }]);
    }
}
