//! ITU-R P.1546-6 point-to-area field strength, ported 2026-12-13 from the implementation ITU-R WP 3K approved
//! (github.com/eeveetza/p1546, Stevanovic / OFCOM and others; acknowledged as its licence asks). Changes: rewritten in Rust; the
//! interpolation of equation (11b) uses one logarithm base. Step numbers are the Recommendation's (Annex 5).

use super::p1546_tables::{HEIGHTS, TABLES};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zone { Land, Sea, Warm, Cold }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Area { Rural, Suburban, Urban, DenseUrban, Sea }

#[derive(Debug, Clone)]
pub struct Link {
    pub f_mhz: f64,
    /// percentage of time, 1–50
    pub t: f64,
    /// effective height of the transmitting antenna (m)
    pub heff: f64,
    /// receiving antenna height above ground (m)
    pub h2: f64,
    /// representative clutter height at the receiver (m)
    pub r2: f64,
    pub area: Area,
    /// (distance km, zone) of each part of the path
    pub path: Vec<(f64, Zone)>,
    /// percentage of locations, 1–99
    pub q: f64,
    pub ha: Option<f64>,
    pub hb: Option<f64>,
    /// clutter height at the transmitter (m)
    pub r1: Option<f64>,
    /// terrain clearance angle at the receiver (degrees)
    pub tca: Option<f64>,
    /// terminals' effective clearance angles for troposcatter (degrees)
    pub theta_eff: Option<(f64, f64)>,
    /// a terrain profile was used to get the heights
    pub terrain_known: bool,
    /// terrain height above sea level under the transmitter and under the receiver (m): the slant path runs between the antennas
    pub terrain_ends: Option<(f64, f64)>,
    /// side of the square area for location variability (m), with a terrain profile
    pub wa: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// dB(µV/m) for 1 kW effective radiated power
    pub e_dbuv_m: f64,
    /// the equivalent basic transmission loss
    pub loss_db: f64,
}

// (percentage time, path: 1 land 2 sea 3 cold 4 warm, nominal frequency); the figure number is the position + 1
const FIGURES: [(f64, u8, f64); 24] = [
    (50.0, 1, 100.0), (10.0, 1, 100.0), (1.0, 1, 100.0), (50.0, 2, 100.0), (10.0, 3, 100.0), (1.0, 3, 100.0), (10.0, 4, 100.0), (1.0, 4, 100.0),
    (50.0, 1, 600.0), (10.0, 1, 600.0), (1.0, 1, 600.0), (50.0, 2, 600.0), (10.0, 3, 600.0), (1.0, 3, 600.0), (10.0, 4, 600.0), (1.0, 4, 600.0),
    (50.0, 1, 2000.0), (10.0, 1, 2000.0), (1.0, 1, 2000.0), (50.0, 2, 2000.0), (10.0, 3, 2000.0), (1.0, 3, 2000.0), (10.0, 4, 2000.0), (1.0, 4, 2000.0),
];

/// The two nominal values around `v` (the same one twice when `v` is nominal; the nearest two outside the range).
fn around(x: &[f64], v: f64) -> (f64, f64) {
    let n = x.len();
    if v > x[n - 1] { return (x[n - 2], x[n - 1]); }
    if v < x[0] { return (x[0], x[1]); }
    match x.iter().position(|a| *a >= v) {
        Some(i) if x[i] == v => (v, v),
        Some(i) => (x[i - 1], x[i]),
        None => (x[n - 2], x[n - 1]),
    }
}

fn log_interp(y1: f64, y2: f64, x1: f64, x2: f64, x: f64) -> f64 { y1 + (y2 - y1) * (x / x1).log10() / (x2 / x1).log10() }

fn distances() -> Vec<f64> { TABLES[0].iter().map(|r| r[0]).collect() }

