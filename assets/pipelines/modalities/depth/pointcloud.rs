//! NATIVE POINT-CLOUD READERS (written 2026-11-26; EDITED, not compiled, not tested). The depth workspace link path refused every .pcd / .las (Analyze was the
//! honest "not implemented"). Read from the published layouts, every point (no caps):
//!  * PCD (Point Cloud Library): text header (FIELDS SIZE TYPE COUNT WIDTH HEIGHT POINTS DATA), then DATA ascii | binary | binary_compressed
//!    (binary_compressed = u32 compressed size, u32 raw size, LZF block — decompressed here natively — holding the fields column by column).
//!  * LAS 1.0–1.4: public header (signature LASF, offset to point data, point format, record length, legacy/64-bit point count, X/Y/Z scale and offset, min/max),
//!    then fixed-length records whose first 12 bytes are i32 X, Y, Z (scaled = raw · scale + offset) and next 2 bytes the intensity. LAZ (LASzip-compressed)
//!    is refused by name: it needs the LASzip arithmetic decoder, which is not native yet.
//! Spacing = mean nearest-neighbour distance over EVERY point via a cell grid (exact NN within the 27 neighbouring cells, widened until a neighbour is found).
pub struct Cloud { pub points: Vec<[f64; 3]>, pub has_rgb: bool, pub has_intensity: bool, pub has_normals: bool, pub has_classification: bool, pub notes: Vec<String> }

fn lzf(src: &[u8], out_len: usize) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(out_len); let mut i = 0usize;
    while i < src.len() {
        let ctrl = src[i] as usize; i += 1;
        if ctrl < 32 { let n = ctrl + 1; if i + n > src.len() { return Err("LZF literal run past the end".into()); } out.extend_from_slice(&src[i..i + n]); i += n; }
        else { let mut len = ctrl >> 5; if len == 7 { len += *src.get(i).ok_or("LZF truncated")? as usize; i += 1; }
            let off = ((ctrl & 0x1f) << 8) + *src.get(i).ok_or("LZF truncated")? as usize + 1; i += 1;
            if off > out.len() { return Err("LZF back-reference before the start".into()); }
            let start = out.len() - off; for k in 0..len + 2 { let c = out[start + k]; out.push(c); } }
    }
    if out.len() != out_len { return Err(format!("LZF produced {} bytes, header says {}", out.len(), out_len)); }
    Ok(out)
}

