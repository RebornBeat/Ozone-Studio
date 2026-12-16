//! 2026-12-16 implied structure: BOX CONTAINMENT. One object's world axis-aligned box lies inside another's. This is a fact about the BOXES: a cup on a shelf unit is inside the unit's box without being inside the unit.

/// (inner, outer) id pairs. Identical boxes contain neither way; a box with a non-finite or inverted bound takes no part.
pub fn pairs(boxes: &[(u64, [f64; 3], [f64; 3])]) -> Vec<(u64, u64)> {
    let valid: Vec<_> = boxes.iter().filter(|(_, lo, hi)| (0..3).all(|i| lo[i].is_finite() && hi[i].is_finite() && lo[i] <= hi[i])).collect();
    let mut out = Vec::new();
    for a in &valid {
        for b in &valid {
            if a.0 == b.0 || (a.1 == b.1 && a.2 == b.2) { continue; }
            if (0..3).all(|i| b.1[i] <= a.1[i] && a.2[i] <= b.2[i]) { out.push((a.0, b.0)); }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::pairs;
    #[test]
    fn a_small_box_in_a_large_one() { assert_eq!(pairs(&[(1, [1.0; 3], [2.0; 3]), (2, [0.0; 3], [5.0; 3])]), vec![(1, 2)]); }
    #[test]
    fn overlapping_is_not_containment() { assert!(pairs(&[(1, [0.0; 3], [3.0; 3]), (2, [2.0; 3], [5.0; 3])]).is_empty()); }
    #[test]
    fn identical_boxes_contain_neither_way() { assert!(pairs(&[(1, [0.0; 3], [1.0; 3]), (2, [0.0; 3], [1.0; 3])]).is_empty()); }
    #[test]
    fn an_inverted_box_takes_no_part() { assert!(pairs(&[(1, [2.0; 3], [1.0; 3]), (2, [0.0; 3], [5.0; 3])]).is_empty()); }
}