fn tabulated(fig: usize, h1: f64, d: f64) -> f64 {
    let col = HEIGHTS.iter().position(|h| *h == h1).map_or(1, |i| i + 1);
    let (d_inf, d_sup) = around(&distances(), d);
    let at = |x: f64| TABLES[fig].iter().find(|r| r[0] == x).map_or(f64::NAN, |r| r[col]);
    if d_inf == d_sup { at(d_sup) } else { log_interp(at(d_inf), at(d_sup), d_inf, d_sup, d) }
}

fn j(nu: f64) -> f64 { 6.9 + 20.0 * (((nu - 0.1).powi(2) + 1.0).sqrt() + nu - 0.1).log10() }

fn q_i(x: f64) -> f64 {
    let t = |y: f64| (-2.0 * y.ln()).sqrt();
    let c = |z: f64| {
        let tz = t(z);
        ((0.010328 * tz + 0.802853) * tz + 2.515517) / (((0.001308 * tz + 0.189269) * tz + 1.432788) * tz + 1.0)
    };
    if x <= 0.5 { t(x) - c(x) } else { -(t(1.0 - x) - c(1.0 - x)) }
}

fn d06(f: f64, h1: f64, h2: f64) -> f64 {
    let h1 = h1.max(0.0);
    let df = 0.0000389 * f * h1 * h2;
    let dh = 4.1 * (h1.sqrt() + h2.sqrt());
    (df * dh / (df + dh)).max(0.001)
}

/// Step 19a: maximum field strength
fn e_max(t: f64, d_land: f64, d_sea: f64) -> f64 {
    let d = d_land + d_sea;
    106.9 - 20.0 * d.log10() + d_sea * 2.38 * (1.0 - (-d / 8.94).exp()) * (50.0 / t).log10() / d
}

fn h1_of(d: f64, l: &Link, sea: bool) -> f64 {
    if sea { return l.heff.max(3.0); }
    if d >= 15.0 { return l.heff; }
    if l.terrain_known { return l.hb.unwrap_or(l.heff); }
    match l.ha {
        Some(ha) if d <= 3.0 => ha,
        Some(ha) => ha + (l.heff - ha) * (d - 3.0) / 12.0,
        None => l.heff,
    }
}

/// knife-edge term of equations (12) for negative heights
fn h1_negative(f_nom: f64, h1: f64) -> f64 {
    let k = if f_nom == 100.0 { 1.35 } else if f_nom == 600.0 { 3.31 } else { 6.0 };
    let v = k * (-h1 / 9000.0).atan().to_degrees();
    6.03 - if v > -0.7806 { j(v) } else { 0.0 }
}

/// Step 8.1: h1 of 10 m and above
fn step81(fig: usize, h1: f64, d: f64) -> f64 {
    let (lo, hi) = around(&HEIGHTS, h1);
    if lo == hi { tabulated(fig, hi, d) } else { log_interp(tabulated(fig, lo, d), tabulated(fig, hi, d), lo, hi, h1) }
}

/// Step 8.2: h1 below 10 m
fn step82(fig: usize, h1: f64, d: f64, sea: bool, f_nom: f64, e_max_here: f64, t: f64) -> f64 {
    let e10 = tabulated(fig, 10.0, d);
    let e20 = tabulated(fig, 20.0, d);
    let zero = e10 + 0.5 * ((e10 - e20) + h1_negative(f_nom, -10.0));
    if !sea {
        return if h1 >= 0.0 { zero + 0.1 * h1 * (e10 - zero) } else { zero + h1_negative(f_nom, h1) };
    }
    let d_h1 = d06(f_nom, h1, 10.0);
    let d_20 = d06(f_nom, 20.0, 10.0);
    if d <= d_h1 { return e_max_here; }
    if d < d_20 {
        let at20 = log_interp(tabulated(fig, 10.0, d_20), tabulated(fig, 20.0, d_20), 10.0, 20.0, h1);
        return log_interp(e_max(t, 0.0, d_h1), at20, d_h1, d_20, d);
    }
    let e1 = log_interp(e10, e20, 10.0, 20.0, h1);
    let e2 = zero + 0.1 * h1 * (e10 - zero);
    let fs = (d - d_20) / d;
    e1 * (1.0 - fs) + e2 * fs
}

