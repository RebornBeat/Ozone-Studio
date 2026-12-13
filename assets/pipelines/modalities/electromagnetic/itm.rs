//! Longley-Rice Irregular Terrain Model (ITM), ported 2026-12-13 from NTIA's reference C++ (github.com/NTIA/itm, a US Government
//! work, public domain). Names follow the source. Tested against NTIA's own reference cases (testdata/itm_*.csv).

const PI: f64 = std::f64::consts::PI;
const A_0: f64 = 6370e3;
const A_9000: f64 = 9000e3;
const THIRD: f64 = 1.0 / 3.0;

/// What the model needs about the link and the ground it runs over.
#[derive(Debug, Clone, Copy)]
pub struct Radio {
    pub h_tx_m: f64,
    pub h_rx_m: f64,
    /// 1 equatorial … 5 continental temperate … 7 maritime temperate over sea
    pub climate: usize,
    /// surface refractivity, N-units
    pub n_0: f64,
    pub f_mhz: f64,
    pub vertical: bool,
    pub epsilon: f64,
    pub sigma: f64,
    /// variability mode: 0 single message, 1 accidental, 2 mobile, 3 broadcast; +10 location off, +20 situation off
    pub mdvar: u32,
    /// percentages in (0, 100)
    pub time: f64,
    pub location: f64,
    pub situation: f64,
}

#[derive(Clone, Copy)]
struct C(f64, f64);
impl C {
    fn sqrt(self) -> C {
        let m = (self.0 * self.0 + self.1 * self.1).sqrt();
        C(((m + self.0) / 2.0).max(0.0).sqrt(), ((m - self.0) / 2.0).max(0.0).sqrt().copysign(self.1))
    }
    fn div(self, o: C) -> C {
        let d = o.0 * o.0 + o.1 * o.1;
        C((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
    fn abs2(self) -> f64 { self.0 * self.0 + self.1 * self.1 }
}

fn dim(x: f64, y: f64) -> f64 { (x - y).max(0.0) }

fn validate(r: &Radio) -> Result<(), String> {
    let within = |v: f64, lo: f64, hi: f64, what: &str| if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("{what} {v} is outside {lo}–{hi}")) };
    within(r.h_tx_m, 0.5, 3000.0, "transmitter height (m)")?;
    within(r.h_rx_m, 0.5, 3000.0, "receiver height (m)")?;
    within(r.f_mhz, 20.0, 20000.0, "frequency (MHz)")?;
    within(r.climate as f64, 1.0, 7.0, "climate")?;
    within(r.n_0, 250.0, 400.0, "surface refractivity")?;
    within(r.time, 0.001, 99.999, "time %")?;
    within(r.location, 0.001, 99.999, "location %")?;
    within(r.situation, 0.001, 99.999, "situation %")?;
    if !(r.epsilon > 1.0) || !(r.sigma > 0.0) { return Err("ground permittivity must exceed 1 and conductivity 0".to_string()); }
    Ok(())
}

fn terrain_roughness(d: f64, delta_h: f64) -> f64 { delta_h * (1.0 - 0.8 * (-d / 50e3).exp()) }
fn sigma_h(delta_h: f64) -> f64 { 0.78 * delta_h * (-0.5 * delta_h.powf(0.25)).exp() }
fn free_space_loss(d: f64, f_mhz: f64) -> f64 { 32.45 + 20.0 * f_mhz.log10() + 20.0 * (d / 1000.0).log10() }
fn fresnel_integral(v2: f64) -> f64 { if v2 < 5.76 { 6.02 + 9.11 * v2.sqrt() - 1.27 * v2 } else { 12.953 + 10.0 * v2.log10() } }

fn iccdf(q: f64) -> f64 {
    let x = if q > 0.5 { 1.0 - q } else { q };
    let t = (-2.0 * x.ln()).sqrt();
    let zeta = ((0.010328 * t + 0.802853) * t + 2.515516) / (((0.001308 * t + 0.189269) * t + 1.432788) * t + 1.0);
    if q > 0.5 { -(t - zeta) } else { t - zeta }
}

/// ground impedance, effective earth curvature, surface refractivity at the path's height
fn initialize_point_to_point(f_mhz: f64, h_sys: f64, n_0: f64, vertical: bool, epsilon: f64, sigma: f64) -> (C, f64, f64) {
    let n_s = if h_sys == 0.0 { n_0 } else { n_0 * (-h_sys / 9460.0).exp() };
    let gamma_e = 157e-9 * (1.0 - 0.04665 * (n_s / 179.3).exp());
    let ep_r = C(epsilon, 18000.0 * sigma / f_mhz);
    let mut z_g = C(ep_r.0 - 1.0, ep_r.1).sqrt();
    if vertical { z_g = z_g.div(ep_r); }
    (z_g, gamma_e, n_s)
}

fn initialize_area(siting: [u32; 2], gamma_e: f64, delta_h: f64, h: [f64; 2]) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (mut h_e, mut d_hzn, mut theta) = ([0.0; 2], [0.0; 2], [0.0; 2]);
    for i in 0..2 {
        if siting[i] == 0 {
            h_e[i] = h[i];
        } else {
            let mut b: f64 = if siting[i] == 1 { 4.0 } else { 9.0 };
            if h[i] < 5.0 { b *= (0.1 * PI * h[i]).sin(); }
            h_e[i] = h[i] + (1.0 + b) * (-(2.0 * h[i] / delta_h.max(1e-3)).min(20.0)).exp();
        }
        let d_ls = (2.0 * h_e[i] / gamma_e).sqrt();
        d_hzn[i] = d_ls * (-0.07 * (delta_h / h_e[i].max(5.0)).sqrt()).exp();
        theta[i] = (0.65 * delta_h * (d_ls / d_hzn[i] - 1.0) - 2.0 * h_e[i]) / d_ls;
    }
    (h_e, d_hzn, theta)
}

