//! NATIVE BVH READER (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — BioVision Hierarchy motion capture. HIERARCHY: `ROOT` /
//! `JOINT <name> { OFFSET x y z  CHANNELS n <names…>  … }` and `End Site { OFFSET … }` (kept as end sites of their joint); MOTION:
//! `Frames: N`, `Frame Time: t`, then N lines of values in channel order. Every joint, offset, channel and frame is read. Per channel the
//! motion is summarised (min / max / mean / range over all frames) and the FULL series is returned (`series`, channel-major) — nothing is
//! dropped. Units are the file's (offsets usually cm or inches — BVH does not state them; reported as "file units", never assumed).
//! A frame line with the wrong number of values is reported (line number, count) and not used — never padded.
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct BJoint { pub name: String, pub parent: Option<usize>, pub offset: [f64; 3], pub channels: Vec<String>, pub end_sites: Vec<[f64; 3]> }

pub fn read(text: &str) -> Result<Value, String> {
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0usize; let mut joints: Vec<BJoint> = Vec::new(); let mut stack: Vec<Option<usize>> = Vec::new();
    let num = |t: Option<&&str>| -> Result<f64, String> { t.ok_or("unexpected end of file")?.parse::<f64>().map_err(|e| format!("not a number: {e}")) };
    if toks.first().map(|t| t.to_uppercase()) != Some("HIERARCHY".into()) { return Err("not a BVH file (no HIERARCHY)".into()); }
    i += 1;
    let mut in_end = false;
    while i < toks.len() && toks[i].to_uppercase() != "MOTION" {
        match toks[i].to_uppercase().as_str() {
            "ROOT" | "JOINT" => {
                let name = toks.get(i + 1).ok_or("joint without a name")?.to_string();
                let parent = stack.iter().rev().find_map(|x| *x);
                joints.push(BJoint { name, parent, offset: [0.0; 3], channels: vec![], end_sites: vec![] }); i += 2;
            }
            "END" => { in_end = true; i += 2; }   // "End Site"
            "{" => { stack.push(if in_end { None } else { Some(joints.len() - 1) }); i += 1; }
            "}" => { if stack.pop().flatten().is_none() { in_end = false; } i += 1; }
            "OFFSET" => {
                let o = [num(toks.get(i + 1))?, num(toks.get(i + 2))?, num(toks.get(i + 3))?];
                if in_end { let owner = stack.iter().rev().find_map(|x| *x).ok_or("End Site outside a joint")?; joints[owner].end_sites.push(o); }
                else { let k = stack.last().copied().flatten().ok_or("OFFSET outside a joint")?; joints[k].offset = o; }
                i += 4;
            }
            "CHANNELS" => {
                let n = num(toks.get(i + 1))? as usize; let k = stack.last().copied().flatten().ok_or("CHANNELS outside a joint")?;
                joints[k].channels = toks.get(i + 2..i + 2 + n).ok_or("CHANNELS list truncated")?.iter().map(|s| s.to_string()).collect(); i += 2 + n;
            }
            _ => i += 1,
        }
    }
    let nch: usize = joints.iter().map(|j| j.channels.len()).sum();
    // MOTION: find "Frames:" and "Frame Time:" then values line by line (from the raw text, so a bad line is reported by number)
    let motion_at = text.to_uppercase().find("MOTION").ok_or("no MOTION section")?;
    let lines: Vec<&str> = text[motion_at..].lines().collect();
    let mut frames_declared: Option<usize> = None; let mut frame_time: Option<f64> = None; let mut rows: Vec<Vec<f64>> = Vec::new(); let mut bad: Vec<Value> = Vec::new();
    for (k, l) in lines.iter().enumerate().skip(1) {
        let t = l.trim(); if t.is_empty() { continue; }
        if let Some(v) = t.strip_prefix("Frames:") { frames_declared = v.trim().parse().ok(); continue; }
        if let Some(v) = t.strip_prefix("Frame Time:") { frame_time = v.trim().parse().ok(); continue; }
        let vals: Result<Vec<f64>, _> = t.split_whitespace().map(|x| x.parse::<f64>()).collect();
        match vals { Ok(v) if v.len() == nch => rows.push(v), Ok(v) => bad.push(json!({"motion_line": k + 1, "values": v.len(), "expected": nch})), Err(e) => bad.push(json!({"motion_line": k + 1, "error": e.to_string()})) }
    }
    let mut series: Vec<Vec<f64>> = vec![Vec::with_capacity(rows.len()); nch];
    for r in &rows { for (c, v) in r.iter().enumerate() { series[c].push(*v); } }
    let mut ch_index = 0usize;
    let jout: Vec<Value> = joints.iter().map(|j| {
        let chans: Vec<Value> = j.channels.iter().map(|c| { let s = &series[ch_index]; ch_index += 1;
            let (mn, mx) = s.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            json!({"channel": c, "index": ch_index - 1, "min": if s.is_empty() { Value::Null } else { json!(mn) }, "max": if s.is_empty() { Value::Null } else { json!(mx) },
                "mean": if s.is_empty() { Value::Null } else { json!(s.iter().sum::<f64>() / s.len() as f64) }, "range": if s.is_empty() { Value::Null } else { json!(mx - mn) }}) }).collect();
        json!({"name": j.name, "parent": j.parent, "offset": j.offset, "channels": chans, "end_sites": j.end_sites})
    }).collect();
    Ok(json!({"joints": jout, "frames": rows.len(), "frames_declared": frames_declared, "frame_time_s": frame_time,
        "duration_s": frame_time.map(|t| t * rows.len() as f64), "bad_frame_lines": bad, "series": series, "units": "file units (BVH does not state them)"}))
}
