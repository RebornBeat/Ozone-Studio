//! NATIVE VCF READER (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): data rows `CHROM POS ID REF ALT QUAL FILTER INFO …`. One row per ALT allele. `.` means not stated and
//! stays absent. Symbolic alleles (`<DEL>` …) and breakends keep their text; their kind is taken from the symbol where the specification defines it.

#[derive(Debug, Clone, PartialEq)]
pub struct Row { pub chrom: String, pub pos: usize, pub id: Option<String>, pub reference: String, pub alt: String, pub kind: &'static str, pub qual: Option<f32>, pub depth: Option<u32>, pub allele_frequency: Option<f64>, pub line: usize }

fn kind(reference: &str, alt: &str) -> &'static str {
    if let Some(s) = alt.strip_prefix('<') {
        return if s.starts_with("DEL") { "Deletion" } else if s.starts_with("INS") { "Insertion" } else if s.starts_with("INV") { "Inversion" } else if s.starts_with("DUP") { "Duplication" } else if s.starts_with("CNV") { "CNV" } else { "Complex" };
    }
    if alt.contains('[') || alt.contains(']') { return "Translocation"; }
    match (reference.len(), alt.len()) {
        (1, 1) => "SNP",
        (r, a) if r == a => "MNP",
        (r, a) if a > r && alt.starts_with(reference) => "Insertion",
        (r, a) if r > a && reference.starts_with(alt) => "Deletion",
        _ => "Complex",
    }
}

pub fn parse(text: &str) -> Result<(Vec<Row>, Vec<(usize, String)>), String> {
    let mut rows = Vec::new();
    let mut unread = Vec::new();
    if !text.lines().next().map_or(false, |l| l.starts_with("##fileformat=VCF")) { return Err("not a VCF file (first line must be ##fileformat=VCF…)".to_string()); }
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() { continue; }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 8 { unread.push((i + 1, "fewer than 8 columns".to_string())); continue; }
        let Ok(pos) = f[1].parse::<usize>() else { unread.push((i + 1, "POS is not a number".to_string())); continue };
        let info = |key: &str| f[7].split(';').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v));
        let known = |s: &str| (s != "." && !s.is_empty()).then(|| s.to_string());
        for (n, alt) in f[4].split(',').enumerate() {
            if alt == "." || alt == "*" { unread.push((i + 1, format!("ALT `{alt}` is not an allele"))); continue; }
            rows.push(Row { chrom: f[0].to_string(), pos, id: known(f[2]), reference: f[3].to_string(), alt: alt.to_string(), kind: kind(f[3], alt), qual: f[5].parse().ok(), depth: info("DP").and_then(|v| v.parse().ok()),
                allele_frequency: info("AF").and_then(|v| v.split(',').nth(n)).and_then(|v| v.parse().ok()), line: i + 1 });
        }
    }
    if rows.is_empty() { return Err(format!("no variant row was read ({} unread)", unread.len())); }
    Ok((rows, unread))
}

#[cfg(test)]
mod tests {
    #[test]
    fn alleles_kinds_and_absent_values() {
        let t = "##fileformat=VCFv4.2\n#CHROM\tPOS\tID\tREF\tALT\tQUAL\tFILTER\tINFO\nchr1\t10\trs1\tA\tG,AT\t50\tPASS\tDP=12;AF=0.25,0.5\nchr1\t20\t.\tACG\tA\t.\t.\t.\nchr1\t30\t.\tA\t<DEL>\t.\t.\t.\nbad\trow\n";
        let (r, u) = super::parse(t).unwrap();
        assert_eq!(r.iter().map(|x| x.kind).collect::<Vec<_>>(), vec!["SNP", "Insertion", "Deletion", "Deletion"]);
        assert_eq!((r[0].qual, r[1].allele_frequency, r[0].id.as_deref()), (Some(50.0), Some(0.5), Some("rs1")));
        assert_eq!((r[2].qual, r[2].depth, r[2].id.clone()), (None, None, None));
        assert_eq!(u.len(), 1);
        assert!(super::parse("chr1\t1").is_err());
    }
}
