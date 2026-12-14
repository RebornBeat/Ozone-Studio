//! Depth from rasters: a depth image (PNG 8/16-bit, TIFF, EXR, NPY) back-projected with the stated intrinsics, and a rectified stereo pair
//! matched by semi-global matching (census cost, eight path directions, left-right check). Values the source does not measure stay absent.

use crate::pointcloud::Cloud;

/// Depth samples in raw units, row by row.
fn load(path: &str) -> Result<(usize, usize, Vec<f64>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if bytes.starts_with(b"\x93NUMPY") { return npy(&bytes).map_err(|e| format!("{path}: {e}")); }
    let img = image::load_from_memory(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let values = match img {
        image::DynamicImage::ImageLuma8(i) => i.into_raw().into_iter().map(f64::from).collect(),
        image::DynamicImage::ImageLuma16(i) => i.into_raw().into_iter().map(f64::from).collect(),
        image::DynamicImage::ImageRgb32F(i) => i.pixels().map(|p| p.0[0] as f64).collect(),
        _ => return Err(format!("{path}: a depth image has one channel; this one is a colour image")),
    };
    Ok((w, h, values))
}

/// NumPy `.npy`, 2-D, little-endian numbers in row order.
fn npy(b: &[u8]) -> Result<(usize, usize, Vec<f64>), String> {
    let (len, start) = if b.get(6) == Some(&1) { (u16::from_le_bytes([b[8], b[9]]) as usize, 10) } else { (u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize, 12) };
    let head = String::from_utf8_lossy(b.get(start..start + len).ok_or("truncated NPY header")?).into_owned();
    if head.contains("'fortran_order': True") { return Err("NPY in column order is not read".into()); }
    let descr = head.split("'descr': '").nth(1).and_then(|s| s.split('\'').next()).ok_or("NPY states no type")?;
    let shape: Vec<usize> = head.split("'shape': (").nth(1).and_then(|s| s.split(')').next()).ok_or("NPY states no shape")?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [h, w] = shape[..] else { return Err("NPY depth must be two-dimensional".into()) };
    let data = &b[start + len..];
    let size: usize = descr.get(2..).and_then(|s| s.parse().ok()).ok_or("bad NPY type")?;
    let values: Vec<f64> = data.chunks_exact(size).take(w * h).map(|c| Ok(match descr {
        "<f4" => f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
        "<f8" => f64::from_le_bytes(c.try_into().map_err(|_| "NPY")?),
        "<u2" => u16::from_le_bytes([c[0], c[1]]) as f64,
        "<i2" => i16::from_le_bytes([c[0], c[1]]) as f64,
        "<u4" => u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
        "|u1" => c[0] as f64,
        other => return Err(format!("NPY type {other} is not read")),
    })).collect::<Result<_, String>>()?;
    if values.len() != w * h { return Err("NPY holds fewer values than its shape".into()); }
    Ok((w, h, values))
}

pub struct Pinhole { pub fx: f64, pub fy: f64, pub cx: f64, pub cy: f64 }

fn pinhole(width: usize, height: usize, k: &Pinhole, depth: impl Fn(usize) -> Option<f64>) -> Vec<[f64; 3]> {
    (0..width * height).filter_map(|i| depth(i).map(|z| [((i % width) as f64 - k.cx) * z / k.fx, ((i / width) as f64 - k.cy) * z / k.fy, z])).collect()
}

/// A depth image as a cloud in the camera frame. Zero and non-finite samples are "no measurement" (the sensor convention).
pub fn depth_image(path: &str, width: u32, height: u32, scale: f64, min_m: f64, max_m: f64, k: Option<Pinhole>) -> Result<Cloud, String> {
    let (w, h, v) = load(path)?;
    if (width != 0 && width as usize != w) || (height != 0 && height as usize != h) { return Err(format!("{path}: {w}×{h}, not the declared {width}×{height}")); }
    if !(scale > 0.0) { return Err("depth_scale must be positive (metres per raw unit)".into()); }
    let k = k.filter(|k| k.fx > 0.0 && k.fy > 0.0).ok_or("a depth image needs camera intrinsics (fx, fy, cx, cy) to give points; none is assumed")?;
    let (mut none, mut outside) = (0usize, 0usize);
    let depth: Vec<Option<f64>> = v.iter().map(|&raw| {
        if raw == 0.0 || !raw.is_finite() { none += 1; return None; }
        let z = raw * scale;
        if (max_m > min_m) && (z < min_m || z > max_m) { outside += 1; return None; }
        Some(z)
    }).collect();
    let points = pinhole(w, h, &k, |i| depth[i]);
    if points.is_empty() { return Err(format!("{path}: no pixel holds a depth ({none} unmeasured, {outside} outside {min_m}–{max_m} m)")); }
    let notes = vec![format!("depth image {w}×{h}: {} points; {none} pixels unmeasured (0 / not finite), {outside} outside the declared range; camera frame, metres", points.len())];
    Ok(Cloud { points, has_rgb: false, has_intensity: false, has_normals: false, has_classification: false, notes })
}

fn grey(path: &str) -> Result<(usize, usize, Vec<u8>), String> {
    let g = image::open(path).map_err(|e| format!("{path}: {e}"))?.into_luma8();
    Ok((g.width() as usize, g.height() as usize, g.into_raw()))
}

/// 5×5 census: which neighbours are darker than the centre (illumination-independent).
fn census(v: &[u8], w: usize, h: usize) -> Vec<u32> {
    let mut out = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            let c = v[y * w + x];
            let mut bits = 0u32;
            for dy in -2i64..=2 {
                for dx in -2i64..=2 {
                    if dx == 0 && dy == 0 { continue; }
                    let (xx, yy) = ((x as i64 + dx).clamp(0, w as i64 - 1) as usize, (y as i64 + dy).clamp(0, h as i64 - 1) as usize);
                    bits = (bits << 1) | u32::from(v[yy * w + xx] < c);
                }
            }
            out[y * w + x] = bits;
        }
    }
    out
}

