//! Serial-chain kinematics from what the source STATES (2026-12-13). A segment is either a Denavit-Hartenberg row or a
//! URDF-style joint frame (origin, fixed rpy, axis). Nothing is defaulted: no link length, twist or axis is invented.
//! Supersedes the `a_mm: 100.0` chains that the FK / IK / Jacobian / workspace arms built for themselves.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Motion { Revolute, Prismatic, Fixed }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Geometry {
    /// standard DH: Rz(theta) Tz(d) Tx(a) Rx(alpha); the joint moves theta (revolute) or d (prismatic)
    Dh { a_mm: f64, d_mm: f64, alpha_rad: f64, theta_rad: f64 },
    /// Trans(origin) Rz(yaw) Ry(pitch) Rx(roll), then motion about / along `axis` in that frame
    Frame { origin_mm: [f64; 3], rpy_rad: [f64; 3], axis: [f64; 3] },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub name: String,
    pub motion: Motion,
    pub geometry: Geometry,
    /// None = the source states no limit
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

pub type T = [[f64; 4]; 4];

fn identity() -> T { let mut m = [[0.0; 4]; 4]; for i in 0..4 { m[i][i] = 1.0; } m }

fn mul(a: &T, b: &T) -> T {
    let mut m = [[0.0; 4]; 4];
    for i in 0..4 { for j in 0..4 { for k in 0..4 { m[i][j] += a[i][k] * b[k][j]; } } }
    m
}

fn translate(p: [f64; 3]) -> T { let mut m = identity(); for i in 0..3 { m[i][3] = p[i]; } m }

/// Rodrigues rotation about a unit axis
fn rotate(axis: [f64; 3], q: f64) -> T {
    let [x, y, z] = axis;
    let (s, c) = q.sin_cos();
    let v = 1.0 - c;
    let mut m = identity();
    m[0] = [c + x * x * v, x * y * v - z * s, x * z * v + y * s, 0.0];
    m[1] = [y * x * v + z * s, c + y * y * v, y * z * v - x * s, 0.0];
    m[2] = [z * x * v - y * s, z * y * v + x * s, c + z * z * v, 0.0];
    m
}

fn unit(a: [f64; 3]) -> Result<[f64; 3], String> {
    let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if !(n > 1e-12) { return Err("a moving joint states no axis".to_string()); }
    Ok([a[0] / n, a[1] / n, a[2] / n])
}

pub fn dof(chain: &[Segment]) -> usize { chain.iter().filter(|s| s.motion != Motion::Fixed).count() }

struct Posed { end: T, joints: Vec<([f64; 3], [f64; 3], Motion)> } // (axis in world, origin in world, motion) per moving joint

fn pose_all(chain: &[Segment], q: &[f64]) -> Result<Posed, String> {
    if chain.is_empty() { return Err("the chain states no segments".to_string()); }
    if q.len() != dof(chain) { return Err(format!("{} joint values given for a chain with {} moving joints", q.len(), dof(chain))); }
    let mut t = identity();
    let mut joints = Vec::new();
    let mut i = 0;
    for seg in chain {
        let value = if seg.motion == Motion::Fixed { 0.0 } else { i += 1; q[i - 1] };
        match &seg.geometry {
            Geometry::Dh { a_mm, d_mm, alpha_rad, theta_rad } => {
                if seg.motion != Motion::Fixed { joints.push(([t[0][2], t[1][2], t[2][2]], [t[0][3], t[1][3], t[2][3]], seg.motion)); }
                let theta = theta_rad + if seg.motion == Motion::Revolute { value } else { 0.0 };
                let d = d_mm + if seg.motion == Motion::Prismatic { value } else { 0.0 };
                t = mul(&t, &rotate([0.0, 0.0, 1.0], theta));
                t = mul(&t, &translate([0.0, 0.0, d]));
                t = mul(&t, &translate([*a_mm, 0.0, 0.0]));
                t = mul(&t, &rotate([1.0, 0.0, 0.0], *alpha_rad));
            }
            Geometry::Frame { origin_mm, rpy_rad, axis } => {
                t = mul(&t, &translate(*origin_mm));
                t = mul(&t, &rotate([0.0, 0.0, 1.0], rpy_rad[2]));
                t = mul(&t, &rotate([0.0, 1.0, 0.0], rpy_rad[1]));
                t = mul(&t, &rotate([1.0, 0.0, 0.0], rpy_rad[0]));
                if seg.motion != Motion::Fixed {
                    let a = unit(*axis)?;
                    let w = [0, 1, 2].map(|r| t[r][0] * a[0] + t[r][1] * a[1] + t[r][2] * a[2]);
                    joints.push((w, [t[0][3], t[1][3], t[2][3]], seg.motion));
                    t = match seg.motion {
                        Motion::Revolute => mul(&t, &rotate(a, value)),
                        _ => mul(&t, &translate([a[0] * value, a[1] * value, a[2] * value])),
                    };
                }
            }
        }
    }
    Ok(Posed { end: t, joints })
}

