//! WILDMAN-CRIPPEN logP and MOLAR REFRACTIVITY (2026-12-15; EDITED, not compiled). Each atom (every hydrogen is an atom of its own) is typed by the FIRST pattern of the
//! published table it matches (smarts.rs); logP and refractivity are the sums of the types' contributions. An atom no pattern matches contributes nothing and is REPORTED
//! (never hidden). This is a calculation from a table, not a measurement and not a model's guess; the table is crippen_table.rs.

use crate::molparse::ParsedMol;
use crate::smarts;

include!("crippen_table.rs");

#[derive(Debug, Clone, PartialEq)]
pub struct Crippen { pub log_p: f64, pub molar_refractivity: f64, /// target atom indices no pattern matched
    pub unmatched: Vec<usize>, /// number of atoms typed (hydrogens included)
    pub typed: usize }

pub fn compute(mol: &ParsedMol) -> Result<Crippen, String> {
    let target = smarts::Target::from_mol(mol)?;
    let queries: Vec<smarts::Query> = TABLE.iter().map(|r| smarts::parse(r.1).map_err(|e| format!("Crippen pattern {} ({}): {e}", r.0, r.1))).collect::<Result<_, _>>()?;
    let n = target.z.len();
    let mut typed: Vec<Option<usize>> = vec![None; n];
    for (k, q) in queries.iter().enumerate() {
        for i in 0..n { if typed[i].is_none() && smarts::matches_at(q, &target, i) { typed[i] = Some(k); } }
    }
    let (mut log_p, mut mr, mut unmatched, mut count) = (0.0, 0.0, Vec::new(), 0usize);
    for (i, t) in typed.iter().enumerate() {
        match t { Some(k) => { log_p += TABLE[*k].2; mr += TABLE[*k].3; count += 1; } None => unmatched.push(i) }
    }
    Ok(Crippen { log_p, molar_refractivity: mr, unmatched, typed: count })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(smiles: &str) -> Crippen { compute(&crate::molparse::parse_smiles(smiles).unwrap()).unwrap() }
    // reference: RDKit Crippen.MolLogP / MolMR on the same structures
    #[test] fn matches_rdkit_on_small_molecules() {
        for (smiles, lp, mr) in [("C", 0.6361, 6.7310), ("CCO", -0.0014, 12.7598), ("c1ccccc1", 1.6866, 26.4420), ("CC(=O)O", 0.0909, 13.3098), ("O", -0.8247, 3.6138), ("c1ccncc1", 1.0816, 24.2370), ("c1cc[nH]c1", 1.0147, 20.7927), ("O=C1NNC(=O)N1", -1.609, 22.034)] {
            let c = of(smiles);
            assert!((c.log_p - lp).abs() < 1e-3 && (c.molar_refractivity - mr).abs() < 1e-3, "{smiles}: logP {} MR {} unmatched {:?}", c.log_p, c.molar_refractivity, c.unmatched);
        }
    }
    #[test] fn every_pattern_of_the_table_parses() {
        for r in TABLE { smarts::parse(r.1).unwrap_or_else(|e| panic!("{} {}: {e}", r.0, r.1)); }
        assert_eq!(TABLE.len(), 110);
    }
}
