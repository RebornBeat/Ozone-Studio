//! NATIVE KiCad PCB READER (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — the native replacement for the s-expression reading in
//! `tools/ee-mcp/pcb_study.py` used by the graph tool's `pcb.py` (kept as pcb_legacy.py). Reads a `.kicad_pcb` (KiCad 5 – 9).
//! Fixes over the legacy (which lost or invented data):
//!   * KiCad 5 boards use `(module …)`, not `(footprint …)`: the legacy found ZERO components on them; both are read;
//!   * KiCad 7+ `(arc (start)(mid)(end) …)` track arcs were ignored (track length undercounted); arcs are read and their TRUE arc length
//!     (circle through start / mid / end) is added;
//!   * an unparseable number became 0.0 (an invented coordinate); it is now absent (null) and counted in `unparsed_numbers`;
//!   * pad rotation inside a rotated footprint: the pad's own `at` angle is kept as `pad_rotation`.
//! Pad absolute position = footprint position + pad offset rotated by the footprint angle (KiCad's y axis points DOWN: the same transform
//! as the legacy, recorded). Everything is returned: every footprint, pad, net, segment / arc (grouped per net), via, zone. The decoupling
//! nomination (a 100 nF-class `C*` capacitor -> the nearest `U*` pad on the same non-ground net) is the legacy RULE, returned as
//! `decoupling_candidates` with the rule text — not a judgement.
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub enum S { A(String), L(Vec<S>) }

pub fn parse(text: &str) -> Result<S, String> {
    let mut stack: Vec<Vec<S>> = vec![Vec::new()];
    let b: Vec<char> = text.chars().collect(); let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '(' { stack.push(Vec::new()); i += 1; }
        else if c == ')' { let done = stack.pop().ok_or("unbalanced ')'")?; stack.last_mut().ok_or("unbalanced ')'")?.push(S::L(done)); i += 1; }
        else if c.is_whitespace() { i += 1; }
        else if c == '"' {
            let mut s = String::new(); i += 1;
            while i < b.len() && b[i] != '"' { if b[i] == '\\' && i + 1 < b.len() { s.push(b[i + 1]); i += 2; } else { s.push(b[i]); i += 1; } }
            i += 1; stack.last_mut().unwrap().push(S::A(s));
        } else {
            let j0 = i; while i < b.len() && !b[i].is_whitespace() && b[i] != '(' && b[i] != ')' { i += 1; }
            stack.last_mut().unwrap().push(S::A(b[j0..i].iter().collect()));
        }
    }
    if stack.len() != 1 { return Err("unbalanced '(' (file truncated?)".into()); }
    stack.pop().unwrap().into_iter().next().ok_or_else(|| "empty file".to_string())
}

fn head(s: &S) -> Option<&str> { if let S::L(v) = s { if let Some(S::A(h)) = v.first() { return Some(h.as_str()); } } None }
fn kids<'a>(s: &'a S, name: &str) -> Vec<&'a S> { if let S::L(v) = s { v.iter().filter(|c| head(c) == Some(name)).collect() } else { vec![] } }
fn atom(s: &S, k: usize) -> Option<&str> { if let S::L(v) = s { if let Some(S::A(a)) = v.get(k) { return Some(a.as_str()); } } None }

