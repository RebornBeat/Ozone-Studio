//! Native solid volume of a STEP B-rep (2026-12-13). Divergence theorem, V = Σ faces ∫∫ F du dv with F = ⅓ r·(∂r/∂u × ∂r/∂v),
//! turned into line integrals along each face's own trimming loops (Green), so partial and holed faces need no triangulation:
//!   ∫∫_D F du dv = −∮ H du,  H(u,v) = ∫ F dv        (or ∮ G dv, G = ∫ F du, when a torus face wraps in v)
//! A STEP loop runs counter-clockwise about the face's outward normal, so the sign comes out right without further care; only a
//! sphere cap needs the face's sense, to know which pole it holds. Planes, cylinders, cones, spheres and tori; edges that are lines
//! or circles. Anything else is named and gives no value.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use super::step::{Ent, Val};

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

#[derive(Debug, Clone, Copy)]
pub enum Surface {
    Plane(Frame),
    Cylinder(Frame, f64),
    /// radius at the origin, semi-angle
    Cone(Frame, f64, f64),
    Sphere(Frame, f64),
    /// major radius, minor radius
    Torus(Frame, f64, f64),
}

impl Surface {
    fn frame(&self) -> &Frame { match self { Surface::Plane(f) | Surface::Cylinder(f, _) | Surface::Cone(f, _, _) | Surface::Sphere(f, _) | Surface::Torus(f, _, _) => f } }

    /// point and both tangents
    fn at(&self, u: f64, v: f64) -> (P, P, P) {
        let f = self.frame();
        let (s, c) = u.sin_cos();
        let radial = [0, 1, 2].map(|i| c * f.x[i] + s * f.y[i]);
        let turn = [0, 1, 2].map(|i| -s * f.x[i] + c * f.y[i]);
        let round = |rho: f64, h: f64| comb(f.o, rho, radial, 0.0, f.y, h, f.z);
        match *self {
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
            Surface::Plane(_) => (Some(x), y),
            Surface::Cylinder(..) | Surface::Cone(..) => (u, z),
            Surface::Sphere(_, r) => (u, (z / r).clamp(-1.0, 1.0).asin()),
            Surface::Torus(_, big, _) => (u, z.atan2(rho - big)),
        }
    }

    fn integrand(&self, u: f64, v: f64) -> f64 {
        let (r, ru, rv) = self.at(u, v);
        dot(r, cross(ru, rv)) / 3.0
    }
}

