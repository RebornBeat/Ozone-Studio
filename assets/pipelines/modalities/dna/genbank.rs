//! NATIVE GenBank flat-file reader + genetic-code translation (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14) — replaces Biopython (SeqIO, Seq.translate,
//! gc_fraction) in dna-mcp. Reads LOCUS (length, topology), ACCESSION/VERSION, SOURCE/ORGANISM, every FEATURES entry (key, location string with complement/join/order
//! and </> partial markers parsed into 1-based inclusive spans + strand, every /qualifier="value" including multi-line values), and the ORIGIN sequence (a CON record
//! without ORIGIN has no sequence — reported, and a companion FASTA can supply it, exactly as the old worker did). Translation uses the NCBI genetic-code tables by
//! number (1 standard, 4 mycoplasma/spiroplasma — UGA = Trp, 11 bacterial/archaeal/plant plastid); other tables are refused with the reason (never substituted).
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Feature { pub key: String, pub location: String, pub spans: Vec<(usize, usize)>, pub strand: i8, pub partial: bool, pub qualifiers: BTreeMap<String, Vec<String>> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Record { pub locus: String, pub length_bp: Option<usize>, pub topology: Option<String>, pub accession: Option<String>, pub version: Option<String>, pub organism: Option<String>, pub features: Vec<Feature>, pub sequence: String, pub notes: Vec<String> }

fn parse_location(loc: &str) -> (Vec<(usize, usize)>, i8, bool) {
    let partial = loc.contains('<') || loc.contains('>');
    let strand = if loc.contains("complement(") { -1 } else { 1 };
    let cleaned: String = loc.chars().map(|c| if c.is_ascii_digit() || c == '.' || c == ',' { c } else { ' ' }).collect();
    let mut spans = Vec::new();
    for part in cleaned.split(|c| c == ',' || c == ' ').filter(|x| !x.is_empty()) {
        let mut it = part.split("..").filter(|x| !x.is_empty());
        if let Some(a) = it.next().and_then(|x| x.parse::<usize>().ok()) { let b = it.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(a); spans.push((a.min(b), a.max(b))); }
    }
    (spans, strand, partial)
}

pub fn parse(text: &str) -> Record {
    let mut r = Record::default(); let mut section = ""; let mut cur: Option<Feature> = None; let mut last_q: Option<String> = None;
    let flush = |cur: &mut Option<Feature>, r: &mut Record| { if let Some(mut f) = cur.take() { let (s, st, p) = parse_location(&f.location); f.spans = s; f.strand = st; f.partial = p; r.features.push(f); } };
    for line in text.lines() {
        if line.starts_with("//") { break; }
        if !line.starts_with(' ') && !line.is_empty() {
            let key = line.split_whitespace().next().unwrap_or("");
            match key {
                "LOCUS" => { let w: Vec<&str> = line.split_whitespace().collect(); r.locus = w.get(1).unwrap_or(&"").to_string(); r.length_bp = w.iter().position(|x| *x == "bp" || *x == "aa").and_then(|i| w.get(i.wrapping_sub(1))).and_then(|x| x.parse().ok()); r.topology = w.iter().find(|x| **x == "circular" || **x == "linear").map(|x| x.to_string()); }
                "ACCESSION" => r.accession = line.split_whitespace().nth(1).map(String::from),
                "VERSION" => r.version = line.split_whitespace().nth(1).map(String::from),
                "FEATURES" => { section = "features"; continue; }
                "ORIGIN" => { flush(&mut cur, &mut r); section = "origin"; continue; }
                "CONTIG" => { flush(&mut cur, &mut r); r.notes.push(format!("CON record: {} — no inline sequence (supply a FASTA)", line.trim())); section = ""; continue; }
                _ => { flush(&mut cur, &mut r); section = ""; }
            }
            continue;
        }
        if line.trim_start().starts_with("ORGANISM") { r.organism = Some(line.trim_start()["ORGANISM".len()..].trim().to_string()); continue; }
        match section {
            "features" => {
                let body = if line.len() > 21 { &line[21..] } else { "" };
                let key_col = if line.len() > 5 { line[5..line.len().min(21)].trim() } else { "" };
                if !key_col.is_empty() { flush(&mut cur, &mut r); cur = Some(Feature { key: key_col.to_string(), location: body.trim().to_string(), ..Default::default() }); last_q = None; }
                else if let Some(f) = cur.as_mut() {
                    let b = body.trim();
                    if let Some(q) = b.strip_prefix('/') { let (k, v) = q.split_once('=').map(|(k, v)| (k.to_string(), v.trim_matches('"').to_string())).unwrap_or((q.to_string(), String::new())); f.qualifiers.entry(k.clone()).or_default().push(v); last_q = Some(k); }
                    else if let Some(k) = &last_q { if let Some(v) = f.qualifiers.get_mut(k).and_then(|v| v.last_mut()) { let sep = if k == "translation" { "" } else { " " }; v.push_str(sep); v.push_str(b.trim_matches('"')); } }
                    else { f.location.push_str(b); }
                }
            }
            "origin" => { for c in line.chars() { if c.is_ascii_alphabetic() { r.sequence.push(c.to_ascii_uppercase()); } } }
            _ => {}
        }
    }
    flush(&mut cur, &mut r);
    r
}

/// NCBI genetic code tables (amino acids in TCAG × TCAG × TCAG order).
fn table(n: u32) -> Option<&'static str> { match n { 1 | 11 => Some("FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG"), 4 => Some("FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG"), _ => None } }
/// Translate codon by codon; a codon with N or another non-ACGT letter → 'X' (stated); a trailing partial codon is reported, not translated.
pub fn translate(seq: &str, code: u32) -> Result<(String, usize), String> {
    let t = table(code).ok_or_else(|| format!("genetic code table {code} is not implemented natively (1, 4, 11 are) — refusing rather than substituting"))?.as_bytes();
    let idx = |c: u8| match c { b'T' | b'U' => Some(0), b'C' => Some(1), b'A' => Some(2), b'G' => Some(3), _ => None };
    let s: Vec<u8> = seq.bytes().map(|b| b.to_ascii_uppercase()).collect(); let mut out = String::new();
    for c in s.chunks_exact(3) { out.push(match (idx(c[0]), idx(c[1]), idx(c[2])) { (Some(a), Some(b), Some(d)) => t[a * 16 + b * 4 + d] as char, _ => 'X' }); }
    Ok((out, s.len() % 3))
}
// Biopython gc_fraction default (ambiguous="remove"): G+C+S over A+C+G+T(U)+S+W.
// 2026-11-27 (build pass): this comment used to sit MID-LINE and swallowed the rest of the function (the same comment-swallow class as prot_nodes).
pub fn gc_percent(seq: &str) -> Option<f64> {
    let n = seq.chars().filter(|c| "ACGTUSW".contains(*c)).count();
    if n == 0 { return None; }
    let gc = seq.chars().filter(|c| matches!(c, 'G' | 'C' | 'S')).count();
    Some(100.0 * gc as f64 / n as f64)
}