// ── terrain profile: pfl[0] = number of intervals, pfl[1] = spacing (m), then the elevations ────────────────────────

fn find_horizons(pfl: &[f64], a_e: f64, h: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let np = pfl[0] as usize;
    let xi = pfl[1];
    let d = pfl[0] * pfl[1];
    let z_tx = pfl[2] + h[0];
    let z_rx = pfl[np + 2] + h[1];
    let mut theta = [(z_rx - z_tx) / d - d / (2.0 * a_e), -(z_rx - z_tx) / d - d / (2.0 * a_e)];
    let mut d_hzn = [d, d];
    let (mut d_tx, mut d_rx) = (0.0, d);
    for i in 1..np {
        d_tx += xi;
        d_rx -= xi;
        let t_tx = (pfl[i + 2] - z_tx) / d_tx - d_tx / (2.0 * a_e);
        let t_rx = -(z_rx - pfl[i + 2]) / d_rx - d_rx / (2.0 * a_e);
        if t_tx > theta[0] { theta[0] = t_tx; d_hzn[0] = d_tx; }
        if t_rx > theta[1] { theta[1] = t_rx; d_hzn[1] = d_rx; }
    }
    (theta, d_hzn)
}

fn least_squares(pfl: &[f64], d_start: f64, d_end: f64) -> (f64, f64) {
    let np = pfl[0] as usize;
    let mut i_start = dim(d_start / pfl[1], 0.0) as usize;
    let mut i_end = np - dim(np as f64, d_end / pfl[1]) as usize;
    if i_end <= i_start {
        i_start = dim(i_start as f64, 1.0) as usize;
        i_end = np - dim(np as f64, i_end as f64 + 1.0) as usize;
    }
    let x_length = (i_end - i_start) as f64;
    let mut mid = -0.5 * x_length;
    let mid_end = i_end as f64 + mid;
    let mut sum = 0.5 * (pfl[i_start + 2] + pfl[i_end + 2]);
    let mut scaled = 0.5 * (pfl[i_start + 2] - pfl[i_end + 2]) * mid;
    let mut i = 2.0;
    while i <= x_length {
        i_start += 1;
        mid += 1.0;
        sum += pfl[i_start + 2];
        scaled += pfl[i_start + 2] * mid;
        i += 1.0;
    }
    sum /= x_length;
    scaled = scaled * 12.0 / ((x_length * x_length + 2.0) * x_length);
    (sum - scaled * mid_end, sum + scaled * (np as f64 - mid_end))
}

