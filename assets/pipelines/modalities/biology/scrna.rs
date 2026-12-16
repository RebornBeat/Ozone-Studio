//! NATIVE SINGLE-CELL MATRIX READER (2026-12-16; EDITED, not compiled): the 10x Genomics / MatrixMarket layout: `matrix.mtx` (coordinate format, rows = features / genes, columns = barcodes / cells, 1-based
//! `row col value` entries), with `features.tsv` (or `genes.tsv`: id, name, type) and `barcodes.tsv` beside it when present. Read as the file states it:
//!   * the header (`%%MatrixMarket matrix coordinate <field> <symmetry>`) and the size line `rows cols entries`; a `pattern` matrix states presence only (value = 1, noted),
//!   * an entry whose index is outside the stated size, or that is not numeric, is a LISTED gap (kept by line number), never dropped silently and never counted,
//!   * per gene: cells it is detected in and total counts; per cell: genes detected and total counts: computed from the entries,
//!   * gzip-compressed sidecar files are not decoded here (stated as a gap, the matrix itself is plain text).
//! Nothing is normalised, filtered or clustered here: those are analyses with settings and judgements, not facts of the file.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Matrix {
    pub genes: usize, pub cells: usize, pub declared_entries: usize,
    pub entries: Vec<(u32, u32, f64)>,
    pub pattern: bool,
    pub gaps: Vec<String>,
}

pub fn parse_mtx(text: &str) -> Result<Matrix, String> {
    let mut lines = text.lines().enumerate();
    let (_, head) = lines.next().ok_or("empty file")?;
    let h = head.to_ascii_lowercase();
    if !h.starts_with("%%matrixmarket") { return Err("not a MatrixMarket file (no %%MatrixMarket header)".into()); }
    if !h.contains("coordinate") { return Err("only the coordinate layout is read (the 10x matrix is coordinate)".into()); }
    let mut m = Matrix { pattern: h.contains("pattern"), ..Default::default() };
    let mut sized = false;
    for (n, l) in lines {
        let t = l.trim();
        if t.is_empty() || t.starts_with('%') { continue; }
        let f: Vec<&str> = t.split_whitespace().collect();
        if !sized {
            if f.len() < 3 { return Err(format!("line {}: the size line must be `rows cols entries`", n + 1)); }
            match (f[0].parse::<usize>(), f[1].parse::<usize>(), f[2].parse::<usize>()) { (Ok(r), Ok(c), Ok(e)) => { m.genes = r; m.cells = c; m.declared_entries = e; sized = true; } _ => return Err(format!("line {}: the size line is not three whole numbers", n + 1)) }
            continue;
        }
        let (i, j) = match (f.first().and_then(|x| x.parse::<usize>().ok()), f.get(1).and_then(|x| x.parse::<usize>().ok())) { (Some(i), Some(j)) => (i, j), _ => { m.gaps.push(format!("line {}: not `row col [value]`: kept as a gap", n + 1)); continue } };
        if i == 0 || j == 0 || i > m.genes || j > m.cells { m.gaps.push(format!("line {}: index ({i}, {j}) lies outside the stated {} x {}: kept as a gap, not counted", n + 1, m.genes, m.cells)); continue; }
        let v = if m.pattern { 1.0 } else { match f.get(2).and_then(|x| x.parse::<f64>().ok()) { Some(v) if v.is_finite() => v, _ => { m.gaps.push(format!("line {}: the value is not a finite number: kept as a gap", n + 1)); continue } } };
        m.entries.push((i as u32 - 1, j as u32 - 1, v));
    }
    if !sized { return Err("no size line".into()); }
    if m.entries.len() + m.gaps.iter().filter(|g| g.starts_with("line")).count() != m.declared_entries { m.gaps.push(format!("the size line declares {} entries; {} were read and {} listed as gaps", m.declared_entries, m.entries.len(), m.gaps.len())); }
    Ok(m)
}

/// (cells detected, total counts) per gene index; (genes detected, total counts) per cell index. A gene or cell with no entry is present with 0 / 0.0 (the matrix states no count for it: it is a measured zero in a sparse layout).
pub fn stats(m: &Matrix) -> (Vec<(u32, f64)>, Vec<(u32, f64)>) {
    let (mut g, mut c) = (vec![(0u32, 0.0f64); m.genes], vec![(0u32, 0.0f64); m.cells]);
    for &(i, j, v) in &m.entries { if v != 0.0 { g[i as usize].0 += 1; c[j as usize].0 += 1; } g[i as usize].1 += v; c[j as usize].1 += v; }
    (g, c)
}

/// first column of each non-empty line (features: id, name, type: tab separated); barcodes: one per line
pub fn sidecar(text: &str) -> Vec<Vec<String>> { text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.split('\t').map(|x| x.trim().to_string()).collect()).collect() }

