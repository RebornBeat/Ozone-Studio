//! 2026-12-16 implied structure: the ANGLE between two fitted planes, from their normals (0 = parallel, 90 = perpendicular; a normal's sign carries no meaning here). The angle is recorded as measured: no tolerance is invented to call a pair "parallel".

pub fn degrees(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    let n = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (la, lb) = (n(a), n(b));
    if !(la.is_finite() && lb.is_finite() && la > 1e-12 && lb > 1e-12) { return None; }
    let cos = ((a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (la * lb)).abs().min(1.0);
    Some(cos.acos().to_degrees())
}

#[cfg(test)]
mod tests {
    use super::degrees;
    #[test]
    fn parallel() { assert!(degrees([0.0, 0.0, 1.0], [0.0, 0.0, 3.0]).unwrap() < 1e-6); }
    #[test]
    fn opposite_normals_are_the_same_plane_direction() { assert!(degrees([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]).unwrap() < 1e-6); }
    #[test]
    fn perpendicular() { assert!((degrees([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap() - 90.0).abs() < 1e-9); }
    #[test]
    fn forty_five() { assert!((degrees([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]).unwrap() - 45.0).abs() < 1e-9); }
    #[test]
    fn a_zero_normal_has_no_angle() { assert!(degrees([0.0; 3], [1.0, 0.0, 0.0]).is_none()); }
}