fn compute_delta_h(pfl: &[f64], d_start: f64, d_end: f64) -> f64 {
    let np = pfl[0] as usize;
    let mut x_start = d_start / pfl[1];
    let mut x_end = d_end / pfl[1];
    if x_end - x_start < 2.0 { return 0.0; }
    let p10 = ((0.1 * (x_end - x_start + 8.0)) as usize).max(4).min(25);
    let n = 10 * p10 - 5;
    let p90 = n - p10;
    let np_s = (n - 1) as f64;
    let mut s = vec![np_s, 1.0];
    x_end = (x_end - x_start) / np_s;
    let mut i = x_start as usize;
    x_start -= i as f64 + 1.0;
    for _ in 0..n {
        while x_start > 0.0 && i + 1 < np {
            x_start -= 1.0;
            i += 1;
        }
        s.push(pfl[i + 3] + (pfl[i + 3] - pfl[i + 2]) * x_start);
        x_start += x_end;
    }
    let (mut y1, y2) = least_squares(&s, 0.0, np_s);
    let slope = (y2 - y1) / np_s;
    let mut diffs = Vec::with_capacity(n);
    for j in 0..n {
        diffs.push(s[j + 2] - y1);
        y1 += slope;
    }
    diffs.sort_by(|a, b| b.total_cmp(a));
    (diffs[p10 - 1] - diffs[p90]) / (1.0 - 0.8 * (-(d_end - d_start) / 50e3).exp())
}

/// horizon angles and distances, effective heights, terrain irregularity, path length
fn quick_pfl(pfl: &[f64], gamma_e: f64, h: [f64; 2]) -> ([f64; 2], [f64; 2], [f64; 2], f64, f64) {
    let d = pfl[0] * pfl[1];
    let np = pfl[0] as usize;
    let a_e = 1.0 / gamma_e;
    let (mut theta, mut d_hzn) = find_horizons(pfl, a_e, h);
    let d_start = (15.0 * h[0]).min(0.1 * d_hzn[0]);
    let d_end = d - (15.0 * h[1]).min(0.1 * d_hzn[1]);
    let delta_h = compute_delta_h(pfl, d_start, d_end);
    let mut h_e = [0.0; 2];
    if d_hzn[0] + d_hzn[1] > 1.5 * d {
        let (fit_tx, fit_rx) = least_squares(pfl, d_start, d_end);
        h_e = [h[0] + dim(pfl[2], fit_tx), h[1] + dim(pfl[np + 2], fit_rx)];
        let horizon = |he: f64| (2.0 * he * a_e).sqrt() * (-0.07 * (delta_h / he.max(5.0)).sqrt()).exp();
        d_hzn = [horizon(h_e[0]), horizon(h_e[1])];
        let combined = d_hzn[0] + d_hzn[1];
        if combined <= d {
            let q = (d / combined).powi(2);
            for i in 0..2 {
                h_e[i] *= q;
                d_hzn[i] = horizon(h_e[i]);
            }
        }
        for i in 0..2 {
            let q = (2.0 * h_e[i] * a_e).sqrt();
            theta[i] = (0.65 * delta_h * (q / d_hzn[i] - 1.0) - 2.0 * h_e[i]) / q;
        }
    } else {
        let (fit_tx, _) = least_squares(pfl, d_start, 0.9 * d_hzn[0]);
        h_e[0] = h[0] + dim(pfl[2], fit_tx);
        let (_, fit_rx) = least_squares(pfl, d - 0.9 * d_hzn[1], d_end);
        h_e[1] = h[1] + dim(pfl[np + 2], fit_rx);
    }
    (theta, d_hzn, h_e, delta_h, d)
}

// ── losses ──────────────────────────────────────────────────────────────────────────────────────────────────────────

struct Path {
    theta: [f64; 2],
    d_hzn: [f64; 2],
    h_e: [f64; 2],
    h: [f64; 2],
    z_g: C,
    gamma_e: f64,
    n_s: f64,
    delta_h: f64,
    point_to_point: bool,
}

fn knife_edge(d: f64, f: f64, a_e: f64, theta_los: f64, d_hzn: [f64; 2]) -> f64 {
    let d_ml = d_hzn[0] + d_hzn[1];
    let theta_nlos = d / a_e - theta_los;
    let d_nlos = d - d_ml;
    let v = |dh: f64| 0.0795775 * (f / 47.7) * theta_nlos.powi(2) * dh * d_nlos / (d_nlos + dh);
    fresnel_integral(v(d_hzn[0])) + fresnel_integral(v(d_hzn[1]))
}

fn height_function(x: f64, k: f64) -> f64 {
    if x < 200.0 {
        let w = -k.ln();
        if k < 1e-5 || x * w.powi(3) > 5495.0 {
            if x > 1.0 { 17.372 * x.ln() - 117.0 } else { -117.0 }
        } else {
            2.5e-5 * x.powi(2) / k - 8.686 * w - 15.0
        }
    } else {
        let mut r = 0.05751 * x - 4.343 * x.ln();
        if x < 2000.0 {
            let w = 0.0134 * x * (-0.005 * x).exp();
            r = (1.0 - w) * r + w * (17.372 * x.ln() - 117.0);
        }
        r
    }
}