/// Steps 7–10 for one zone and one nominal percentage of time
fn at_percentage(l: &Link, pct: f64, zone: Zone, h1: f64, d: f64, max_here: f64) -> f64 {
    let sea = zone != Zone::Land;
    let figure = |freq: f64| -> usize {
        FIGURES.iter().position(|(p, path, f)| {
            *p == pct && *f == freq && match zone {
                Zone::Land => *path == 1,
                Zone::Warm if pct != 50.0 => *path == 4,
                _ => *path == 2 || *path == 3,
            }
        }).unwrap_or(0)
    };
    let step7 = |d: f64| -> f64 {
        let (f_inf, f_sup) = around(&[100.0, 600.0, 2000.0], l.f_mhz);
        let one = |freq: f64| {
            let fig = figure(freq);
            if h1 >= 10.0 { step81(fig, h1, d).min(max_here) } else { step82(fig, h1, d, sea, freq, max_here, l.t) }
        };
        if f_inf == f_sup {
            one(f_sup)
        } else {
            let e = log_interp(one(f_inf), one(f_sup), f_inf, f_sup, l.f_mhz);
            if l.f_mhz > 2000.0 { e.min(max_here) } else { e }
        }
    };
    let d_600 = d06(600.0, h1, 10.0);
    if sea && l.f_mhz < 100.0 && d < d_600 {
        let d_f = d06(l.f_mhz, h1, 10.0);
        if d <= d_f { return e_max(l.t, 0.0, d); } // (15a)
        return log_interp(e_max(l.t, 0.0, d_f), step7(d_600), d_f, d_600, d); // (15b)
    }
    step7(d)
}

/// Step 6: interpolate between the nominal percentages of time
fn zone_field(l: &Link, zone: Zone, h1: f64, d: f64, max_here: f64) -> f64 {
    let (t_inf, t_sup) = around(&[1.0, 10.0, 50.0], l.t);
    let e_sup = at_percentage(l, t_sup, zone, h1, d, max_here);
    if t_inf == t_sup { return e_sup; }
    let e_inf = at_percentage(l, t_inf, zone, h1, d, max_here);
    let (q_sup, q_inf, q_t) = (q_i(t_sup / 100.0), q_i(t_inf / 100.0), q_i(l.t / 100.0));
    e_sup * (q_inf - q_t) / (q_inf - q_sup) + e_inf * (q_t - q_sup) / (q_inf - q_sup)
}

fn d_slope(ha: f64, h2: f64, d: f64, ends: Option<(f64, f64)>) -> f64 {
    let (t, r) = ends.unwrap_or((0.0, 0.0));
    (d * d + 1e-6 * ((ha + t) - (h2 + r)).powi(2)).sqrt()
}