pub fn read_kicad_pcb(path: &str) -> Result<Value, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let root = parse(&txt)?;
    if head(&root) != Some("kicad_pcb") { return Err("not a .kicad_pcb file (root is not (kicad_pcb …))".into()); }
    let mut unparsed = 0usize;
    let mut num = |s: Option<&str>| -> Option<f64> { match s { Some(t) => match t.parse::<f64>() { Ok(v) => Some(v), Err(_) => { unparsed += 1; None } }, None => None } };
    let layers: Vec<String> = kids(&root, "layers").iter().flat_map(|ls| if let S::L(v) = ls { v.iter().skip(1).filter_map(|l| atom(l, 1).map(String::from)).collect::<Vec<_>>() } else { vec![] }).collect();
    let mut nets: BTreeMap<i64, String> = BTreeMap::new();
    for n in kids(&root, "net") { if let (Some(c), Some(nm)) = (atom(n, 1).and_then(|c| c.parse::<i64>().ok()), atom(n, 2)) { nets.insert(c, nm.to_string()); } }
    let net_of = |s: &S| -> Option<String> { kids(s, "net").first().and_then(|n| atom(n, 2).map(String::from).or_else(|| atom(n, 1).and_then(|c| c.parse::<i64>().ok().and_then(|c| nets.get(&c).cloned()).or_else(|| Some(c.to_string()))))) };
    let mut fps = Vec::new(); let mut pads = Vec::new();
    for f in kids(&root, "footprint").into_iter().chain(kids(&root, "module")) {
        let at = kids(f, "at"); let at = at.first();
        let (fx, fy, rot) = (at.and_then(|a| num(atom(a, 1))), at.and_then(|a| num(atom(a, 2))), at.and_then(|a| num(atom(a, 3))).unwrap_or(0.0));
        let (mut rf, mut val) = (String::new(), String::new());
        for p in kids(f, "property") { match atom(p, 1) { Some("Reference") => rf = atom(p, 2).unwrap_or("").into(), Some("Value") => val = atom(p, 2).unwrap_or("").into(), _ => {} } }
        if rf.is_empty() { for t in kids(f, "fp_text") { match atom(t, 1) { Some("reference") => rf = atom(t, 2).unwrap_or("").into(), Some("value") => val = atom(t, 2).unwrap_or("").into(), _ => {} } } }
        let fi = fps.len();
        let (cs, sn) = ((-rot).to_radians().cos(), (-rot).to_radians().sin());
        for pd in kids(f, "pad") {
            let pat = kids(pd, "at"); let pat = pat.first();
            let (px, py) = (pat.and_then(|a| num(atom(a, 1))), pat.and_then(|a| num(atom(a, 2))));
            let abs = match (fx, fy, px, py) { (Some(fx), Some(fy), Some(px), Some(py)) => Some((fx + px * cs - py * sn, fy + px * sn + py * cs)), _ => None };
            pads.push(json!({"footprint": fi, "reference": rf, "number": atom(pd, 1), "net": net_of(pd), "x": abs.map(|a| a.0), "y": abs.map(|a| a.1),
                "pad_rotation": pat.and_then(|a| num(atom(a, 3)))}));
        }
        fps.push(json!({"reference": rf, "value": val, "x": fx, "y": fy, "rotation": rot, "kind": head(f)}));
    }
    // tracks: segments + arcs per net
    let mut per: BTreeMap<String, (usize, usize, f64, Vec<f64>, Vec<String>)> = BTreeMap::new();
    let key = |n: Option<String>| n.unwrap_or_else(|| "(no net)".into());
    for s in kids(&root, "segment") {
        let p = |n: &str| kids(s, n).first().map(|x| (atom(x, 1).and_then(|t| t.parse::<f64>().ok()), atom(x, 2).and_then(|t| t.parse::<f64>().ok())));
        let len = match (p("start"), p("end")) { (Some((Some(a), Some(b))), Some((Some(c), Some(d)))) => Some(((c - a).powi(2) + (d - b).powi(2)).sqrt()), _ => None };
        let e = per.entry(key(net_of(s))).or_insert((0, 0, 0.0, vec![], vec![]));
        e.0 += 1; if let Some(l) = len { e.2 += l; } else { unparsed += 1; }
        if let Some(w) = kids(s, "width").first().and_then(|w| atom(w, 1)).and_then(|t| t.parse::<f64>().ok()) { if !e.3.contains(&w) { e.3.push(w); } }
        if let Some(l) = kids(s, "layer").first().and_then(|l| atom(l, 1)) { if !e.4.iter().any(|x| x == l) { e.4.push(l.to_string()); } }
    }
    for s in kids(&root, "arc") {
        let p = |n: &str| kids(s, n).first().and_then(|x| Some((atom(x, 1)?.parse::<f64>().ok()?, atom(x, 2)?.parse::<f64>().ok()?)));
        let e = per.entry(key(net_of(s))).or_insert((0, 0, 0.0, vec![], vec![]));
        e.1 += 1;
        match (p("start"), p("mid"), p("end")) {
            (Some(a), Some(m), Some(b)) => {
                // circle through three points; length = radius * swept angle (through mid)
                let d = 2.0 * (a.0 * (m.1 - b.1) + m.0 * (b.1 - a.1) + b.0 * (a.1 - m.1));
                if d.abs() < 1e-12 { e.2 += ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt(); } else {
                    let sq = |p: (f64, f64)| p.0 * p.0 + p.1 * p.1;
                    let ux = (sq(a) * (m.1 - b.1) + sq(m) * (b.1 - a.1) + sq(b) * (a.1 - m.1)) / d; let uy = (sq(a) * (b.0 - m.0) + sq(m) * (a.0 - b.0) + sq(b) * (m.0 - a.0)) / d;
                    let r = ((a.0 - ux).powi(2) + (a.1 - uy).powi(2)).sqrt();
                    let ang = |p: (f64, f64)| (p.1 - uy).atan2(p.0 - ux);
                    let tau = std::f64::consts::TAU; let norm = |x: f64| ((x % tau) + tau) % tau;
                    let (t0, tm, t1) = (ang(a), ang(m), ang(b));
                    let ccw = norm(t1 - t0); let mid_on_ccw = norm(tm - t0) < ccw;
                    e.2 += r * if mid_on_ccw { ccw } else { tau - ccw };
                }
            }
            _ => unparsed += 1,
        }
        if let Some(w) = kids(s, "width").first().and_then(|w| atom(w, 1)).and_then(|t| t.parse::<f64>().ok()) { if !e.3.contains(&w) { e.3.push(w); } }
        if let Some(l) = kids(s, "layer").first().and_then(|l| atom(l, 1)) { if !e.4.iter().any(|x| x == l) { e.4.push(l.to_string()); } }
    }
    let mut vias: BTreeMap<String, usize> = BTreeMap::new();
    for v in kids(&root, "via") { *vias.entry(key(net_of(v))).or_insert(0) += 1; }
    let zones: Vec<Value> = kids(&root, "zone").iter().map(|z| json!({"net": kids(z, "net_name").first().and_then(|n| atom(n, 1)).map(String::from),
        "layer": kids(z, "layer").first().and_then(|l| atom(l, 1)).map(String::from), "layers": kids(z, "layers").first().map(|l| if let S::L(v) = l { v.iter().skip(1).filter_map(|x| if let S::A(a) = x { Some(a.clone()) } else { None }).collect::<Vec<_>>() } else { vec![] })})).collect();
    // decoupling nomination (legacy RULE)
    let is100 = |v: &str| { let l = v.to_lowercase().replace(' ', ""); l.starts_with("100n") || l.starts_with("0.1u") || l.starts_with("0,1u") || l.starts_with("100000p") || l == "104" || l.contains("100nf") };
    let isgnd = |n: &str| { let l = n.to_lowercase(); l.contains("gnd") || l.contains("ground") || l.contains("vss") };
    let mut dec = Vec::new();
    for (fi, f) in fps.iter().enumerate() {
        let (rf, val) = (f["reference"].as_str().unwrap_or(""), f["value"].as_str().unwrap_or(""));
        if !rf.to_uppercase().starts_with('C') || !is100(val) { continue; }
        let mut best: Option<(f64, usize, String)> = None;
        for p in pads.iter().filter(|p| p["footprint"].as_u64() == Some(fi as u64)) {
            let (Some(n), Some(x), Some(y)) = (p["net"].as_str(), p["x"].as_f64(), p["y"].as_f64()) else { continue };
            if isgnd(n) { continue; }
            for q in pads.iter() {
                if !q["reference"].as_str().unwrap_or("").to_uppercase().starts_with('U') || q["net"].as_str() != Some(n) { continue; }
                if let (Some(qx), Some(qy)) = (q["x"].as_f64(), q["y"].as_f64()) { let d = ((x - qx).powi(2) + (y - qy).powi(2)).sqrt(); if best.as_ref().map_or(true, |b| d < b.0) { best = Some((d, q["footprint"].as_u64().unwrap_or(0) as usize, n.to_string())); } }
            }
        }
        if let Some((d, to, n)) = best { dec.push(json!({"capacitor": fi, "ic": to, "distance_mm": d, "net": n})); }
    }
    // 2026-11-30: KiCad 10 (version 2026xxxx) writes NO top-level net table — every item names its net (`(net "GND")`). The net list is then
    // the names the board's items reference (code absent, never invented); with a table, names referenced but not declared are added the same way.
    let mut net_list: Vec<Value> = nets.iter().map(|(c, n)| json!({"code": c, "name": n})).collect();
    {
        let declared: std::collections::HashSet<&String> = nets.values().collect();
        let mut referenced: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for p in &pads { if let Some(n) = p["net"].as_str() { referenced.insert(n.to_string()); } }
        for k in per.keys().chain(vias.keys()) { referenced.insert(k.clone()); }
        for z in &zones { if let Some(n) = z["net"].as_str() { referenced.insert(n.to_string()); } }
        for n in referenced { if !n.is_empty() && n != "(no net)" && !declared.contains(&n) { net_list.push(json!({"code": null, "name": n, "source": "referenced by the board's items (no net table entry)"})); } }
    }
    Ok(json!({
        "layers": layers, "nets": net_list,
        "footprints": fps, "pads": pads,
        "track_groups": per.iter().map(|(k, (ns, na, len, w, l))| json!({"net": k, "segments": ns, "arcs": na, "length_mm": len, "widths_mm": w, "layers": l})).collect::<Vec<_>>(),
        "via_groups": vias.iter().map(|(k, n)| json!({"net": k, "count": n})).collect::<Vec<_>>(),
        "zones": zones, "decoupling_candidates": dec, "unparsed_numbers": unparsed,
        "rules": "decoupling = a C* footprint valued 100 nF-class -> the nearest U* pad on the same non-ground net (legacy RULE: name / value patterns, not a judgement); KiCad y axis points down"
    }))
}
