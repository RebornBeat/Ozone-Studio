//! 2026-12-16 implied structure: HARMONIC CANDIDATES. The k-th harmonic of a carrier at f0 is at k*f0. Two detected signals are NOMINATED when the higher one's centre lies within the two stated bandwidths' reach of k*f0, k >= 2.
//! A nomination only: two unrelated transmitters can sit at an integer ratio. A signal without a positive stated frequency and bandwidth takes no part, and a tolerance as wide as f0/2 (every frequency would match) nominates nothing.

pub struct S { pub id: u64, pub freq_hz: f64, pub bandwidth_hz: f64 }

#[derive(Debug, PartialEq)]
pub struct Candidate { pub harmonic: u64, pub carrier: u64, pub k: u64, pub offset_hz: f64, pub tolerance_hz: f64 }

pub fn candidates(signals: &[S]) -> Vec<Candidate> {
    let usable = |s: &S| s.freq_hz.is_finite() && s.freq_hz > 0.0 && s.bandwidth_hz.is_finite() && s.bandwidth_hz > 0.0;
    let mut out = Vec::new();
    for lo in signals.iter().filter(|s| usable(s)) {
        for hi in signals.iter().filter(|s| usable(s) && s.freq_hz > lo.freq_hz) {
            let k = (hi.freq_hz / lo.freq_hz).round();
            if k < 2.0 { continue; }
            let tolerance = (hi.bandwidth_hz + k * lo.bandwidth_hz) / 2.0;
            if tolerance >= lo.freq_hz / 2.0 { continue; }
            let offset = hi.freq_hz - k * lo.freq_hz;
            if offset.abs() <= tolerance { out.push(Candidate { harmonic: hi.id, carrier: lo.id, k: k as u64, offset_hz: offset, tolerance_hz: tolerance }); }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{candidates, S};
    fn s(id: u64, f: f64, bw: f64) -> S { S { id, freq_hz: f, bandwidth_hz: bw } }
    #[test]
    fn the_third_harmonic_is_nominated() {
        let c = candidates(&[s(1, 100e6, 10e3), s(2, 300.005e6, 20e3)]);
        assert_eq!((c.len(), c[0].carrier, c[0].harmonic, c[0].k), (1, 1, 2, 3));
    }
    #[test]
    fn off_an_integer_ratio_is_not() { assert!(candidates(&[s(1, 100e6, 10e3), s(2, 250e6, 10e3)]).is_empty()); }
    #[test]
    fn no_bandwidth_no_nomination() { assert!(candidates(&[s(1, 100e6, 0.0), s(2, 200e6, 10e3)]).is_empty()); }
    #[test]
    fn a_tolerance_wider_than_the_spacing_nominates_nothing() { assert!(candidates(&[s(1, 1e6, 2e6), s(2, 2e6, 1e3)]).is_empty()); }
}
