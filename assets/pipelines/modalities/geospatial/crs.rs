//! NATIVE CRS INVERSE TRANSFORMS (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — projected coordinates → geographic lon / lat so the
//! engine's GEODESIC measures apply (the salvage gap "geospatial CRS transform"). Read from an ESRI / OGC WKT `PROJCS` (a shapefile `.prj`):
//!   * Transverse Mercator (UTM and national TM grids) — Krüger n-series to 4th order (Karney 2011, "Transverse Mercator with an accuracy of a
//!     few nanometers"; 4th order is sub-millimetre within UTM zones). Latitude of origin must be 0 (UTM and most grids); a non-zero origin is
//!     refused with the reason (needs the meridian-arc offset — recorded);
//!   * Web Mercator (Mercator_Auxiliary_Sphere / Popular Visualisation Pseudo-Mercator, EPSG:3857) — spherical, R = semi-major axis;
//!   * Lambert Conformal Conic, two standard parallels (Snyder 1987, eqs. 15-1..15-11 and 7-9 iterated to 1e-12 rad).
//! DATUM: only WGS 84 and GRS 1980 based datums (WGS84, NAD83, ETRS89, GDA94 / 2020 …) are accepted — treated as WGS 84 (the realisations differ by
//! about a metre or two; stated in `datum_note`). Any other ellipsoid (Clarke 1866 / NAD27, International 1924 / ED50, Bessel …) needs a DATUM SHIFT,
//! which is not built: refused with the reason — never projected on the wrong datum. Linear units: the WKT's last UNIT (metre, foot, US survey
//! foot) converts coordinates AND false easting / northing (ESRI convention: false E / N in the linear unit). Prime meridian offsets are added.
use serde_json::Value;

#[derive(Debug, Clone)]
pub enum Kind { TransverseMercator { k0: f64, lon0: f64 }, WebMercator { lon0: f64 }, Lcc2 { lat1: f64, lat2: f64, lat0: f64, lon0: f64 } }
#[derive(Debug, Clone)]
pub struct Proj { pub kind: Kind, pub a: f64, pub f: f64, pub fe: f64, pub fn_: f64, pub unit_m: f64, pub name: String, pub datum_note: String }

fn bracket_args<'a>(w: &'a str, key: &str) -> Vec<&'a str> {
    // every `KEY[ … ]` occurrence's inside text (top-level bracket matching)
    let mut out = Vec::new(); let up = w.to_uppercase(); let k = format!("{}[", key.to_uppercase()); let mut from = 0;
    while let Some(p) = up[from..].find(&k) {
        let s = from + p + k.len(); let mut d = 1; let mut e = s;
        for (i, c) in w[s..].char_indices() { match c { '[' => d += 1, ']' => { d -= 1; if d == 0 { e = s + i; break; } } _ => {} } }
        out.push(&w[s..e]); from = e.max(s);
    }
    out
}
fn split_top(s: &str) -> Vec<String> {
    let mut v = Vec::new(); let mut d = 0; let mut cur = String::new(); let mut q = false;
    for c in s.chars() { match c { '"' => { q = !q; cur.push(c) } '[' if !q => { d += 1; cur.push(c) } ']' if !q => { d -= 1; cur.push(c) } ',' if !q && d == 0 => { v.push(cur.trim().to_string()); cur.clear(); } _ => cur.push(c) } }
    if !cur.trim().is_empty() { v.push(cur.trim().to_string()); }
    v
}
fn unq(s: &str) -> String { s.trim().trim_matches('"').to_string() }

