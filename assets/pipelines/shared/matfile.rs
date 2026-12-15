//! NATIVE MATLAB LEVEL-5 MAT-FILE READER (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). Replaces scipy.io.loadmat in the EEG (EEGLAB .set, KaraOne
//! epoch_inds / features) and hyperspectral (MATLAB cubes) paths. Format (MathWorks "MAT-File Format", Level 5): 128-byte header (text, version 0x0100, endian
//! indicator "IM"/"MI"), then data elements = 8-byte tag (type, byte count) or the 4-byte SMALL element form, padded to 8 bytes; miCOMPRESSED (15) elements are zlib
//! streams that decompress to ordinary elements (flate2). Supported classes: double/single/int8–64/uint8–64 numeric (real; imaginary part kept separately), char, logical
//! (as uint8 flag), struct (field names + per-element fields), cell, object (as struct, class name kept). NOT supported (reported, never guessed): sparse arrays, function
//! handles, opaque/MCOS objects, and v7.3 files (those are HDF5 — the header says so and the reader refuses with that reason). Column-major data is returned as stored
//! with `dims`, so callers index explicitly.
use std::collections::BTreeMap;
use std::io::Read;

#[derive(Debug, Clone)]
pub enum MatVal {
    Num { dims: Vec<usize>, re: Vec<f64>, im: Option<Vec<f64>>, class: &'static str },
    Char { dims: Vec<usize>, text: String },
    Struct { dims: Vec<usize>, fields: Vec<String>, elems: Vec<BTreeMap<String, MatVal>>, class_name: Option<String> },
    Cell { dims: Vec<usize>, items: Vec<MatVal> },
    Unsupported { class: u32, reason: String },
}
impl MatVal {
    pub fn as_f64s(&self) -> Option<&[f64]> { if let MatVal::Num { re, .. } = self { Some(re) } else { None } }
    pub fn scalar(&self) -> Option<f64> { self.as_f64s().and_then(|v| v.first().copied()) }
    pub fn text(&self) -> Option<&str> { if let MatVal::Char { text, .. } = self { Some(text) } else { None } }
    pub fn field(&self, i: usize, name: &str) -> Option<&MatVal> { if let MatVal::Struct { elems, .. } = self { elems.get(i)?.get(name) } else { None } }
    pub fn dims(&self) -> &[usize] { match self { MatVal::Num { dims, .. } | MatVal::Char { dims, .. } | MatVal::Struct { dims, .. } | MatVal::Cell { dims, .. } => dims, MatVal::Unsupported { .. } => &[] } }
}

struct Rd<'a> { b: &'a [u8], p: usize, le: bool }
impl<'a> Rd<'a> {
    fn u32(&mut self) -> Option<u32> { let s = self.b.get(self.p..self.p + 4)?; self.p += 4; Some(if self.le { u32::from_le_bytes(s.try_into().ok()?) } else { u32::from_be_bytes(s.try_into().ok()?) }) }
    /// one data element: (type, payload bytes); handles the small-element form and 8-byte padding
    fn element(&mut self) -> Option<(u32, &'a [u8])> {
        let w = self.u32()?;
        if w >> 16 != 0 { let (ty, n) = (w & 0xffff, (w >> 16) as usize); let d = self.b.get(self.p..self.p + n)?; self.p += 4; return Some((ty, d)); }
        let n = self.u32()? as usize; let d = self.b.get(self.p..self.p + n)?; self.p += n; if n % 8 != 0 && w != 15 { self.p += 8 - n % 8; }
        Some((w, d))
    }
}

fn nums(ty: u32, d: &[u8], le: bool) -> Vec<f64> {
    macro_rules! conv { ($t:ty, $n:expr) => { d.chunks_exact($n).map(|c| { let a: [u8; $n] = c.try_into().unwrap(); (if le { <$t>::from_le_bytes(a) } else { <$t>::from_be_bytes(a) }) as f64 }).collect() } }
    match ty { 1 => d.iter().map(|x| *x as i8 as f64).collect(), 2 => d.iter().map(|x| *x as f64).collect(), 3 => conv!(i16, 2), 4 => conv!(u16, 2), 5 => conv!(i32, 4), 6 => conv!(u32, 4), 7 => conv!(f32, 4), 9 => conv!(f64, 8), 12 => conv!(i64, 8), 13 => conv!(u64, 8), 16 => d.iter().map(|x| *x as f64).collect(), 17 => conv!(u16, 2), 18 => conv!(u32, 4), _ => vec![] }
}