pub fn field_strength(l: &Link) -> Result<Field, String> {
    let within = |v: f64, lo: f64, hi: f64, what: &str| if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("{what} {v} is outside {lo}–{hi}")) };
    within(l.f_mhz, 30.0, 4000.0, "frequency (MHz)")?;
    within(l.t, 1.0, 50.0, "percentage of time")?;
    within(l.q, 1.0, 99.0, "percentage of locations")?;
    let total: f64 = l.path.iter().map(|p| p.0).sum();
    within(total, 0.0, 1000.0, "distance (km)")?;
    if !(total > 0.0) || l.path.is_empty() { return Err("the path needs a positive length".to_string()); }
    // a mixed path with both warm and cold sea is taken as warm
    let warm = l.path.iter().any(|p| p.1 == Zone::Warm);
    let path: Vec<(f64, Zone)> = l.path.iter().map(|&(d, z)| (d, if warm && z == Zone::Cold { Zone::Warm } else { z })).collect();
    let general_sea = path.len() == 1 && path[0].1 != Zone::Land;
    let h1 = h1_of(total, l, general_sea).min(3000.0);
    let d = total.max(1.0);
    let d_land: f64 = path.iter().filter(|p| p.1 == Zone::Land).map(|p| p.0).sum();
    let d_sea: f64 = path.iter().filter(|p| p.1 != Zone::Land).map(|p| p.0).sum();
    let mut max_here = e_max(l.t, d_land, d_sea);
    if let Some(ha) = l.ha { max_here += 20.0 * (total / d_slope(ha, l.h2, total, l.terrain_ends)).log10(); }
    // Steps 6–10 per part, then Step 11 (mixed paths)
    let (mut land, mut sea) = (0.0, 0.0);
    for &(d_part, zone) in &path {
        let e = zone_field(l, zone, h1, d, max_here);
        if zone == Zone::Land { land += e * d_part; } else { sea += e * d_part; }
    }
    let mut e = if d_land == 0.0 || d_sea == 0.0 {
        (land + sea) / total
    } else {
        let f_sea = d_sea / total;
        let delta = sea / d_sea - land / d_land;
        let v = (1.0 + delta / 40.0).max(1.0);
        let a = (1.0 - (1.0 - f_sea).powf(2.0 / 3.0)).powf(v);
        (1.0 - a) * land / d_land + a * sea / d_sea
    };
    if let Some(tca) = l.tca {
        let tca = tca.clamp(0.55, 40.0);
        let (nup, nu) = (0.036 * l.f_mhz.sqrt(), 0.065 * tca * l.f_mhz.sqrt());
        e += (if nup > -0.7806 { j(nup) } else { 0.0 }) - (if nu > -0.7806 { j(nu) } else { 0.0 }); // Step 12
    }
    if let Some((a, b)) = l.theta_eff {
        // Step 13: troposcatter
        let theta_s = (180.0 * d / std::f64::consts::PI / 4.0 * 3.0 / 6370.0 + a + b).max(0.0);
        let ets = 24.4 - 20.0 * d.log10() - 10.0 * theta_s - (5.0 * l.f_mhz.log10() - 2.5 * (l.f_mhz.log10() - 3.3).powi(2)) + 0.15 * 325.0 + 10.1 * (-(0.02 * l.t).log10()).powf(0.7);
        e = e.max(ets);
    }
    // Step 14: receiving antenna height against its surroundings
    let k_h2 = 3.2 + 6.2 * l.f_mhz.log10();
    if l.area == Area::Sea {
        if l.h2 < 3.0 { return Err("over sea the receiving antenna must be at least 3 m".to_string()); }
        let c10 = k_h2 * (l.h2 / 10.0).log10();
        if l.h2 >= 10.0 {
            e += c10;
        } else {
            let (d10, dh2) = (d06(l.f_mhz, h1, 10.0), d06(l.f_mhz, h1, l.h2));
            e += if d >= d10 { c10 } else if d <= dh2 { 0.0 } else { c10 * (d / dh2).log10() / (d10 / dh2).log10() };
        }
    } else {
        if l.h2 < 1.0 { return Err("over land the receiving antenna must be at least 1 m".to_string()); }
        if l.area == Area::Rural {
            e += k_h2 * (l.h2 / 10.0).log10();
        } else {
            let rp = ((1000.0 * d * l.r2 - 15.0 * h1) / (1000.0 * d - 15.0)).max(1.0);
            let mut c = if l.h2 < rp {
                let h_dif = rp - l.h2;
                let nu = 0.0108 * l.f_mhz.sqrt() * (h_dif * (h_dif / 27.0).atan().to_degrees()).sqrt();
                6.03 - j(nu)
            } else {
                k_h2 * (l.h2 / rp).log10()
            };
            if rp < 10.0 { c -= k_h2 * (10.0 / rp).log10(); }
            e += c;
        }
    }
    if let (Some(ha), Some(r1)) = (l.ha, l.r1) {
        // Step 15: clutter at the transmitter
        let h_dif = ha - r1;
        let root = (h_dif * (h_dif / 27.0).atan().to_degrees()).abs().sqrt();
        let nu = if r1 >= ha { 0.0108 * l.f_mhz.sqrt() * root } else { -0.0108 * l.f_mhz.sqrt() * root };
        if nu > -0.7806 { e -= j(nu); }
    }
    if let Some(ha) = l.ha {
        e += 20.0 * (d / d_slope(ha, l.h2, d, l.terrain_ends)).log10(); // Step 16
        if total < 0.9999999999 {
            // Step 17: below 1 km
            let slope = d_slope(ha, l.h2, total, l.terrain_ends);
            e = if total <= 0.04 {
                106.9 - 20.0 * slope.log10()
            } else {
                let (lo, hi) = (d_slope(ha, l.h2, 0.04, l.terrain_ends), d_slope(ha, l.h2, 1.0, l.terrain_ends));
                log_interp(106.9 - 20.0 * lo.log10(), e, lo, hi, slope)
            };
        }
    } else if total < 1.0 {
        return Err("below 1 km the transmitting antenna height above ground is needed".to_string());
    }
    if l.q != 50.0 && l.area != Area::Sea {
        // Step 18: location variability
        let sigma = if l.terrain_known {
            (0.024 * l.f_mhz / 1000.0 + 0.52) * l.wa.ok_or("the square area width is needed with a terrain profile")?.powf(0.28)
        } else {
            match l.area { Area::Urban | Area::DenseUrban => 8.0, Area::Suburban => 10.0, Area::Rural => 12.0, Area::Sea => 0.0 }
        };
        e += q_i(l.q / 100.0) * sigma;
    }
    e = e.min(max_here);
    Ok(Field { e_dbuv_m: e, loss_db: 139.3 - e + 20.0 * l.f_mhz.log10() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(f: f64, t: f64, heff: f64, d: f64) -> Link {
        Link { f_mhz: f, t, heff, h2: 10.0, r2: 10.0, area: Area::Rural, path: vec![(d, Zone::Land)], q: 50.0, ha: None, hb: None, r1: None, tca: None, theta_eff: None, terrain_known: false, terrain_ends: None, wa: None }
    }

    /// At nominal frequency, time, height and distance, rural with a 10 m receiver, the result IS the tabulated value.
    #[test]
    fn nominal_inputs_give_the_tabulated_value() {
        for (f, t, fig) in [(100.0, 50.0, 0usize), (600.0, 10.0, 9), (2000.0, 1.0, 18)] {
            for (col, h) in HEIGHTS.iter().enumerate() {
                for d in [20.0, 100.0, 500.0] {
                    let want = TABLES[fig].iter().find(|r| r[0] == d).unwrap()[col + 1];
                    let got = field_strength(&link(f, t, *h, d)).unwrap().e_dbuv_m;
                    assert!((got - want).abs() < 1e-9, "f={f} t={t} h={h} d={d}: {got} vs {want}");
                }
            }
        }
    }

    #[test]
    fn between_nominals_the_value_lies_between_and_refuses_outside() {
        let at = |f: f64, h: f64, d: f64| field_strength(&link(f, 50.0, h, d)).unwrap().e_dbuv_m;
        let (a, b, m) = (at(600.0, 75.0, 50.0), at(600.0, 150.0, 50.0), at(600.0, 100.0, 50.0));
        assert!(m > a.min(b) && m < a.max(b));
        assert!(at(600.0, 150.0, 22.0) > at(600.0, 150.0, 80.0), "weaker farther away");
        assert!(field_strength(&link(20.0, 50.0, 75.0, 10.0)).is_err());
        assert!(field_strength(&link(600.0, 60.0, 75.0, 10.0)).is_err());
    }

    /// The validation results shipped with the ITU-R approved implementation: inputs and expected outputs. They stay outside the
    /// repository (~/ozone-data/ref/p1546/results, from github.com/eeveetza/p1546 matlab/validation_results). cargo test -- --ignored
    #[test]
    #[ignore = "needs the P.1546 validation result files in ~/ozone-data/ref/p1546/results"]
    fn matches_the_approved_implementations_validation_results() {
        let dir = format!("{}/ozone-data/ref/p1546/results", std::env::var("HOME").unwrap());
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with("_log.csv")).collect();
        names.sort();
        let (mut checked, mut off) = (0, Vec::new());
        for path in &names {
            let text = std::fs::read_to_string(path).unwrap().trim_start_matches('\u{feff}').to_string();
            let sep = if text.lines().next().map_or(false, |l| l.contains(';')) { ';' } else { ',' }; // the files use either
            let row = |key: &str| text.lines().find(|l| l.starts_with(key)).map(|l| l.split(sep).map(str::trim).collect::<Vec<_>>());
            let num = |key: &str| row(key).and_then(|r| r.get(3).and_then(|v| v.parse::<f64>().ok()));
            let need = |key: &str| num(key).unwrap_or_else(|| panic!("{path:?}: no {key}"));
            let (mut parts, d) = (Vec::new(), need("Horizontal path length d"));
            if let Some(v) = num("Land path").filter(|v| *v > 0.0) { parts.push((v, Zone::Land)); }
            let sea_key = if row("Sea path").is_some() { "Sea path" } else { "See path" }; // spelt so in some files
            if let Some(v) = num(sea_key).filter(|v| *v > 0.0) {
                let zone = match row(sea_key).and_then(|r| r.get(1).map(|z| z.to_string())).as_deref() { Some("Warm") => Zone::Warm, _ => Zone::Cold };
                parts.push((v, zone));
            }
            let area = match row("Rx clutter type").and_then(|r| r.get(3).map(|v| v.to_string())).as_deref() {
                Some("Rural") => Area::Rural, Some("Suburban") => Area::Suburban, Some("Urban") => Area::Urban, Some("Dense Urban") => Area::DenseUrban, Some("Sea") => Area::Sea, other => panic!("{path:?}: area {other:?}"),
            };
            let (h1, ha, tca) = (need("Tx antenna height h1"), num("Tx antenna height a. g. ha"), num("Terrain clearance angle tca"));
            // the end heights of the terrain profile the result was computed from, where that profile is held
            let stem = path.file_name().unwrap().to_string_lossy().rsplitn(3, '_').nth(2).unwrap_or("").to_string();
            let terrain_ends = std::fs::read_to_string(format!("{dir}/../profiles/{stem}.csv")).ok().and_then(|p| {
                let heights: Vec<f64> = p.lines().skip_while(|l| !l.contains("Begin of Profile")).skip(1).take_while(|l| !l.contains("End of Profile"))
                    .filter(|l| !l.starts_with("Number")).filter_map(|l| l.split(',').nth(1)?.trim().parse().ok()).collect();
                heights.first().copied().zip(heights.last().copied())
            });
            let link = Link {
                f_mhz: need("Frequency f"), t: need("Percentage time t"), heff: h1, h2: need("Rx antenna height a. g. h2"), r2: need("Rx clutter height R2"), area, path: parts,
                q: need("Percentage location q"), ha, hb: (d < 15.0).then_some(h1), r1: num("Tx clutter height R1"), tca,
                theta_eff: num("Tx effective TCA").zip(tca), terrain_known: true, terrain_ends, wa: num("Square area width wa"),
            };
            let got = field_strength(&link).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            let power = 10.0 * need("Tx Power").log10();
            let (want_e, want_l) = (need("Resulting field strength for given PTx"), need("Resulting basic transmission loss"));
            checked += 1;
            let worst = (got.e_dbuv_m + power - want_e).abs().max((got.loss_db - want_l).abs());
            if !(worst <= 0.01) { off.push(format!("{}: d={d} got {:.4} / {:.4}, expected {want_e:.4} / {want_l:.4}", path.file_name().unwrap().to_string_lossy(), got.e_dbuv_m + power, got.loss_db)); }
        }
        assert!(checked >= 50 && off.is_empty(), "{} of {checked} differ by more than 0.01 dB:\n{}", off.len(), off.join("\n"));
    }
}
