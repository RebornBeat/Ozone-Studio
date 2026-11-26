//! C1 — NATIVE STEP (ISO 10303-21, AP203/AP214/AP242) READER → B-REP (written 2026-11-25; EDITED, not compiled, not tested). Replaces FreeCAD for READING and GRAPHING
//! STEP files (FreeCAD stays only for Tier 3 regeneration). A Part-21 file IS a graph: every DATA instance is `#id = ENTITY(args…)` whose args reference other
//! instances by `#id`. This module (1) parses EVERY instance (simple and complex `( A(..) B(..) )` instances; strings, enumerations `.X.`, numbers, references, lists,
//! `$` and `*`), (2) walks the topology MANIFOLD_SOLID_BREP / BREP_WITH_VOIDS / SHELL_BASED_SURFACE_MODEL → CLOSED_SHELL / OPEN_SHELL → ADVANCED_FACE → FACE(_OUTER)_BOUND →
//! EDGE_LOOP → ORIENTED_EDGE → EDGE_CURVE → VERTEX_POINT → CARTESIAN_POINT, and (3) returns bodies / faces / edges / vertices with EXACT topology (face adjacency through
//! shared EDGE_CURVEs), exact surface / curve TYPES, exact plane normals (AXIS2_PLACEMENT_3D axis), exact LINE edge lengths, vertex positions in the file's length unit
//! (converted to mm when the unit is SI metre with a prefix, or a conversion-based inch). NOT measured here (Tier 2, stated in `notes`, never filled with a placeholder):
//! face areas, true surface centroids, solid volume, lengths of non-line edges.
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
pub struct StepFace { pub id: u64, pub body: u64, pub surface: String, pub normal: Option<[f64; 3]>, pub edges: Vec<u64>, pub outer_edges: Vec<u64>, pub adjacent: Vec<u64>, /// C4 (2026-11-25): each bound's vertex ids in loop order (orientation applied) + whether it is the outer bound + whether every edge of it is a LINE
    pub loops: Vec<(bool, Vec<u64>, bool)>, /// exact area for a PLANE face bounded only by LINE edges (Newell, outer − holes); None otherwise
    pub area_mm2: Option<f64> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct StepEdge { pub id: u64, pub v1: u64, pub v2: u64, pub curve: String, pub length: Option<f64>, pub faces: Vec<u64> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct StepBody { pub id: u64, pub name: String, pub closed: bool, pub faces: Vec<u64> }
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
        let mut body = StepBody { id: *id, name: match e.args.first() { Some(Val::Str(s)) => s.clone(), _ => String::new() }, closed, faces: vec![] };
        for sh in shells { if let Some(s) = get(sh) { if s.name == "CLOSED_SHELL" || s.name == "OPEN_SHELL" || s.name == "ORIENTED_CLOSED_SHELL" { for f in s.args.get(1).map(refs).unwrap_or_default() { body.faces.push(f); face_body.insert(f, *id); } } } }
        b.bodies.push(body);
    }
    for (fid, e) in &ents {
        if e.name != "ADVANCED_FACE" && e.name != "FACE_SURFACE" { continue; }
        let (surface, normal) = e.args.get(2).and_then(r).map(surface_of).unwrap_or(("Unrecognised".into(), None));
        let mut f = StepFace { id: *fid, body: face_body.get(fid).copied().unwrap_or(0), surface, normal, ..Default::default() };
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
                    let cn = ec.args.get(3).and_then(r).and_then(get).map(|c| names(c).into_iter().find(|n| n.ends_with("CURVE") || matches!(n.as_str(), "LINE" | "CIRCLE" | "ELLIPSE" | "PARABOLA" | "HYPERBOLA")).unwrap_or_else(|| names(c).join("+"))).unwrap_or_else(|| "Unrecognised".into());
                    let length = if cn == "LINE" { match (vp(ec.args.get(1)), vp(ec.args.get(2))) { (Some(a), Some(c)) => Some(((a[0] - c[0]).powi(2) + (a[1] - c[1]).powi(2) + (a[2] - c[2]).powi(2)).sqrt()), _ => None } } else { None };
                    StepEdge { id: ec_id, v1, v2, curve: cn, length, faces: vec![] }
                });
            }
            f.loops.push((outer, lverts, all_lines));
        }
        b.faces.push(f);
    }
    for (eid, fs) in &edge_faces { if let Some(ed) = edges.get_mut(eid) { let mut v = fs.clone(); v.sort(); v.dedup(); ed.faces = v; } }
    let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
    for fs in edge_faces.values() { for a in fs { for c in fs { if a != c { adj.entry(*a).or_default().push(*c); } } } }
    for f in b.faces.iter_mut() { let mut v = adj.remove(&f.id).unwrap_or_default(); v.sort(); v.dedup(); f.adjacent = v; f.edges.sort(); f.edges.dedup(); }
    for ed in edges.values() { for vid in [ed.v1, ed.v2] { if let Some(p) = get(vid).and_then(|vx| vx.args.get(1).and_then(r)).and_then(point) { b.vertices.insert(vid, p); } } }
    b.edges = edges.into_values().collect();
    // C4 (EDITED 2026-11-25): EXACT area of PLANE faces bounded only by LINE edges — Newell's polygon area of each loop (vertex positions in mm), outer minus holes
    let newell = |ids: &[u64]| -> Option<f64> { let p: Vec<[f64; 3]> = ids.iter().map(|v| b.vertices.get(v).copied()).collect::<Option<Vec<_>>>()?; if p.len() < 3 { return None; } let mut n = [0f64; 3]; for i in 0..p.len() { let (a, c) = (p[i], p[(i + 1) % p.len()]); n[0] += (a[1] - c[1]) * (a[2] + c[2]); n[1] += (a[2] - c[2]) * (a[0] + c[0]); n[2] += (a[0] - c[0]) * (a[1] + c[1]); } Some(0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()) };
    for f in b.faces.iter_mut() {
        if f.surface != "PLANE" || f.loops.is_empty() || !f.loops.iter().all(|l| l.2) { continue; }
        let mut a = 0.0; let mut ok = true;
        for (outer, ids, _) in &f.loops { match newell(ids) { Some(x) => a += if *outer { x } else { -x }, None => ok = false } }
        if ok { f.area_mm2 = Some(a.abs()); }
    }
    // C5 (EDITED 2026-11-25, uncompiled/untested): EXACT ANALYTIC areas for two common curved/circular cases (no tessellation needed):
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
                if h > 0.0 { f.area_mm2 = Some(2.0 * std::f64::consts::PI * circ[0].2 * h); c5 += 1; }
            }
        }
    }
    b.notes.push(format!("C5 analytic: {c5} faces got exact areas (full-circle discs/washers, full cylinder bands); other curved faces, centroids and volumes absent (tessellation not built)"));
    b.notes.push("Tier 1 (read + topology): face areas beyond the C4/C5 exact cases, surface centroids, solid volume and arc/spline edge lengths are NOT measured here — left absent".into());
    b
}
