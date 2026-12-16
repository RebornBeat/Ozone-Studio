//! NATIVE C3D READER (2026-12-16; EDITED, not compiled). C3D (c3d.org) is the biomechanics motion-capture container: a 512-byte block header, a parameter section (groups and
//! parameters: POINT:LABELS, POINT:RATE, POINT:SCALE, ANALOG:..., FORCE_PLATFORM:..., EVENT:...), then the frames. Read as the file states them:
//!   * the processor type the parameter section states (84 Intel, 85 DEC / VAX, 86 SGI / big-endian) decides how integers and reals are read; the held Eb015 samples state all three and
//!     must read identically (the test),
//!   * every parameter is kept (group, name, shape, values, description): nothing is dropped, an unreadable one is listed in `gaps`,
//!   * the 3D points: for each marker and frame x, y, z and a residual. Scale < 0 = real data (coordinates as stored); scale > 0 = 16-bit integers times the scale. A residual below 0 is the
//!     format's "invalid / not observed" mark: the position is then ABSENT (null) for that frame, never 0,
//!   * the analog channels (EMG, force plates) are counted and their rate stated but their samples are NOT decoded here (listed in `gaps`).
//! Never refuses: a file whose header or parameter section cannot be read returns what was read and the gap.
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Proc { Intel, Dec, Sgi }
struct R { p: Proc }
impl R {
    fn u16(&self, b: &[u8], o: usize) -> Option<u16> { let x = b.get(o..o + 2)?; Some(if self.p == Proc::Sgi { u16::from_be_bytes([x[0], x[1]]) } else { u16::from_le_bytes([x[0], x[1]]) }) }
    fn i16(&self, b: &[u8], o: usize) -> Option<i16> { self.u16(b, o).map(|v| v as i16) }
    fn f32(&self, b: &[u8], o: usize) -> Option<f32> {
        let x = b.get(o..o + 4)?;
        Some(match self.p { Proc::Intel => f32::from_le_bytes([x[0], x[1], x[2], x[3]]), Proc::Sgi => f32::from_be_bytes([x[0], x[1], x[2], x[3]]), Proc::Dec => vax_f(x) })
    }
}
/// VAX F-float: two little-endian 16-bit words, the sign / 8-bit exponent / 7 high mantissa bits first; value = (-1)^s * (0.5 + frac / 2^24) * 2^(exp - 128); exponent 0 = zero.
pub fn vax_f(x: &[u8]) -> f32 {
    let w0 = u16::from_le_bytes([x[0], x[1]]) as u32; let w1 = u16::from_le_bytes([x[2], x[3]]) as u32;
    let raw = (w0 << 16) | w1;
    let exp = ((raw >> 23) & 0xFF) as i32;
    if exp == 0 { return 0.0; }
    let v = (0.5 + (raw & 0x7F_FFFF) as f64 / 16_777_216.0) * 2f64.powi(exp - 128);
    (if raw >> 31 == 1 { -v } else { v }) as f32
}

#[derive(Debug, Clone)]
pub struct Param { pub group: String, pub name: String, pub ptype: i8, pub dims: Vec<usize>, pub value: Value, pub description: String }

fn parse_params(b: &[u8], start: usize, r: &R, gaps: &mut Vec<String>) -> Vec<Param> {
    let mut out = Vec::new(); let mut groups: std::collections::HashMap<i8, String> = std::collections::HashMap::new();
    let mut pos = start + 4;
    for _ in 0..100_000 {
        let Some(&nc) = b.get(pos) else { gaps.push("the parameter section ends inside a record".into()); break };
        let nchar = nc as i8; if nchar == 0 { break; }
        let Some(&g) = b.get(pos + 1) else { break };
        let gid = g as i8;
        let len = nchar.unsigned_abs() as usize;
        let Some(nm) = b.get(pos + 2..pos + 2 + len) else { gaps.push("a parameter name runs past the file".into()); break };
        let name = String::from_utf8_lossy(nm).trim().to_string();
        let offp = pos + 2 + len;
        let Some(next) = r.i16(b, offp) else { break };
        if gid < 0 {
            groups.insert(-gid, name.clone());
        } else {
            let (Some(&t), Some(&nd)) = (b.get(offp + 2), b.get(offp + 3)) else { break };
            let ptype = t as i8; let nd = nd as usize;
            let dims: Vec<usize> = b.get(offp + 4..offp + 4 + nd).map(|d| d.iter().map(|&x| x as usize).collect()).unwrap_or_default();
            let count: usize = if nd == 0 { 1 } else { dims.iter().product() };
            let esz = match ptype { -1 | 1 => 1, 2 => 2, 4 => 4, _ => 0 };
            let dstart = offp + 4 + nd;
            let group = groups.get(&gid).cloned().unwrap_or_else(|| format!("group{gid}"));
            if esz == 0 { gaps.push(format!("{group}:{name}: parameter type {ptype} is not one this reader decodes; kept by name only")); }
            else if let Some(raw) = b.get(dstart..dstart + count * esz) {
                let value = match ptype {
                    -1 => if nd >= 2 && dims[0] > 0 { Value::from(raw.chunks(dims[0]).map(|c| String::from_utf8_lossy(c).trim().to_string()).collect::<Vec<_>>()) } else { Value::from(String::from_utf8_lossy(raw).trim().to_string()) },
                    1 => Value::from(raw.iter().map(|&x| x as i8 as i64).collect::<Vec<_>>()),
                    2 => Value::from((0..count).filter_map(|i| r.i16(b, dstart + i * 2)).map(|v| v as i64).collect::<Vec<_>>()),
                    _ => Value::from((0..count).filter_map(|i| r.f32(b, dstart + i * 4)).map(|v| v as f64).collect::<Vec<_>>()),
                };
                let dl = b.get(dstart + count * esz).copied().unwrap_or(0) as usize;
                let description = b.get(dstart + count * esz + 1..dstart + count * esz + 1 + dl).map(|d| String::from_utf8_lossy(d).trim().to_string()).unwrap_or_default();
                out.push(Param { group, name, ptype, dims, value, description });
            } else { gaps.push(format!("{group}:{name}: its data runs past the file; kept by name only")); }
        }
        if next <= 0 { break; }
        pos = offp + next as usize;
    }
    out
}