/// End-effector transform (base frame)
pub fn forward(chain: &[Segment], q: &[f64]) -> Result<T, String> { Ok(pose_all(chain, q)?.end) }

pub fn position(t: &T) -> [f64; 3] { [t[0][3], t[1][3], t[2][3]] }

/// roll, pitch, yaw of the rotation part (Rz Ry Rx)
pub fn rpy(t: &T) -> [f64; 3] {
    [t[2][1].atan2(t[2][2]), (-t[2][0]).atan2((t[2][1].powi(2) + t[2][2].powi(2)).sqrt()), t[1][0].atan2(t[0][0])]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

/// Geometric Jacobian, 6 x n: linear (mm per rad or mm) over angular velocity (rad per rad), base frame
pub fn jacobian(chain: &[Segment], q: &[f64]) -> Result<Vec<Vec<f64>>, String> {
    let p = pose_all(chain, q)?;
    let end = position(&p.end);
    let mut j = vec![vec![0.0; p.joints.len()]; 6];
    for (c, (z, o, motion)) in p.joints.iter().enumerate() {
        let (lin, ang) = match motion {
            Motion::Revolute => (cross(*z, [end[0] - o[0], end[1] - o[1], end[2] - o[2]]), *z),
            _ => (*z, [0.0; 3]),
        };
        for r in 0..3 { j[r][c] = lin[r]; j[r + 3][c] = ang[r]; }
    }
    Ok(j)
}

/// Singular values of the Jacobian, largest first, min(6, n) of them (cyclic Jacobi on the smaller of JtJ / JJt)
pub fn singular_values(j: &[Vec<f64>]) -> Vec<f64> {
    let rows = j.len();
    let n = j.first().map_or(0, |r| r.len());
    let k = rows.min(n);
    if k == 0 { return Vec::new(); }
    let mut a = vec![vec![0.0; k]; k];
    for x in 0..k {
        for y in 0..k {
            a[x][y] = if n <= rows { (0..rows).map(|r| j[r][x] * j[r][y]).sum() } else { (0..n).map(|c| j[x][c] * j[y][c]).sum() };
        }
    }
    let total: f64 = a.iter().flatten().map(|v| v * v).sum();
    loop {
        let off: f64 = (0..k).flat_map(|x| (0..k).filter(move |y| *y != x).map(move |y| (x, y))).map(|(x, y)| a[x][y] * a[x][y]).sum();
        if off <= total * 1e-28 { break; }
        for p in 0..k {
            for q in p + 1..k {
                if a[p][q].abs() < 1e-300 { continue; }
                let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
                let (s, c) = theta.sin_cos();
                for r in 0..k { let (u, v) = (a[r][p], a[r][q]); a[r][p] = c * u - s * v; a[r][q] = s * u + c * v; }
                for r in 0..k { let (u, v) = (a[p][r], a[q][r]); a[p][r] = c * u - s * v; a[q][r] = s * u + c * v; }
            }
        }
    }
    let mut out: Vec<f64> = (0..k).map(|i| a[i][i].max(0.0).sqrt()).collect();
    out.sort_by(|x, y| y.total_cmp(x));
    out
}

pub struct Ik { pub q: Vec<f64>, pub iterations: u32, pub position_error_mm: f64, pub orientation_error_rad: f64, pub converged: bool }

/// rotation vector that takes `now` to `want` (base frame)
fn rotation_error(now: &T, want: &T) -> [f64; 3] {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 { for j in 0..3 { r[i][j] = (0..3).map(|k| want[i][k] * now[j][k]).sum(); } }
    let cos = ((r[0][0] + r[1][1] + r[2][2] - 1.0) / 2.0).clamp(-1.0, 1.0);
    let angle = cos.acos();
    let v = [r[2][1] - r[1][2], r[0][2] - r[2][0], r[1][0] - r[0][1]];
    if angle < 1e-9 { return [v[0] / 2.0, v[1] / 2.0, v[2] / 2.0]; }
    let s = angle.sin();
    if s.abs() < 1e-6 {
        // half turn: the axis is the largest column of (R + I)
        let k = (0..3).max_by(|a, b| r[*a][*a].total_cmp(&r[*b][*b])).unwrap_or(0);
        let col = [0, 1, 2].map(|i| r[i][k] + if i == k { 1.0 } else { 0.0 });
        let n = col.iter().map(|c| c * c).sum::<f64>().sqrt().max(1e-12);
        return [col[0] / n * angle, col[1] / n * angle, col[2] / n * angle];
    }
    [v[0] * angle / (2.0 * s), v[1] * angle / (2.0 * s), v[2] * angle / (2.0 * s)]
}

fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs()))?;
        if a[p][c].abs() < 1e-30 { return None; }
        a.swap(c, p); b.swap(c, p);
        for r in c + 1..n { let f = a[r][c] / a[c][c]; for k in c..n { a[r][k] -= f * a[c][k]; } b[r] -= f * b[c]; }
    }
    for c in (0..n).rev() { for k in c + 1..n { b[c] -= a[c][k] * b[k]; } b[c] /= a[c][c]; }
    Some(b)
}

