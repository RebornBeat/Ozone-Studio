//! NATIVE image measurement primitives (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14) — replaces OpenCV (cv2) in graph-mcp extractors/hue.py, extractors/lines.py
//! and autotool `vfx`. Methods (stated, so results are reproducible): grey = 0.299 R + 0.587 G + 0.114 B (OpenCV's weights); Gaussian blur separable, sigma from the kernel
//! size when not given (OpenCV's rule 0.3·((k−1)/2 − 1) + 0.8); Sobel 3×3; Canny with the L1 gradient |gx|+|gy| (OpenCV default), 4-direction non-maximum suppression and
//! hysteresis; LINE SEGMENTS = a DETERMINISTIC Hough transform (OpenCV's probabilistic Hough is randomised, so results will not match it segment-for-segment): accumulator
//! peaks in descending votes, edge pixels within 1 px of the peak line sorted along it, split at gaps > max_gap, kept when ≥ min_len, pixels consumed. HSV in degrees /
//! fractions; CIELAB from sRGB (gamma-linearised, D65). Full resolution — nothing is downscaled or capped.
pub struct Img { pub w: usize, pub h: usize, pub rgba: Vec<u8> }
pub fn load(path: &str) -> Result<Img, String> { let i = image::open(path).map_err(|e| format!("{path}: {e}"))?.to_rgba8(); Ok(Img { w: i.width() as usize, h: i.height() as usize, rgba: i.into_raw() }) }
pub fn gray(i: &Img) -> Vec<f32> { i.rgba.chunks_exact(4).map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect() }
pub fn gauss(g: &[f32], w: usize, h: usize, k: usize, sigma: Option<f32>) -> Vec<f32> {
    let s = sigma.unwrap_or(0.3 * ((k as f32 - 1.0) * 0.5 - 1.0) + 0.8); let r = (k / 2) as isize;
    let mut ker: Vec<f32> = (-r..=r).map(|x| (-(x * x) as f32 / (2.0 * s * s)).exp()).collect(); let sm: f32 = ker.iter().sum(); for v in ker.iter_mut() { *v /= sm; }
    let refl = |x: isize, n: usize| -> usize { let n = n as isize; let mut x = x; if x < 0 { x = -x - 1; } if x >= n { x = 2 * n - x - 1; } x.clamp(0, n - 1) as usize };
    let mut tmp = vec![0f32; w * h]; let mut out = vec![0f32; w * h];
    for y in 0..h { for x in 0..w { tmp[y * w + x] = (-r..=r).map(|d| ker[(d + r) as usize] * g[y * w + refl(x as isize + d, w)]).sum(); } }
    for y in 0..h { for x in 0..w { out[y * w + x] = (-r..=r).map(|d| ker[(d + r) as usize] * tmp[refl(y as isize + d, h) * w + x]).sum(); } }
    out
}
pub fn sobel(g: &[f32], w: usize, h: usize) -> (Vec<f32>, Vec<f32>) {
    let at = |x: isize, y: isize| g[(y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize];
    let (mut gx, mut gy) = (vec![0f32; w * h], vec![0f32; w * h]);
    for y in 0..h as isize { for x in 0..w as isize { let i = y as usize * w + x as usize;
        gx[i] = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x - 1, y) + at(x - 1, y + 1));
        gy[i] = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x, y - 1) + at(x + 1, y - 1)); } }
    (gx, gy)
}
pub fn canny(g: &[f32], w: usize, h: usize, lo: f32, hi: f32) -> Vec<bool> {
    let (gx, gy) = sobel(g, w, h); let mag: Vec<f32> = gx.iter().zip(&gy).map(|(a, b)| a.abs() + b.abs()).collect();
    let mut nms = vec![0f32; w * h];
    for y in 1..h.saturating_sub(1) { for x in 1..w.saturating_sub(1) { let i = y * w + x; let a = gy[i].atan2(gx[i]).to_degrees().rem_euclid(180.0);
        let (o1, o2) = if a < 22.5 || a >= 157.5 { (i - 1, i + 1) } else if a < 67.5 { (i - w + 1, i + w - 1) } else if a < 112.5 { (i - w, i + w) } else { (i - w - 1, i + w + 1) };
        if mag[i] >= mag[o1] && mag[i] >= mag[o2] { nms[i] = mag[i]; } } }
    let mut e = vec![false; w * h]; let mut st: Vec<usize> = (0..w * h).filter(|&i| nms[i] >= hi).collect(); for &i in &st { e[i] = true; }
    while let Some(i) = st.pop() { let (x, y) = ((i % w) as isize, (i / w) as isize); for dy in -1..=1 { for dx in -1..=1 { let (nx, ny) = (x + dx, y + dy); if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize { continue; } let j = ny as usize * w + nx as usize; if !e[j] && nms[j] >= lo { e[j] = true; st.push(j); } } } }
    e
}
/// deterministic Hough segments: (x1, y1, x2, y2) for every segment ≥ min_len with gaps ≤ max_gap, from accumulator peaks with ≥ threshold votes
pub fn hough_segments(edges: &[bool], w: usize, h: usize, theta_steps: usize, threshold: usize, min_len: f32, max_gap: f32) -> Vec<[f32; 4]> {
    let diag = ((w * w + h * h) as f32).sqrt().ceil() as isize; let nr = (2 * diag + 1) as usize;
    let (cs, sn): (Vec<f32>, Vec<f32>) = (0..theta_steps).map(|t| { let a = std::f32::consts::PI * t as f32 / theta_steps as f32; (a.cos(), a.sin()) }).unzip();
    let mut alive: Vec<bool> = edges.to_vec(); let pts: Vec<(usize, usize)> = (0..w * h).filter(|&i| edges[i]).map(|i| (i % w, i / w)).collect();
    let mut acc = vec![0u32; nr * theta_steps];
    for &(x, y) in &pts { for t in 0..theta_steps { let r = (x as f32 * cs[t] + y as f32 * sn[t]).round() as isize + diag; acc[r as usize * theta_steps + t] += 1; } }
    let mut peaks: Vec<(u32, usize, usize)> = (0..nr).flat_map(|r| (0..theta_steps).map(move |t| (r, t))).filter_map(|(r, t)| { let v = acc[r * theta_steps + t]; if (v as usize) < threshold { return None; } let mut lmax = true; for dr in -1isize..=1 { for dt in -1isize..=1 { if dr == 0 && dt == 0 { continue; } let (rr, tt) = (r as isize + dr, (t as isize + dt).rem_euclid(theta_steps as isize)); if rr < 0 || rr >= nr as isize { continue; } if acc[rr as usize * theta_steps + tt as usize] > v { lmax = false; } } } if lmax { Some((v, r, t)) } else { None } }).collect();   // local maxima only (3×3 in ρ×θ) — bounds the per-peak pixel scans
    peaks.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = Vec::new();
    for (_, r, t) in peaks {
        let rho = r as f32 - diag as f32; let (c, s) = (cs[t], sn[t]);
        let mut on: Vec<(f32, usize)> = pts.iter().filter(|(x, y)| alive[y * w + x] && ((*x as f32 * c + *y as f32 * s) - rho).abs() <= 1.0).map(|(x, y)| (-(*x as f32) * s + *y as f32 * c, y * w + x)).collect();
        if on.len() < threshold { continue; }
        on.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut start = 0usize;
        for k in 1..=on.len() {
            if k == on.len() || on[k].0 - on[k - 1].0 > max_gap {
                let (a, b) = (on[start], on[k - 1]);
                if b.0 - a.0 >= min_len { out.push([(a.1 % w) as f32, (a.1 / w) as f32, (b.1 % w) as f32, (b.1 / w) as f32]); for z in &on[start..k] { alive[z.1] = false; } }
                start = k;
            }
        }
    }
    out
}
pub fn hsv(p: &[u8]) -> (f32, f32, f32) { let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0); let mx = r.max(g).max(b); let mn = r.min(g).min(b); let d = mx - mn;
    let h = if d == 0.0 { 0.0 } else if mx == r { 60.0 * ((g - b) / d).rem_euclid(6.0) } else if mx == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) }; (h, if mx == 0.0 { 0.0 } else { d / mx }, mx) }
