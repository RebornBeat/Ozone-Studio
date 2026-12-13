//! Native solid volume of a STEP B-rep (2026-12-13). Divergence theorem, V = Σ faces ∫∫ F du dv with F = ⅓ r·(∂r/∂u × ∂r/∂v),
//! turned into line integrals along each face's own trimming loops (Green), so partial and holed faces need no triangulation:
//!   ∫∫_D F du dv = −∮ H du,  H(u,v) = ∫ F dv        (or ∮ G dv, G = ∫ F du, when a torus face wraps in v)
//! A STEP loop runs counter-clockwise about the face's outward normal, so the sign comes out right without further care; only a
//! sphere cap needs the face's sense, to know which pole it holds. Planes, cylinders, cones, spheres and tori; edges that are lines
//! or circles. Anything else is named and gives no value.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use super::freeform::{Curve, Free};
use super::step::{Ent, Val};
use std::rc::Rc;

pub type P = [f64; 3];

#[derive(Debug, Clone, Copy)]
pub struct Frame { pub o: P, pub x: P, pub y: P, pub z: P }

fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: P, b: P) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: P, b: P) -> P { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn comb(o: P, a: f64, x: P, b: f64, y: P, c: f64, z: P) -> P { [0, 1, 2].map(|i| o[i] + a * x[i] + b * y[i] + c * z[i]) }
fn unit(a: P) -> Option<P> { let n = dot(a, a).sqrt(); (n > 1e-12).then(|| a.map(|v| v / n)) }

impl Frame {
    pub fn new(o: P, axis: P, reference: P) -> Option<Frame> {
        let z = unit(axis)?;
        let d = dot(reference, z);
        let x = unit(sub(reference, z.map(|v| v * d)))?;
        Some(Frame { o, x, y: cross(z, x), z })
    }
    fn local(&self, p: P) -> P { let q = sub(p, self.o); [dot(q, self.x), dot(q, self.y), dot(q, self.z)] }
}

#[derive(Debug, Clone)]
pub enum Surface {
    Plane(Frame),
    Cylinder(Frame, f64),
    /// radius at the origin, semi-angle
    Cone(Frame, f64, f64),
    Sphere(Frame, f64),
    /// major radius, minor radius
    Torus(Frame, f64, f64),
    /// spline, extrusion or revolution (freeform.rs)
    Free(Rc<Free>),
}

impl Surface {
    fn frame(&self) -> &Frame {
        match self {
            Surface::Plane(f) | Surface::Cylinder(f, _) | Surface::Cone(f, _, _) | Surface::Sphere(f, _) | Surface::Torus(f, _, _) => f,
            Surface::Free(_) => unreachable!("free surfaces are handled before a frame is asked for"),
        }
    }

    /// point and both tangents
    fn at(&self, u: f64, v: f64) -> (P, P, P) {
        if let Surface::Free(s) = self { return s.at(u, v); }
        let f = self.frame();
        let (s, c) = u.sin_cos();
        let radial = [0, 1, 2].map(|i| c * f.x[i] + s * f.y[i]);
        let turn = [0, 1, 2].map(|i| -s * f.x[i] + c * f.y[i]);
        let round = |rho: f64, h: f64| comb(f.o, rho, radial, 0.0, f.y, h, f.z);
        match *self {
            Surface::Free(_) => unreachable!(),
            Surface::Plane(_) => (comb(f.o, u, f.x, v, f.y, 0.0, f.z), f.x, f.y),
            Surface::Cylinder(_, r) => (round(r, v), turn.map(|t| t * r), f.z),
            Surface::Cone(_, r, a) => {
                let rho = r + v * a.tan();
                (round(rho, v), turn.map(|t| t * rho), [0, 1, 2].map(|i| a.tan() * radial[i] + f.z[i]))
            }
            Surface::Sphere(_, r) => {
                let (sv, cv) = v.sin_cos();
                (round(r * cv, r * sv), turn.map(|t| t * r * cv), [0, 1, 2].map(|i| r * (-sv * radial[i] + cv * f.z[i])))
            }
            Surface::Torus(_, big, small) => {
                let (sv, cv) = v.sin_cos();
                (round(big + small * cv, small * sv), turn.map(|t| t * (big + small * cv)), [0, 1, 2].map(|i| small * (-sv * radial[i] + cv * f.z[i])))
            }
        }
    }

    /// (u, v) of a point on the surface; u is None on an axis (pole, apex)
    fn uv(&self, p: P) -> (Option<f64>, f64) {
        let [x, y, z] = self.frame().local(p);
        let rho = (x * x + y * y).sqrt();
        let u = (rho > 1e-9).then(|| y.atan2(x));
        match *self {
            Surface::Free(_) => unreachable!(),
            Surface::Plane(_) => (Some(x), y),
            Surface::Cylinder(..) | Surface::Cone(..) => (u, z),
            Surface::Sphere(_, r) => (u, (z / r).clamp(-1.0, 1.0).asin()),
            // A spindle torus (tube wider than the ring) passes through its axis: there the signed radius `big + small·cos v` is
            // negative, the point's azimuth is half a turn from u. Take whichever reading puts the point on the tube.
            Surface::Torus(_, big, small) => {
                let off = |signed: f64| ((signed - big).hypot(z) - small).abs();
                match u {
                    Some(u) if off(-rho) < off(rho) => (Some(u + PI), z.atan2(-rho - big)),
                    _ => (u, z.atan2(rho - big)),
                }
            }
        }
    }

    fn periods(&self) -> (Option<f64>, Option<f64>) {
        match self {
            Surface::Plane(_) => (None, None),
            Surface::Torus(..) => (Some(TAU), Some(TAU)),
            Surface::Free(s) => s.periods(),
            _ => (Some(TAU), None),
        }
    }

    fn breaks(&self, along_u: bool) -> Vec<f64> {
        match self { Surface::Free(s) => if along_u { s.breaks_u() } else { s.breaks_v() }, _ => Vec::new() }
    }

    /// Every property's surface integrand: the first seven are fluxes of the outward normal (volume, ∫x dV, ∫x² dV per axis), the
    /// last four are over the area itself.
    fn integrand(&self, u: f64, v: f64) -> Sums {
        let (r, ru, rv) = self.at(u, v);
        let n = cross(ru, rv);
        let a = dot(n, n).sqrt();
        [dot(r, n) / 3.0, r[0] * r[0] * n[0] / 2.0, r[1] * r[1] * n[1] / 2.0, r[2] * r[2] * n[2] / 2.0, r[0].powi(3) * n[0] / 3.0, r[1].powi(3) * n[1] / 3.0, r[2].powi(3) * n[2] / 3.0, a, r[0] * a, r[1] * a, r[2] * a]
    }
}

pub type Sums = [f64; 11];
const ZERO: Sums = [0.0; 11];
fn add(a: Sums, b: Sums, k: f64) -> Sums { std::array::from_fn(|i| a[i] + k * b[i]) }

/// 8-point Gauss-Legendre over [a, b], in 4 pieces
fn integrate(a: f64, b: f64, f: impl Fn(f64) -> Sums) -> Sums {
    const X: [f64; 4] = [0.1834346424956498, 0.5255324099163290, 0.7966664774136267, 0.9602898564975363];
    const W: [f64; 4] = [0.3626837833783620, 0.3137066458778873, 0.2223810344533745, 0.1012285362903763];
    let h = (b - a) / 4.0;
    let mut out = ZERO;
    for k in 0..4 {
        let (mid, half) = (a + h * (k as f64 + 0.5), h / 2.0);
        for i in 0..4 {
            out = add(out, f(mid + half * X[i]), W[i] * half);
            out = add(out, f(mid - half * X[i]), W[i] * half);
        }
    }
    out
}

/// `integrate`, split at the places the surface is not smooth
fn integrate_split(a: f64, b: f64, breaks: &[f64], f: impl Fn(f64) -> Sums) -> Sums {
    let (lo, hi) = (a.min(b), a.max(b));
    let mut cuts: Vec<f64> = breaks.iter().copied().filter(|x| *x > lo && *x < hi).collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let pts: Vec<f64> = std::iter::once(lo).chain(cuts).chain([hi]).collect();
    let sum = pts.windows(2).fold(ZERO, |acc, w| add(acc, integrate(w[0], w[1], &f), 1.0));
    if a <= b { sum } else { add(ZERO, sum, -1.0) }
}

/// One trimming loop as points in order along it (closed: the last joins the first).
pub type Loop = Vec<P>;

pub struct Face {
    pub surface: Surface,
    pub loops: Vec<Loop>,
    /// the face's outward normal is the surface's normal reversed
    pub reversed: bool,
}

/// Unwrapped (u, v) along a loop, and how many times it goes round in u and in v.
fn unwrap(s: &Surface, pts: &[P]) -> Result<(Vec<(f64, f64)>, i32, i32), String> {
    let (pu, pv) = s.periods();
    let closed: Vec<P> = pts.iter().chain(pts.first()).copied().collect();
    let out: Vec<(f64, f64)> = if let Surface::Free(free) = s {
        let mut near = closed.first().map_or((0.0, 0.0), |&p| free.guess(p));
        closed.iter().map(|&p| {
            near = match free.invert(p, near) {
                Ok(found) => found,
                Err(_) => {
                    // a fresh guess lands in the base range: bring it next to where the loop was
                    let (u, v) = free.invert(p, free.guess(p))?;
                    let beside = |x: f64, prev: f64, period: Option<f64>| period.map_or(x, |q| x - ((x - prev) / q).round() * q);
                    (beside(u, near.0, pu), beside(v, near.1, pv))
                }
            };
            Ok(near)
        }).collect::<Result<_, String>>()?
    } else {
        let raw: Vec<(Option<f64>, f64)> = closed.iter().map(|p| s.uv(*p)).collect();
        let mut last_u = raw.iter().find_map(|r| r.0).unwrap_or(0.0);
        let mut last_v = raw.first().map_or(0.0, |r| r.1);
        let near = |x: f64, prev: f64, period: Option<f64>| period.map_or(x, |p| x - ((x - prev) / p).round() * p);
        raw.iter().map(|&(u, v)| {
            if let Some(u) = u { last_u = near(u, last_u, pu); }
            last_v = near(v, last_v, pv);
            (last_u, last_v)
        }).collect()
    };
    let turns = |a: f64, b: f64, period: Option<f64>| period.map_or(0, |p| ((b - a) / p).round() as i32);
    let (first, end) = (out.first().copied().unwrap_or((0.0, 0.0)), out.last().copied().unwrap_or((0.0, 0.0)));
    let (tu, tv) = (turns(first.0, end.0, pu), turns(first.1, end.1, pv));
    Ok((out, tu, tv))
}

/// A closed sphere or torus with no edges: the whole parameter rectangle.
fn whole(s: &Surface, sense: f64) -> Result<Sums, String> {
    let (lo, hi) = match s { Surface::Sphere(..) => (-PI / 2.0, PI / 2.0), Surface::Torus(..) => (0.0, TAU), _ => return Err("a face with no boundary that is not a whole sphere or torus".to_string()) };
    let mut total = ZERO;
    for k in 0..4 {
        let (from, to) = (TAU * k as f64 / 4.0, TAU * (k + 1) as f64 / 4.0);
        total = add(total, integrate(from, to, |u| integrate(lo, hi, |v| s.integrand(u, v))), 1.0);
    }
    Ok(std::array::from_fn(|i| if i < 7 { sense * total[i] } else { total[i] }))
}

/// The face's share of every property. Area terms come out positive whatever way the face points.
fn flux(face: &Face) -> Result<Sums, String> {
    let s = &face.surface;
    let sense = if face.reversed { -1.0 } else { 1.0 };
    if face.loops.iter().all(|l| l.len() < 2) {
        return whole(s, sense);
    }
    let loops: Vec<(Vec<(f64, f64)>, i32, i32)> = face.loops.iter().filter(|l| l.len() > 1).map(|l| unwrap(s, l)).collect::<Result<_, _>>()?;
    let winds_u: i32 = loops.iter().map(|l| l.1).sum();
    let winds_v = loops.iter().any(|l| l.2 != 0);
    // a sphere bounded only by its own seam (one meridian, out and back) is the whole sphere
    if matches!(s, Surface::Sphere(..)) && winds_u == 0 && loops.iter().all(|l| l.0.iter().all(|p| (p.0 - l.0[0].0).abs() < 1e-6)) {
        return whole(s, sense);
    }
    if matches!(s, Surface::Free(_)) && winds_u != 0 {
        return Err("a spline or swept face that closes on a pole is not built".to_string());
    }
    let (breaks_u, breaks_v) = (s.breaks(true), s.breaks(false));
    let base_v = match s {
        // a cap holds a pole: the direction of its rim (seen about the surface's own normal) says which
        Surface::Sphere(..) if winds_u != 0 => if (winds_u as f64) * sense > 0.0 { PI / 2.0 } else { -PI / 2.0 },
        // a single rim round a cone: the face runs to the apex
        Surface::Cone(_, r, a) if winds_u != 0 && a.tan().abs() > 1e-12 => -r / a.tan(),
        _ => loops.first().and_then(|l| l.0.first()).map_or(0.0, |p| p.1),
    };
    let base_u = loops.first().and_then(|l| l.0.first()).map_or(0.0, |p| p.0);
    let mut total = ZERO;
    for (uv, _, _) in &loops {
        // the antiderivative across the direction of travel, and which coordinate travels
        let at = |p: (f64, f64)| -> (Sums, f64) {
            if winds_v {
                (integrate_split(base_u, p.0, &breaks_u, |t| s.integrand(t, p.1)), p.1)
            } else {
                (add(ZERO, integrate_split(base_v, p.1, &breaks_v, |t| s.integrand(p.0, t)), -1.0), p.0)
            }
        };
        // every edge is sampled in an even number of equal steps: each pair is one quadratic arc (exact to fourth order)
        let mut k = 0;
        while k + 1 < uv.len() {
            let (fa, a) = at(uv[k]);
            if k + 2 < uv.len() {
                let ((fm, m), (fb, b)) = (at(uv[k + 1]), at(uv[k + 2]));
                total = add(total, fa, (-3.0 * a + 4.0 * m - b) / 6.0);
                total = add(total, fm, 4.0 * (b - a) / 6.0);
                total = add(total, fb, (a - 4.0 * m + 3.0 * b) / 6.0);
                k += 2;
            } else {
                let (fb, b) = at(uv[k + 1]);
                total = add(total, add(fa, fb, 1.0), (b - a) / 2.0);
                k += 1;
            }
        }
    }
    // the boundary runs counter-clockwise about the face's own normal: seen from the surface's normal that flips with the face
    Ok(std::array::from_fn(|i| if i < 7 { total[i] } else { sense * total[i] }))
}

/// Properties of one solid at unit density.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Properties {
    pub volume: f64,
    pub area: f64,
    pub centroid: P,
    /// moments of inertia about the axes through the centroid
    pub inertia: P,
    /// (area, centroid of the area) per face, in the order given
    pub faces: Vec<(f64, P)>,
    /// the file's ids of those faces, where the caller knows them
    pub face_ids: Vec<u64>,
}

