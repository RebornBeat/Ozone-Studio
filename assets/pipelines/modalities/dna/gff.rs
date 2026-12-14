//! NATIVE GFF3 READER (written 2026-12-02; compiled and tested; checked on public sample files 2026-12-14). Nine tab columns `seqid source type start end score strand phase attributes`; attributes `key=value;…`
//! (percent-escapes decoded; `Parent` may list several ids); the `##FASTA` section ends the features. The file's own `Parent` links are the ONLY source of gene → transcript
//! (`TranscribesTo`) and transcript → exon relations — nothing is derived from overlaps. Rows that cannot be read are listed, never dropped.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feature { pub seqid: String, pub ftype: String, pub start: usize, pub end: usize, pub strand: char, pub id: Option<String>, pub name: Option<String>, pub parents: Vec<String>, pub line: usize }

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(v); i += 3; continue; }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Feature types that are TRANSCRIPTS (Sequence Ontology terms used as the child of a gene).
pub fn is_transcript(t: &str) -> bool {
    matches!(t, "mRNA" | "transcript" | "ncRNA" | "lnc_RNA" | "lncRNA" | "tRNA" | "rRNA" | "miRNA" | "snRNA" | "snoRNA" | "primary_transcript")
}

pub fn parse(text: &str) -> (Vec<Feature>, Vec<(usize, String)>) {
    let (mut out, mut unread) = (Vec::new(), Vec::new());
    for (i, line) in text.lines().enumerate() {
        if line.starts_with("##FASTA") { break; }
        if line.trim().is_empty() || line.starts_with('#') { continue; }
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() != 9 { unread.push((i + 1, format!("{} columns instead of 9", c.len()))); continue; }
        let (Ok(start), Ok(end)) = (c[3].parse::<usize>(), c[4].parse::<usize>()) else { unread.push((i + 1, "start / end are not integers".to_string())); continue };
        if start == 0 || end < start { unread.push((i + 1, format!("invalid span {start}..{end}"))); continue; }
        let mut f = Feature { seqid: decode(c[0]), ftype: c[2].to_string(), start, end, strand: c[6].chars().next().unwrap_or('.'), line: i + 1, ..Default::default() };
        for kv in c[8].split(';') {
            let Some((k, v)) = kv.split_once('=') else { continue };
            match k.trim() {
                "ID" => f.id = Some(decode(v)),
                "Name" => f.name = Some(decode(v)),
                "Parent" => f.parents = v.split(',').map(decode).collect(),
                _ => {}
            }
        }
        out.push(f);
    }
    (out, unread)
}

/// GTF (GFF2 dialect): the same nine columns, attributes `gene_id "g"; transcript_id "t";`. The file's own two ids state which transcript belongs to which gene; a gene or
/// transcript the file has no row of its own for gets a feature spanning its rows (marked by `line` = the first row naming it). Returned in the GFF3 shape so one graph builder
/// serves both: gene (id) ← transcript (Parent = gene) ← other rows (Parent = transcript).
pub fn parse_gtf(text: &str) -> (Vec<Feature>, Vec<(usize, String)>) {
    let (mut genes, mut txs, mut rows, mut unread): (Vec<Feature>, Vec<Feature>, Vec<Feature>, Vec<(usize, String)>) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut gi: std::collections::HashMap<String, usize> = Default::default();
    let mut ti: std::collections::HashMap<String, usize> = Default::default();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') { continue; }
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() != 9 { unread.push((i + 1, format!("{} columns instead of 9", c.len()))); continue; }
        let (Ok(start), Ok(end)) = (c[3].parse::<usize>(), c[4].parse::<usize>()) else { unread.push((i + 1, "start / end are not integers".to_string())); continue };
        if start == 0 || end < start { unread.push((i + 1, format!("invalid span {start}..{end}"))); continue; }
        let attr = |key: &str| -> Option<String> {
            c[8].split(';').map(str::trim).find_map(|kv| kv.strip_prefix(key).and_then(|r| r.strip_prefix(' ')).map(|v| v.trim().trim_matches('"').to_string())).filter(|v| !v.is_empty())
        };
        let Some(gene) = attr("gene_id") else { unread.push((i + 1, "no gene_id".to_string())); continue };
        let tx = attr("transcript_id");
        let base = Feature { seqid: c[0].to_string(), ftype: c[2].to_string(), start, end, strand: c[6].chars().next().unwrap_or('.'), line: i + 1, ..Default::default() };
        // grow (or open) the gene and transcript spans from this row
        let grow = |list: &mut Vec<Feature>, index: &mut std::collections::HashMap<String, usize>, id: &str, ftype: &str, name: Option<String>, parents: Vec<String>| {
            match index.get(id) {
                Some(&k) => { list[k].start = list[k].start.min(start); list[k].end = list[k].end.max(end); }
                None => { index.insert(id.to_string(), list.len()); list.push(Feature { ftype: ftype.to_string(), id: Some(id.to_string()), name, parents, ..base.clone() }); }
            }
        };
        grow(&mut genes, &mut gi, &gene, "gene", attr("gene_name"), Vec::new());
        let Some(tx) = tx else { continue }; // a gene row: it only describes the gene
        grow(&mut txs, &mut ti, &tx, "transcript", attr("transcript_name"), vec![gene.clone()]);
        if base.ftype != "gene" && base.ftype != "transcript" {
            rows.push(Feature { parents: vec![tx], ..base });
        }
    }
    genes.extend(txs);
    genes.extend(rows);
    (genes, unread)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gene_transcript_exon_rows() {
        let g = "##gff-version 3\nchr1\tx\tgene\t100\t900\t.\t+\t.\tID=g1;Name=ABC%3B1\nchr1\tx\tmRNA\t100\t900\t.\t+\t.\tID=t1;Parent=g1\nchr1\tx\texon\t100\t200\t.\t+\t.\tParent=t1,t2\nbad line\n##FASTA\n>chr1\nACGT\n";
        let (f, u) = parse(g);
        assert_eq!(f.len(), 3);
        assert_eq!(f[0].name.as_deref(), Some("ABC;1"));
        assert_eq!(f[1].parents, vec!["g1".to_string()]);
        assert_eq!(f[2].parents, vec!["t1".to_string(), "t2".to_string()]);
        assert!(is_transcript(&f[1].ftype));
        assert_eq!(u.len(), 1);
    }
    #[test]
    fn gtf_ids_state_gene_transcript_membership() {
        let t = "chr1\tx\texon\t100\t200\t.\t+\t.\tgene_id \"g1\"; transcript_id \"t1\"; gene_name \"ABC\";\nchr1\tx\texon\t300\t400\t.\t+\t.\tgene_id \"g1\"; transcript_id \"t1\";\nchr1\tx\texon\t1\t2\t.\t+\t.\tnothing\n";
        let (f, u) = parse_gtf(t);
        assert_eq!(f.len(), 4, "one gene, one transcript, two exons");
        assert_eq!((f[0].ftype.as_str(), f[0].start, f[0].end, f[0].name.as_deref()), ("gene", 100, 400, Some("ABC")));
        assert_eq!(f[1].parents, vec!["g1".to_string()]);
        assert_eq!(f[2].parents, vec!["t1".to_string()]);
        assert_eq!(u.len(), 1);
    }
}
