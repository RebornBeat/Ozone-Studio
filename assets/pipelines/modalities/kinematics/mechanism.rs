//! GEAR-TRAIN and CAM-FOLLOWER computation (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14). Only what the input states is used: which gears mesh must be stated
//! (a flat gear list says nothing about it) and a cam profile is read only when its meaning is stated.

use std::collections::BTreeMap;

pub struct Gear<'a> { pub name: &'a str, pub teeth: u32, pub module_mm: f64, pub pressure_angle_deg: f64, pub is_driver: bool }

#[derive(Debug, Clone, PartialEq)]
pub struct MeshPair { pub a: usize, pub b: usize, pub ratio_a_over_b: f64 }

#[derive(Debug, Clone)]
pub struct Train {
    pub meshes: Vec<MeshPair>,
    /// per gear: |angular speed| relative to the driver; None = not connected to a driver through the stated meshes
    pub speed_ratio: Vec<Option<f64>>,
}

/// Speed magnitudes only: the direction of rotation depends on external / internal teeth, which a gear spec does not state.
pub fn gear_train(gears: &[Gear<'_>], meshes: &[[String; 2]]) -> Result<Train, String> {
    if meshes.is_empty() { return Err("no mesh pair is stated: which gears mesh cannot be read from a gear list".to_string()); }
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, g) in gears.iter().enumerate() {
        if g.teeth == 0 { return Err(format!("gear `{}` states no teeth", g.name)); }
        if index.insert(g.name, i).is_some() { return Err(format!("two gears are named `{}`", g.name)); }
    }
    let mut pairs = Vec::new();
    for [x, y] in meshes {
        let (Some(&a), Some(&b)) = (index.get(x.as_str()), index.get(y.as_str())) else { return Err(format!("mesh `{x}` - `{y}` names a gear that is not listed")) };
        if a == b { return Err(format!("gear `{x}` cannot mesh with itself")); }
        if (gears[a].module_mm - gears[b].module_mm).abs() > 1e-9 { return Err(format!("`{x}` and `{y}` have different modules: they cannot mesh")); }
        if (gears[a].pressure_angle_deg - gears[b].pressure_angle_deg).abs() > 1e-9 { return Err(format!("`{x}` and `{y}` have different pressure angles: they cannot mesh")); }
        pairs.push(MeshPair { a, b, ratio_a_over_b: gears[a].teeth as f64 / gears[b].teeth as f64 });
    }
    let drivers: Vec<usize> = gears.iter().enumerate().filter(|(_, g)| g.is_driver).map(|(i, _)| i).collect();
    if drivers.len() != 1 { return Err(format!("exactly one driver gear is needed, {} are marked", drivers.len())); }
    let mut speed: Vec<Option<f64>> = vec![None; gears.len()];
    speed[drivers[0]] = Some(1.0);
    let mut queue = vec![drivers[0]];
    while let Some(x) = queue.pop() {
        let from = speed[x].unwrap_or(1.0);
        for p in &pairs {
            // meshing gears share pitch-line speed: w_other = w_x * z_x / z_other
            let other = if p.a == x { p.b } else if p.b == x { p.a } else { continue };
            let w = from * gears[x].teeth as f64 / gears[other].teeth as f64;
            match speed[other] {
                None => { speed[other] = Some(w); queue.push(other); }
                Some(have) if (have - w).abs() > 1e-9 * have.abs().max(w.abs()) => return Err(format!("the stated meshes give `{}` two different speeds: the train cannot turn", gears[other].name)),
                Some(_) => {}
            }
        }
    }
    Ok(Train { meshes: pairs, speed_ratio: speed })
}

/// A displacement diagram (cam angle in degrees, follower lift in mm), one revolution, at a constant rpm → per sample (angle, lift, velocity mm/s, acceleration mm/s²) by
/// central differences over the neighbouring samples (periodic).
pub fn cam_motion(profile: &[[f64; 2]], rpm: f64) -> Result<Vec<[f64; 4]>, String> {
    let n = profile.len();
    if n < 3 { return Err("a displacement diagram needs at least 3 samples".to_string()); }
    if !(rpm > 0.0) { return Err("the cam speed (rpm) must be positive".to_string()); }
    if profile.iter().any(|p| !(p[0] >= 0.0 && p[0] < 360.0) || !p[1].is_finite()) { return Err("cam angles must lie in [0, 360) and lifts must be finite".to_string()); }
    if profile.windows(2).any(|w| w[1][0] <= w[0][0]) { return Err("cam angles must be strictly increasing".to_string()); }
    let omega = rpm * std::f64::consts::TAU / 60.0; // rad/s
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p, c, q) = (profile[(i + n - 1) % n], profile[i], profile[(i + 1) % n]);
        let before = (c[0] - p[0]).rem_euclid(360.0).to_radians();
        let after = (q[0] - c[0]).rem_euclid(360.0).to_radians();
        // three-point formulas for unequal spacing
        let d1 = (q[1] * before * before - p[1] * after * after + c[1] * (after * after - before * before)) / (before * after * (before + after));
        let d2 = 2.0 * (q[1] * before + p[1] * after - c[1] * (before + after)) / (before * after * (before + after));
        out.push([c[0], c[1], d1 * omega, d2 * omega * omega]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g(name: &str, teeth: u32, is_driver: bool) -> Gear<'_> { Gear { name, teeth, module_mm: 2.0, pressure_angle_deg: 20.0, is_driver } }

    #[test]
    fn a_two_stage_train_and_its_refusals() {
        let gears = [g("in", 10, true), g("mid", 20, false), g("out", 40, false), g("loose", 12, false)];
        let m = |a: &str, b: &str| [a.to_string(), b.to_string()];
        let t = gear_train(&gears, &[m("in", "mid"), m("mid", "out")]).unwrap();
        assert_eq!(t.speed_ratio, vec![Some(1.0), Some(0.5), Some(0.25), None]);
        assert_eq!(t.meshes[0].ratio_a_over_b, 0.5);
        assert!(gear_train(&gears, &[]).is_err());
        assert!(gear_train(&gears, &[m("in", "nobody")]).is_err());
        assert!(gear_train(&gears, &[m("in", "mid"), m("mid", "out"), m("out", "in")]).is_ok(), "a consistent loop of external ratios agrees in magnitude");
    }

    #[test]
    fn a_sinusoidal_lift_gives_its_derivatives() {
        let profile: Vec<[f64; 2]> = (0..360).map(|d| [d as f64, 5.0 * (d as f64).to_radians().sin()]).collect();
        let r = cam_motion(&profile, 60.0).unwrap();
        let w = std::f64::consts::TAU;
        assert!((r[0][2] - 5.0 * w).abs() < 0.01, "velocity at 0 deg");
        assert!((r[90][3] + 5.0 * w * w).abs() < 0.1, "acceleration at 90 deg");
        assert!(cam_motion(&profile[..2], 60.0).is_err());
        assert!(cam_motion(&[[0.0, 1.0], [0.0, 2.0], [10.0, 1.0]], 60.0).is_err());
    }
}
