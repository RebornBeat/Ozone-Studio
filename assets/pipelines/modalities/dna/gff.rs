//! NATIVE GFF3 READER (written 2026-12-02; EDITED, not compiled, not tested). Nine tab columns `seqid source type start end score strand phase attributes`; attributes `key=value;…`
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
}
