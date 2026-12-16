//! 2026-12-16 implied structure: the RANGE ORDER of the echoes of one ping. That one echo returned from nearer than another is measured. WHICH echo is the seabed is not: the strongest is often the bottom and
//! sometimes a school of fish or a second multiple, so the strongest is recorded as the strongest and nothing here is labelled "bottom".

use std::collections::BTreeMap;

pub struct E { pub id: u64, pub ping: u32, pub range_m: f32, pub strength_db: f32 }

pub struct Ping { pub ping: u32, pub by_range: Vec<u64>, pub strongest: Option<u64> }

/// Pings with two or more echoes of finite range. Echoes at exactly equal range keep their input order.
pub fn pings(echoes: &[E]) -> Vec<Ping> {
    let mut by: BTreeMap<u32, Vec<&E>> = BTreeMap::new();
    for e in echoes { if e.range_m.is_finite() { by.entry(e.ping).or_default().push(e); } }
    by.into_iter().filter(|(_, v)| v.len() > 1).map(|(ping, mut v)| {
        v.sort_by(|a, b| a.range_m.total_cmp(&b.range_m));
        let strongest = v.iter().filter(|e| e.strength_db.is_finite()).max_by(|a, b| a.strength_db.total_cmp(&b.strength_db)).map(|e| e.id);
        Ping { ping, by_range: v.iter().map(|e| e.id).collect(), strongest }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::{pings, E};
    fn e(id: u64, ping: u32, r: f32, s: f32) -> E { E { id, ping, range_m: r, strength_db: s } }

    #[test]
    fn echoes_are_ordered_by_range_within_a_ping() {
        let p = pings(&[e(1, 7, 40.0, -30.0), e(2, 7, 12.0, -60.0), e(3, 7, 25.0, -55.0)]);
        assert_eq!(p[0].by_range, vec![2, 3, 1]);
        assert_eq!(p[0].strongest, Some(1));
    }
    #[test]
    fn pings_do_not_mix() {
        let p = pings(&[e(1, 1, 10.0, 0.0), e(2, 2, 5.0, 0.0), e(3, 1, 3.0, 0.0), e(4, 2, 9.0, 0.0)]);
        assert_eq!((p[0].by_range.clone(), p[1].by_range.clone()), (vec![3, 1], vec![2, 4]));
    }
    #[test]
    fn one_echo_has_no_order() { assert!(pings(&[e(1, 1, 10.0, 0.0)]).is_empty()); }
    #[test]
    fn an_echo_without_a_range_takes_no_part() { assert!(pings(&[e(1, 1, f32::NAN, 0.0), e(2, 1, 4.0, 0.0)]).is_empty()); }
}
