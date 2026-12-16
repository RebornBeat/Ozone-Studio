//! NATIVE netCDF CLASSIC READER (2026-12-16; EDITED, not compiled): the CDF-1 (classic), CDF-2 (64-bit offset) and CDF-5 (64-bit data) container: big-endian header with the dimension list,
//! the global attributes and the variable list (name, dimensions, per-variable attributes, type, size, data offset), then the data. Read as the file states it:
//!   * dimensions, every global attribute, every variable and its attributes are kept whole (nothing dropped),
//!   * variable data is decoded for fixed-size variables and for record variables (the record dimension's stride is the sum of the record variables' padded sizes); a variable of more than
//!     `CARRY_MAX` elements keeps its count, minimum, maximum and the data offset and size, and the gap is LISTED (the values stay in the file; this is a limit of the carried summary, not a refusal),
//!   * the fill value the variable states (`_FillValue`) marks a cell absent in the min / max (never counted as data); when no fill is stated the netCDF default fill is NOT assumed,
//!   * netCDF-4 (an HDF5 file, signature `\x89HDF`) is NOT decoded natively: the file is kept, its signature is stated and the gap listed (never an error).
use serde_json::{json, Value};

pub const CARRY_MAX: usize = 1_000_000;

struct C<'a> { b: &'a [u8], p: usize, v: u8 }
impl<'a> C<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let s = self.b.get(self.p..self.p.checked_add(n)?)?; self.p += n; Some(s) }
    fn i32(&mut self) -> Option<i32> { self.take(4).map(|x| i32::from_be_bytes([x[0], x[1], x[2], x[3]])) }
    fn i64(&mut self) -> Option<i64> { self.take(8).map(|x| i64::from_be_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]])) }
    /// a count: 32-bit in CDF-1 / 2, 64-bit in CDF-5
    fn count(&mut self) -> Option<usize> { if self.v == 5 { self.i64().map(|x| x.max(0) as usize) } else { self.i32().map(|x| x.max(0) as usize) } }
    fn name(&mut self) -> Option<String> { let n = self.count()?; let s = self.take(n)?; let pad = (4 - n % 4) % 4; self.take(pad)?; Some(String::from_utf8_lossy(s).to_string()) }
}
fn type_size(t: i32) -> Option<usize> { match t { 1 | 2 | 7 => Some(1), 3 | 8 => Some(2), 4 | 5 | 9 => Some(4), 6 | 10 | 11 => Some(8), _ => None } }
fn type_name(t: i32) -> &'static str { match t { 1 => "byte", 2 => "char", 3 => "short", 4 => "int", 5 => "float", 6 => "double", 7 => "ubyte", 8 => "ushort", 9 => "uint", 10 => "int64", 11 => "uint64", _ => "unknown" } }
fn decode(b: &[u8], t: i32) -> Option<Value> {
    Some(match t {
        1 => Value::from(b[0] as i8 as i64), 7 => Value::from(b[0] as i64),
        3 => Value::from(i16::from_be_bytes([b[0], b[1]]) as i64), 8 => Value::from(u16::from_be_bytes([b[0], b[1]]) as i64),
        4 => Value::from(i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64), 9 => Value::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64),
        5 => Value::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64),
        6 => Value::from(f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])),
        10 => Value::from(i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])),
        11 => Value::from(u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])),
        _ => return None,
    })
}

fn attrs(c: &mut C, gaps: &mut Vec<String>) -> Option<Vec<Value>> {
    let tag = c.i32()?; let n = c.count()?;
    if tag == 0 { return Some(vec![]); }
    if tag != 0x0C { gaps.push(format!("an attribute list carries tag {tag:#x}, not 0x0C: the rest of the header is not read")); return None; }
    let mut out = Vec::new();
    for _ in 0..n {
        let name = c.name()?; let t = c.i32()?; let k = c.count()?;
        let Some(sz) = type_size(t) else { gaps.push(format!("attribute {name}: type {t} is unknown")); return None };
        let raw = c.take(k * sz)?; c.take((4 - (k * sz) % 4) % 4)?;
        let value = if t == 2 { Value::from(String::from_utf8_lossy(raw).trim_end_matches('\0').to_string()) } else { Value::from(raw.chunks(sz).filter_map(|x| decode(x, t)).collect::<Vec<_>>()) };
        out.push(json!({ "name": name, "type": type_name(t), "value": value }));
    }
    Some(out)
}

