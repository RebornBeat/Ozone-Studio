//! 2026-12-16 implied structure: SEQUENCE COVERAGE of a protein by its placed peptides: residues inside at least one peptide, over the protein's length. Placements are 1-based and inclusive; one outside the sequence is counted as unusable, never clipped.

pub struct Coverage { pub covered: u32, pub length: u32, pub spans: Vec<(u32, u32)>, pub unusable: usize }

pub fn of(length: u32, placements: impl Iterator<Item = (u32, u32)>) -> Option<Coverage> {
    if length == 0 { return None; }
    let mut ok = Vec::new();
    let mut unusable = 0usize;
    for (a, b) in placements {
        if a >= 1 && a <= b && b <= length { ok.push((a, b)); } else { unusable += 1; }
    }
    if ok.is_empty() && unusable == 0 { return None; }
    ok.sort_unstable();
    let mut spans: Vec<(u32, u32)> = Vec::new();
    for (a, b) in ok {
        match spans.last_mut() {
            Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
            _ => spans.push((a, b)),
        }
    }
    Some(Coverage { covered: spans.iter().map(|(a, b)| b - a + 1).sum(), length, spans, unusable })
}

#[cfg(test)]
mod tests {
    use super::of;
    #[test]
    fn overlapping_peptides_count_a_residue_once() {
        let c = of(100, [(1, 10), (5, 20)].into_iter()).unwrap();
        assert_eq!((c.covered, c.spans), (20, vec![(1, 20)]));
    }
    #[test]
    fn separate_peptides_leave_a_hole() { assert_eq!(of(100, [(1, 10), (21, 30)].into_iter()).unwrap().spans.len(), 2); }
    #[test]
    fn touching_peptides_merge() { assert_eq!(of(100, [(1, 10), (11, 20)].into_iter()).unwrap().spans, vec![(1, 20)]); }
    #[test]
    fn a_placement_past_the_end_is_not_clipped() {
        let c = of(15, [(10, 20)].into_iter()).unwrap();
        assert_eq!((c.covered, c.unusable), (0, 1));
    }
    #[test]
    fn no_peptides_no_claim() { assert!(of(15, std::iter::empty()).is_none()); }
}
