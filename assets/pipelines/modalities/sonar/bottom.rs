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

/// The question put to the judge for one channel: what was measured about the strongest echo of each ping. None with fewer than two pings (there is no series to judge).
pub fn question(freq_hz: i64, pings: &[Ping], echoes: &[crate::SonarEcho], stated_bottom: &str) -> Option<String> {
    let mut ranges: Vec<f64> = Vec::new();
    let mut farthest = 0usize;
    for p in pings {
        let Some(id) = p.strongest else { continue };
        let Some(e) = echoes.iter().find(|e| e.echo_id == id) else { continue };
        ranges.push(e.range_m as f64);
        if p.by_range.last() == Some(&id) { farthest += 1; }
    }
    if ranges.len() < 2 { return None; }
    let median = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); let n = v.len(); if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 } };
    let step = median(ranges.windows(2).map(|w| (w[1] - w[0]).abs()).collect());
    let (lo, hi) = ranges.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, r| (a.0.min(*r), a.1.max(*r)));
    Some(format!("A {freq_hz} Hz echosounder channel. In each of {} pings the strongest echo was taken. Its range is {lo:.2} m at the least, {:.2} m at the median and {hi:.2} m at the most; the median change from one ping to the next is {step:.2} m; in {farthest} of the {} pings it is also the farthest echo detected. The file's stated bottom type is {stated_bottom}. A seabed return is normally strong, present ping after ping and continuous in range; a fish school comes and goes or jumps in range, and a second multiple sits near twice the seabed's range. Do these strongest echoes trace the seabed?", ranges.len(), median(ranges.clone()), ranges.len()))
}

#[cfg(test)]
mod tests {
    use super::{pings, question, E};
    #[test]
    fn the_question_states_what_was_measured() {
        let raw = [e(1, 1, 50.0, -20.0), e(2, 1, 12.0, -60.0), e(3, 2, 51.0, -21.0), e(4, 2, 9.0, -58.0)];
        let echoes: Vec<crate::SonarEcho> = raw.iter().map(|x| crate::SonarEcho { echo_id: x.id, range_m: x.range_m, ..Default::default() }).collect();
        let q = question(38000, &pings(&raw), &echoes, "Unknown").unwrap();
        assert!(q.contains("2 pings") && q.contains("in 2 of the 2 pings") && q.contains("next is 1.00 m"), "{q}");
    }
    #[test]
    fn one_ping_is_not_a_series() {
        let raw = [e(1, 1, 50.0, -20.0), e(2, 1, 12.0, -60.0)];
        let echoes: Vec<crate::SonarEcho> = raw.iter().map(|x| crate::SonarEcho { echo_id: x.id, range_m: x.range_m, ..Default::default() }).collect();
        assert!(question(38000, &pings(&raw), &echoes, "Unknown").is_none());
    }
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