/// Damped least squares. `want_rpy` None = position only. Stops when converged, or when the error no longer falls (said by `converged: false`).
pub fn inverse(chain: &[Segment], want_mm: [f64; 3], want_rpy: Option<[f64; 3]>, start: &[f64]) -> Result<Ik, String> {
    let (tol_mm, tol_rad) = (0.01, 1e-4);
    // a length that makes radians comparable with mm: the chain's own size
    let scale: f64 = chain.iter().map(|s| match &s.geometry {
        Geometry::Dh { a_mm, d_mm, .. } => (a_mm * a_mm + d_mm * d_mm).sqrt(),
        Geometry::Frame { origin_mm, .. } => origin_mm.iter().map(|v| v * v).sum::<f64>().sqrt(),
    }).sum::<f64>().max(1.0);
    let target = want_rpy.map(|r| mul(&mul(&rotate([0.0, 0.0, 1.0], r[2]), &rotate([0.0, 1.0, 0.0], r[1])), &rotate([1.0, 0.0, 0.0], r[0])));
    let error = |q: &[f64]| -> Result<(Vec<f64>, f64, f64), String> {
        let t = forward(chain, q)?;
        let p = position(&t);
        let mut e: Vec<f64> = (0..3).map(|i| want_mm[i] - p[i]).collect();
        let pos = e.iter().map(|v| v * v).sum::<f64>().sqrt();
        let mut rot = 0.0;
        if let Some(w) = &target {
            let r = rotation_error(&t, w);
            rot = r.iter().map(|v| v * v).sum::<f64>().sqrt();
            e.extend(r.iter().map(|v| v * scale));
        }
        Ok((e, pos, rot))
    };
    let moving: Vec<&Segment> = chain.iter().filter(|s| s.motion != Motion::Fixed).collect();
    let mut q = start.to_vec();
    let (mut e, mut pos, mut rot) = error(&q)?;
    let mut lambda = scale * 0.05;
    let mut iterations = 0u32;
    while (pos > tol_mm || rot > tol_rad) && lambda < scale * 1e6 {
        iterations += 1;
        let mut j = jacobian(chain, &q)?;
        j.truncate(e.len());
        for r in 3..j.len() { for v in j[r].iter_mut() { *v *= scale; } }
        let n = q.len();
        let jtj: Vec<Vec<f64>> = (0..n).map(|x| (0..n).map(|y| j.iter().map(|r| r[x] * r[y]).sum::<f64>() + if x == y { lambda * lambda } else { 0.0 }).collect()).collect();
        let jte: Vec<f64> = (0..n).map(|x| j.iter().zip(&e).map(|(r, v)| r[x] * v).sum()).collect();
        let Some(step) = solve(jtj, jte) else { break };
        let next: Vec<f64> = q.iter().zip(&step).zip(&moving).map(|((v, d), s)| {
            let mut n = v + d;
            if let Some(l) = s.lower { n = n.max(l); }
            if let Some(u) = s.upper { n = n.min(u); }
            n
        }).collect();
        let (ne, np, nr) = error(&next)?;
        let cost = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>();
        if cost(&ne) < cost(&e) * (1.0 - 1e-9) { q = next; e = ne; pos = np; rot = nr; lambda /= 2.0; } else { lambda *= 4.0; }
    }
    Ok(Ik { q, iterations, position_error_mm: pos, orientation_error_rad: rot, converged: pos <= tol_mm && rot <= tol_rad })
}