pub fn summary(m: &Matrix) -> BTreeMap<&'static str, f64> {
    let (g, c) = stats(m);
    let mut s = BTreeMap::new();
    s.insert("genes", m.genes as f64); s.insert("cells", m.cells as f64); s.insert("entries", m.entries.len() as f64);
    s.insert("density", if m.genes * m.cells > 0 { m.entries.len() as f64 / (m.genes as f64 * m.cells as f64) } else { 0.0 });
    s.insert("total_counts", m.entries.iter().map(|e| e.2).sum());
    s.insert("genes_detected_in_any_cell", g.iter().filter(|x| x.0 > 0).count() as f64);
    s.insert("cells_with_any_gene", c.iter().filter(|x| x.0 > 0).count() as f64);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    // a 3-gene x 4-cell matrix written out by hand: gene1: cell1=5, cell3=2; gene2: cell1=1; gene3: nothing; cell4: nothing. Expected values worked out by hand.
    const M: &str = "%%MatrixMarket matrix coordinate integer general\n%comment\n3 4 3\n1 1 5\n1 3 2\n2 1 1\n";
    #[test] fn the_size_and_entries_are_read_and_nothing_is_a_gap() { let m = parse_mtx(M).unwrap(); assert_eq!((m.genes, m.cells, m.entries.len()), (3, 4, 3)); assert!(m.gaps.is_empty(), "{:?}", m.gaps); }
    #[test] fn per_gene_and_per_cell_counts_follow_from_the_entries() {
        let (g, c) = stats(&parse_mtx(M).unwrap());
        assert_eq!(g, vec![(2, 7.0), (1, 1.0), (0, 0.0)]); assert_eq!(c, vec![(2, 6.0), (0, 0.0), (1, 2.0), (0, 0.0)]);
    }
    #[test] fn density_is_entries_over_genes_times_cells() { assert!((summary(&parse_mtx(M).unwrap())["density"] - 3.0 / 12.0).abs() < 1e-12); }
    #[test] fn an_index_outside_the_stated_size_is_a_listed_gap_not_counted() { let m = parse_mtx("%%MatrixMarket matrix coordinate integer general\n2 2 2\n1 1 1\n3 1 9\n").unwrap(); assert_eq!(m.entries.len(), 1); assert!(m.gaps.iter().any(|g| g.contains("outside"))); }
    #[test] fn a_pattern_matrix_states_presence_only() { let m = parse_mtx("%%MatrixMarket matrix coordinate pattern general\n2 2 1\n2 1\n").unwrap(); assert!(m.pattern); assert_eq!(m.entries, vec![(1, 0, 1.0)]); }
    #[test] fn a_file_that_is_not_matrix_market_is_named() { assert!(parse_mtx("gene\tcell\n").is_err()); }

    // REAL DATA: the held 10x PBMC 3k filtered matrix (Cell Ranger, hg19; 7,621,991-byte archive fetched through the gate from cf.10xgenomics.com, sha256 847d6ebd9a1ec9a7...). The expected numbers were computed by an
    // INDEPENDENT awk pass over the file (a different path from this parser): 32,738 genes x 2,700 cells, 2,286,884 entries, total counts 6,390,631, 16,634 genes detected in at least one cell, all 2,700 cells with
    // at least one gene, no non-integer count, cell 1: 781 genes and 2,421 counts. The header states the entry count: the reader must find exactly that many, and no gap.
    const REAL: &str = "/home/rebornbeat/ozone-data/real/bio/10x/pbmc3k/filtered_gene_bc_matrices/hg19/matrix.mtx";
    #[test] fn the_real_pbmc3k_matrix_reads_every_entry_it_declares_with_no_gap() {
        let Ok(t) = std::fs::read_to_string(REAL) else { return }; let m = parse_mtx(&t).unwrap();
        assert_eq!((m.genes, m.cells, m.entries.len()), (32738, 2700, 2_286_884)); assert!(m.gaps.is_empty(), "{:?}", &m.gaps[..m.gaps.len().min(3)]);
    }
    #[test] fn the_real_matrix_totals_match_the_independent_awk_pass() {
        let Ok(t) = std::fs::read_to_string(REAL) else { return }; let m = parse_mtx(&t).unwrap(); let s = summary(&m);
        assert_eq!(s["total_counts"], 6_390_631.0); assert_eq!(s["genes_detected_in_any_cell"], 16634.0); assert_eq!(s["cells_with_any_gene"], 2700.0);
        let (_, c) = stats(&m); assert_eq!(c[0], (781, 2421.0));
    }
    #[test] fn the_real_features_file_has_one_row_per_gene_and_the_first_is_the_documented_one() {
        let Ok(t) = std::fs::read_to_string("/home/rebornbeat/ozone-data/real/bio/10x/pbmc3k/filtered_gene_bc_matrices/hg19/genes.tsv") else { return };
        let f = sidecar(&t); assert_eq!(f.len(), 32738); assert_eq!(f[0], vec!["ENSG00000243485".to_string(), "MIR1302-10".to_string()]);
    }
}
