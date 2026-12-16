//! 2026-12-16 implied structure: INTER-HEMISPHERIC ASYMMETRY of a homologous electrode pair, per band: ln(right power) - ln(left power) (the index as Davidson's frontal-asymmetry literature writes it).
//! A measurement only. No reading of what an asymmetry means is attached. A band is left out, with the reason, when either side lacks exactly one positive finite power for it.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// One measured band power: (band name, low Hz, high Hz, absolute power).
pub type Band = (String, f32, f32, f32);

pub fn index(left: &[Band], right: &[Band]) -> (Map<String, Value>, Vec<String>) {
    let by = |side: &[Band]| {
        let mut m: BTreeMap<String, Vec<(f32, f32, f32)>> = BTreeMap::new();
        for (name, lo, hi, p) in side { m.entry(name.clone()).or_default().push((*lo, *hi, *p)); }
        m
    };
    let (l, r) = (by(left), by(right));
    let mut out = Map::new();
    let mut gaps = Vec::new();
    let mut names: Vec<&String> = l.keys().chain(r.keys()).collect();
    names.sort();
    names.dedup();
    for name in names {
        match (l.get(name).map(Vec::as_slice), r.get(name).map(Vec::as_slice)) {
            (Some([(llo, lhi, lp)]), Some([(rlo, rhi, rp)])) => {
                if llo != rlo || lhi != rhi { gaps.push(format!("{name}: the two sides were measured over different frequency limits")); }
                else if !(lp.is_finite() && rp.is_finite() && *lp > 0.0 && *rp > 0.0) { gaps.push(format!("{name}: a power is not positive and finite")); }
                else { out.insert(name.clone(), json!({ "ln_right_minus_ln_left": (*rp as f64).ln() - (*lp as f64).ln(), "left_power": lp, "right_power": rp })); }
            }
            (Some(_), Some(_)) => gaps.push(format!("{name}: more than one power is stated for a side (time windows), so no single index is formed")),
            _ => gaps.push(format!("{name}: measured on one side only")),
        }
    }
    (out, gaps)
}

#[cfg(test)]
mod tests {
    use super::index;
    fn b(p: f32) -> Vec<super::Band> { vec![("Alpha".to_string(), 8.0, 13.0, p)] }

    #[test]
    fn equal_power_is_zero() {
        let (o, g) = index(&b(4.0), &b(4.0));
        assert!(o["Alpha"]["ln_right_minus_ln_left"].as_f64().unwrap().abs() < 1e-12);
        assert!(g.is_empty());
    }
    #[test]
    fn e_times_more_on_the_right_is_one() {
        let (o, _) = index(&b(1.0), &b(std::f32::consts::E));
        assert!((o["Alpha"]["ln_right_minus_ln_left"].as_f64().unwrap() - 1.0).abs() < 1e-6);
    }
    #[test]
    fn zero_power_gives_no_index() {
        let (o, g) = index(&b(0.0), &b(4.0));
        assert!(o.is_empty() && g.len() == 1);
    }
    #[test]
    fn one_sided_gives_no_index() {
        let (o, g) = index(&b(2.0), &[]);
        assert!(o.is_empty() && g[0].contains("one side"));
    }
    #[test]
    fn several_windows_give_no_index() {
        let mut two = b(2.0);
        two.extend(b(3.0));
        assert!(index(&two, &b(4.0)).0.is_empty());
    }
}