fn smooth_earth(d: f64, f: f64, a_e: f64, theta_los: f64, p: &Path) -> f64 {
    let theta_nlos = d / a_e - theta_los;
    let d_ml = p.d_hzn[0] + p.d_hzn[1];
    let a = [(d - d_ml) / (d / a_e - theta_los), 0.5 * p.d_hzn[0].powi(2) / p.h_e[0], 0.5 * p.d_hzn[1].powi(2) / p.h_e[1]];
    let d_km = [a[0] * theta_nlos / 1000.0, p.d_hzn[0] / 1000.0, p.d_hzn[1] / 1000.0];
    let mut k = [0.0; 3];
    let mut x = [0.0; 3];
    for i in 0..3 {
        let c_0 = ((4.0 / 3.0) * A_0 / a[i]).powf(THIRD);
        k[i] = 0.017778 * c_0 * f.powf(-THIRD) / p.z_g.abs2().sqrt();
        x[i] = (1.607 - k[i]) * c_0.powi(2) * f.powf(THIRD) * d_km[i];
    }
    x[0] += x[1] + x[2];
    0.05751 * x[0] - 10.0 * x[0].log10() - height_function(x[1], k[1]) - height_function(x[2], k[2]) - 20.0
}

fn diffraction(d: f64, a_e: f64, theta_los: f64, d_sml: f64, f: f64, p: &Path) -> f64 {
    let a_k = knife_edge(d, f, a_e, theta_los, p.d_hzn);
    let a_se = smooth_earth(d, f, a_e, theta_los, p);
    let a_fo = (5.0 * (1.0 + 1e-5 * p.h[0] * p.h[1] * f * sigma_h(terrain_roughness(d_sml, p.delta_h))).log10()).min(15.0);
    let mut q = p.h[0] * p.h[1];
    let qk = p.h_e[0] * p.h_e[1] - q;
    if p.point_to_point { q += 10.0; }
    let d_ml = p.d_hzn[0] + p.d_hzn[1];
    q = ((1.0 + qk / q).sqrt() + (-theta_los * a_e + d_ml) / d) * (terrain_roughness(d, p.delta_h) * f / 47.7).min(6283.2);
    let w = 25.1 / (25.1 + q.sqrt());
    w * a_se + (1.0 - w) * a_k + a_fo
}

fn line_of_sight(d: f64, m_d: f64, a_d0: f64, d_sml: f64, f: f64, p: &Path) -> f64 {
    let s_h = sigma_h(terrain_roughness(d, p.delta_h));
    let wn = f / 47.7;
    let h_sum = p.h_e[0] + p.h_e[1];
    let sin_psi = h_sum / (d.powi(2) + h_sum.powi(2)).sqrt();
    let damp = (-(wn * s_h * sin_psi).min(10.0)).exp();
    let mut r_e = C(sin_psi - p.z_g.0, -p.z_g.1).div(C(sin_psi + p.z_g.0, p.z_g.1));
    r_e = C(r_e.0 * damp, r_e.1 * damp);
    let q = r_e.abs2();
    if q < 0.25 || q < sin_psi {
        let k = (sin_psi / q).sqrt();
        r_e = C(r_e.0 * k, r_e.1 * k);
    }
    let mut delta_phi = wn * 2.0 * p.h_e[0] * p.h_e[1] / d;
    if delta_phi > PI / 2.0 { delta_phi = PI - (PI / 2.0).powi(2) / delta_phi; }
    let rr = C(delta_phi.cos() + r_e.0, -delta_phi.sin() + r_e.1);
    let a_t = -10.0 * rr.abs2().log10();
    let a_d = m_d * d + a_d0;
    let w = 1.0 / (1.0 + f * p.delta_h / d_sml.max(10e3));
    w * a_t + (1.0 - w) * a_d
}

fn h0_curve(j: usize, r: f64) -> f64 {
    const A: [f64; 5] = [25.0, 80.0, 177.0, 395.0, 705.0];
    const B: [f64; 5] = [24.0, 45.0, 68.0, 80.0, 105.0];
    10.0 * (1.0 + A[j] * (1.0 / r).powi(4) + B[j] * (1.0 / r).powi(2)).log10()
}
fn h0_function(r: f64, eta_s: f64) -> f64 {
    let eta = eta_s.max(1.0).min(5.0);
    let i = eta as usize;
    let q = eta - i as f64;
    let base = h0_curve(i - 1, r);
    if q != 0.0 { (1.0 - q) * base + q * h0_curve(i, r) } else { base }
}