pub fn properties(faces: &[Face]) -> Result<Properties, String> {
    let mut total = ZERO;
    let mut per_face = Vec::new();
    for f in faces {
        let one = flux(f)?;
        per_face.push((one[7], [one[8] / one[7], one[9] / one[7], one[10] / one[7]]));
        total = add(total, one, 1.0);
    }
    // an inside-out shell gives every volume integral the other sign
    let sign = if total[0] < 0.0 { -1.0 } else { 1.0 };
    let volume = sign * total[0];
    let centroid = [0, 1, 2].map(|i| sign * total[1 + i] / volume);
    let second = [0, 1, 2].map(|i| sign * total[4 + i] - volume * centroid[i] * centroid[i]);
    Ok(Properties { volume, area: total[7], centroid, inertia: [second[1] + second[2], second[0] + second[2], second[0] + second[1]], faces: per_face, face_ids: Vec::new() })
}

pub fn volume(faces: &[Face]) -> Result<f64, String> { Ok(properties(faces)?.volume) }

/// Points along a circle of `frame` from `a` to `b`, counter-clockwise about its axis (a == b: the whole circle).
pub fn arc(frame: &Frame, radius: f64, a: P, b: P) -> Loop {
    let angle = |p: P| { let l = frame.local(p); l[1].atan2(l[0]) };
    let (from, to) = (angle(a), angle(b));
    let mut sweep = (to - from).rem_euclid(TAU);
    if sweep < 1e-9 { sweep = TAU; }
    let n = ((sweep / TAU * 180.0).ceil() as usize).max(4) * 2; // even
    (0..=n).map(|i| { let t = from + sweep * i as f64 / n as f64; comb(frame.o, radius * t.cos(), frame.x, radius * t.sin(), frame.y, 0.0, frame.z) }).collect()
}