pub fn read_pcd(path: &str) -> Result<Cloud, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (mut fields, mut size, mut typ, mut count): (Vec<String>, Vec<usize>, Vec<char>, Vec<usize>) = (vec![], vec![], vec![], vec![]);
    let (mut points, mut data_kind, mut pos) = (0usize, String::new(), 0usize);
    while pos < b.len() {
        let end = b[pos..].iter().position(|&c| c == b'\n').map(|k| pos + k).unwrap_or(b.len());
        let line = String::from_utf8_lossy(&b[pos..end]).trim().to_string(); pos = end + 1;
        let mut w = line.split_whitespace(); let key = w.next().unwrap_or("").to_uppercase(); let rest: Vec<&str> = w.collect();
        match key.as_str() {
            "FIELDS" => fields = rest.iter().map(|x| x.to_lowercase()).collect(),
            "SIZE" => size = rest.iter().filter_map(|x| x.parse().ok()).collect(),
            "TYPE" => typ = rest.iter().filter_map(|x| x.chars().next()).collect(),
            "COUNT" => count = rest.iter().filter_map(|x| x.parse().ok()).collect(),
            "POINTS" => points = rest.first().and_then(|x| x.parse().ok()).unwrap_or(0),
            "DATA" => { data_kind = rest.first().map(|x| x.to_lowercase()).unwrap_or_default(); break; }
            _ => {}
        }
    }
    if fields.is_empty() || data_kind.is_empty() { return Err(format!("{path}: malformed PCD header (no FIELDS or DATA)")); }
    if count.is_empty() { count = vec![1; fields.len()]; }
    if size.len() != fields.len() || typ.len() != fields.len() || count.len() != fields.len() { return Err(format!("{path}: PCD FIELDS / SIZE / TYPE / COUNT lengths differ")); }
    let idx = |n: &str| fields.iter().position(|f| f == n);
    let (ix, iy, iz) = (idx("x").ok_or("PCD has no x field")?, idx("y").ok_or("PCD has no y field")?, idx("z").ok_or("PCD has no z field")?);
    let val = |bytes: &[u8], t: char, s: usize| -> f64 { match (t, s) { ('F', 4) => f32::from_le_bytes(bytes[..4].try_into().unwrap()) as f64, ('F', 8) => f64::from_le_bytes(bytes[..8].try_into().unwrap()),
        ('I', 1) => bytes[0] as i8 as f64, ('I', 2) => i16::from_le_bytes(bytes[..2].try_into().unwrap()) as f64, ('I', 4) => i32::from_le_bytes(bytes[..4].try_into().unwrap()) as f64,
        ('U', 1) => bytes[0] as f64, ('U', 2) => u16::from_le_bytes(bytes[..2].try_into().unwrap()) as f64, ('U', 4) => u32::from_le_bytes(bytes[..4].try_into().unwrap()) as f64, _ => f64::NAN } };
    let mut pts = Vec::with_capacity(points); let mut notes = Vec::new();
    match data_kind.as_str() {
        "ascii" => { let text = String::from_utf8_lossy(&b[pos..]); let col = |f: usize| -> usize { (0..f).map(|k| count[k]).sum() };
            for line in text.lines().filter(|l| !l.trim().is_empty()) { let v: Vec<f64> = line.split_whitespace().map(|x| x.parse::<f64>().unwrap_or(f64::NAN)).collect();
                if v.len() > col(iz) { pts.push([v[col(ix)], v[col(iy)], v[col(iz)]]); } } }
        "binary" => { let stride: usize = (0..fields.len()).map(|k| size[k] * count[k]).sum(); let off = |f: usize| -> usize { (0..f).map(|k| size[k] * count[k]).sum() };
            for rec in b[pos..].chunks_exact(stride) { pts.push([val(&rec[off(ix)..], typ[ix], size[ix]), val(&rec[off(iy)..], typ[iy], size[iy]), val(&rec[off(iz)..], typ[iz], size[iz])]); } }
        "binary_compressed" => { let h = &b[pos..]; if h.len() < 8 { return Err(format!("{path}: truncated binary_compressed block")); }
            let (cs, us) = (u32::from_le_bytes(h[0..4].try_into().unwrap()) as usize, u32::from_le_bytes(h[4..8].try_into().unwrap()) as usize);
            let raw = lzf(h.get(8..8 + cs).ok_or("binary_compressed block shorter than stated")?, us).map_err(|e| format!("{path}: {e}"))?;
            // column layout: each field's values for all points, one field after the other
            let n = points; let start = |f: usize| -> usize { (0..f).map(|k| size[k] * count[k] * n).sum() };
            for i in 0..n { let g = |f: usize| val(&raw[start(f) + i * size[f] * count[f]..], typ[f], size[f]); pts.push([g(ix), g(iy), g(iz)]); } }
        other => return Err(format!("{path}: PCD DATA '{other}' is not a known encoding")),
    }
    if points != 0 && pts.len() != points { notes.push(format!("header POINTS {points}, read {}", pts.len())); }
    let nan = pts.iter().filter(|p| p.iter().any(|v| !v.is_finite())).count(); if nan > 0 { notes.push(format!("{nan} points with non-finite coordinates (kept in the count, excluded from geometry)")); }
    Ok(Cloud { points: pts, has_rgb: fields.iter().any(|f| f == "rgb" || f == "rgba"), has_intensity: fields.iter().any(|f| f == "intensity"), has_normals: fields.iter().any(|f| f == "normal_x"), has_classification: fields.iter().any(|f| f == "label" || f == "classification"), notes })
}