/// 8-point Gauss-Legendre over [a, b], in 4 pieces
fn integrate(a: f64, b: f64, f: impl Fn(f64) -> f64) -> f64 {
    const X: [f64; 4] = [0.1834346424956498, 0.5255324099163290, 0.7966664774136267, 0.9602898564975363];
    const W: [f64; 4] = [0.3626837833783620, 0.3137066458778873, 0.2223810344533745, 0.1012285362903763];
    let h = (b - a) / 4.0;
    (0..4).map(|k| {
        let (mid, half) = (a + h * (k as f64 + 0.5), h / 2.0);
        (0..4).map(|i| W[i] * (f(mid + half * X[i]) + f(mid - half * X[i]))).sum::<f64>() * half
    }).sum()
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
fn unwrap(s: &Surface, pts: &[P]) -> (Vec<(f64, f64)>, i32, i32) {
    let periodic_u = !matches!(s, Surface::Plane(_));
    let periodic_v = matches!(s, Surface::Torus(..));
    let raw: Vec<(Option<f64>, f64)> = pts.iter().chain(pts.first()).map(|p| s.uv(*p)).collect();
    let mut last_u = raw.iter().find_map(|r| r.0).unwrap_or(0.0);
    let mut last_v = raw.first().map_or(0.0, |r| r.1);
    let near = |x: f64, prev: f64| x - ((x - prev) / TAU).round() * TAU;
    let out: Vec<(f64, f64)> = raw.iter().map(|&(u, v)| {
        if let Some(u) = u { last_u = if periodic_u { near(u, last_u) } else { u }; }
        last_v = if periodic_v { near(v, last_v) } else { v };
        (last_u, last_v)
    }).collect();
    let turns = |a: f64, b: f64, periodic: bool| if periodic { ((b - a) / TAU).round() as i32 } else { 0 };
    let (first, end) = (out.first().copied().unwrap_or((0.0, 0.0)), out.last().copied().unwrap_or((0.0, 0.0)));
    (out, turns(first.0, end.0, periodic_u), turns(first.1, end.1, periodic_v))
}

/// The face's share of the volume.
fn flux(face: &Face) -> Result<f64, String> {
    let s = &face.surface;
    let sense = if face.reversed { -1.0 } else { 1.0 };
    if face.loops.iter().all(|l| l.len() < 2) {
        // no trimming: a closed surface on its own
        return match *s {
            Surface::Sphere(_, r) => Ok(sense * (4.0 / 3.0 * PI * r.powi(3))),
            Surface::Torus(_, big, small) => Ok(sense * 2.0 * PI * PI * big * small * small),
            _ => Err("a face with no boundary that is not a whole sphere or torus".to_string()),
        };
    }
    let loops: Vec<(Vec<(f64, f64)>, i32, i32)> = face.loops.iter().filter(|l| l.len() > 1).map(|l| unwrap(s, l)).collect();
    let winds_u: i32 = loops.iter().map(|l| l.1).sum();
    let winds_v = loops.iter().any(|l| l.2 != 0);
    // a sphere bounded only by its own seam (one meridian, out and back) is the whole sphere
    if let Surface::Sphere(_, r) = *s {
        if winds_u == 0 && loops.iter().all(|l| l.0.iter().all(|p| (p.0 - l.0[0].0).abs() < 1e-6)) {
            return Ok(sense * (4.0 / 3.0 * PI * r.powi(3)));
        }
    }
    let base_v = match s {
        // a cap holds a pole: the direction of its rim (seen about the surface's own normal) says which
        Surface::Sphere(..) if winds_u != 0 => if (winds_u as f64) * sense > 0.0 { PI / 2.0 } else { -PI / 2.0 },
        // a single rim round a cone: the face runs to the apex
        Surface::Cone(_, r, a) if winds_u != 0 && a.tan().abs() > 1e-12 => -r / a.tan(),
        _ => loops.first().and_then(|l| l.0.first()).map_or(0.0, |p| p.1),
    };
    let base_u = loops.first().and_then(|l| l.0.first()).map_or(0.0, |p| p.0);
    let mut total = 0.0;
    for (uv, _, _) in &loops {
        for w in uv.windows(2) {
            let ((ua, va), (ub, vb)) = (w[0], w[1]);
            let (um, vm) = ((ua + ub) / 2.0, (va + vb) / 2.0);
            if winds_v {
                let g = |u: f64, v: f64| integrate(base_u, u, |t| s.integrand(t, v));
                total += (g(ua, va) + 4.0 * g(um, vm) + g(ub, vb)) / 6.0 * (vb - va);
            } else {
                let h = |u: f64, v: f64| integrate(base_v, v, |t| s.integrand(u, t));
                total -= (h(ua, va) + 4.0 * h(um, vm) + h(ub, vb)) / 6.0 * (ub - ua);
            }
        }
    }
    Ok(total)
}

pub fn volume(faces: &[Face]) -> Result<f64, String> {
    let mut v = 0.0;
    for f in faces { v += flux(f)?; }
    Ok(v.abs())
}

/// Points along a circle of `frame` from `a` to `b`, counter-clockwise about its axis (a == b: the whole circle).
pub fn arc(frame: &Frame, radius: f64, a: P, b: P) -> Loop {
    let angle = |p: P| { let l = frame.local(p); l[1].atan2(l[0]) };
    let (from, to) = (angle(a), angle(b));
    let mut sweep = (to - from).rem_euclid(TAU);
    if sweep < 1e-9 { sweep = TAU; }
    let n = ((sweep / TAU * 360.0).ceil() as usize).max(8);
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
            other => Err(format!("a {other} surface is not built")),
        }
    }
    fn edge_points(&self, oriented: u64) -> Result<Loop, String> {
        let o = self.ents.get(&oriented).ok_or("an edge is missing")?;
        let ec = self.ent(o.args.get(3))?;
        let (a, b) = (self.vertex(ec.args.get(1))?, self.vertex(ec.args.get(2))?);
        let curve = self.ent(ec.args.get(3))?;
        let along_curve = !no(ec.args.get(4));
        let mut pts = match curve.name.as_str() {
            "LINE" => (0..=64).map(|i| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / 64.0)).collect::<Loop>(),
            "CIRCLE" => {
                let f = self.frame(curve.args.get(1))?;
                let r = num(curve.args.get(2)).ok_or("a circle without its radius")? * self.k;
                if along_curve { arc(&f, r, a, b) } else { let mut p = arc(&f, r, b, a); p.reverse(); p }
            }
            other => return Err(format!("a {other} edge is not built")),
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
            pts.pop(); // the loop closes on itself
            if no(b.args.get(2)) { pts.reverse(); }
            loops.push(pts);
        }
        Ok(Face { surface, loops, reversed: no(e.args.get(3)) })
    }
}