// ── from the parsed STEP entities ───────────────────────────────────────────────────────────────────────────────────

fn id_of(v: Option<&Val>) -> Option<u64> { match v { Some(Val::Ref(x)) => Some(*x), _ => None } }
fn num(v: Option<&Val>) -> Option<f64> { match v { Some(Val::Num(x)) => Some(*x), _ => None } }
fn no(v: Option<&Val>) -> bool { matches!(v, Some(Val::Enum(s)) if s == "F") }
fn list(v: Option<&Val>) -> Vec<u64> { match v { Some(Val::List(l)) => l.iter().filter_map(|x| id_of(Some(x))).collect(), _ => Vec::new() } }

struct Reader<'a> { ents: &'a BTreeMap<u64, Ent>, k: f64 }

impl Reader<'_> {
    fn ent(&self, v: Option<&Val>) -> Result<&Ent, String> { id_of(v).and_then(|i| self.ents.get(&i)).ok_or_else(|| "a referenced entity is missing".to_string()) }
    fn triple(&self, v: Option<&Val>) -> Result<P, String> {
        let e = self.ent(v)?;
        match e.args.get(1) {
            Some(Val::List(l)) if l.len() == 3 => Ok([0, 1, 2].map(|i| num(l.get(i)).unwrap_or(0.0))),
            _ => Err(format!("{} without three values", e.name)),
        }
    }
    fn point(&self, v: Option<&Val>) -> Result<P, String> { Ok(self.triple(v)?.map(|c| c * self.k)) }
    fn vertex(&self, v: Option<&Val>) -> Result<P, String> { let e = self.ent(v)?; self.point(e.args.get(1)) }
    fn frame(&self, v: Option<&Val>) -> Result<Frame, String> {
        let e = self.ent(v)?;
        let o = self.point(e.args.get(1))?;
        let z = if id_of(e.args.get(2)).is_some() { self.triple(e.args.get(2))? } else { [0.0, 0.0, 1.0] };
        let x = if id_of(e.args.get(3)).is_some() { self.triple(e.args.get(3))? } else if z[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        Frame::new(o, z, x).ok_or_else(|| "a placement with no direction".to_string())
    }
    /// arguments of a named part of a complex entity
    fn part<'e>(e: &'e Ent, name: &str) -> Option<&'e [Val]> { e.parts.iter().find(|p| p.0 == name).map(|p| p.1.as_slice()) }
    fn numbers(v: Option<&Val>) -> Vec<f64> { match v { Some(Val::List(l)) => l.iter().filter_map(|x| num(Some(x))).collect(), _ => Vec::new() } }
    fn knots(mults: Option<&Val>, values: Option<&Val>) -> Vec<f64> {
        Self::numbers(mults).iter().zip(Self::numbers(values)).flat_map(|(m, k)| std::iter::repeat(k).take(*m as usize)).collect()
    }
    fn points(&self, v: Option<&Val>) -> Result<Vec<P>, String> {
        match v { Some(Val::List(l)) => l.iter().map(|x| self.point(Some(x))).collect(), _ => Err("a list of control points is missing".to_string()) }
    }

    fn curve(&self, e: &Ent) -> Result<Curve, String> {
        let spline = |degree: Option<&Val>, ctrl: Option<&Val>, mults: Option<&Val>, knots: Option<&Val>, weights: Option<&Val>| -> Result<Curve, String> {
            let ctrl = self.points(ctrl)?;
            let degree = num(degree).ok_or("a spline without its degree")? as usize;
            let knots = Self::knots(mults, knots);
            let weights = weights.map_or_else(|| vec![1.0; ctrl.len()], |w| Self::numbers(Some(w)));
            if knots.len() != ctrl.len() + degree + 1 || weights.len() != ctrl.len() { return Err("a spline curve whose knots do not fit its points".to_string()); }
            Ok(Curve::Spline { degree, ctrl, weights, knots })
        };
        let conic = |a: usize, b: usize| -> Result<Curve, String> {
            let len = |i: usize| num(e.args.get(i)).map(|x| x * self.k).ok_or_else(|| format!("{} without its radius", e.name));
            Ok(Curve::Conic { f: self.frame(e.args.get(1))?, a: len(a)?, b: len(b)? })
        };
        match e.name.as_str() {
            "LINE" => {
                let vector = self.ent(e.args.get(2))?;
                let d = self.triple(vector.args.get(1))?;
                let size = num(vector.args.get(2)).unwrap_or(1.0) * self.k;
                Ok(Curve::Line { o: self.point(e.args.get(1))?, d: d.map(|x| x * size) })
            }
            "CIRCLE" => conic(2, 2),
            "ELLIPSE" => conic(2, 3),
            "B_SPLINE_CURVE_WITH_KNOTS" => spline(e.args.get(1), e.args.get(2), e.args.get(6), e.args.get(7), None),
            "COMPLEX" => {
                let base = Self::part(e, "B_SPLINE_CURVE").ok_or("a complex curve that is not a spline")?;
                let knots = Self::part(e, "B_SPLINE_CURVE_WITH_KNOTS").ok_or("a spline curve without knots")?;
                spline(base.first(), base.get(1), knots.first(), knots.get(1), Self::part(e, "RATIONAL_B_SPLINE_CURVE").and_then(|w| w.first()))
            }
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" => self.curve(self.ent(e.args.get(1))?),
            other => Err(format!("a {other} curve is not built")),
        }
    }

    fn spline_surface(&self, degrees: (Option<&Val>, Option<&Val>), ctrl: Option<&Val>, mults: (Option<&Val>, Option<&Val>), knots: (Option<&Val>, Option<&Val>), weights: Option<&Val>) -> Result<Surface, String> {
        let control: Vec<Vec<P>> = match ctrl { Some(Val::List(rows)) => rows.iter().map(|r| self.points(Some(r))).collect::<Result<_, _>>()?, _ => return Err("a spline surface without control points".to_string()) };
        let (du, dv) = (num(degrees.0).ok_or("no u degree")? as usize, num(degrees.1).ok_or("no v degree")? as usize);
        let (ku, kv) = (Self::knots(mults.0, knots.0), Self::knots(mults.1, knots.1));
        let weights: Vec<Vec<f64>> = match weights {
            Some(Val::List(rows)) => rows.iter().map(|r| Self::numbers(Some(r))).collect(),
            _ => control.iter().map(|r| vec![1.0; r.len()]).collect(),
        };
        let nv = control.first().map_or(0, |r| r.len());
        if nv == 0 || control.iter().any(|r| r.len() != nv) || ku.len() != control.len() + du + 1 || kv.len() != nv + dv + 1 || weights.len() != control.len() || weights.iter().any(|r| r.len() != nv) {
            return Err("a spline surface whose knots or weights do not fit its points".to_string());
        }
        Ok(Surface::Free(Rc::new(Free::Spline { du, dv, control, weights, ku, kv })))
    }

    fn surface(&self, v: Option<&Val>) -> Result<Surface, String> {
        let e = self.ent(v)?;
        let f = || self.frame(e.args.get(1));
        let len = |i: usize| num(e.args.get(i)).map(|x| x * self.k).ok_or_else(|| format!("{} without its radius", e.name));
        match e.name.as_str() {
            "PLANE" => Ok(Surface::Plane(f()?)),
            "CYLINDRICAL_SURFACE" => Ok(Surface::Cylinder(f()?, len(2)?)),
            "CONICAL_SURFACE" => {
                let a = num(e.args.get(3)).ok_or("a cone without its angle")?;
                Ok(Surface::Cone(f()?, len(2)?, if a > PI / 2.0 { a.to_radians() } else { a }))
            }
            "SPHERICAL_SURFACE" => Ok(Surface::Sphere(f()?, len(2)?)),
            "TOROIDAL_SURFACE" => Ok(Surface::Torus(f()?, len(2)?, len(3)?)),
            "B_SPLINE_SURFACE_WITH_KNOTS" => self.spline_surface((e.args.get(1), e.args.get(2)), e.args.get(3), (e.args.get(8), e.args.get(9)), (e.args.get(10), e.args.get(11)), None),
            "COMPLEX" => {
                let base = Self::part(e, "B_SPLINE_SURFACE").ok_or("a complex surface that is not a spline")?;
                let k = Self::part(e, "B_SPLINE_SURFACE_WITH_KNOTS").ok_or("a spline surface without knots")?;
                self.spline_surface((base.first(), base.get(1)), base.get(2), (k.first(), k.get(1)), (k.get(2), k.get(3)), Self::part(e, "RATIONAL_B_SPLINE_SURFACE").and_then(|w| w.first()))
            }
            "SURFACE_OF_LINEAR_EXTRUSION" => {
                let profile = self.curve(self.ent(e.args.get(1))?)?;
                let vector = self.ent(e.args.get(2))?;
                Ok(Surface::Free(Rc::new(Free::Extrusion { profile, dir: self.triple(vector.args.get(1))? })))
            }
            "SURFACE_OF_REVOLUTION" => {
                let profile = self.curve(self.ent(e.args.get(1))?)?;
                let placement = self.ent(e.args.get(2))?;
                let (origin, axis) = (self.point(placement.args.get(1))?, self.triple(placement.args.get(2))?);
                let n = dot(axis, axis).sqrt();
                if n < 1e-12 { return Err("a revolution without an axis".to_string()); }
                Ok(Surface::Free(Rc::new(Free::Revolution { profile, origin, axis: axis.map(|x| x / n) })))
            }
            other => Err(format!("a {other} surface is not built")),
        }
    }
    fn edge_points(&self, oriented: u64) -> Result<Loop, String> {
        let o = self.ents.get(&oriented).ok_or("an edge is missing")?;
        let ec = self.ent(o.args.get(3))?;
        let (a, b) = (self.vertex(ec.args.get(1))?, self.vertex(ec.args.get(2))?);
        let mut curve = self.ent(ec.args.get(3))?;
        while matches!(curve.name.as_str(), "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE") { curve = self.ent(curve.args.get(1))?; }
        let along_curve = !no(ec.args.get(4));
        let mut pts = match curve.name.as_str() {
            "LINE" => (0..=64).map(|i| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / 64.0)).collect::<Loop>(),
            "CIRCLE" => {
                let f = self.frame(curve.args.get(1))?;
                let r = num(curve.args.get(2)).ok_or("a circle without its radius")? * self.k;
                if along_curve { arc(&f, r, a, b) } else { let mut p = arc(&f, r, b, a); p.reverse(); p }
            }
            _ => self.curve(curve)?.between(a, b, along_curve),
        };
        if no(o.args.get(4)) { pts.reverse(); }
        Ok(pts)
    }
    fn face(&self, id: u64) -> Result<Face, String> {
        let e = self.ents.get(&id).ok_or_else(|| format!("face #{id} is missing"))?;
        let surface = self.surface(e.args.get(2)).map_err(|w| format!("face #{id}: {w}"))?;
        let mut loops = Vec::new();
        for bound in list(e.args.get(1)) {
            let b = self.ents.get(&bound).ok_or("a face bound is missing")?;
            let lp = self.ent(b.args.get(1))?;
            if lp.name != "EDGE_LOOP" { continue; } // a vertex loop marks a pole or apex: nothing to run along
            let mut pts: Loop = Vec::new();
            for oe in list(lp.args.get(1)) {
                let mut edge = self.edge_points(oe).map_err(|w| format!("face #{id}: {w}"))?;
                if !pts.is_empty() && !edge.is_empty() { edge.remove(0); }
                pts.extend(edge);
            }
            if no(b.args.get(2)) { pts.reverse(); } // before the pop: the loop still starts at an edge's end
            pts.pop(); // the loop closes on itself
            loops.push(pts);
        }
        Ok(Face { surface, loops, reversed: no(e.args.get(3)) })
    }
}