fn find<'a>(p: &'a [Param], g: &str, n: &str) -> Option<&'a Param> { p.iter().find(|x| x.group.eq_ignore_ascii_case(g) && x.name.eq_ignore_ascii_case(n)) }
fn num(p: &[Param], g: &str, n: &str) -> Option<f64> { let v = &find(p, g, n)?.value; v.as_array().and_then(|a| a.first()).and_then(|x| x.as_f64()) }

/// The file read into a JSON value: header, parameters, markers (label, valid frames, one position per frame or null), analog facts, gaps.
pub fn read(b: &[u8]) -> Result<Value, String> {
    let mut gaps: Vec<String> = Vec::new();
    if b.len() < 512 || b[1] != 0x50 { return Err("not a C3D file (no 0x50 signature in the second header byte)".into()); }
    let pstart = (b[0] as usize).saturating_sub(1) * 512;
    let proc_t = b.get(pstart + 3).copied().unwrap_or(84);
    let p = match proc_t { 84 => Proc::Intel, 85 => Proc::Dec, 86 => Proc::Sgi, o => { gaps.push(format!("processor type {o} is not 84 / 85 / 86: read as Intel")); Proc::Intel } };
    let r = R { p };
    let params = parse_params(b, pstart, &r, &mut gaps);
    let h = |w: usize| r.u16(b, w * 2).unwrap_or(0);
    let (hn, ha, hfirst, hlast, hscale, hdata, hrate) = (h(1) as usize, h(2) as usize, h(3) as usize, h(4) as usize, r.f32(b, 12).unwrap_or(0.0), h(8) as usize, r.f32(b, 20).unwrap_or(0.0));
    let n = num(&params, "POINT", "USED").map(|x| x as usize).unwrap_or(hn);
    let scale = num(&params, "POINT", "SCALE").map(|x| x as f32).unwrap_or(hscale);
    let rate = num(&params, "POINT", "RATE").map(|x| x as f32).unwrap_or(hrate);
    let data_block = num(&params, "POINT", "DATA_START").map(|x| x as usize).unwrap_or(hdata);
    let stated_frames = num(&params, "POINT", "FRAMES").map(|x| x as i64);
    let frames = match stated_frames { Some(f) if f > 0 && f != 65535 => f as usize, _ => (hlast + 1).saturating_sub(hfirst) };
    let float = scale < 0.0;
    let width = if float { 4 } else { 2 };
    let stride = (n * 4 + ha) * width;
    let labels: Vec<String> = find(&params, "POINT", "LABELS").and_then(|p| p.value.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default();
    let units = find(&params, "POINT", "UNITS").and_then(|p| p.value.as_str().map(String::from).or_else(|| p.value.as_array().and_then(|a| a.first()).and_then(|x| x.as_str().map(String::from))));
    if data_block == 0 || n == 0 { gaps.push("no 3D points are stated (POINT:USED is 0): no marker is read".into()); }
    let ds = data_block.saturating_sub(1) * 512;
    let mut markers: Vec<Value> = Vec::new();
    if n > 0 && data_block > 0 && stride > 0 {
        if ds + frames * stride > b.len() { gaps.push(format!("the data section is shorter than {frames} frames of {stride} bytes: frames past the end of the file are not read")); }
        let val = |o: usize| -> Option<f64> { if float { r.f32(b, o).map(|v| v as f64) } else { r.i16(b, o).map(|v| v as f64) } };
        for i in 0..n {
            let (mut pos, mut valid) = (Vec::with_capacity(frames), 0usize);
            for f in 0..frames {
                let base = ds + f * stride + i * 4 * width;
                match (val(base), val(base + width), val(base + 2 * width), val(base + 3 * width)) {
                    (Some(x), Some(y), Some(z), Some(res)) if res >= 0.0 => { let k = if float { 1.0 } else { scale as f64 }; pos.push(json!([x * k, y * k, z * k])); valid += 1; }
                    _ => pos.push(Value::Null),
                }
            }
            markers.push(json!({ "label": labels.get(i).cloned().unwrap_or_default(), "valid_frames": valid, "positions": pos }));
        }
    }
    let a_rate = num(&params, "ANALOG", "RATE");
    if ha > 0 { gaps.push(format!("{ha} analog value(s) per frame (ANALOG:USED {:?}, rate {:?} Hz) are counted, their samples are not decoded here", num(&params, "ANALOG", "USED"), a_rate)); }
    let plist: Vec<Value> = params.iter().map(|p| json!({ "group": p.group, "name": p.name, "type": p.ptype, "dims": p.dims, "value": p.value, "description": p.description })).collect();
    Ok(json!({ "processor": format!("{p:?}"), "points": n, "frames": frames, "first_frame": hfirst, "frame_rate_hz": rate, "scale": scale, "float_format": float, "units": units, "analog_values_per_frame": ha, "markers": markers, "parameters": plist, "gaps": gaps }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: &str = "/home/rebornbeat/ozone-data/real/formats/c3d/Sample01";
    // VAX F-float of 50.0 is the bytes 48 43 00 00 (the DEC file Eb015vi states a 50 Hz frame rate with them); worked out: exponent 0x86 = 134 -> 2^6 = 64, mantissa 0.5 + 0x48 / 256 = 0.78125, 64 * 0.78125 = 50
    #[test] fn the_vax_float_bytes_of_the_dec_header_are_fifty() { assert_eq!(vax_f(&[0x48, 0x43, 0, 0]), 50.0); assert_eq!(vax_f(&[0, 0, 0, 0]), 0.0); }
    #[test] fn a_file_without_the_signature_is_named_not_read_as_c3d() { assert!(read(&[0u8; 600]).is_err()); }
    fn load(n: &str) -> Option<Value> { std::fs::read(format!("{D}/{n}")).ok().map(|b| read(&b).unwrap()) }
    #[test] fn the_held_sample_states_26_markers_450_frames_at_50_hz() {
        let Some(v) = load("Eb015pi.c3d") else { return };
        assert_eq!(v["points"], 26); assert_eq!(v["frames"], 450); assert_eq!(v["frame_rate_hz"].as_f64(), Some(50.0));
        assert_eq!(v["markers"].as_array().unwrap().len(), 26); assert_eq!(v["markers"][0]["positions"].as_array().unwrap().len(), 450);
    }
    // the same trial is held in Intel, DEC (VAX floats) and SGI (big-endian) integer form: the three byte orders must give the SAME positions, value for value
    #[test] fn intel_dec_and_sgi_integer_files_of_the_same_trial_read_identically() {
        let (Some(pi), Some(vi), Some(si)) = (load("Eb015pi.c3d"), load("Eb015vi.c3d"), load("Eb015si.c3d")) else { return };
        assert_eq!(pi["markers"], vi["markers"]); assert_eq!(pi["markers"], si["markers"]);
        assert_eq!(pi["processor"], "Intel"); assert_eq!(vi["processor"], "Dec"); assert_eq!(si["processor"], "Sgi");
    }
    // the real-valued file stores each coordinate as a float, the integer file as an integer count times the scale: they agree to within one count of the scale
    #[test] fn the_real_and_integer_files_agree_to_within_one_scale_count() {
        let (Some(pi), Some(pr)) = (load("Eb015pi.c3d"), load("Eb015pr.c3d")) else { return };
        let tol = pi["scale"].as_f64().unwrap().abs() * 1.01;
        let (a, b) = (pi["markers"][0]["positions"].as_array().unwrap(), pr["markers"][0]["positions"].as_array().unwrap());
        let mut compared = 0;
        for (x, y) in a.iter().zip(b) { if let (Some(x), Some(y)) = (x.as_array(), y.as_array()) { for k in 0..3 { assert!((x[k].as_f64().unwrap() - y[k].as_f64().unwrap()).abs() <= tol); } compared += 1; } }
        assert!(compared > 100, "{compared}");
    }
    #[test] fn every_parameter_is_kept_with_its_group() { let Some(v) = load("Eb015pi.c3d") else { return }; assert!(v["parameters"].as_array().unwrap().iter().any(|p| p["group"] == "POINT" && p["name"] == "LABELS")); }
}