/// Volume (mm³) of the body whose faces are `faces`; `k` converts the file's length unit to mm.
pub fn step_volume(ents: &BTreeMap<u64, Ent>, faces: &[u64], k: f64) -> Result<f64, String> {
    let r = Reader { ents, k };
    let built: Vec<Face> = faces.iter().map(|&f| r.face(f)).collect::<Result<_, _>>()?;
    volume(&built)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(z: f64) -> Frame { Frame::new([0.0, 0.0, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap() }
    fn ring(z: f64, r: f64, ccw: bool) -> Loop {
        let mut p = arc(&frame(z), r, [r, 0.0, z], [r, 0.0, z]);
        p.pop();
        if !ccw { p.reverse(); }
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

    #[test]
    fn a_half_cylinder_is_trimmed_by_its_own_edges() {
        // radius 2, height 4, y ≥ 0: side, two half discs, one flat rectangle
        let half = |z: f64| arc(&frame(z), 2.0, [2.0, 0.0, z], [-2.0, 0.0, z]);
        let line = |a: P, b: P| (0..=64).map(|i| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / 64.0)).collect::<Loop>();
        let join = |parts: Vec<Loop>| { let mut o: Loop = Vec::new(); for mut p in parts { if !o.is_empty() { p.remove(0); } o.extend(p); } o.pop(); o };
        let top_back = { let mut p = half(4.0); p.reverse(); p };
        let side = Face { surface: Surface::Cylinder(frame(0.0), 2.0), loops: vec![join(vec![half(0.0), line([-2.0, 0.0, 0.0], [-2.0, 0.0, 4.0]), top_back.clone(), line([2.0, 0.0, 4.0], [2.0, 0.0, 0.0])])], reversed: false };
        let top = Face { surface: Surface::Plane(frame(4.0)), loops: vec![join(vec![half(4.0), line([-2.0, 0.0, 4.0], [2.0, 0.0, 4.0])])], reversed: false };
        let bottom = { let mut l = join(vec![half(0.0), line([-2.0, 0.0, 0.0], [2.0, 0.0, 0.0])]); l.reverse(); Face { surface: Surface::Plane(frame(0.0)), loops: vec![l], reversed: true } };
        let wall = Frame::new([0.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
        let rect = Face { surface: Surface::Plane(wall), loops: vec![join(vec![line([-2.0, 0.0, 0.0], [2.0, 0.0, 0.0]), line([2.0, 0.0, 0.0], [2.0, 0.0, 4.0]), line([2.0, 0.0, 4.0], [-2.0, 0.0, 4.0]), line([-2.0, 0.0, 4.0], [-2.0, 0.0, 0.0])])], reversed: false };
        close(volume(&[side, top, bottom, rect]).unwrap(), 8.0 * PI);
    }
}
