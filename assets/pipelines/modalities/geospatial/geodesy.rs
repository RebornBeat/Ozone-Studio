//! NATIVE geodesy + GeoJSON validity (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14) — replaces pyproj Geod and shapely in graph-mcp `autotool_geo`.
//! AREA: WGS84 polygon area on the AUTHALIC sphere (equal-area latitude β, radius R_q — the sphere with the ellipsoid's exact total area), spherical-excess sum
//! (Chamberlain & Duquette form). Edges are great circles in (β, λ), so a polygon differs from pyproj's ellipsoidal-geodesic edges by a small amount for very long
//! edges (stated in every result). LENGTH: Vincenty's inverse formula on WGS84 (mm-level); a segment where it does not converge (near-antipodal) is measured on the
//! authalic sphere instead and COUNTED in the result. VALIDITY (shapely's rules for what can be checked from coordinates): ≥ 4 positions per ring, closed ring,
//! ring self-intersection (with the location), holes inside their shell, holes not crossing each other. CENTROID: planar area-weighted centroid in lon/lat (what
//! shapely returns). Every feature is processed — no cap.
const A: f64 = 6378137.0; const F: f64 = 1.0 / 298.257223563;
fn e2() -> f64 { F * (2.0 - F) }
fn qf(phi: f64) -> f64 { let e = e2().sqrt(); let s = phi.sin(); (1.0 - e2()) * (s / (1.0 - e2() * s * s) - (1.0 / (2.0 * e)) * ((1.0 - e * s) / (1.0 + e * s)).ln()) }
fn authalic_radius() -> f64 { A * (qf(std::f64::consts::FRAC_PI_2) / 2.0).sqrt() }
fn beta(lat_deg: f64) -> f64 { (qf(lat_deg.to_radians()) / qf(std::f64::consts::FRAC_PI_2)).clamp(-1.0, 1.0).asin() }
/// signed area (m²) of one ring [lon, lat] on the authalic sphere
pub fn ring_area_m2(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len(); if n < 3 { return 0.0; } let r = authalic_radius(); let mut s = 0.0;
    for i in 0..n { let (p, q) = (ring[i], ring[(i + 1) % n]); let mut dl = (q[0] - p[0]).to_radians(); if dl > std::f64::consts::PI { dl -= 2.0 * std::f64::consts::PI; } if dl < -std::f64::consts::PI { dl += 2.0 * std::f64::consts::PI; } s += dl * (2.0 + beta(p[1]).sin() + beta(q[1]).sin()); }
    s * r * r / 2.0
}
/// Vincenty inverse distance (m) or None when it does not converge
pub fn vincenty_m(p: [f64; 2], q: [f64; 2]) -> Option<f64> {
    let b = A * (1.0 - F); let l = (q[0] - p[0]).to_radians();
    let (u1, u2) = (((1.0 - F) * p[1].to_radians().tan()).atan(), ((1.0 - F) * q[1].to_radians().tan()).atan());
    let (su1, cu1, su2, cu2) = (u1.sin(), u1.cos(), u2.sin(), u2.cos()); let mut lam = l;
    for _ in 0..200 {
        let (sl, cl) = (lam.sin(), lam.cos()); let ss = ((cu2 * sl).powi(2) + (cu1 * su2 - su1 * cu2 * cl).powi(2)).sqrt();
        if ss == 0.0 { return Some(0.0); }
        let cs = su1 * su2 + cu1 * cu2 * cl; let sig = ss.atan2(cs); let sa = cu1 * cu2 * sl / ss; let c2a = 1.0 - sa * sa;
        let c2sm = if c2a != 0.0 { cs - 2.0 * su1 * su2 / c2a } else { 0.0 };
        let c = F / 16.0 * c2a * (4.0 + F * (4.0 - 3.0 * c2a));
        let prev = lam; lam = l + (1.0 - c) * F * sa * (sig + c * ss * (c2sm + c * cs * (-1.0 + 2.0 * c2sm * c2sm)));
        if (lam - prev).abs() < 1e-12 {
            let u2_ = c2a * (A * A - b * b) / (b * b); let a_ = 1.0 + u2_ / 16384.0 * (4096.0 + u2_ * (-768.0 + u2_ * (320.0 - 175.0 * u2_))); let b_ = u2_ / 1024.0 * (256.0 + u2_ * (-128.0 + u2_ * (74.0 - 47.0 * u2_)));
            let ds = b_ * ss * (c2sm + b_ / 4.0 * (cs * (-1.0 + 2.0 * c2sm * c2sm) - b_ / 6.0 * c2sm * (-3.0 + 4.0 * ss * ss) * (-3.0 + 4.0 * c2sm * c2sm)));
            return Some(b * a_ * (sig - ds));
        }
    }
    None
}
fn sphere_m(p: [f64; 2], q: [f64; 2]) -> f64 { let (b1, b2) = (beta(p[1]), beta(q[1])); let dl = (q[0] - p[0]).to_radians(); let c = (b1.sin() * b2.sin() + b1.cos() * b2.cos() * dl.cos()).clamp(-1.0, 1.0); authalic_radius() * c.acos() }
pub fn path_length_m(pts: &[[f64; 2]], fallbacks: &mut usize) -> f64 { pts.windows(2).map(|w| vincenty_m(w[0], w[1]).unwrap_or_else(|| { *fallbacks += 1; sphere_m(w[0], w[1]) })).sum() }
pub fn seg_x(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<[f64; 2]> {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) { let t = d1 / (d1 - d2); return Some([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]); }
    None
}
pub fn pip(p: [f64; 2], ring: &[[f64; 2]]) -> bool { let mut ins = false; let n = ring.len(); let mut j = n - 1; for i in 0..n { let (a, b) = (ring[i], ring[j]); if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] { ins = !ins; } j = i; } ins }
/// shapely-style validity of one polygon (shell + holes): Ok or the first reason with its location
pub fn polygon_validity(rings: &[Vec<[f64; 2]>]) -> Result<(), String> {
    for (k, r) in rings.iter().enumerate() {
        if r.len() < 4 { return Err(format!("Too few points in ring {k} ({})", r.len())); }
        if r.first() != r.last() { return Err(format!("Ring {k} is not closed")); }
        let n = r.len() - 1;
        for i in 0..n { for j in (i + 2)..n { if i == 0 && j == n - 1 { continue; } if let Some(x) = seg_x(r[i], r[i + 1], r[j], r[j + 1]) { return Err(format!("Ring Self-intersection[{:.6} {:.6}]", x[0], x[1])); } } }
    }
    for (k, h) in rings.iter().enumerate().skip(1) { if !h.iter().take(h.len().saturating_sub(1)).any(|p| pip(*p, &rings[0])) { return Err(format!("Hole {k} lies outside its shell")); } }
    for a in 1..rings.len() { for b in (a + 1)..rings.len() { for i in 0..rings[a].len() - 1 { for j in 0..rings[b].len() - 1 { if let Some(x) = seg_x(rings[a][i], rings[a][i + 1], rings[b][j], rings[b][j + 1]) { return Err(format!("Interior rings {a} and {b} cross at [{:.6} {:.6}]", x[0], x[1])); } } } } }
    Ok(())
}
/// planar area-weighted centroid (lon, lat) of polygons (each = shell + holes), as shapely computes
pub fn centroid(polys: &[Vec<Vec<[f64; 2]>>]) -> Option<[f64; 2]> {
    let (mut ax, mut ay, mut at) = (0.0, 0.0, 0.0);
    for p in polys { for (k, r) in p.iter().enumerate() { let sgn = if k == 0 { 1.0 } else { -1.0 }; let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0); for w in r.windows(2) { let c = w[0][0] * w[1][1] - w[1][0] * w[0][1]; a += c; cx += (w[0][0] + w[1][0]) * c; cy += (w[0][1] + w[1][1]) * c; } a /= 2.0; if a.abs() > 0.0 { let s = sgn * a.abs(); ax += cx / (6.0 * a) * s; ay += cy / (6.0 * a) * s; at += s; } } }
    if at.abs() > 0.0 { Some([ax / at, ay / at]) } else { None }
}