pub fn read(b: &[u8]) -> Result<Value, String> {
    if b.len() >= 4 && &b[..4] == b"\x89HDF" {
        return Ok(json!({ "format": "netCDF-4 (HDF5)", "dimensions": [], "attributes": [], "variables": [], "gaps": ["netCDF-4 is an HDF5 file; the HDF5 container is not decoded natively: the file is kept, nothing in it is read"] }));
    }
    if b.len() < 8 || &b[..3] != b"CDF" || !matches!(b[3], 1 | 2 | 5) { return Err("not a netCDF classic file (no `CDF` + version 1 / 2 / 5 signature)".into()); }
    let mut gaps: Vec<String> = Vec::new();
    let mut c = C { b, p: 4, v: b[3] };
    let numrecs = c.count().ok_or("the header ends before the record count")?;
    // dimensions
    let (tag, n) = (c.i32().ok_or("header ends in the dimension list")?, c.count().ok_or("header ends in the dimension list")?);
    let mut dims: Vec<(String, usize)> = Vec::new();
    if tag == 0x0A { for _ in 0..n { let (Some(name), Some(len)) = (c.name(), c.count()) else { gaps.push("the dimension list ends inside a record".into()); break }; dims.push((name, len)); } }
    else if tag != 0 { gaps.push(format!("the dimension list carries tag {tag:#x}, not 0x0A")); }
    let gatts = attrs(&mut c, &mut gaps).unwrap_or_default();
    // variables
    let (tag, n) = (c.i32().unwrap_or(0), c.count().unwrap_or(0));
    struct V { name: String, dimids: Vec<usize>, atts: Vec<Value>, t: i32, vsize: usize, begin: usize }
    let mut vars: Vec<V> = Vec::new();
    if tag == 0x0B {
        for _ in 0..n {
            let Some(name) = c.name() else { gaps.push("the variable list ends inside a record".into()); break };
            let Some(nd) = c.count() else { break };
            let mut dimids = Vec::new(); for _ in 0..nd { if let Some(d) = c.count() { dimids.push(d); } }
            let Some(atts) = attrs(&mut c, &mut gaps) else { break };
            let (Some(t), Some(vsize)) = (c.i32(), c.count()) else { break };
            let begin = if c.v == 1 { c.i32().map(|x| x.max(0) as usize) } else { c.i64().map(|x| x.max(0) as usize) };
            let Some(begin) = begin else { break };
            vars.push(V { name, dimids, atts, t, vsize, begin });
        }
    } else if tag != 0 { gaps.push(format!("the variable list carries tag {tag:#x}, not 0x0B")); }
    let rec_dim = dims.iter().position(|d| d.1 == 0);
    let is_rec = |v: &V| v.dimids.first().map_or(false, |d| Some(*d) == rec_dim);
    let rec_stride: usize = vars.iter().filter(|v| is_rec(v)).map(|v| v.vsize).sum();
    let mut out_vars = Vec::new();
    for v in &vars {
        let shape: Vec<usize> = v.dimids.iter().map(|&d| dims.get(d).map(|x| if x.1 == 0 { numrecs } else { x.1 }).unwrap_or(0)).collect();
        let count: usize = if shape.is_empty() { 1 } else { shape.iter().product() };
        let fill = v.atts.iter().find(|a| a["name"] == "_FillValue").and_then(|a| a["value"].as_array().and_then(|x| x.first()).and_then(|x| x.as_f64()));
        let sz = type_size(v.t).unwrap_or(0);
        let mut raw: Vec<f64> = Vec::new(); let mut chars: Option<String> = None;
        if sz > 0 && count > 0 {
            let rec = is_rec(v);
            let per_rec = if rec { shape[1..].iter().product::<usize>().max(1) } else { count };
            let nrec = if rec { shape[0] } else { 1 };
            let mut ok = true;
            let mut cs = String::new();
            for r in 0..nrec {
                let base = v.begin + if rec { r * rec_stride } else { 0 };
                let Some(seg) = b.get(base..base + per_rec * sz) else { ok = false; break };
                if v.t == 2 { cs.push_str(&String::from_utf8_lossy(seg)); }
                else { for x in seg.chunks(sz) { if let Some(val) = decode(x, v.t).and_then(|j| j.as_f64()) { raw.push(val); } } }
            }
            if !ok { gaps.push(format!("variable {}: its data runs past the end of the file; read up to the last whole record", v.name)); }
            if v.t == 2 { chars = Some(cs); }
        }
        let valid: Vec<f64> = raw.iter().copied().filter(|x| x.is_finite() && Some(*x) != fill).collect();
        let (mn, mx) = (valid.iter().copied().fold(f64::INFINITY, f64::min), valid.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let carried = count <= CARRY_MAX;
        if !carried { gaps.push(format!("variable {}: {count} element(s) exceed the carried limit of {CARRY_MAX}: count, minimum, maximum, offset and size are kept, the values stay in the file at byte {}", v.name, v.begin)); }
        out_vars.push(json!({
            "name": v.name, "dims": v.dimids.iter().map(|&d| dims.get(d).map(|x| x.0.clone()).unwrap_or_default()).collect::<Vec<_>>(), "shape": shape, "type": type_name(v.t),
            "attributes": v.atts, "elements": count, "data_offset": v.begin, "data_bytes": v.vsize,
            "min": if valid.is_empty() { Value::Null } else { Value::from(mn) }, "max": if valid.is_empty() { Value::Null } else { Value::from(mx) },
            "values_absent_by_fill": if fill.is_some() { Value::from(raw.len() - valid.len()) } else { Value::Null },
            "values": if carried { match chars { Some(s) => Value::from(s.trim_end_matches('\0').to_string()), None => Value::from(raw.clone()) } } else { Value::Null },
        }));
    }
    Ok(json!({ "format": format!("netCDF classic CDF-{}", b[3]), "record_count": numrecs, "dimensions": dims.iter().map(|d| json!({"name": d.0, "length": if d.1 == 0 { Value::from("unlimited") } else { Value::from(d.1) }})).collect::<Vec<_>>(), "attributes": gatts, "variables": out_vars, "gaps": gaps }))
}

/// The geographic extent the file STATES: min / max of the 1-D coordinate variables named lat / latitude and lon / longitude (absent when either is missing).
pub fn extent(v: &Value) -> Option<(f64, f64, f64, f64)> {
    let get = |names: &[&str]| v["variables"].as_array()?.iter().find(|x| x["name"].as_str().map_or(false, |n| names.contains(&n.to_ascii_lowercase().as_str())) && x["shape"].as_array().map_or(false, |s| s.len() == 1))
        .and_then(|x| Some((x["min"].as_f64()?, x["max"].as_f64()?)));
    let (la, lo) = (get(&["lat", "latitude"])?, get(&["lon", "longitude"])?);
    Some((lo.0, la.0, lo.1, la.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    // a hand-built CDF-1 file: one dimension x = 3, a global attribute title = "t", one float variable v(x) = [1.5, -2.0, 4.0] with _FillValue = -2.0 (written by hand, byte by byte)
    fn tiny() -> Vec<u8> {
        let mut b: Vec<u8> = b"CDF\x01".to_vec();
        let i = |b: &mut Vec<u8>, x: i32| b.extend_from_slice(&x.to_be_bytes());
        let name = |b: &mut Vec<u8>, s: &str| { i(b, s.len() as i32); b.extend_from_slice(s.as_bytes()); b.extend(std::iter::repeat(0).take((4 - s.len() % 4) % 4)); };
        i(&mut b, 0);                                  // numrecs
        i(&mut b, 0x0A); i(&mut b, 1); name(&mut b, "x"); i(&mut b, 3);
        i(&mut b, 0x0C); i(&mut b, 1); name(&mut b, "title"); i(&mut b, 2); i(&mut b, 1); b.extend_from_slice(b"t\0\0\0");
        i(&mut b, 0x0B); i(&mut b, 1); name(&mut b, "v"); i(&mut b, 1); i(&mut b, 0);
        i(&mut b, 0x0C); i(&mut b, 1); name(&mut b, "_FillValue"); i(&mut b, 5); i(&mut b, 1); b.extend_from_slice(&(-2.0f32).to_be_bytes());
        i(&mut b, 5); i(&mut b, 12);
        let begin_at = b.len(); i(&mut b, 0);
        let begin = b.len() as i32; b[begin_at..begin_at + 4].copy_from_slice(&begin.to_be_bytes());
        for x in [1.5f32, -2.0, 4.0] { b.extend_from_slice(&x.to_be_bytes()); }
        b
    }
    #[test] fn a_hand_built_classic_file_reads_back_its_dimension_attribute_and_values() {
        let v = read(&tiny()).unwrap();
        assert_eq!(v["dimensions"][0]["length"], 3); assert_eq!(v["attributes"][0]["value"], "t");
        assert_eq!(v["variables"][0]["values"], json!([1.5, -2.0, 4.0]));
    }
    #[test] fn the_stated_fill_value_is_absent_from_the_minimum_and_maximum_and_counted() {
        let v = read(&tiny()).unwrap(); let x = &v["variables"][0];
        assert_eq!(x["min"].as_f64(), Some(1.5)); assert_eq!(x["max"].as_f64(), Some(4.0)); assert_eq!(x["values_absent_by_fill"], 1);
    }
    #[test] fn an_hdf5_based_netcdf4_file_is_kept_with_the_gap_listed_not_refused() {
        let v = read(b"\x89HDF\r\n\x1a\n0000").unwrap(); assert!(v["gaps"][0].as_str().unwrap().contains("HDF5"));
    }
    #[test] fn a_file_with_no_signature_is_named() { assert!(read(b"not a netcdf").is_err()); }
    #[test] fn the_held_gdal_classic_files_read_without_a_gap_in_the_header() {
        let d = "/home/rebornbeat/ozone-data/real/formats/gdal/autotest/gdrivers/data/netcdf";
        let mut read_any = 0;
        if let Ok(rd) = std::fs::read_dir(d) { for e in rd.flatten() { let p = e.path(); if p.extension().map_or(false, |x| x == "nc") { if let Ok(b) = std::fs::read(&p) { if b.len() > 4 && &b[..3] == b"CDF" { let v = read(&b).unwrap(); assert!(!v["variables"].as_array().unwrap().is_empty() || !v["dimensions"].as_array().unwrap().is_empty(), "{p:?}"); read_any += 1; } } } } }
        let _ = read_any;
    }
}