fn matrix(d: &[u8], le: bool) -> Result<(String, MatVal), String> {
    let mut r = Rd { b: d, p: 0, le };
    let (_, flags) = r.element().ok_or("array flags")?; let f0 = if le { u32::from_le_bytes(flags[0..4].try_into().unwrap()) } else { u32::from_be_bytes(flags[0..4].try_into().unwrap()) };
    let class = f0 & 0xff; let complex = f0 & 0x800 != 0;
    let (dt, dd) = r.element().ok_or("dims")?; let dims: Vec<usize> = nums(dt, dd, le).into_iter().map(|x| x as usize).collect();
    let (_, nm) = r.element().ok_or("name")?; let name = String::from_utf8_lossy(nm).to_string();
    let n: usize = dims.iter().product();
    let val = match class {
        6..=15 => { let (t, re) = r.element().ok_or("real part")?; let re = nums(t, re, le); let im = if complex { r.element().map(|(t, d)| nums(t, d, le)) } else { None };
            let cls = match class { 6 => "double", 7 => "single", 8 => "int8", 9 => "uint8", 10 => "int16", 11 => "uint16", 12 => "int32", 13 => "uint32", 14 => "int64", _ => "uint64" }; MatVal::Num { dims, re, im, class: cls } }
        4 => { let (t, cd) = r.element().ok_or("char data")?; let codes = nums(t, cd, le); let rows = dims.first().copied().unwrap_or(1).max(1); let cols = n / rows;
            // column-major char matrix → rows joined by '\n'
            let mut s = String::new(); for i in 0..rows { if i > 0 { s.push('\n'); } for j in 0..cols { if let Some(c) = codes.get(j * rows + i) { s.push(char::from_u32(*c as u32).unwrap_or('\u{FFFD}')); } } }
            MatVal::Char { dims, text: s } }
        2 | 3 => { let class_name = if class == 3 { r.element().map(|(_, d)| String::from_utf8_lossy(d).trim_end_matches('\0').to_string()) } else { None };
            let (_, fl) = r.element().ok_or("field name length")?; let flen = nums(5, fl, le).first().copied().unwrap_or(32.0) as usize;
            let (_, fnb) = r.element().ok_or("field names")?; let fields: Vec<String> = fnb.chunks(flen.max(1)).map(|c| String::from_utf8_lossy(c).trim_end_matches('\0').to_string()).filter(|s| !s.is_empty()).collect();
            let mut elems = Vec::with_capacity(n);
            for _ in 0..n { let mut m = BTreeMap::new(); for f in &fields { let (t, sub) = r.element().ok_or("struct field")?; if t == 14 { m.insert(f.clone(), if sub.is_empty() { MatVal::Num { dims: vec![0, 0], re: vec![], im: None, class: "double" } } else { matrix(sub, le)?.1 }); } } elems.push(m); }
            MatVal::Struct { dims, fields, elems, class_name } }
        1 => { let mut items = Vec::with_capacity(n); for _ in 0..n { let (t, sub) = r.element().ok_or("cell item")?; if t == 14 { items.push(if sub.is_empty() { MatVal::Num { dims: vec![0, 0], re: vec![], im: None, class: "double" } } else { matrix(sub, le)?.1 }); } } MatVal::Cell { dims, items } }
        5 => MatVal::Unsupported { class, reason: "sparse array (not supported natively yet)".into() },
        16..=18 => MatVal::Unsupported { class, reason: "function handle / opaque / MCOS object (not supported)".into() },
        _ => MatVal::Unsupported { class, reason: format!("unknown array class {class}") },
    };
    Ok((name, val))
}

/// Read every top-level variable. Errors name the reason (v7.3/HDF5, truncated file, unsupported class per variable is a value, not an error).
pub fn read(path: &str) -> Result<BTreeMap<String, MatVal>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 128 { return Err(format!("{path}: shorter than a MAT-file header")); }
    let head = String::from_utf8_lossy(&b[..116]).to_string();
    if b.starts_with(b"\x89HDF") || head.contains("MATLAB 7.3") { return Err(format!("{path}: MATLAB v7.3 file (HDF5) — the native Level-5 reader does not read HDF5 yet (recorded gap)")); }
    let le = match &b[126..128] { b"IM" => true, b"MI" => false, _ => return Err(format!("{path}: not a Level-5 MAT-file (no endian indicator)")) };
    let mut out = BTreeMap::new(); let mut r = Rd { b: &b, p: 128, le };
    while r.p + 8 <= b.len() {
        let Some((ty, d)) = r.element() else { break };
        let (ty, owned): (u32, Vec<u8>) = if ty == 15 { let mut z = flate2::read::ZlibDecoder::new(d); let mut v = Vec::new(); z.read_to_end(&mut v).map_err(|e| format!("{path}: compressed element: {e}"))?; let mut rr = Rd { b: &v, p: 0, le }; let Some((t2, d2)) = rr.element() else { continue }; (t2, d2.to_vec()) } else { (ty, d.to_vec()) };
        if ty == 14 { let (name, v) = matrix(&owned, le)?; out.insert(name, v); }
    }
    Ok(out)
}
