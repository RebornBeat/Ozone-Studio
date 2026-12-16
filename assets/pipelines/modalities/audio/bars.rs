//! 2026-12-16 implied structure: the BAR a beat falls in, from STATED downbeats. Bar 1 opens at the first downbeat; a beat before it is a pickup and has no bar. With no downbeats there are no bars.

pub fn bar_of(t: f32, downbeats: &[f32]) -> Option<usize> {
    let n = downbeats.iter().filter(|d| d.is_finite() && **d <= t + 1e-3).count();
    (n > 0).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::bar_of;
    #[test]
    fn a_pickup_has_no_bar() { assert_eq!(bar_of(0.2, &[1.0, 3.0]), None); }
    #[test]
    fn a_downbeat_opens_its_bar() { assert_eq!(bar_of(3.0, &[1.0, 3.0]), Some(2)); }
    #[test]
    fn a_beat_between_downbeats_belongs_to_the_earlier() { assert_eq!(bar_of(2.5, &[3.0, 1.0]), Some(1)); }
    #[test]
    fn no_downbeats_no_bars() { assert_eq!(bar_of(2.5, &[]), None); }
}
