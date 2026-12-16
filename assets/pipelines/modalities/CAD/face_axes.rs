//! 2026-12-16: PARALLEL, PERPENDICULAR and CONCENTRIC from the B-rep's own surfaces. A planar face has a normal; a cylindrical, conical or toroidal face has an axis (a point and a direction).
//! Faces are grouped, not compared pairwise into edges: faces whose normal or axis directions agree share one DIRECTION, two directions at 90 degrees are PERPENDICULAR, and axial faces on the same line share one AXIS.
//! Tolerances are numerical (the file's printed precision), stated below. Only faces of the same body are related: two bodies may be written in different placements.

/// sine / cosine bound for "the same direction" and "at 90 degrees"
pub const ANGULAR: f64 = 1e-6;
/// millimetres, for "the same line"
pub const LINEAR_MM: f64 = 1e-4;

pub struct F { pub id: u64, pub body: u64, pub dir: [f64; 3], pub origin_mm: Option<[f64; 3]> }

pub struct Direction { pub body: u64, pub dir: [f64; 3], pub faces: Vec<u64> }
pub struct Axis { pub body: u64, pub origin_mm: [f64; 3], pub dir: [f64; 3], pub faces: Vec<u64> }
pub struct Relations { pub directions: Vec<Direction>, pub perpendicular: Vec<(usize, usize)>, pub axes: Vec<Axis> }

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: [f64; 3]) -> f64 { dot(a, a).sqrt() }
fn unit(a: [f64; 3]) -> Option<[f64; 3]> { let n = norm(a); (n.is_finite() && n > 1e-12).then(|| [a[0] / n, a[1] / n, a[2] / n]) }

/// `origin_mm` is given for axial faces only. Directions are kept when two or more faces share one or when one takes part in a right angle; axes when two or more faces share one.
pub fn relate(faces: &[F]) -> Relations {
    let mut all: Vec<Direction> = Vec::new();
    let mut axes: Vec<Axis> = Vec::new();
    for f in faces {
        let Some(d) = unit(f.dir) else { continue };
        match all.iter_mut().find(|c| c.body == f.body && norm(cross(c.dir, d)) <= ANGULAR) {
            Some(c) => c.faces.push(f.id),
            None => all.push(Direction { body: f.body, dir: d, faces: vec![f.id] }),
        }
        let Some(o) = f.origin_mm.filter(|o| o.iter().all(|x| x.is_finite())) else { continue };
        match axes.iter_mut().find(|a| a.body == f.body && norm(cross(a.dir, d)) <= ANGULAR && norm(cross([o[0] - a.origin_mm[0], o[1] - a.origin_mm[1], o[2] - a.origin_mm[2]], a.dir)) <= LINEAR_MM) {
            Some(a) => a.faces.push(f.id),
            None => axes.push(Axis { body: f.body, origin_mm: o, dir: d, faces: vec![f.id] }),
        }
    }
    let mut right: Vec<(usize, usize)> = Vec::new();
    for i in 0..all.len() {
        for j in (i + 1)..all.len() {
            if all[i].body == all[j].body && dot(all[i].dir, all[j].dir).abs() <= ANGULAR { right.push((i, j)); }
        }
    }
    let mut keep: Vec<Option<usize>> = vec![None; all.len()];
    let mut directions = Vec::new();
    for (i, c) in all.into_iter().enumerate() {
        if c.faces.len() > 1 || right.iter().any(|p| p.0 == i || p.1 == i) { keep[i] = Some(directions.len()); directions.push(c); }
    }
    let perpendicular = right.into_iter().filter_map(|(i, j)| Some((keep[i]?, keep[j]?))).collect();
    axes.retain(|a| a.faces.len() > 1);
    Relations { directions, perpendicular, axes }
}

#[cfg(test)]
mod tests {
    use super::{relate, F};
    fn plane(id: u64, dir: [f64; 3]) -> F { F { id, body: 1, dir, origin_mm: None } }
    fn cyl(id: u64, dir: [f64; 3], o: [f64; 3]) -> F { F { id, body: 1, dir, origin_mm: Some(o) } }

    #[test]
    fn a_box_has_three_directions_of_two_faces_and_three_right_angles() {
        let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let r = relate(&[plane(1, x), plane(2, [-1.0, 0.0, 0.0]), plane(3, y), plane(4, [0.0, -1.0, 0.0]), plane(5, z), plane(6, [0.0, 0.0, -1.0])]);
        assert_eq!(r.directions.iter().map(|d| d.faces.len()).collect::<Vec<_>>(), vec![2, 2, 2]);
        assert_eq!(r.perpendicular.len(), 3);
        assert!(r.axes.is_empty());
    }
    #[test]
    fn a_tube_has_one_axis_with_both_walls() {
        let r = relate(&[cyl(1, [0.0, 0.0, 1.0], [5.0, 5.0, 0.0]), cyl(2, [0.0, 0.0, -1.0], [5.0, 5.0, 30.0])]);
        assert_eq!(r.axes.len(), 1);
        assert_eq!(r.axes[0].faces, vec![1, 2]);
    }
    #[test]
    fn parallel_holes_side_by_side_are_not_concentric() {
        let r = relate(&[cyl(1, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0]), cyl(2, [0.0, 0.0, 1.0], [10.0, 0.0, 0.0])]);
        assert!(r.axes.is_empty());
        assert_eq!(r.directions.len(), 1);
    }
    #[test]
    fn a_lone_oblique_face_is_related_to_nothing() {
        let r = relate(&[plane(1, [1.0, 1.0, 1.0])]);
        assert!(r.directions.is_empty() && r.perpendicular.is_empty());
    }
    #[test]
    fn faces_of_two_bodies_are_not_related() {
        let r = relate(&[plane(1, [0.0, 0.0, 1.0]), F { id: 2, body: 2, dir: [0.0, 0.0, 1.0], origin_mm: None }]);
        assert!(r.directions.is_empty());
    }
}
