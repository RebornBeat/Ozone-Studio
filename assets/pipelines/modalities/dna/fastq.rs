//! Native FASTQ reader: every record, sequence and quality possibly wrapped over several lines (the quality ends when it has as many letters
//! as the sequence: a line starting with `@` inside it is quality, not a new record). Read line by line.

use std::io::BufRead;
use serde_json::json;

pub fn read(path: &str) -> Result<serde_json::Value, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut lines = std::io::BufReader::new(file).lines();
    let mut next = || -> Result<Option<String>, String> { lines.next().transpose().map_err(|e| format!("{path}: {e}")).map(|l| l.map(|l| l.trim_end().to_string())) };
    let mut records: Vec<(String, usize, usize, usize, u64)> = Vec::new();   // id, length, G + C, N, sum of quality bytes
    let (mut lowest, mut highest) = (u8::MAX, 0u8);
    loop {
        let header = match next()? { None => break, Some(l) if l.is_empty() => continue, Some(l) => l };
        let n = records.len() + 1;
        let id = header.strip_prefix('@').ok_or_else(|| format!("{path}: record {n} does not start with '@'"))?.to_string();
        let mut seq = Vec::new();
        loop {
            let l = next()?.ok_or_else(|| format!("{path}: record {n} ({id}) has no '+' line"))?;
            if l.starts_with('+') { break; }
            seq.extend_from_slice(l.as_bytes());
        }
        let mut qual: Vec<u8> = Vec::with_capacity(seq.len());
        while qual.len() < seq.len() || (seq.is_empty() && qual.is_empty()) {
            let Some(l) = next()? else { break };
            qual.extend_from_slice(l.as_bytes());
            if seq.is_empty() { break; }
        }
        if qual.len() != seq.len() { return Err(format!("{path}: record {n} ({id}) has {} bases and {} quality letters", seq.len(), qual.len())); }
        let (mut gc, mut unknown, mut sum) = (0, 0, 0u64);
        for (&b, &q) in seq.iter().zip(&qual) {
            match b.to_ascii_uppercase() { b'G' | b'C' | b'S' => gc += 1, b'N' => unknown += 1, _ => {} }
            (lowest, highest, sum) = (lowest.min(q), highest.max(q), sum + q as u64);
        }
        records.push((id, seq.len(), gc, unknown, sum));
    }
    if records.is_empty() { return Err(format!("{path}: no FASTQ record")); }
    // The offset of the quality letters is not written in the file. A letter below ';' exists only with Phred+33; when none does, the two
    // conventions cannot be told apart and no quality figure is given.
    let offset: Option<u64> = (lowest < b';').then_some(33);
    let bases: usize = records.iter().map(|r| r.1).sum();
    Ok(json!({
        "format": "FASTQ", "records": records.len(), "bases": bases,
        "quality_offset": offset, "quality_offset_note": if offset.is_some() { "Phred+33: letters below ';' occur" } else { "not determinable from the letters (Phred+33 or +64): qualities absent" },
        "mean_quality": offset.filter(|_| bases > 0).map(|o| records.iter().map(|r| r.4).sum::<u64>() as f64 / bases as f64 - o as f64),
        "reads": records.iter().map(|(id, len, gc, unknown, sum)| json!({ "id": id, "length": len, "gc": gc, "n": unknown,
            "mean_quality": offset.filter(|_| *len > 0).map(|o| *sum as f64 / *len as f64 - o as f64) })).collect::<Vec<_>>(),
    }))
}
