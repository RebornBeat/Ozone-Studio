//! Curves and swept / spline surfaces for the native STEP volume (2026-12-13): lines, ellipses, rational B-splines, surfaces of
//! linear extrusion and of revolution. A boundary point's (u, v) is found by Gauss-Newton from the point before it.

use std::f64::consts::TAU;

use super::solid::{Frame, P};

fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: P, b: P) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: P, b: P) -> P { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn dist(a: P, b: P) -> f64 { dot(sub(a, b), sub(a, b)).sqrt() }

/// The non-zero B-spline basis values at `t` and the index of the first of them.
fn basis(degree: usize, knots: &[f64], n: usize, t: f64) -> (usize, Vec<f64>) {
    let mut span = degree;
    while span + 1 < n && knots[span + 1] <= t { span += 1; }
    let mut b = vec![1.0];
    for d in 1..=degree {
        let mut next = vec![0.0; d + 1];
        for (r, value) in b.iter().enumerate() {
            let (lo, hi) = (knots[span + 1 + r - d], knots[span + 1 + r]);
            let w = if hi > lo { (t - lo) / (hi - lo) } else { 0.0 };
            next[r] += value * (1.0 - w);
            next[r + 1] += value * w;
        }
        b = next;
    }
    (span - degree, b)
}

#[derive(Debug, Clone)]
pub enum Curve {
    Line { o: P, d: P },
    /// ellipse (circle when a == b): parameter is the angle
    Conic { f: Frame, a: f64, b: f64 },
    Spline { degree: usize, ctrl: Vec<P>, weights: Vec<f64>, knots: Vec<f64> },
}

impl Curve {
    pub fn domain(&self) -> (f64, f64) {
        match self {
            Curve::Line { .. } => (f64::NEG_INFINITY, f64::INFINITY),
            Curve::Conic { .. } => (0.0, TAU),
            Curve::Spline { degree, ctrl, knots, .. } => (knots[*degree], knots[ctrl.len()]),
        }
    }
    pub fn period(&self) -> Option<f64> {
        let (lo, hi) = self.domain();
        match self {
            Curve::Line { .. } => None,
            Curve::Conic { .. } => Some(TAU),
            Curve::Spline { .. } => (dist(self.at(lo), self.at(hi)) < 1e-6).then_some(hi - lo),
        }
    }
    pub fn at(&self, t: f64) -> P {
        match self {
            Curve::Line { o, d } => [0, 1, 2].map(|i| o[i] + t * d[i]),
            Curve::Conic { f, a, b } => [0, 1, 2].map(|i| f.o[i] + a * t.cos() * f.x[i] + b * t.sin() * f.y[i]),
            Curve::Spline { degree, ctrl, weights, knots } => {
                let (lo, hi) = (knots[*degree], knots[ctrl.len()]);
                let (first, b) = basis(*degree, knots, ctrl.len(), t.clamp(lo, hi));
                let (mut p, mut w) = ([0.0; 3], 0.0);
                for (i, v) in b.iter().enumerate() {
                    let q = v * weights[first + i];
                    for k in 0..3 { p[k] += q * ctrl[first + i][k]; }
                    w += q;
                }
                p.map(|x| x / w)
            }
        }
    }
    /// a parameter brought back into the domain of a closed curve
    pub fn wrap(&self, t: f64) -> f64 {
        match self.period() {
            Some(p) => { let lo = self.domain().0; lo + (t - lo).rem_euclid(p) }
            None => { let (lo, hi) = self.domain(); t.max(lo).min(hi) }
        }
    }
    /// parameter of the curve's point nearest `p`
    pub fn project(&self, p: P) -> f64 {
        if let Curve::Line { o, d } = self { return dot(sub(p, *o), *d) / dot(*d, *d); }
        let (lo, hi) = self.domain();
        let mut t = (0..=200).map(|i| lo + (hi - lo) * i as f64 / 200.0).min_by(|a, b| dist(self.at(*a), p).total_cmp(&dist(self.at(*b), p))).unwrap_or(lo);
        let h = (hi - lo) * 1e-6;
        for _ in 0..30 {
            let (a, b) = (self.wrap(t - h), self.wrap(t + h));
            let d = sub(self.at(t + h), self.at(t - h)).map(|x| x / (2.0 * h));
            let d = if self.period().is_none() { sub(self.at(b), self.at(a)).map(|x| x / (b - a)) } else { d };
            let step = dot(sub(self.at(self.wrap(t)), p), d) / dot(d, d).max(1e-30);
            t = self.wrap(t - step);
            if step.abs() < h { break; }
        }
        t
    }
    /// points from `a` to `b` along the curve (`with`: in the parameter's direction); the same point twice is the whole closed curve
    pub fn between(&self, a: P, b: P, with: bool) -> Vec<P> {
        let (from, mut to) = (self.project(a), self.project(b));
        if let Some(p) = self.period() {
            let mut sweep = if with { (to - from).rem_euclid(p) } else { -(from - to).rem_euclid(p) };
            if sweep.abs() < p * 1e-7 { sweep = if with { p } else { -p }; }
            to = from + sweep;
        }
        (0..=180).map(|i| { let t = from + (to - from) * i as f64 / 180.0; self.at(if self.period().is_some() { self.wrap(t) } else { t }) }).collect()
    }
}

#[derive(Debug, Clone)]
pub enum Free {
    /// control[i][j]: i along u, j along v
    Spline { du: usize, dv: usize, control: Vec<Vec<P>>, weights: Vec<Vec<f64>>, ku: Vec<f64>, kv: Vec<f64> },
    Extrusion { profile: Curve, dir: P },
    Revolution { profile: Curve, origin: P, axis: P },
}

impl Free {
    pub fn periods(&self) -> (Option<f64>, Option<f64>) {
        match self {
            Free::Spline { du, dv, control, ku, kv, .. } => {
                let (nu, nv) = (control.len(), control[0].len());
                let (u0, u1, v0, v1) = (ku[*du], ku[nu], kv[*dv], kv[nv]);
                let closed = |a: (f64, f64), b: (f64, f64)| dist(self.point(a.0, a.1), self.point(b.0, b.1)) < 1e-6;
                let at = |k: f64, lo: f64, hi: f64| lo + (hi - lo) * k;
                let cu = [0.13, 0.57, 0.91].iter().all(|&k| closed((u0, at(k, v0, v1)), (u1, at(k, v0, v1))));
                let cv = [0.13, 0.57, 0.91].iter().all(|&k| closed((at(k, u0, u1), v0), (at(k, u0, u1), v1)));
                (cu.then_some(u1 - u0), cv.then_some(v1 - v0))
            }
            Free::Extrusion { profile, .. } => (profile.period(), None),
            Free::Revolution { profile, .. } => (Some(TAU), profile.period()),
        }
    }
    pub fn domain(&self) -> ((f64, f64), (f64, f64)) {
        match self {
            Free::Spline { du, dv, control, ku, kv, .. } => ((ku[*du], ku[control.len()]), (kv[*dv], kv[control[0].len()])),
            Free::Extrusion { profile, .. } => (profile.domain(), (f64::NEG_INFINITY, f64::INFINITY)),
            Free::Revolution { profile, .. } => ((0.0, TAU), profile.domain()),
        }
    }
    /// where the integrand is not smooth: quadrature is split there
    pub fn breaks_v(&self) -> Vec<f64> {
        match self {
            Free::Spline { kv, .. } => kv.clone(),
            Free::Revolution { profile: Curve::Spline { knots, .. }, .. } => knots.clone(),
            _ => Vec::new(),
        }
    }
    pub fn breaks_u(&self) -> Vec<f64> {
        match self {
            Free::Spline { ku, .. } => ku.clone(),
            Free::Extrusion { profile: Curve::Spline { knots, .. }, .. } => knots.clone(),
            _ => Vec::new(),
        }
    }
    pub fn point(&self, u: f64, v: f64) -> P {
        match self {
            Free::Spline { du, dv, control, weights, ku, kv } => {
                let (i0, bu) = basis(*du, ku, control.len(), u);
                let (j0, bv) = basis(*dv, kv, control[0].len(), v);
                let (mut p, mut w) = ([0.0; 3], 0.0);
                for (i, a) in bu.iter().enumerate() {
                    for (j, b) in bv.iter().enumerate() {
                        let q = a * b * weights[i0 + i][j0 + j];
                        for k in 0..3 { p[k] += q * control[i0 + i][j0 + j][k]; }
                        w += q;
                    }
                }
                p.map(|x| x / w)
            }
            Free::Extrusion { profile, dir } => { let c = profile.at(u); [0, 1, 2].map(|i| c[i] + v * dir[i]) }
            Free::Revolution { profile, origin, axis } => {
                // Rodrigues about the axis
                let q = sub(profile.at(v), *origin);
                let (s, c) = u.sin_cos();
                let (x, d) = (cross(*axis, q), dot(*axis, q));
                [0, 1, 2].map(|i| origin[i] + q[i] * c + x[i] * s + axis[i] * d * (1.0 - c))
            }
        }
    }
    /// parameters brought into the domain: wrapped where closed, held at the edge where not
    fn inside(&self, u: f64, v: f64) -> (f64, f64) {
        let ((u0, u1), (v0, v1)) = self.domain();
        let (pu, pv) = self.periods();
        let fit = |x: f64, lo: f64, hi: f64, p: Option<f64>| match p { Some(p) => lo + (x - lo).rem_euclid(p), None => x.max(lo).min(hi) };
        (fit(u, u0, u1, pu), fit(v, v0, v1, pv))
    }
    /// point and both tangents
    pub fn at(&self, u: f64, v: f64) -> (P, P, P) {
        let (u, v) = self.inside(u, v);
        let ((u0, u1), (v0, v1)) = self.domain();
        let h = 1e-6;
        let (ua, ub) = ((u - h).max(u0), (u + h).min(u1));
        let (va, vb) = ((v - h).max(v0), (v + h).min(v1));
        let ru = sub(self.point(ub, v), self.point(ua, v)).map(|x| x / (ub - ua));
        let rv = sub(self.point(u, vb), self.point(u, va)).map(|x| x / (vb - va));
        (self.point(u, v), ru, rv)
    }
    /// a starting guess: the nearest of a grid (open directions without bounds start from the profile's projection)
    pub fn guess(&self, p: P) -> (f64, f64) {
        let ((u0, u1), (v0, v1)) = self.domain();
        match self {
            Free::Extrusion { profile, dir } => {
                let flat = |q: P| { let t = dot(q, *dir) / dot(*dir, *dir); [0, 1, 2].map(|i| q[i] - t * dir[i]) };
                let (lo, hi) = if u0.is_finite() { (u0, u1) } else { let t = profile.project(p); (t - 1.0, t + 1.0) };
                let u = (0..=100).map(|i| lo + (hi - lo) * i as f64 / 100.0).min_by(|a, b| dist(flat(profile.at(*a)), flat(p)).total_cmp(&dist(flat(profile.at(*b)), flat(p)))).unwrap_or(lo);
                (u, dot(sub(p, profile.at(u)), *dir) / dot(*dir, *dir))
            }
            _ => {
                let (v0, v1) = if v0.is_finite() { (v0, v1) } else {
                    let Free::Revolution { profile, origin, axis } = self else { return (u0, 0.0) };
                    // an unbounded profile (a line): look around the height the point is at
                    let h = dot(sub(p, *origin), *axis);
                    let t = profile.project([0, 1, 2].map(|i| origin[i] + h * axis[i]));
                    (t - 2.0 * (dist(p, *origin) + 1.0), t + 2.0 * (dist(p, *origin) + 1.0))
                };
                let mut best = (f64::INFINITY, u0, v0);
                for i in 0..=36 {
                    for j in 0..=36 {
                        let (u, v) = (u0 + (u1 - u0) * i as f64 / 36.0, v0 + (v1 - v0) * j as f64 / 36.0);
                        let d = dist(self.point(u, v), p);
                        if d < best.0 { best = (d, u, v); }
                    }
                }
                (best.1, best.2)
            }
        }
    }
    /// (u, v) of the surface point at `p`, continuing from `near` (closed directions stay unwrapped)
    pub fn invert(&self, p: P, near: (f64, f64)) -> Result<(f64, f64), String> {
        let (pu, pv) = self.periods();
        let ((u0, u1), (v0, v1)) = self.domain();
        let (mut u, mut v) = near;
        for _ in 0..40 {
            let (r, ru, rv) = self.at(u, v);
            let e = sub(r, p);
            let (a, b, c, x, y) = (dot(ru, ru), dot(ru, rv), dot(rv, rv), dot(ru, e), dot(rv, e));
            let det = a * c - b * b;
            let (du, dv) = if det.abs() > 1e-12 * (a * c).max(1e-30) { ((b * y - c * x) / det, (b * x - a * y) / det) } else if a >= c { (-x / a.max(1e-30), 0.0) } else { (0.0, -y / c.max(1e-30)) };
            u += du;
            v += dv;
            if pu.is_none() { u = u.max(u0).min(u1); }
            if pv.is_none() { v = v.max(v0).min(v1); }
            if du.abs() < 1e-10 && dv.abs() < 1e-10 { break; }
        }
        let off = dist(self.at(u, v).0, p);
        if off > 0.01 { return Err(format!("a boundary point is {off:.3} mm off its surface")); }
        Ok((u, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::solid::{arc, volume, Face, Loop, Surface};
    use std::f64::consts::PI;

    fn frame(z: f64) -> Frame { Frame::new([0.0, 0.0, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap() }
    fn ring(z: f64, ccw: bool) -> Loop {
        let mut p = arc(&frame(z), 2.0, [2.0, 0.0, z], [2.0, 0.0, z]);
        p.pop();
        if !ccw { p.reverse(); p.rotate_right(1); }
        p
    }
    /// radius 2, height 5 with the given side surface
    fn cylinder(side: Free) -> f64 {
        let side = Face { surface: Surface::Free(std::rc::Rc::new(side)), loops: vec![ring(0.0, true), ring(5.0, false)], reversed: false };
        let disc = |z: f64, up: bool| Face { surface: Surface::Plane(frame(z)), loops: vec![ring(z, up)], reversed: !up };
        volume(&[side, disc(0.0, false), disc(5.0, true)]).unwrap()
    }

    #[test]
    fn the_same_cylinder_as_extrusion_revolution_and_rational_spline() {
        let want = 20.0 * PI;
        let close = |v: f64| assert!((v - want).abs() < 1e-4 * want, "{v} vs {want}");
        close(cylinder(Free::Extrusion { profile: Curve::Conic { f: frame(0.0), a: 2.0, b: 2.0 }, dir: [0.0, 0.0, 1.0] }));
        close(cylinder(Free::Revolution { profile: Curve::Line { o: [2.0, 0.0, 0.0], d: [0.0, 0.0, 1.0] }, origin: [0.0; 3], axis: [0.0, 0.0, 1.0] }));
        // the nine-point rational circle, swept straight
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let xy = [[2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [-2.0, 2.0], [-2.0, 0.0], [-2.0, -2.0], [0.0, -2.0], [2.0, -2.0], [2.0, 0.0]];
        let control = xy.iter().map(|p| vec![[p[0], p[1], 0.0], [p[0], p[1], 5.0]]).collect();
        let weights = (0..9).map(|i| { let q = if i % 2 == 1 { w } else { 1.0 }; vec![q, q] }).collect();
        let ku = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
        close(cylinder(Free::Spline { du: 2, dv: 1, control, weights, ku, kv: vec![0.0, 0.0, 1.0, 1.0] }));
    }

    #[test]
    fn a_curve_is_cut_between_two_of_its_points() {
        let c = Curve::Conic { f: frame(0.0), a: 3.0, b: 1.0 };
        let half = c.between([3.0, 0.0, 0.0], [-3.0, 0.0, 0.0], true);
        assert!(half[90][1] > 0.99 && c.between([3.0, 0.0, 0.0], [-3.0, 0.0, 0.0], false)[90][1] < -0.99);
    }
}