impl Proj {
    pub fn from_wkt(w: &str) -> Result<Proj, String> {
        if !w.trim_start().to_uppercase().starts_with("PROJCS") { return Err("not a PROJCS WKT".into()); }
        let name = split_top(bracket_args(w, "PROJCS").first().copied().unwrap_or("")).first().map(|s| unq(s)).unwrap_or_default();
        let sph = bracket_args(w, "SPHEROID").first().map(|s| split_top(s)).ok_or("no SPHEROID in the WKT")?;
        let a: f64 = sph.get(1).and_then(|x| x.parse().ok()).ok_or("SPHEROID semi-major axis unreadable")?;
        let invf: f64 = sph.get(2).and_then(|x| x.parse().ok()).ok_or("SPHEROID inverse flattening unreadable")?;
        let f = if invf == 0.0 { 0.0 } else { 1.0 / invf };
        // WGS 84: a 6378137, 1/f 298.257223563; GRS 1980: 6378137, 298.257222101
        let wgs_like = (a - 6378137.0).abs() < 1e-3 && ((invf - 298.257223563).abs() < 1e-6 || (invf - 298.257222101).abs() < 1e-6);
        let sphere_3857 = (a - 6378137.0).abs() < 1e-3 && invf == 0.0;
        if !wgs_like && !sphere_3857 { return Err(format!("datum ellipsoid a={a}, 1/f={invf} is not WGS 84 / GRS 1980: a datum shift is required and is not built — not transformed (no wrong-datum coordinates)")); }
        let datum_note = if sphere_3857 { "sphere a=6378137 (Web Mercator), coordinates are WGS 84 lon / lat".to_string() } else if (invf - 298.257222101).abs() < 1e-6 { "GRS 1980 datum treated as WGS 84 (realisation differences ~1–2 m)".to_string() } else { "WGS 84".to_string() };
        let param = |k: &str| -> Option<f64> { bracket_args(w, "PARAMETER").into_iter().map(split_top).find(|p| p.first().map(|n| unq(n).eq_ignore_ascii_case(k)).unwrap_or(false)).and_then(|p| p.get(1).and_then(|x| x.parse().ok())) };
        let unit_m = bracket_args(w, "UNIT").last().map(|u| split_top(u)).and_then(|u| u.get(1).and_then(|x| x.parse::<f64>().ok())).unwrap_or(1.0);
        let pm = bracket_args(w, "PRIMEM").first().map(|p| split_top(p)).and_then(|p| p.get(1).and_then(|x| x.parse::<f64>().ok())).unwrap_or(0.0);
        let proj = bracket_args(w, "PROJECTION").first().map(|p| unq(split_top(p).first().map(|s| s.as_str()).unwrap_or(""))).unwrap_or_default().to_lowercase();
        let fe = param("False_Easting").unwrap_or(0.0) * unit_m; let fn_ = param("False_Northing").unwrap_or(0.0) * unit_m;
        let lon0 = param("Central_Meridian").or(param("Longitude_Of_Origin")).unwrap_or(0.0) + pm;
        let kind = if proj.contains("transverse_mercator") || proj == "gauss_kruger" {
            let lat0 = param("Latitude_Of_Origin").unwrap_or(0.0);
            if lat0.abs() > 1e-12 { return Err(format!("Transverse Mercator with latitude of origin {lat0} ≠ 0 is not built (needs the meridian-arc offset) — not transformed")); }
            Kind::TransverseMercator { k0: param("Scale_Factor").unwrap_or(1.0), lon0 }
        } else if proj.contains("mercator_auxiliary_sphere") || proj.contains("popular_visualisation") || (proj.contains("mercator") && sphere_3857) {
            Kind::WebMercator { lon0 }
        } else if proj.contains("lambert_conformal_conic") {
            let (l1, l2) = (param("Standard_Parallel_1").ok_or("LCC without Standard_Parallel_1")?, param("Standard_Parallel_2").or(param("Standard_Parallel_1")).unwrap());
            Kind::Lcc2 { lat1: l1, lat2: l2, lat0: param("Latitude_Of_Origin").unwrap_or(0.0), lon0 }
        } else { return Err(format!("projection '{proj}' is not built (Transverse Mercator, Web Mercator and Lambert Conformal Conic are) — not transformed")); };
        Ok(Proj { kind, a, f, fe, fn_, unit_m, name, datum_note })
    }