pub fn read_las(path: &str) -> Result<Cloud, String> {
    if path.to_lowercase().ends_with(".laz") { return Err(format!("{path}: LAZ is LASzip-compressed — the LASzip decoder is not native yet; nothing was read")); }
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 227 || &b[0..4] != b"LASF" { return Err(format!("{path}: not LAS (no LASF signature)")); }
    let u32at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()); let u16at = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap()); let f64at = |o: usize| f64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let (minor, off_pts, fmt_byte, rec_len) = (b[25], u32at(96) as usize, b[104], u16at(105) as usize);
    if fmt_byte & 0xC0 != 0 { return Err(format!("{path}: compressed point records (LAZ inside .las) — not native yet")); }
    let fmt = fmt_byte & 0x3f; let legacy = u32at(107) as u64;
    let n = if minor >= 4 && b.len() >= 255 && legacy == 0 { u64::from_le_bytes(b[247..255].try_into().unwrap()) } else { legacy } as usize;
    let (sx, sy, sz, ox, oy, oz) = (f64at(131), f64at(139), f64at(147), f64at(155), f64at(163), f64at(171));
    let mut pts = Vec::with_capacity(n); let mut notes = Vec::new();
    for k in 0..n { let o = off_pts + k * rec_len; if o + 12 > b.len() { notes.push(format!("file ends after {k} of {n} stated points")); break; }
        let i = |q: usize| i32::from_le_bytes(b[o + q..o + q + 4].try_into().unwrap()) as f64; pts.push([i(0) * sx + ox, i(4) * sy + oy, i(8) * sz + oz]); }
    notes.push(format!("LAS 1.{minor}, point data record format {fmt}, record length {rec_len} B; scale {sx}/{sy}/{sz}, offset {ox}/{oy}/{oz}; coordinate reference from the VLRs is not interpreted (absent)"));
    Ok(Cloud { points: pts, has_rgb: matches!(fmt, 2 | 3 | 5 | 7 | 8 | 10), has_intensity: true, has_normals: false, has_classification: true, notes })
}

/// Bounding box over finite points, and mean nearest-neighbour distance over EVERY finite point (cell grid; ring widened until a neighbour exists).
pub fn geometry(points: &[[f64; 3]]) -> Option<([f64; 3], [f64; 3], f64)> {
    let p: Vec<[f64; 3]> = points.iter().filter(|p| p.iter().all(|v| v.is_finite())).copied().collect();
    if p.len() < 2 { return None; }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); for q in &p { for k in 0..3 { lo[k] = lo[k].min(q[k]); hi[k] = hi[k].max(q[k]); } }
    let vol = (0..3).map(|k| (hi[k] - lo[k]).max(1e-12)).product::<f64>(); let cell = (vol / p.len() as f64).cbrt().max(1e-9);
    let key = |q: &[f64; 3]| ((((q[0] - lo[0]) / cell).floor()) as i64, (((q[1] - lo[1]) / cell).floor()) as i64, (((q[2] - lo[2]) / cell).floor()) as i64);
    let mut grid: std::collections::HashMap<(i64, i64, i64), Vec<usize>> = std::collections::HashMap::new(); for (i, q) in p.iter().enumerate() { grid.entry(key(q)).or_default().push(i); }
    let mut sum = 0.0;
    for (i, q) in p.iter().enumerate() { let (cx, cy, cz) = key(q); let mut best = f64::INFINITY; let mut r = 1i64;
        loop { for dx in -r..=r { for dy in -r..=r { for dz in -r..=r { if let Some(v) = grid.get(&(cx + dx, cy + dy, cz + dz)) { for &j in v { if j != i { let d = (0..3).map(|k| (q[k] - p[j][k]).powi(2)).sum::<f64>(); if d < best { best = d; } } } } } } }
            // a neighbour found within ring r is exact only if no closer one can lie outside: accept once best <= (r·cell)²
            if best.is_finite() && best <= (r as f64 * cell).powi(2) { break; } r += 1; }
        sum += best.sqrt(); }
    Some((lo, hi, sum / p.len() as f64))
}