/// F7 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): EXACT relation of two polygon shells (exterior rings; holes are not used yet — stated by the caller): "within" (every vertex of
/// A inside or on B and no proper edge crossing), "encloses" (the reverse), "overlaps" (a proper edge crossing, or vertices of each inside the other), "borders" (no
/// interior contact but a vertex of one lies on an edge of the other within 1e-9°), "disjoint" otherwise.
pub fn exact_relation(a: &[[f64; 2]], b: &[[f64; 2]]) -> &'static str {
    let on_edge = |p: [f64; 2], r: &[[f64; 2]]| r.windows(2).any(|w| { let (x, y) = (w[0], w[1]); let cr = (y[0] - x[0]) * (p[1] - x[1]) - (y[1] - x[1]) * (p[0] - x[0]); cr.abs() < 1e-9 && p[0] >= x[0].min(y[0]) - 1e-9 && p[0] <= x[0].max(y[0]) + 1e-9 && p[1] >= x[1].min(y[1]) - 1e-9 && p[1] <= x[1].max(y[1]) + 1e-9 });
    let crossing = a.windows(2).any(|e| b.windows(2).any(|f| seg_x(e[0], e[1], f[0], f[1]).is_some()));
    let a_in_b = a.iter().all(|p| pip(*p, b) || on_edge(*p, b)); let b_in_a = b.iter().all(|p| pip(*p, a) || on_edge(*p, a));
    if !crossing && a_in_b && !b_in_a { return "within"; }
    if !crossing && b_in_a && !a_in_b { return "encloses"; }
    if !crossing && a_in_b && b_in_a { return "equal"; }
    let a_some = a.iter().any(|p| pip(*p, b) && !on_edge(*p, b)); let b_some = b.iter().any(|p| pip(*p, a) && !on_edge(*p, a));
    if crossing || a_some || b_some { return "overlaps"; }
    if a.iter().any(|p| on_edge(*p, b)) || b.iter().any(|p| on_edge(*p, a)) { return "borders"; }
    "disjoint"
}