pub fn lab(p: &[u8]) -> [f32; 3] {
    let lin = |c: u8| { let v = c as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; let (r, g, b) = (lin(p[0]), lin(p[1]), lin(p[2]));
    let (x, y, z) = ((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 }; let (fx, fy, fz) = (f(x), f(y), f(z)); [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}
/// grain: std of (g − Gauss5σ1.2(g)) over the lowest-gradient 40 % of pixels (the old `_noise`)
pub fn grain(g: &[f32], w: usize, h: usize) -> f32 {
    let b = gauss(g, w, h, 5, Some(1.2)); let (gx, gy) = sobel(&b, w, h); let mut mag: Vec<(f32, usize)> = gx.iter().zip(&gy).enumerate().map(|(i, (a, c))| ((a * a + c * c).sqrt(), i)).collect();
    mag.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)); let k = ((mag.len() as f32) * 0.4).ceil() as usize; let thr = mag.get(k.saturating_sub(1)).map(|m| m.0).unwrap_or(0.0);
    let res: Vec<f32> = (0..w * h).filter(|&i| { let a = gx[i]; let c = gy[i]; (a * a + c * c).sqrt() <= thr }).map(|i| g[i] - b[i]).collect();
    if res.is_empty() { return 0.0; } let m = res.iter().sum::<f32>() / res.len() as f32; (res.iter().map(|x| (x - m).powi(2)).sum::<f32>() / res.len() as f32).sqrt()
}

/// F2 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): GRAPH FEEDBACK into the line finder. The collinear relationship (same direction within `angle_tol_deg`, perpendicular
/// offset within `dist_tol` px, end-to-start gap along the line ≤ `max_gap`) groups segments into chains; each chain's line is RE-FIT by total least squares through
/// ALL edge pixels within 1 px of its member segments, and its extent = the extreme projections. Repeated until no chain changes (iterations returned). The original
/// segments are NOT replaced: each refined line lists the indices of the segments it came from (`members`), so nothing is lost and the gate can compare both.
pub fn refine_collinear(segs: &[[f32; 4]], edges: &[bool], w: usize, angle_tol_deg: f32, dist_tol: f32, max_gap: f32) -> (Vec<([f32; 4], Vec<usize>)>, usize) {
    let mut lines: Vec<([f32; 4], Vec<usize>)> = segs.iter().enumerate().map(|(i, s)| (*s, vec![i])).collect();
    let ang = |s: &[f32; 4]| (s[3] - s[1]).atan2(s[2] - s[0]).to_degrees().rem_euclid(180.0);
    let pts: Vec<(f32, f32)> = (0..edges.len()).filter(|&i| edges[i]).map(|i| ((i % w) as f32, (i / w) as f32)).collect();
    let mut iters = 0;
    loop {
        iters += 1; let mut merged = false; let n = lines.len(); let mut used = vec![false; n]; let mut next: Vec<([f32; 4], Vec<usize>)> = Vec::new();
        for i in 0..n {
            if used[i] { continue; } used[i] = true; let mut group = vec![i];
            for j in (i + 1)..n {
                if used[j] { continue; } let (a, b) = (&lines[i].0, &lines[j].0);
                let d = (ang(a) - ang(b)).abs(); if d.min(180.0 - d) > angle_tol_deg { continue; }
                let (dx, dy) = (a[2] - a[0], a[3] - a[1]); let l = (dx * dx + dy * dy).sqrt().max(1e-6); let (ux, uy) = (dx / l, dy / l);
                let perp = |x: f32, y: f32| ((x - a[0]) * -uy + (y - a[1]) * ux).abs(); if perp(b[0], b[1]) > dist_tol || perp(b[2], b[3]) > dist_tol { continue; }
                let along = |x: f32, y: f32| (x - a[0]) * ux + (y - a[1]) * uy; let (b0, b1) = (along(b[0], b[1]).min(along(b[2], b[3])), along(b[0], b[1]).max(along(b[2], b[3])));
                let gap = if b0 > l { b0 - l } else if b1 < 0.0 { -b1 } else { 0.0 }; if gap > max_gap { continue; }
                used[j] = true; group.push(j);
            }
            if group.len() == 1 { next.push(lines[i].clone()); continue; }
            merged = true;
            let members: Vec<usize> = group.iter().flat_map(|g| lines[*g].1.clone()).collect();
            // total-least-squares refit through every edge pixel within 1 px of any member segment
            let near = |x: f32, y: f32| group.iter().any(|g| { let s = &lines[*g].0; let (dx, dy) = (s[2] - s[0], s[3] - s[1]); let l2 = (dx * dx + dy * dy).max(1e-6); let t = (((x - s[0]) * dx + (y - s[1]) * dy) / l2).clamp(0.0, 1.0); let (px, py) = (s[0] + t * dx, s[1] + t * dy); ((x - px).powi(2) + (y - py).powi(2)).sqrt() <= 1.0 });
            let sel: Vec<(f32, f32)> = pts.iter().copied().filter(|(x, y)| near(*x, *y)).collect();
            if sel.len() < 2 { next.push(lines[i].clone()); continue; }
            let (mx, my) = (sel.iter().map(|p| p.0).sum::<f32>() / sel.len() as f32, sel.iter().map(|p| p.1).sum::<f32>() / sel.len() as f32);
            let (mut sxx, mut syy, mut sxy) = (0f32, 0f32, 0f32); for (x, y) in &sel { sxx += (x - mx) * (x - mx); syy += (y - my) * (y - my); sxy += (x - mx) * (y - my); }
            let th = 0.5 * (2.0 * sxy).atan2(sxx - syy); let (ux, uy) = (th.cos(), th.sin());
            let proj: Vec<f32> = sel.iter().map(|(x, y)| (x - mx) * ux + (y - my) * uy).collect();
            let (lo, hi) = (proj.iter().cloned().fold(f32::INFINITY, f32::min), proj.iter().cloned().fold(f32::NEG_INFINITY, f32::max));
            next.push(([mx + lo * ux, my + lo * uy, mx + hi * ux, my + hi * uy], members));
        }
        lines = next;
        if !merged || iters >= 50 { break; }
    }
    (lines.into_iter().filter(|(_, m)| m.len() > 1).collect(), iters)
}