/// Volume (mm³) of the body whose faces are `faces`; `k` converts the file's length unit to mm.
pub fn step_properties(ents: &BTreeMap<u64, Ent>, faces: &[u64], k: f64) -> Result<Properties, String> {
    let r = Reader { ents, k };
    let built: Vec<Face> = faces.iter().map(|&f| r.face(f)).collect::<Result<_, _>>()?;
    properties(&built)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(z: f64) -> Frame { Frame::new([0.0, 0.0, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap() }
    fn ring(z: f64, r: f64, ccw: bool) -> Loop {
        let mut p = arc(&frame(z), r, [r, 0.0, z], [r, 0.0, z]);
        p.pop();
        if !ccw { p.reverse(); p.rotate_right(1); }
        p
    }
    /// outward normal +z: rim counter-clockwise about +z
    fn disc(z: f64, r: f64, up: bool) -> Face { Face { surface: Surface::Plane(frame(z)), loops: vec![ring(z, r, up)], reversed: !up } }
    fn close(a: f64, b: f64) { assert!((a - b).abs() < 1e-6 * b.abs(), "{a} vs {b}"); }

    #[test]
    fn cylinder_cone_and_sphere_cap_have_their_volumes() {
        // cylinder radius 3, height 5: the side runs round the top clockwise and the bottom counter-clockwise
        let side = Face { surface: Surface::Cylinder(frame(0.0), 3.0), loops: vec![ring(0.0, 3.0, true), ring(5.0, 3.0, false)], reversed: false };
        close(volume(&[side, disc(0.0, 3.0, false), disc(5.0, 3.0, true)]).unwrap(), 45.0 * PI);
        // cone frustum radius 4 → 2 over height 3 (semi-angle negative: it narrows)
        let a = (-2.0f64 / 3.0).atan();
        let side = Face { surface: Surface::Cone(frame(0.0), 4.0, a), loops: vec![ring(0.0, 4.0, true), ring(3.0, 2.0, false)], reversed: false };
        close(volume(&[side, disc(0.0, 4.0, false), disc(3.0, 2.0, true)]).unwrap(), PI * 3.0 / 3.0 * (16.0 + 8.0 + 4.0));
        // a whole cone, radius 4 and height 3: one rim, the apex has no edge
        let tip = Face { surface: Surface::Cone(frame(0.0), 4.0, (-4.0f64 / 3.0).atan()), loops: vec![ring(0.0, 4.0, true)], reversed: false };
        close(volume(&[tip, disc(0.0, 4.0, false)]).unwrap(), 16.0 * PI);
        // hemisphere radius 2 on its disc
        let dome = Face { surface: Surface::Sphere(frame(0.0), 2.0), loops: vec![ring(0.0, 2.0, true)], reversed: false };
        close(volume(&[dome, disc(0.0, 2.0, false)]).unwrap(), 2.0 / 3.0 * PI * 8.0);
    }

    /// Ring 1, tube 2: at tube angle 150° the signed radius is 1 + 2·cos 150° < 0, so the point lies across the axis from u = 0.
    #[test]
    fn a_point_on_the_inner_sheet_of_a_spindle_torus_keeps_its_place() {
        let torus = Surface::Torus(frame(0.0), 1.0, 2.0);
        let v = 150f64.to_radians();
        let p = [1.0 + 2.0 * v.cos(), 0.0, 2.0 * v.sin()];
        assert!(p[0] < 0.0);
        let (u, back_v) = torus.uv(p);
        let back = torus.at(u.unwrap(), back_v).0;
        for k in 0..3 { assert!((back[k] - p[k]).abs() < 1e-9, "{p:?} -> {back:?}"); }
    }

    #[test]
    fn a_half_cylinder_is_trimmed_by_its_own_edges() {
        // radius 2, height 4, y ≥ 0: side, two half discs, one flat rectangle
        let half = |z: f64| arc(&frame(z), 2.0, [2.0, 0.0, z], [-2.0, 0.0, z]);
        let line = |a: P, b: P| (0..=64).map(|i| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / 64.0)).collect::<Loop>();
        let join = |parts: Vec<Loop>| { let mut o: Loop = Vec::new(); for mut p in parts { if !o.is_empty() { p.remove(0); } o.extend(p); } o.pop(); o };
        let top_back = { let mut p = half(4.0); p.reverse(); p };
        let backwards = |mut l: Loop| { l.reverse(); l.rotate_right(1); l };
        let side = Face { surface: Surface::Cylinder(frame(0.0), 2.0), loops: vec![join(vec![half(0.0), line([-2.0, 0.0, 0.0], [-2.0, 0.0, 4.0]), top_back.clone(), line([2.0, 0.0, 4.0], [2.0, 0.0, 0.0])])], reversed: false };
        let top = Face { surface: Surface::Plane(frame(4.0)), loops: vec![join(vec![half(4.0), line([-2.0, 0.0, 4.0], [2.0, 0.0, 4.0])])], reversed: false };
        let bottom = Face { surface: Surface::Plane(frame(0.0)), loops: vec![backwards(join(vec![half(0.0), line([-2.0, 0.0, 0.0], [2.0, 0.0, 0.0])]))], reversed: true };
        let wall = Frame::new([0.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
        let rect = Face { surface: Surface::Plane(wall), loops: vec![join(vec![line([-2.0, 0.0, 0.0], [2.0, 0.0, 0.0]), line([2.0, 0.0, 0.0], [2.0, 0.0, 4.0]), line([2.0, 0.0, 4.0], [-2.0, 0.0, 4.0]), line([-2.0, 0.0, 4.0], [-2.0, 0.0, 0.0])])], reversed: false };
        close(volume(&[side, top, bottom, rect]).unwrap(), 8.0 * PI);
    }
}
