//! NATIVE METABOLITE-TABLE READER (2026-12-14): a MetaboLights metabolite assignment file (MAF, `m_*_maf.tsv`) — one row per metabolite, tab separated, a header
//! row naming the columns. The standard columns (identifier, formula, SMILES, InChI, name, shift, species, ...) are kept by name; every other column of the
//! file is a sample, and its value is that sample's abundance. Empty cells are absent, not zero.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row { pub fields: Vec<(String, String)>, pub abundances: Vec<(String, f64)>, pub line: usize }

const STANDARD: &[&str] = &["database_identifier", "chemical_formula", "smiles", "inchi", "metabolite_identification", "chemical_shift", "multiplicity", "mass_to_charge", "fragmentation",
    "modifications", "charge", "retention_time", "taxid", "species", "database", "database_version", "reliability", "uri", "search_engine", "search_engine_score", "smallmolecule_abundance_sub",
    "smallmolecule_abundance_stdev_sub", "smallmolecule_abundance_std_error_sub", "assigned_chebi_identifier", "assigned_refmet_identifier", "chebi_identifier_search_status",
    "chebi_identifier_search_score", "ms_level", "polarity", "mass_error"];

pub fn parse(text: &str) -> Result<(Vec<Row>, Vec<(usize, String)>), String> {
    let mut lines = text.lines().enumerate();
    let header: Vec<String> = lines.next().ok_or("empty file")?.1.split('\t').map(|h| h.trim().to_string()).collect();
    if !header.iter().any(|h| h == "metabolite_identification" || h == "database_identifier") { return Err("no `metabolite_identification` / `database_identifier` column: not a metabolite assignment table".into()); }
    let (mut rows, mut unread) = (Vec::new(), Vec::new());
    for (i, l) in lines {
        if l.trim().is_empty() { continue; }
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() > header.len() { unread.push((i + 1, format!("{} cells for {} columns", f.len(), header.len()))); continue; }
        let mut row = Row { line: i + 1, ..Default::default() };
        for (h, v) in header.iter().zip(&f) {
            let v = v.trim(); if v.is_empty() { continue; }
            if STANDARD.contains(&h.as_str()) { row.fields.push((h.clone(), v.to_string())); }
            else if let Ok(x) = v.parse::<f64>() { row.abundances.push((h.clone(), x)); }
            else { row.fields.push((h.clone(), v.to_string())); }
        }
        rows.push(row);
    }
    Ok((rows, unread))
}

#[cfg(test)]
mod tests {
    #[test]
    fn standard_columns_samples_and_empty_cells() {
        let (r, u) = super::parse("database_identifier\tmetabolite_identification\tsmiles\tS1\tS2\nCHEBI:1\tglucose\t\t1.5\t\n").unwrap();
        assert!(u.is_empty() && r.len() == 1);
        assert_eq!(r[0].fields, vec![("database_identifier".to_string(), "CHEBI:1".to_string()), ("metabolite_identification".to_string(), "glucose".to_string())]);
        assert_eq!(r[0].abundances, vec![("S1".to_string(), 1.5)]);
    }
    #[test]
    fn other_tables_are_refused() { assert!(super::parse("a\tb\n1\t2\n").is_err()); }
}