fn f_function(td: f64) -> f64 {
    let i = if td <= 10e3 { 0 } else if td <= 70e3 { 1 } else { 2 };
    [133.4, 104.6, 71.8][i] + [0.332e-3, 0.212e-3, 0.157e-3][i] * td + [-10.0, -2.5, 5.0][i] * td.log10()
}

fn troposcatter(d: f64, a_e: f64, f: f64, theta_los: f64, h0: &mut f64, p: &Path) -> f64 {
    let wn = f / 47.7;
    let h_0_value;
    if *h0 > 15.0 {
        h_0_value = *h0;
    } else {
        let mut ad = p.d_hzn[0] - p.d_hzn[1];
        let mut rr = p.h_e[1] / p.h_e[0];
        if ad < 0.0 {
            ad = -ad;
            rr = 1.0 / rr;
        }
        let theta = p.theta[0] + p.theta[1] + d / a_e;
        let r_1 = 2.0 * wn * theta * p.h_e[0];
        let r_2 = 2.0 * wn * theta * p.h_e[1];
        if r_1 < 0.2 && r_2 < 0.2 { return 1001.0; }
        let mut s = (d - ad) / (d + ad);
        let q = (rr / s).max(0.1).min(10.0);
        s = s.max(0.1);
        let h_0_m = (d - ad) * (d + ad) * theta * 0.25 / d;
        let eta_s = (h_0_m / 1.7556e3) * (1.0 + (0.031 - p.n_s * 2.32e-3 + p.n_s.powi(2) * 5.67e-6) * (-(h_0_m / 8.0e3).min(1.7).powi(6)).exp());
        let h_00 = (h0_function(r_1, eta_s) + h0_function(r_2, eta_s)) / 2.0;
        let delta = h_00.min(6.0 * (0.6 - eta_s.max(1.0).log10()) * s.log10() * q.log10());
        let mut v = (h_00 + delta).max(0.0);
        if eta_s < 1.0 {
            let root2 = std::f64::consts::SQRT_2;
            v = eta_s * v + (1.0 - eta_s) * 10.0 * (((1.0 + root2 / r_1) * (1.0 + root2 / r_2)).powi(2) * (r_1 + r_2) / (r_1 + r_2 + 2.0 * root2)).log10();
        }
        if v > 15.0 && *h0 >= 0.0 { v = *h0; }
        h_0_value = v;
    }
    *h0 = h_0_value;
    let th = d / a_e - theta_los;
    f_function(th * d) + 10.0 * (wn * 47.7 * th.powi(4)).log10() - 0.1 * (p.n_s - 301.0) * (-th * d / 40e3).exp() + h_0_value
}

