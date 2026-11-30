//! NATIVE NumPy ARRAY READER (written 2026-11-30; EDITED, built). `.npy` (format 1.0 / 2.0 / 3.0: magic "\x93NUMPY", version, header length,
//! a Python-dict header with `descr`, `fortran_order`, `shape`) and `.npz` (a zip of `.npy` members). dtypes read: little / big endian
//! f8 f4 i8 i4 i2 i1 u8 u4 u2 u1, booleans, and fixed-width unicode `<U…` (for channel names). Object arrays (pickles) are REFUSED (never
//! unpickled). A signal `.npz` is read as the graph tool's old extractor documented it: `data` (channels × samples), optional `fs` (sample rate),
//! optional `names`. Nothing is invented: no `fs` → the caller refuses with the reason.
use std::io::Read;

#[derive(Debug, Clone)]
pub enum Arr { Num { shape: Vec<usize>, data: Vec<f64> }, Str { shape: Vec<usize>, data: Vec<String> } }

fn header_field<'a>(h: &'a str, key: &str) -> Option<&'a str> {
    let k = format!("'{key}':"); let i = h.find(&k)? + k.len(); Some(h[i..].trim_start())
}

pub fn parse_npy(b: &[u8]) -> Result<Arr, String> {
    if b.len() < 10 || &b[0..6] != b"\x93NUMPY" { return Err("not a .npy array (no \\x93NUMPY magic)".into()); }
    let (hl, off) = if b[6] == 1 { (u16::from_le_bytes([b[8], b[9]]) as usize, 10) } else { (u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize, 12) };
    let h = std::str::from_utf8(b.get(off..off + hl).ok_or("truncated .npy header")?).map_err(|_| "header not UTF-8")?;
    let descr = header_field(h, "descr").and_then(|v| v.split('\'').nth(1)).ok_or("no descr in the .npy header")?.to_string();
    if descr.contains('O') { return Err("object array (pickled Python objects): refused — never unpickled".into()); }
    let fortran = header_field(h, "fortran_order").map(|v| v.starts_with("True")).unwrap_or(false);
    let shape_txt = header_field(h, "shape").ok_or("no shape in the .npy header")?;
    let inner = &shape_txt[shape_txt.find('(').ok_or("bad shape")? + 1..shape_txt.find(')').ok_or("bad shape")?];
    let shape: Vec<usize> = inner.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| s.parse::<usize>().map_err(|e| format!("shape: {e}"))).collect::<Result<_, _>>()?;
    let n: usize = shape.iter().product::<usize>().max(if shape.is_empty() { 1 } else { 0 });
    let body = &b[off + hl..];
    let big = descr.starts_with('>');
    let kind = descr.trim_start_matches(['<', '>', '|', '=']);
    let (k, w): (char, usize) = (kind.chars().next().ok_or("empty descr")?, kind[1..].parse().map_err(|_| format!("unsupported dtype {descr}"))?);
    let dims = shape.clone();
    let reorder = |mut v: Vec<f64>| -> Vec<f64> {
        // Fortran order: transpose into C order (row-major) so data[i * cols + j] holds row i, col j for 2-D arrays
        if fortran && dims.len() == 2 { let (r, c) = (dims[0], dims[1]); let mut o = vec![0.0; r * c]; for i in 0..r { for j in 0..c { o[i * c + j] = v[j * r + i]; } } v = o; }
        v
    };
    if k == 'U' {
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let s = body.get(i * w * 4..(i + 1) * w * 4).ok_or("truncated unicode array")?;
            let st: String = s.chunks(4).map(|c| if big { u32::from_be_bytes([c[0], c[1], c[2], c[3]]) } else { u32::from_le_bytes([c[0], c[1], c[2], c[3]]) })
                .take_while(|&u| u != 0).filter_map(char::from_u32).collect();
            out.push(st);
        }
        return Ok(Arr::Str { shape, data: out });
    }
    let need = n * w; if body.len() < need { return Err(format!("truncated data: {} bytes for {} × {}-byte values", body.len(), n, w)); }
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let c = &body[i * w..(i + 1) * w];
        let mut a = [0u8; 8]; a[..w].copy_from_slice(c); if big { a[..w].reverse(); }
        let x = match (k, w) {
            ('f', 8) => f64::from_le_bytes(a), ('f', 4) => f32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
            ('i', 8) => i64::from_le_bytes(a) as f64, ('i', 4) => i32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64, ('i', 2) => i16::from_le_bytes([a[0], a[1]]) as f64, ('i', 1) => a[0] as i8 as f64,
            ('u', 8) => u64::from_le_bytes(a) as f64, ('u', 4) => u32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64, ('u', 2) => u16::from_le_bytes([a[0], a[1]]) as f64, ('u', 1) | ('b', 1) => a[0] as f64,
            _ => return Err(format!("unsupported dtype {descr}")),
        };
        v.push(x);
    }
    Ok(Arr::Num { shape, data: reorder(v) })
}

/// every member of an .npz, by name without the `.npy` suffix
pub fn read_npz(path: &str) -> Result<Vec<(String, Arr)>, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("{path}: not a readable .npz (zip): {e}"))?;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut m = z.by_index(i).map_err(|e| format!("{path}: member {i}: {e}"))?;
        let name = m.name().trim_end_matches(".npy").to_string();
        let mut b = Vec::new(); m.read_to_end(&mut b).map_err(|e| format!("{path}: {name}: {e}"))?;
        out.push((name.clone(), parse_npy(&b).map_err(|e| format!("{path}: {name}: {e}"))?));
    }
    Ok(out)
}

/// A signal .npz: (channel names, channels × samples, sample rate if the file states it)
pub fn read_signal_npz(path: &str) -> Result<(Vec<String>, Vec<Vec<f64>>, Option<f64>), String> {
    let members = read_npz(path)?;
    let get = |k: &str| members.iter().find(|(n, _)| n == k).map(|(_, a)| a.clone());
    let (shape, data) = match get("data") { Some(Arr::Num { shape, data }) => (shape, data), Some(_) => return Err("`data` is not numeric".into()),
        None => return Err(format!("no `data` array in the .npz (members: {})", members.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "))) };
    if shape.len() != 2 { return Err(format!("`data` has shape {shape:?}: a signal is channels × samples (2-D)")); }
    let (ch, ns) = (shape[0], shape[1]);
    let chans: Vec<Vec<f64>> = (0..ch).map(|i| data[i * ns..(i + 1) * ns].to_vec()).collect();
    let fs = match get("fs") { Some(Arr::Num { data, .. }) => data.first().copied(), _ => None };
    let names = match get("names") { Some(Arr::Str { data, .. }) if data.len() == ch => data, _ => (1..=ch).map(|i| format!("ch{i}")).collect() };
    Ok((names, chans, fs))
}