/// Disparity of the left image in pixels (None where the two directions disagree). Searched over 0..=width/2.
pub fn disparity(left: &str, right: &str) -> Result<(usize, usize, Vec<Option<f32>>), String> {
    let (w, h, l) = grey(left)?;
    let (w2, h2, r) = grey(right)?;
    if (w, h) != (w2, h2) { return Err(format!("the pair differs in size ({w}×{h} and {w2}×{h2}): not rectified images of one camera pair")); }
    let nd = w / 2 + 1;
    let (cl, cr) = (census(&l, w, h), census(&r, w, h));
    let mut cost = vec![24u16; w * h * nd];
    for y in 0..h { for x in 0..w { for d in 0..nd.min(x + 1) { cost[(y * w + x) * nd + d] = (cl[y * w + x] ^ cr[y * w + x - d]).count_ones() as u16; } } }
    let (p1, p2) = (3u16, 40u16);
    let mut total = vec![0u32; w * h * nd];
    for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
        // costs along the path, kept for the previous row (or previous pixel) only
        let mut prev_row = vec![0u16; w * nd];
        let mut row = vec![0u16; w * nd];
        for yi in 0..h {
            let y = if dy < 0 { h - 1 - yi } else { yi };
            for xi in 0..w {
                let x = if dx < 0 { w - 1 - xi } else { xi };
                let (px, py) = (x as i64 - dx, y as i64 - dy);
                let inside = px >= 0 && px < w as i64 && py >= 0 && py < h as i64;
                let mut before = vec![0u16; nd];
                if inside { let src = if dy == 0 { &row } else { &prev_row }; before.copy_from_slice(&src[px as usize * nd..(px as usize + 1) * nd]); }
                let low = before.iter().copied().min().unwrap_or(0);
                for d in 0..nd {
                    let c = cost[(y * w + x) * nd + d];
                    let v = if inside {
                        let mut m = before[d].min(low + p2);
                        if d > 0 { m = m.min(before[d - 1] + p1); }
                        if d + 1 < nd { m = m.min(before[d + 1] + p1); }
                        c + m - low
                    } else { c };
                    row[x * nd + d] = v;
                    total[(y * w + x) * nd + d] += v as u32;
                }
            }
            prev_row.copy_from_slice(&row);
        }
    }
    let best = |y: usize, x: usize| (0..nd.min(x + 1)).min_by_key(|&d| total[(y * w + x) * nd + d]).unwrap_or(0);
    let mut out = vec![None; w * h];
    for y in 0..h {
        // the right image's own best disparities, from the same volume
        let right: Vec<usize> = (0..w).map(|xr| (0..nd.min(w - xr)).min_by_key(|&d| total[(y * w + xr + d) * nd + d]).unwrap_or(0)).collect();
        for x in 0..w {
            let d = best(y, x);
            if d == 0 || right[x - d].abs_diff(d) > 1 { continue; }
            let at = |d: usize| total[(y * w + x) * nd + d] as f32;
            let sub = if d + 1 < nd.min(x + 1) { let (a, b, c) = (at(d - 1), at(d), at(d + 1)); let k = a - 2.0 * b + c; if k > 0.0 { (a - c) / (2.0 * k) } else { 0.0 } } else { 0.0 };
            out[y * w + x] = Some(d as f32 + sub);
        }
    }
    Ok((w, h, out))
}

/// A rectified pair as a cloud: depth = focal × baseline / disparity.
pub fn stereo(left: &str, right: &str, baseline_m: f64, focal_px: f64, cx: f64, cy: f64) -> Result<Cloud, String> {
    if !(baseline_m > 0.0 && focal_px > 0.0) { return Err("a stereo pair needs a positive baseline and focal length".into()); }
    let (w, h, d) = disparity(left, right)?;
    let k = Pinhole { fx: focal_px, fy: focal_px, cx: if cx > 0.0 { cx } else { (w as f64 - 1.0) / 2.0 }, cy: if cy > 0.0 { cy } else { (h as f64 - 1.0) / 2.0 } };
    let points = pinhole(w, h, &k, |i| d[i].map(|d| focal_px * baseline_m / d as f64));
    if points.is_empty() { return Err("no pixel could be matched consistently in both directions".into()); }
    let mut sorted: Vec<f32> = d.iter().flatten().copied().collect();
    sorted.sort_by(f32::total_cmp);
    let notes = vec![format!("stereo {w}×{h}: semi-global matching, {} of {} pixels consistent in both directions; disparity {:.2}..{:.2} px (median {:.2}); unmatched pixels are absent, not filled", points.len(), w * h, sorted[0], sorted[sorted.len() - 1], sorted[sorted.len() / 2])];
    Ok(Cloud { points, has_rgb: false, has_intensity: false, has_normals: false, has_classification: false, notes })
}