/// reference attenuation below free space at distance `d`
fn longley_rice(f: f64, d: f64, p: &Path) -> Result<f64, String> {
    let a_e = 1.0 / p.gamma_e;
    let d_sml = (2.0 * p.h_e[0] * a_e).sqrt() + (2.0 * p.h_e[1] * a_e).sqrt();
    let d_ml = p.d_hzn[0] + p.d_hzn[1];
    let theta_los = -(p.theta[0] + p.theta[1]).max(-d_ml / a_e);
    if !(150.0..=400.0).contains(&p.n_s) { return Err(format!("surface refractivity at the path's height {} is outside 150–400", p.n_s)); }
    if !(4_000_000.0..=13_333_333.0).contains(&a_e) { return Err(format!("effective earth radius {a_e} m is outside the model's range")); }
    if p.z_g.0 <= p.z_g.1.abs() { return Err("ground impedance is outside the model's range".to_string()); }
    let step = (a_e.powi(2) / f).powf(THIRD);
    let d_3 = d_sml.max(d_ml + 5.0 * step);
    let d_4 = d_3 + 10.0 * step;
    let a_3 = diffraction(d_3, a_e, theta_los, d_sml, f, p);
    let a_4 = diffraction(d_4, a_e, theta_los, d_sml, f, p);
    let m_d = (a_4 - a_3) / (d_4 - d_3);
    let a_d0 = a_3 - m_d * d_3;
    let a_ref = if d < d_sml {
        let a_sml = d_sml * m_d + a_d0;
        let mut d_0 = 0.04 * f * p.h_e[0] * p.h_e[1];
        let d_1 = if a_d0 >= 0.0 {
            d_0 = d_0.min(0.5 * d_ml);
            d_0 + 0.25 * (d_ml - d_0)
        } else {
            (-a_d0 / m_d).max(0.25 * d_ml)
        };
        let a_1 = line_of_sight(d_1, m_d, a_d0, d_sml, f, p);
        let (mut flag, mut k_1, mut k_2) = (false, 0.0, 0.0);
        if d_0 < d_1 {
            let a_0 = line_of_sight(d_0, m_d, a_d0, d_sml, f, p);
            let q = (d_sml / d_0).ln();
            k_2 = (((d_sml - d_0) * (a_1 - a_0) - (d_1 - d_0) * (a_sml - a_0)) / ((d_sml - d_0) * (d_1 / d_0).ln() - (d_1 - d_0) * q)).max(0.0);
            flag = a_d0 > 0.0 || k_2 > 0.0;
            if flag {
                k_1 = (a_sml - a_0 - k_2 * q) / (d_sml - d_0);
                if k_1 < 0.0 {
                    k_1 = 0.0;
                    k_2 = dim(a_sml, a_0) / q;
                    if k_2 == 0.0 { k_1 = m_d; }
                }
            }
        }
        if !flag {
            k_1 = dim(a_sml, a_1) / (d_sml - d_1);
            k_2 = 0.0;
            if k_1 == 0.0 { k_1 = m_d; }
        }
        a_sml - k_1 * d_sml - k_2 * d_sml.ln() + k_1 * d + k_2 * d.ln()
    } else {
        let d_5 = d_ml + 200e3;
        let d_6 = d_ml + 400e3;
        let mut h0 = -1.0;
        let a_6 = troposcatter(d_6, a_e, f, theta_los, &mut h0, p);
        let a_5 = troposcatter(d_5, a_e, f, theta_los, &mut h0, p);
        let (m_s, a_s0, d_x) = if a_5 < 1000.0 {
            let m_s = (a_6 - a_5) / 200e3;
            let d_x = d_sml.max(d_ml + 1.088 * step * f.ln()).max((a_5 - a_d0 - m_s * d_5) / (m_d - m_s));
            (m_s, (m_d - m_s) * d_x + a_d0, d_x)
        } else {
            (m_d, a_d0, 10e6)
        };
        if d > d_x { m_s * d + a_s0 } else { m_d * d + a_d0 }
    };
    Ok(a_ref.max(0.0))
}

// ── time / location / situation variability ─────────────────────────────────────────────────────────────────────────

fn curve(c1: f64, c2: f64, x1: f64, x2: f64, x3: f64, d_e: f64) -> f64 {
    (c1 + c2 / (1.0 + ((d_e - x2) / x3).powi(2))) * (d_e / x1).powi(2) / (1.0 + (d_e / x1).powi(2))
}

