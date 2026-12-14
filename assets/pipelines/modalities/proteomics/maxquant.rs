//! NATIVE READER for MaxQuant `proteinGroups.txt` (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): a tab-separated table, one protein group per row.
//! Read as stated: `Majority protein IDs` / `Protein IDs`, `Gene names`, `Protein names`, `Mol. weight [kDa]`, `Sequence length`, `Q-value`, and one abundance per sample from the
//! `LFQ intensity <sample>` columns (or, when the file has none, the `Intensity <sample>` columns).
//! Nothing is dropped silently: decoy (`Reverse`), `Potential contaminant`, `Only identified by site` and above-threshold Q-value rows are LISTED with the reason, and a value of 0
//! (MaxQuant's "not quantified") is COUNTED and gives no abundance row — it is not a measured zero.

#[derive(Debug, Clone, PartialEq)]
pub struct Group { pub accession: String, pub gene: Option<String>, pub name: Option<String>, pub mol_weight_kda: Option<f64>, pub length: Option<u32>, pub abundances: Vec<(String, f64)>, pub line: usize }

#[derive(Debug, Clone, Default)]
pub struct Table { pub unit: String, pub samples: Vec<String>, pub groups: Vec<Group>, pub excluded: Vec<(usize, String, String)>, pub not_quantified: usize }

pub fn protein_groups(text: &str, max_q_value: f64) -> Result<Table, String> {
    let mut lines = text.lines().enumerate();
    let (_, head) = lines.next().ok_or("the file is empty")?;
    let cols: Vec<&str> = head.split('\t').map(str::trim).collect();
    let at = |name: &str| cols.iter().position(|c| *c == name);
    let id_col = at("Majority protein IDs").or_else(|| at("Protein IDs")).ok_or("no `Protein IDs` column: this is not a MaxQuant proteinGroups table")?;
    let with_prefix = |p: &str| -> Vec<(usize, String)> { cols.iter().enumerate().filter_map(|(i, c)| c.strip_prefix(p).map(|s| (i, s.to_string()))).collect() };
    let mut unit = "LFQ intensity";
    let mut sample_cols = with_prefix("LFQ intensity ");
    if sample_cols.is_empty() { unit = "intensity"; sample_cols = with_prefix("Intensity "); }
    if sample_cols.is_empty() { return Err("no `LFQ intensity <sample>` or `Intensity <sample>` column: there are no per-sample abundances".to_string()); }
    let mut table = Table { unit: unit.to_string(), samples: sample_cols.iter().map(|(_, s)| s.clone()).collect(), ..Default::default() };
    let (gene_col, name_col, mw_col, len_col, q_col) = (at("Gene names"), at("Protein names"), at("Mol. weight [kDa]"), at("Sequence length"), at("Q-value"));
    let flags: Vec<(usize, &str)> = ["Reverse", "Potential contaminant", "Only identified by site"].iter().filter_map(|f| at(f).map(|i| (i, *f))).collect();
    for (i, row) in lines {
        if row.trim().is_empty() { continue; }
        let v: Vec<&str> = row.split('\t').map(str::trim).collect();
        let cell = |c: Option<usize>| c.and_then(|c| v.get(c)).copied().filter(|s| !s.is_empty());
        let first = |c: Option<usize>| cell(c).map(|s| s.split(';').next().unwrap_or(s).to_string());
        let Some(accession) = first(Some(id_col)) else { table.excluded.push((i + 1, String::new(), "no protein id".to_string())); continue };
        if let Some((_, flag)) = flags.iter().find(|(c, _)| v.get(*c) == Some(&"+")) { table.excluded.push((i + 1, accession, format!("marked `{flag}`"))); continue; }
        if let Some(q) = cell(q_col).and_then(|s| s.parse::<f64>().ok()) {
            if q > max_q_value { table.excluded.push((i + 1, accession, format!("Q-value {q} above the threshold {max_q_value}"))); continue; }
        }
        let mut abundances = Vec::new();
        for (c, sample) in &sample_cols {
            match v.get(*c).and_then(|s| s.parse::<f64>().ok()) {
                Some(x) if x > 0.0 && x.is_finite() => abundances.push((sample.clone(), x)),
                _ => table.not_quantified += 1,
            }
        }
        table.groups.push(Group { accession, gene: first(gene_col), name: first(name_col), mol_weight_kda: cell(mw_col).and_then(|s| s.parse().ok()), length: cell(len_col).and_then(|s| s.parse().ok()), abundances, line: i + 1 });
    }
    if table.groups.is_empty() { return Err(format!("no protein group was read ({} rows excluded)", table.excluded.len())); }
    Ok(table)
}

#[cfg(test)]
mod tests {
    #[test]
    fn samples_flags_q_values_and_zeros() {
        let t = "Protein IDs\tGene names\tQ-value\tReverse\tLFQ intensity A\tLFQ intensity B\n\
                 P1;P1-2\tG1\t0\t\t100\t0\n\
                 REV__P2\t\t0\t+\t5\t5\n\
                 P3\tG3\t0.5\t\t1\t1\n";
        let r = super::protein_groups(t, 0.01).unwrap();
        assert_eq!(r.unit, "LFQ intensity");
        assert_eq!(r.samples, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(r.groups.len(), 1);
        assert_eq!((r.groups[0].accession.as_str(), r.groups[0].gene.as_deref()), ("P1", Some("G1")));
        assert_eq!(r.groups[0].abundances, vec![("A".to_string(), 100.0)]);
        assert_eq!(r.not_quantified, 1);
        assert_eq!(r.excluded.len(), 2);
        assert!(super::protein_groups("a\tb\n1\t2\n", 0.01).is_err());
    }
}