    /// 2026-11-27: a projected CRS named by EPSG code — 3857 (Web Mercator), 32601–32660 (UTM north) and 32701–32760 (UTM south) on WGS 84, or a
    /// WKT string. Anything else is refused with the reason (no guessed parameters).
    pub fn from_code_or_wkt(s: &str) -> Result<Proj, String> {
        let t = s.trim();
        if t.to_uppercase().starts_with("PROJCS") { return Proj::from_wkt(t); }
        let code: u32 = t.to_uppercase().trim_start_matches("EPSG:").parse().map_err(|_| format!("CRS '{t}' is neither an EPSG code nor a PROJCS WKT"))?;
        let (a, f) = (6378137.0, 1.0 / 298.257223563);
        let mk = |kind: Kind, fn_: f64, name: String| Proj { kind, a, f, fe: if name.starts_with("UTM") { 500000.0 } else { 0.0 }, fn_, unit_m: 1.0, name, datum_note: "WGS 84".into() };
        match code {
            3857 | 900913 => Ok(mk(Kind::WebMercator { lon0: 0.0 }, 0.0, "Web Mercator (EPSG:3857)".into())),
            32601..=32660 => { let z = code - 32600; Ok(mk(Kind::TransverseMercator { k0: 0.9996, lon0: -183.0 + 6.0 * z as f64 }, 0.0, format!("UTM zone {z}N (EPSG:{code})"))) }
            32701..=32760 => { let z = code - 32700; Ok(mk(Kind::TransverseMercator { k0: 0.9996, lon0: -183.0 + 6.0 * z as f64 }, 10_000_000.0, format!("UTM zone {z}S (EPSG:{code})"))) }
            _ => Err(format!("EPSG:{code} is not built here (3857 and WGS 84 UTM 326xx / 327xx are; others by WKT)")),
        }
    }

    /// projected (x, y) in the file's linear unit → (lon, lat) degrees
    pub fn inverse(&self, x: f64, y: f64) -> (f64, f64) {
        let (x, y) = (x * self.unit_m - self.fe, y * self.unit_m - self.fn_);
        match self.kind {
            Kind::WebMercator { lon0 } => (lon0 + (x / self.a).to_degrees(), (y / self.a).sinh().atan().to_degrees()),
            Kind::TransverseMercator { k0, lon0 } => {
                let n = self.f / (2.0 - self.f); let (n2, n3, n4) = (n * n, n * n * n, n * n * n * n);
                let big_a = self.a / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0);
                let b = [n / 2.0 - 2.0 * n2 / 3.0 + 37.0 * n3 / 96.0 - n4 / 360.0, n2 / 48.0 + n3 / 15.0 - 437.0 * n4 / 1440.0, 17.0 * n3 / 480.0 - 37.0 * n4 / 840.0, 4397.0 * n4 / 161280.0];
                let d = [2.0 * n - 2.0 * n2 / 3.0 - 2.0 * n3 + 116.0 * n4 / 45.0, 7.0 * n2 / 3.0 - 8.0 * n3 / 5.0 - 227.0 * n4 / 45.0, 56.0 * n3 / 15.0 - 136.0 * n4 / 35.0, 4279.0 * n4 / 630.0];
                let (xi, eta) = (y / (k0 * big_a), x / (k0 * big_a));
                let (mut xp, mut ep) = (xi, eta);
                for (j, bj) in b.iter().enumerate() { let k = 2.0 * (j as f64 + 1.0); xp -= bj * (k * xi).sin() * (k * eta).cosh(); ep -= bj * (k * xi).cos() * (k * eta).sinh(); }
                let chi = (xp.sin() / ep.cosh()).asin();
                let mut phi = chi; for (j, dj) in d.iter().enumerate() { phi += dj * (2.0 * (j as f64 + 1.0) * chi).sin(); }
                (lon0 + ep.sinh().atan2(xp.cos()).to_degrees(), phi.to_degrees())
            }
            Kind::Lcc2 { lat1, lat2, lat0, lon0 } => {
                let e = (self.f * (2.0 - self.f)).sqrt();
                let m = |p: f64| p.cos() / (1.0 - e * e * p.sin().powi(2)).sqrt();
                let t = |p: f64| (std::f64::consts::FRAC_PI_4 - p / 2.0).tan() / ((1.0 - e * p.sin()) / (1.0 + e * p.sin())).powf(e / 2.0);
                let (p1, p2, p0) = (lat1.to_radians(), lat2.to_radians(), lat0.to_radians());
                let nn = if (p1 - p2).abs() < 1e-12 { p1.sin() } else { (m(p1).ln() - m(p2).ln()) / (t(p1).ln() - t(p2).ln()) };
                let ff = m(p1) / (nn * t(p1).powf(nn)); let rho0 = self.a * ff * t(p0).powf(nn);
                let (xs, ys) = if nn < 0.0 { (-x, -(rho0 - y)) } else { (x, rho0 - y) };
                let rho = nn.signum() * (xs * xs + ys * ys).sqrt();
                let tt = (rho / (self.a * ff)).powf(1.0 / nn); let theta = xs.atan2(ys);
                let mut phi = std::f64::consts::FRAC_PI_2 - 2.0 * tt.atan();
                for _ in 0..50 { let nx = std::f64::consts::FRAC_PI_2 - 2.0 * (tt * ((1.0 - e * phi.sin()) / (1.0 + e * phi.sin())).powf(e / 2.0)).atan(); if (nx - phi).abs() < 1e-12 { phi = nx; break; } phi = nx; }
                (lon0 + (theta / nn).to_degrees(), phi.to_degrees())
            }
        }
    }
}

