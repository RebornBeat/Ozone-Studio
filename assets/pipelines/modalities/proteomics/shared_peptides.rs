//! 2026-12-16 implied structure: SHARED PEPTIDES. A peptide sequence with evidence in more than one protein cannot by itself say which protein was present (the protein-inference problem).
//! Read from the evidence list alone. Modified and unmodified forms share a sequence. Leucine / isoleucine are NOT merged: whether they are distinguishable depends on the instrument.
//! "One protein" here means one protein IN THIS EVIDENCE LIST; no database search is implied.

use std::collections::{BTreeMap, BTreeSet};

/// sequence -> the distinct protein ids it has evidence in. Empty sequences and unresolved protein ids (0) take no part.
pub fn proteins_by_sequence<'a>(evidence: impl Iterator<Item = (&'a str, u64)>) -> BTreeMap<String, BTreeSet<u64>> {
    let mut out: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for (sequence, protein) in evidence {
        if sequence.is_empty() || protein == 0 { continue; }
        out.entry(sequence.to_ascii_uppercase()).or_default().insert(protein);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::proteins_by_sequence;

    #[test]
    fn one_sequence_in_two_proteins_is_shared() {
        let m = proteins_by_sequence([("PEPTIDEK", 1), ("PEPTIDEK", 2), ("ONLYHERER", 1)].into_iter());
        assert_eq!(m["PEPTIDEK"].len(), 2);
        assert_eq!(m["ONLYHERER"].len(), 1);
    }
    #[test]
    fn repeated_evidence_in_one_protein_is_not_shared() {
        let m = proteins_by_sequence([("PEPTIDEK", 1), ("peptidek", 1)].into_iter());
        assert_eq!(m["PEPTIDEK"].len(), 1);
    }
    #[test]
    fn leucine_and_isoleucine_are_not_merged() {
        assert_eq!(proteins_by_sequence([("ALK", 1), ("AIK", 2)].into_iter()).len(), 2);
    }
    #[test]
    fn an_unresolved_protein_is_not_counted() {
        assert!(proteins_by_sequence([("PEPTIDEK", 0)].into_iter()).is_empty());
    }
}