fn variability(r: &Radio, h_e: [f64; 2], delta_h: f64, d: f64, a_ref: f64) -> f64 {
    const ALL_YEAR: [[f64; 7]; 5] = [
        [-9.67, -0.62, 1.26, -9.21, -0.62, -0.39, 3.15],
        [12.7, 9.19, 15.5, 9.05, 9.19, 2.86, 857.9],
        [144.9e3, 228.9e3, 262.6e3, 84.1e3, 228.9e3, 141.7e3, 2222.0e3],
        [190.3e3, 205.2e3, 185.2e3, 101.1e3, 205.2e3, 315.9e3, 164.8e3],
        [133.8e3, 143.6e3, 99.8e3, 98.6e3, 143.6e3, 167.4e3, 116.3e3],
    ];
    const BSM1: [f64; 7] = [2.13, 2.66, 6.11, 1.98, 2.68, 6.86, 8.51];
    const BSM2: [f64; 7] = [159.5, 7.67, 6.65, 13.11, 7.16, 10.38, 169.8];
    const XSM1: [f64; 7] = [762.2e3, 100.4e3, 138.2e3, 139.1e3, 93.7e3, 187.8e3, 609.8e3];
    const XSM2: [f64; 7] = [123.6e3, 172.5e3, 242.2e3, 132.7e3, 186.8e3, 169.6e3, 119.9e3];
    const XSM3: [f64; 7] = [94.5e3, 136.4e3, 178.6e3, 193.5e3, 133.5e3, 108.9e3, 106.6e3];
    const BSP1: [f64; 7] = [2.11, 6.87, 10.08, 3.68, 4.75, 8.58, 8.43];
    const BSP2: [f64; 7] = [102.3, 15.53, 9.60, 159.3, 8.12, 13.97, 8.19];
    const XSP1: [f64; 7] = [636.9e3, 138.7e3, 165.3e3, 464.4e3, 93.2e3, 216.0e3, 136.2e3];
    const XSP2: [f64; 7] = [134.8e3, 143.7e3, 225.7e3, 93.1e3, 135.9e3, 152.0e3, 188.5e3];
    const XSP3: [f64; 7] = [95.6e3, 98.6e3, 129.7e3, 94.2e3, 113.4e3, 122.7e3, 122.9e3];
    const C_D: [f64; 7] = [1.224, 0.801, 1.380, 1.000, 1.224, 1.518, 1.518];
    const Z_D: [f64; 7] = [1.282, 2.161, 1.282, 20.0, 1.282, 1.282, 1.282];
    const BFM1: [f64; 7] = [1.0, 1.0, 1.0, 1.0, 0.92, 1.0, 1.0];
    const BFM2: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0];
    const BFM3: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 1.77, 0.0, 0.0];
    const BFP1: [f64; 7] = [1.0, 0.93, 1.0, 0.93, 0.93, 1.0, 1.0];
    const BFP2: [f64; 7] = [0.0, 0.31, 0.0, 0.19, 0.31, 0.0, 0.0];
    const BFP3: [f64; 7] = [0.0, 2.00, 0.0, 1.79, 2.00, 0.0, 0.0];
    let (mut z_t, mut z_l) = (iccdf(r.time / 100.0), iccdf(r.location / 100.0));
    let z_s = iccdf(r.situation / 100.0);
    let c = r.climate - 1;
    let wn = r.f_mhz / 47.7;
    let d_ex = (2.0 * A_9000 * h_e[0]).sqrt() + (2.0 * A_9000 * h_e[1]).sqrt() + (575.7e12 / wn).powf(THIRD);
    let d_e = if d < d_ex { 130e3 * d / d_ex } else { 130e3 + d - d_ex };
    let mut mode = r.mdvar;
    let plus20 = mode >= 20;
    if plus20 { mode -= 20; }
    let sigma_s = if plus20 { 0.0 } else { 5.0 + 3.0 * (-d_e / 100e3).exp() };
    let plus10 = mode >= 10;
    if plus10 { mode -= 10; }
    let v_med = curve(ALL_YEAR[0][c], ALL_YEAR[1][c], ALL_YEAR[2][c], ALL_YEAR[3][c], ALL_YEAR[4][c], d_e);
    match mode {
        0 => { z_t = z_s; z_l = z_s; }
        1 => z_l = z_s,
        2 => z_l = z_t,
        _ => {}
    }
    let sigma_l = if plus10 {
        0.0
    } else {
        let dh = terrain_roughness(d, delta_h);
        10.0 * wn * dh / (wn * dh + 13.0)
    };
    let y_l = sigma_l * z_l;
    let q = (0.133 * wn).ln();
    let g_minus = BFM1[c] + BFM2[c] / ((BFM3[c] * q).powi(2) + 1.0);
    let g_plus = BFP1[c] + BFP2[c] / ((BFP3[c] * q).powi(2) + 1.0);
    let s_t_minus = curve(BSM1[c], BSM2[c], XSM1[c], XSM2[c], XSM3[c], d_e) * g_minus;
    let s_t_plus = curve(BSP1[c], BSP2[c], XSP1[c], XSP2[c], XSP3[c], d_e) * g_plus;
    let s_td = C_D[c] * s_t_plus;
    let tgtd = (s_t_plus - s_td) * Z_D[c];
    let sigma_t = if z_t < 0.0 { s_t_minus } else if z_t <= Z_D[c] { s_t_plus } else { s_td + tgtd / z_t };
    let y_t = sigma_t * z_t;
    let y_s_temp = sigma_s.powi(2) + y_t.powi(2) / (7.8 + z_s.powi(2)) + y_l.powi(2) / (24.0 + z_s.powi(2));
    let (y_r, y_s) = match mode {
        0 => (0.0, (sigma_t.powi(2) + sigma_l.powi(2) + y_s_temp).sqrt() * z_s),
        1 => (y_t, (sigma_l.powi(2) + y_s_temp).sqrt() * z_s),
        2 => ((sigma_t.powi(2) + sigma_l.powi(2)).sqrt() * z_t, y_s_temp.sqrt() * z_s),
        _ => (y_t + y_l, y_s_temp.sqrt() * z_s),
    };
    let result = a_ref - v_med - y_r - y_s;
    if result < 0.0 { result * (29.0 - result) / (29.0 - 10.0 * result) } else { result }
}