/// Transform every coordinate pair of a GeoJSON FeatureCollection in place (Z values kept).
pub fn transform_feature_collection(fc: &mut Value, p: &Proj) {
    fn walk(v: &mut Value, p: &Proj) {
        if let Some(a) = v.as_array_mut() {
            if a.len() >= 2 && a[0].is_number() && a[1].is_number() {
                let (lon, lat) = p.inverse(a[0].as_f64().unwrap_or(f64::NAN), a[1].as_f64().unwrap_or(f64::NAN));
                a[0] = serde_json::json!(lon); a[1] = serde_json::json!(lat);
            } else { for x in a.iter_mut() { walk(x, p); } }
        }
    }
    if let Some(fs) = fc["features"].as_array_mut() { for f in fs { walk(&mut f["geometry"]["coordinates"], p); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Known answer (EDITED, not run; the formula was checked numerically in Python 2026-11-27: 0.3 m / 0.5 m off the published example, which
    // is rounded to whole metres): the CN Tower, UTM 17T E 630084, N 4833438 = 43°38′33.24″N 79°23′13.7″W (Wikipedia "Universal Transverse Mercator").
    const UTM18N: &str = r#"PROJCS["WGS_1984_UTM_Zone_18N",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",-75.0],PARAMETER["Scale_Factor",0.9996],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]]"#;
    #[test]
    fn utm_inverse_known_point() {
        let p = Proj::from_wkt(&UTM18N.replace("-75.0", "-81.0")).unwrap(); let (lon, lat) = p.inverse(630084.0, 4833438.0);
        let (elon, elat) = (-(79.0 + 23.0 / 60.0 + 13.7 / 3600.0), 43.0 + 38.0 / 60.0 + 33.24 / 3600.0);
        assert!((lon - elon).abs() < 2e-5 && (lat - elat).abs() < 2e-5, "{lon} {lat}");
    }
    #[test]
    fn web_mercator_inverts_its_closed_form() {
        let w = r#"PROJCS["WGS_1984_Web_Mercator_Auxiliary_Sphere",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Mercator_Auxiliary_Sphere"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Standard_Parallel_1",0.0],PARAMETER["Auxiliary_Sphere_Type",0.0],UNIT["Meter",1.0]]"#;
        let p = Proj::from_wkt(w).unwrap(); let (lon, lat) = (-74.006f64, 40.7128f64);
        let (x, y) = (6378137.0 * lon.to_radians(), 6378137.0 * (std::f64::consts::FRAC_PI_4 + lat.to_radians() / 2.0).tan().ln());
        let (l2, p2) = p.inverse(x, y); assert!((l2 - lon).abs() < 1e-9 && (p2 - lat).abs() < 1e-9);
    }
    #[test]
    fn nad27_is_refused() {
        let w = UTM18N.replace("6378137.0,298.257223563", "6378206.4,294.9786982");
        assert!(Proj::from_wkt(&w).unwrap_err().contains("datum shift"));
    }
}
