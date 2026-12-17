//! Volume of an IGES "skin": trimmed NURBS surfaces (144 on 128) with no solid or shell entity (2026-12-13), the common form of
//! an IGES export. Each face is integrated over its own (u, v) boundary. Which way a face points is not stated, so neighbours are
//! oriented against each other (a shared edge must be run once each way); a skin with unpaired edges gets no volume.

use std::collections::HashMap;

use super::freeform::{Curve, Free};

type P = [f64; 3];

fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: P, b: P) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: P, b: P) -> P { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

/// A trimmed face: its surface, and its loops as pieces (one per boundary curve) of (u, v) samples in an even number of steps.
/// The first loop is the outer one.
pub struct Skin {
    pub surface: Free,
    pub loops: Vec<Vec<Vec<(f64, f64)>>>,
}

/// samples along a parameter-space curve: `at(t)` over [a, b], even, finer for splines with many spans
pub fn sample(curve: &Curve, from: f64, to: f64) -> Vec<(f64, f64)> {
    let spans = match curve { Curve::Spline { knots, .. } => knots.windows(2).filter(|w| w[1] > w[0]).count().max(1), _ => 1 };
    let n = (spans * 32).max(64);
    (0..=n).map(|i| { let p = curve.at(from + (to - from) * i as f64 / n as f64); (p[0], p[1]) }).collect()
}

fn gauss(a: f64, b: f64, breaks: &[f64], f: impl Fn(f64) -> f64) -> f64 {
    const X: [f64; 4] = [0.1834346424956498, 0.5255324099163290, 0.7966664774136267, 0.9602898564975363];
    const W: [f64; 4] = [0.3626837833783620, 0.3137066458778873, 0.2223810344533745, 0.1012285362903763];
    let (lo, hi) = (a.min(b), a.max(b));
    let mut cuts: Vec<f64> = breaks.iter().copied().filter(|x| *x > lo && *x < hi).collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let pts: Vec<f64> = std::iter::once(lo).chain(cuts).chain([hi]).collect();
    let sum: f64 = pts.windows(2).map(|w| {
        let (mid, half) = ((w[0] + w[1]) / 2.0, (w[1] - w[0]) / 2.0);
        (0..4).map(|i| W[i] * (f(mid + half * X[i]) + f(mid - half * X[i]))).sum::<f64>() * half
    }).sum();
    if a <= b { sum } else { -sum }
}

/// (flux with the surface's own normal, outer loop taken counter-clockwise in (u, v)), and whether each loop must be reversed
fn face_flux(face: &Skin) -> (f64, Vec<bool>) {
    let s = &face.surface;
    let v0 = s.domain().1 .0;
    let breaks = s.breaks_v();
    let integrand = |u: f64, v: f64| { let (r, ru, rv) = s.at(u, v); dot(r, cross(ru, rv)) / 3.0 };
    let (mut total, mut reversed) = (0.0, Vec::new());
    for (li, pieces) in face.loops.iter().enumerate() {
        let (mut flux, mut area) = (0.0, 0.0);
        for piece in pieces {
            let h = |p: (f64, f64)| gauss(v0, p.1, &breaks, |t| integrand(p.0, t));
            for w in piece.windows(3).step_by(2) {
                let (a, m, b) = (w[0], w[1], w[2]);
                let d = (-3.0 * a.0 + 4.0 * m.0 - b.0, b.0 - a.0, a.0 - 4.0 * m.0 + 3.0 * b.0);
                flux -= (h(a) * d.0 + 4.0 * h(m) * d.1 + h(b) * d.2) / 6.0;
            }
            for w in piece.windows(2) { area += (w[0].0 * w[1].1 - w[1].0 * w[0].1) / 2.0; }
        }
        // the outer loop goes counter-clockwise, holes clockwise
        let flip = (area < 0.0) == (li == 0);
        total += if flip { -flux } else { flux };
        reversed.push(flip);
    }
    (total, reversed)
}

/// Volume of each closed piece of skin, or why there is none.
pub fn volumes(faces: &[Skin]) -> Vec<Result<f64, String>> {
    if faces.is_empty() { return Vec::new(); }
    let fluxes: Vec<(f64, Vec<bool>)> = faces.iter().map(face_flux).collect();
    // boundary segments in space, in the direction each face runs them
    let mut segs: Vec<(usize, P, P)> = Vec::new();
    for (i, f) in faces.iter().enumerate() {
        for (li, pieces) in f.loops.iter().enumerate() {
            for piece in pieces {
                let mut pts: Vec<P> = piece.iter().map(|p| f.surface.point(p.0, p.1)).collect();
                if fluxes[i].1[li] { pts.reverse(); }
                segs.extend(pts.windows(2).map(|w| (i, w[0], w[1])));
            }
        }
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for s in &segs { for k in 0..3 { lo[k] = lo[k].min(s.1[k]); hi[k] = hi[k].max(s.1[k]); } }
    let diag = dot(sub(hi, lo), sub(hi, lo)).sqrt();
    if !(diag > 0.0) { return vec![Err("the faces have no extent".to_string())]; }
    let tol = diag * 2e-3;
    segs.retain(|s| dot(sub(s.2, s.1), sub(s.2, s.1)).sqrt() > diag * 1e-7); // poles and collapsed edges
    let longest = segs.iter().map(|s| dot(sub(s.2, s.1), sub(s.2, s.1)).sqrt()).fold(0.0, f64::max);
    let cell = (longest + tol).max(diag / 200.0);
    let key = |p: P| [0, 1, 2].map(|k| (p[k] / cell).floor() as i64);
    let mid = |s: &(usize, P, P)| [0, 1, 2].map(|k| (s.1[k] + s.2[k]) / 2.0);
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (n, s) in segs.iter().enumerate() { grid.entry(key(mid(s))).or_default().push(n); }
    // pair every segment with the nearest other one running along the same place
    let mut relation: HashMap<(usize, usize), f64> = HashMap::new();
    let mut unpaired = vec![0usize; faces.len()];
    for (n, s) in segs.iter().enumerate() {
        let (m, c, dir) = (mid(s), key(mid(s)), sub(s.2, s.1));
        let mut best: Option<(f64, usize, f64)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &o in grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz]).map(|v| v.as_slice()).unwrap_or(&[]) {
                        if o == n { continue; }
                        let t = &segs[o];
                        let e = sub(t.2, t.1);
                        let along = (dot(sub(m, t.1), e) / dot(e, e)).clamp(0.0, 1.0);
                        let q = [0, 1, 2].map(|k| t.1[k] + along * e[k]);
                        let d = dot(sub(m, q), sub(m, q)).sqrt();
                        let cos = dot(dir, e) / (dot(dir, dir) * dot(e, e)).sqrt();
                        // another face at this place; or this face again, at its seam, running the other way
                        if d < tol && cos.abs() > 0.7 && (t.0 != s.0 || cos < 0.0) && best.map_or(true, |b| (t.0 == s.0, d) < (b.1 == s.0, b.0)) { best = Some((d, t.0, cos)); }
                    }
                }
            }
        }
        match best {
            Some((_, other, cos)) if other != s.0 => *relation.entry((s.0, other)).or_insert(0.0) += cos.signum(),
            Some(_) => {}
            None => unpaired[s.0] += 1,
        }
    }
    let mut next: Vec<Vec<(usize, f64)>> = vec![Vec::new(); faces.len()];
    for (&(a, b), &vote) in &relation {
        if vote != 0.0 { next[a].push((b, vote.signum())); next[b].push((a, vote.signum())); }
    }
    // walk each connected piece, orienting each face against the one it was reached from
    let mut sign = vec![0.0f64; faces.len()];
    let mut out = Vec::new();
    for start in 0..faces.len() {
        if sign[start] != 0.0 { continue; }
        sign[start] = 1.0;
        let (mut stack, mut group) = (vec![start], Vec::new());
        let mut clash = false;
        while let Some(f) = stack.pop() {
            group.push(f);
            for &(g, d) in &next[f] {
                let want = -sign[f] * d;
                if sign[g] == 0.0 { sign[g] = want; stack.push(g); } else if sign[g] != want { clash = true; }
            }
        }
        let total_segs = segs.iter().filter(|s| group.contains(&s.0)).count().max(1);
        let lone: usize = group.iter().map(|&f| unpaired[f]).sum();
        out.push(if lone > 0 {
            Err(format!("{} faces do not close: {lone} of {total_segs} boundary segments have no neighbour within {tol:.4} (0.2% of the model diagonal; not calibrated)", group.len()))
        } else if clash {
            Err(format!("{} faces cannot be oriented consistently", group.len()))
        } else {
            Ok(group.iter().map(|&f| sign[f] * fluxes[f].0).sum::<f64>().abs())
        });
    }
    out
}