/// Positions reached over `samples` low-discrepancy joint vectors. Needs a stated range for every moving joint.
pub fn sample_workspace(chain: &[Segment], samples: usize) -> Result<Vec<[f64; 3]>, String> {
    let moving: Vec<&Segment> = chain.iter().filter(|s| s.motion != Motion::Fixed).collect();
    let mut ranges = Vec::new();
    for s in &moving {
        match (s.lower, s.upper) {
            (Some(l), Some(u)) if u >= l => ranges.push((l, u)),
            _ if s.motion == Motion::Revolute => ranges.push((-std::f64::consts::PI, std::f64::consts::PI)), // no stated limit: a full turn covers every pose
            _ => return Err(format!("prismatic joint `{}` states no travel: its workspace is unbounded", s.name)),
        }
    }
    // additive recurrence with the generalised golden ratio: deterministic, covers every joint at once
    let mut phi = 2.0f64;
    for _ in 0..64 { phi = (1.0 + phi).powf(1.0 / (moving.len() as f64 + 1.0)); }
    (0..samples).map(|i| {
        let q: Vec<f64> = ranges.iter().enumerate().map(|(k, (l, u))| l + (u - l) * ((0.5 + (i + 1) as f64 / phi.powi(k as i32 + 1)).fract())).collect();
        Ok(position(&forward(chain, &q)?))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dh(a: f64, alpha: f64) -> Segment { Segment { name: "j".into(), motion: Motion::Revolute, geometry: Geometry::Dh { a_mm: a, d_mm: 0.0, alpha_rad: alpha, theta_rad: 0.0 }, lower: None, upper: None } }
    fn close(a: f64, b: f64, tol: f64) -> bool { (a - b).abs() < tol }

    /// planar two-link arm: the closed form in any robotics textbook, det(J_xy) = l1 l2 sin(q2)
    #[test]
    fn planar_two_link_matches_the_closed_form() {
        let c = [dh(300.0, 0.0), dh(200.0, 0.0)];
        let q = [0.4, 1.1];
        let p = position(&forward(&c, &q).unwrap());
        assert!(close(p[0], 300.0 * 0.4f64.cos() + 200.0 * 1.5f64.cos(), 1e-9));
        assert!(close(p[1], 300.0 * 0.4f64.sin() + 200.0 * 1.5f64.sin(), 1e-9));
        let j = jacobian(&c, &q).unwrap();
        assert!(close(j[0][0] * j[1][1] - j[0][1] * j[1][0], 300.0 * 200.0 * 1.1f64.sin(), 1e-6));
    }

    /// the analytic Jacobian against finite differences of the forward map (a different route to the same quantity), DH and frame chains
    #[test]
    fn jacobian_matches_finite_differences() {
        let frame = Segment { name: "f".into(), motion: Motion::Revolute, geometry: Geometry::Frame { origin_mm: [10.0, 0.0, 120.0], rpy_rad: [0.3, -0.2, 0.5], axis: [0.0, 1.0, 1.0] }, lower: None, upper: None };
        let slide = Segment { name: "p".into(), motion: Motion::Prismatic, geometry: Geometry::Frame { origin_mm: [80.0, 0.0, 0.0], rpy_rad: [0.0; 3], axis: [1.0, 0.0, 0.0] }, lower: None, upper: None };
        let c = [dh(150.0, 1.2), frame, slide, dh(90.0, -0.7)];
        let q = [0.3, -0.8, 25.0, 0.9];
        let j = jacobian(&c, &q).unwrap();
        for k in 0..4 {
            let (mut hi, mut lo) = (q, q);
            hi[k] += 1e-6; lo[k] -= 1e-6;
            let (a, b) = (position(&forward(&c, &hi).unwrap()), position(&forward(&c, &lo).unwrap()));
            for r in 0..3 { assert!(close(j[r][k], (a[r] - b[r]) / 2e-6, 1e-4), "row {r} col {k}"); }
        }
    }

    #[test]
    fn inverse_reaches_a_reachable_point_and_says_when_it_cannot() {
        let c = [dh(300.0, 0.0), dh(200.0, 0.0)];
        let p = position(&forward(&c, &[0.7, -0.9]).unwrap());
        let ik = inverse(&c, p, None, &[0.1, 0.1]).unwrap();
        assert!(ik.converged, "{}", ik.position_error_mm);
        let far = inverse(&c, [900.0, 0.0, 0.0], None, &[0.1, 0.1]).unwrap();
        assert!(!far.converged && close(far.position_error_mm, 400.0, 0.1));
    }

    #[test]
    fn a_straight_arm_is_singular_and_the_workspace_is_the_annulus() {
        let c = [dh(300.0, 0.0), dh(200.0, 0.0)];
        let linear = |q: &[f64]| singular_values(&jacobian(&c, q).unwrap()[..2].to_vec());
        assert!(linear(&[0.2, 0.0])[1] < 1e-6);
        assert!(linear(&[0.2, 1.3])[1] > 50.0);
        let r: Vec<f64> = sample_workspace(&c, 4000).unwrap().iter().map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).collect();
        let (min, max) = (r.iter().cloned().fold(f64::MAX, f64::min), r.iter().cloned().fold(0.0, f64::max));
        assert!(min >= 100.0 - 1e-9 && min < 103.0 && max <= 500.0 + 1e-9 && max > 497.0, "{min} {max}");
        assert!(forward(&c, &[0.0]).is_err());
    }
}