/// How many cubic voxels of edge `size_m` hold at least one finite point (voxel index = floor(coordinate / size)). 0 for a size that is not positive.
pub fn occupied_voxels(points: impl Iterator<Item = [f64; 3]>, size_m: f64) -> u64 {
    if !(size_m > 0.0) { return 0; }
    let set: std::collections::HashSet<(i64, i64, i64)> = points.filter(|p| p.iter().all(|v| v.is_finite()))
        .map(|p| ((p[0] / size_m).floor() as i64, (p[1] / size_m).floor() as i64, (p[2] / size_m).floor() as i64)).collect();
    set.len() as u64
}

#[cfg(test)]
mod voxel_tests {
    #[test]
    fn points_in_one_voxel_count_once_and_negative_coordinates_floor() {
        let pts = vec![[0.1, 0.1, 0.1], [0.4, 0.2, 0.3], [-0.1, 0.1, 0.1], [1.2, 0.1, 0.1], [f64::NAN, 0.0, 0.0]];
        assert_eq!(super::occupied_voxels(pts.clone().into_iter(), 0.5), 3);
        assert_eq!(super::occupied_voxels(pts.into_iter(), 0.0), 0);
    }
}

/// A plane `normal · p + d = 0` and the indices of the points within the distance threshold of it.
#[derive(Debug, Clone)]
pub struct Plane { pub normal: [f64; 3], pub d: f64, pub inliers: Vec<usize> }

/// Planes of a RAW cloud (2026-12-03): RANSAC over `trials` random point triples per plane (a seeded xorshift, so a run repeats exactly), each plane's inliers removed before
/// the next search. Stops at `max_planes`, or when the best plane has fewer than `min_inliers` points. Non-finite points are never inliers.
pub fn fit_planes(points: &[[f64; 3]], max_dist: f64, min_inliers: usize, max_planes: usize, trials: usize) -> Vec<Plane> {
    let mut left: Vec<usize> = (0..points.len()).filter(|&i| points[i].iter().all(|v| v.is_finite())).collect();
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
    let mut out = Vec::new();
    while out.len() < max_planes && left.len() >= 3 {
        let mut best: Option<([f64; 3], f64, usize)> = None;
        for _ in 0..trials {
            let (a, b, c) = (points[left[next(left.len())]], points[left[next(left.len())]], points[left[next(left.len())]]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if !(len > 1e-12) { continue; } // repeated or collinear points
            let n = [n[0] / len, n[1] / len, n[2] / len];
            let d = -(n[0] * a[0] + n[1] * a[1] + n[2] * a[2]);
            let count = left.iter().filter(|&&i| (n[0] * points[i][0] + n[1] * points[i][1] + n[2] * points[i][2] + d).abs() <= max_dist).count();
            if best.map_or(true, |x| count > x.2) { best = Some((n, d, count)); }
        }
        let Some((normal, d, count)) = best else { break };
        if count < min_inliers.max(3) { break; }
        let (inliers, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|&&i| (normal[0] * points[i][0] + normal[1] * points[i][1] + normal[2] * points[i][2] + d).abs() <= max_dist);
        left = rest;
        out.push(Plane { normal, d, inliers });
    }
    out
}

#[cfg(test)]
mod plane_tests {
    #[test]
    fn a_floor_and_a_wall_are_found_once_each() {
        let mut pts = Vec::new();
        for i in 0..20 { for j in 0..20 { pts.push([i as f64 * 0.1, j as f64 * 0.1, 0.0]); } }
        for i in 0..20 { for k in 1..10 { pts.push([5.0, i as f64 * 0.1, k as f64 * 0.1]); } }
        pts.push([f64::NAN, 0.0, 0.0]);
        let planes = super::fit_planes(&pts, 0.001, 50, 8, 500);
        assert_eq!(planes.len(), 2);
        assert_eq!(planes.iter().map(|p| p.inliers.len()).collect::<Vec<_>>(), vec![400, 180]);
        assert!(planes[0].normal[2].abs() > 0.999 && planes[1].normal[0].abs() > 0.999);
    }
}