/// Basic transmission loss (dB) over a terrain profile `pfl` (intervals, spacing m, elevations m).
pub fn point_to_point(r: &Radio, pfl: &[f64]) -> Result<f64, String> {
    validate(r)?;
    let np = *pfl.first().ok_or("the terrain profile is empty")? as usize;
    if np < 2 || pfl.len() < np + 3 || !(pfl[1] > 0.0) { return Err("the terrain profile needs its interval count, spacing and every elevation".to_string()); }
    let p10 = (0.1 * np as f64) as usize;
    let h_sys = (p10..=np - p10).map(|i| pfl[i + 2]).sum::<f64>() / (np - 2 * p10 + 1) as f64;
    let (z_g, gamma_e, n_s) = initialize_point_to_point(r.f_mhz, h_sys, r.n_0, r.vertical, r.epsilon, r.sigma);
    let h = [r.h_tx_m, r.h_rx_m];
    let (theta, d_hzn, h_e, delta_h, d) = quick_pfl(pfl, gamma_e, h);
    let path = Path { theta, d_hzn, h_e, h, z_g, gamma_e, n_s, delta_h, point_to_point: true };
    let a_ref = longley_rice(r.f_mhz, d, &path)?;
    Ok(variability(r, h_e, delta_h, d, a_ref) + free_space_loss(d, r.f_mhz))
}

/// Basic transmission loss (dB) with no profile: a distance and the terrain's irregularity `delta_h_m`. Siting: 0 random, 1 careful, 2 very careful.
pub fn area(r: &Radio, siting: [u32; 2], d_km: f64, delta_h_m: f64) -> Result<f64, String> {
    validate(r)?;
    if !(d_km > 0.0) || !(delta_h_m >= 0.0) || siting.iter().any(|s| *s > 2) { return Err("area mode needs a positive distance, a non-negative terrain irregularity and siting 0-2".to_string()); }
    let (z_g, gamma_e, n_s) = initialize_point_to_point(r.f_mhz, 0.0, r.n_0, r.vertical, r.epsilon, r.sigma);
    let h = [r.h_tx_m, r.h_rx_m];
    let (h_e, d_hzn, theta) = initialize_area(siting, gamma_e, delta_h_m, h);
    let path = Path { theta, d_hzn, h_e, h, z_g, gamma_e, n_s, delta_h: delta_h_m, point_to_point: false };
    let d = d_km * 1000.0;
    let a_ref = longley_rice(r.f_mhz, d, &path)?;
    Ok(free_space_loss(d, r.f_mhz) + variability(r, h_e, delta_h_m, d, a_ref))
}

#[cfg(test)]
mod reference_tests {
    use super::*;
    fn rows(csv: &str) -> Vec<Vec<f64>> {
        csv.lines().filter_map(|l| l.split(',').map(str::trim).filter(|v| !v.is_empty()).map(|v| v.parse::<f64>().ok()).collect::<Option<Vec<_>>>()).filter(|r| !r.is_empty()).collect()
    }

    #[test]
    fn point_to_point_matches_ntias_cases() {
        let cases = rows(include_str!("testdata/itm_p2p.csv"));
        let profiles = rows(include_str!("testdata/itm_pfls.csv"));
        assert_eq!(cases.len(), profiles.len());
        for (c, pfl) in cases.iter().zip(&profiles) {
            let r = Radio { h_tx_m: c[0], h_rx_m: c[1], epsilon: c[2], sigma: c[3], n_0: c[4], f_mhz: c[5], vertical: c[6] == 1.0, climate: c[7] as usize, time: c[8], location: c[9], situation: c[10], mdvar: c[11] as u32 };
            let got = point_to_point(&r, pfl).unwrap();
            assert!((got - c[12]).abs() < 0.02, "got {got}, NTIA {}", c[12]);
        }
    }

    #[test]
    fn area_mode_matches_ntias_cases() {
        let cases = rows(include_str!("testdata/itm_area.csv"));
        assert_eq!(cases.len(), 5);
        for c in &cases {
            let r = Radio { h_tx_m: c[0], h_rx_m: c[1], mdvar: c[3] as u32, epsilon: c[7], sigma: c[8], n_0: c[9], f_mhz: c[10], vertical: c[11] == 1.0, climate: c[12] as usize, time: c[13], location: c[14], situation: c[15] };
            let got = area(&r, [c[5] as u32, c[6] as u32], c[4], c[2]).unwrap();
            assert!((got - c[16]).abs() < 0.06, "got {got}, NTIA {}", c[16]);
        }
    }
}
