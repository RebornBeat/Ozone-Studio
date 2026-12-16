//! MACCS KEYS (2026-12-16; EDITED, not compiled): the 166 public keys as RDKit reads them (maccs_table.rs, generated from the published file). A key is set when its SMARTS matches (count 0). What the native
//! SMARTS subset cannot do is REPORTED per key, never silently left 0:
//!   * a pattern the subset cannot parse (ring closures, recursion `$()`, ring bond `@`, ring primitives): a gap naming the key and the parser's reason,
//!   * a count-thresholded key (14): needs the number of distinct matches; the engine reports where a match STARTS, not distinct matches: a gap,
//!   * key 1 (ISOTOPE): the source leaves it undefined: a gap; keys 125 (more than one aromatic ring) and 166 (more than one fragment) are computed outside SMARTS exactly as the source states.
//! `bits` are the keys set among the COMPUTED ones; `computed` lists every key that was evaluated, so an absent bit is "evaluated and not set" only for a key in `computed`.
use crate::molparse::{self, ParsedMol};
use crate::smarts;
use serde::{Deserialize, Serialize};

include!("maccs_table.rs");

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Maccs { pub bits: Vec<u16>, pub computed: Vec<u16>, pub gaps: Vec<(u16, String)> }

pub fn compute(m: &ParsedMol) -> Maccs {
    let mut out = Maccs::default();
    let target = smarts::Target::from_mol(m);
    for &(key, pat, count) in MACCS {
        match key {
            1 => { out.gaps.push((1, "ISOTOPE: the published source leaves key 1 undefined".into())); continue; }
            125 => {
                let rings = molparse::sssr(m.atoms.len(), &m.bonds);
                // a ring counts as aromatic when every atom of it is aromatic (the source tests the ring's bonds; atom flags are set from the same perception)
                let n = rings.iter().filter(|r| !r.is_empty() && r.iter().all(|&i| m.atoms[i].aromatic)).count();
                out.computed.push(125); if n > 1 { out.bits.push(125); } continue;
            }
            166 => { out.computed.push(166); if molparse::components(m.atoms.len(), &m.bonds) > 1 { out.bits.push(166); } continue; }
            _ => {}
        }
        if count > 0 { out.gaps.push((key, format!("count-thresholded (more than {count} matches): needs the number of distinct matches, the engine reports where a match starts"))); continue; }
        let t = match &target { Ok(t) => t, Err(e) => { out.gaps.push((key, format!("target not built: {e}"))); continue; } };
        match smarts::parse(pat) {
            Err(e) => out.gaps.push((key, format!("`{pat}`: {e}"))),
            Ok(q) => { out.computed.push(key); if (0..m.atoms.len().min(t.z.len())).any(|i| smarts::matches_at(&q, t, i)) { out.bits.push(key); } }
        }
    }
    out.bits.sort(); out.computed.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(s: &str) -> Maccs { compute(&molparse::parse_smiles(s).unwrap()) }
    #[test] fn the_table_has_all_166_keys_in_order() { assert_eq!(MACCS.len(), 166); assert!(MACCS.iter().enumerate().all(|(i, r)| r.0 as usize == i + 1)); }
    #[test] fn every_key_is_either_computed_or_a_named_gap_never_silently_zero() { for s in ["CNO", "CCC", "c1ccccc1", "CC(=O)O.[Na+]"] { let m = of(s); assert_eq!(m.computed.len() + m.gaps.len(), 166, "{s}"); } }
    // CROSS-CHECK, not the target: the source's own doctest gives the on-bits of CNO and CCC. Every key WE computed must agree with it, key by key (a disagreement is a finding to settle from the definition).
    #[test] fn computed_keys_agree_with_the_source_doctest_for_cno() {
        let want = [24u16, 68, 69, 71, 93, 94, 102, 124, 131, 139, 151, 158, 160, 161, 164]; let m = of("CNO");
        for k in &m.computed { assert_eq!(m.bits.contains(k), want.contains(k), "CNO key {k}"); }
    }
    #[test] fn computed_keys_agree_with_the_source_doctest_for_ccc() {
        let want = [74u16, 114, 149, 155, 160]; let m = of("CCC");
        for k in &m.computed { assert_eq!(m.bits.contains(k), want.contains(k), "CCC key {k}"); }
    }
    #[test] fn salt_sets_key_166_and_benzene_not_125() { assert!(of("CC(=O)O.[Na+]").bits.contains(&166)); assert!(!of("CCO").bits.contains(&166)); assert!(!of("c1ccccc1").bits.contains(&125)); assert!(of("c1ccc2ccccc2c1").bits.contains(&125)); }
    #[test] fn key_1_isotope_is_a_named_gap() { assert!(of("CC").gaps.iter().any(|g| g.0 == 1 && g.1.contains("undefined"))); }
}
