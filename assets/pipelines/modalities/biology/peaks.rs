//! NATIVE PEAK-FILE READER (2026-12-14): BED / narrowPeak / broadPeak (ChIP-seq and ATAC-seq peaks; plain or gzip). One peak per line, tab separated:
//! chrom, start (0-based), end, name, score, strand, then for narrowPeak signalValue, pValue (-log10), qValue (-log10), summit offset. Nothing is derived beyond
//! what the coordinates state: two peaks on one chromosome whose intervals overlap are recorded as overlapping. Lines that are not peaks are returned unread.

use std::io::Read;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Peak { pub chrom: String, pub start: u64, pub end: u64, pub name: Option<String>, pub score: Option<f64>, pub strand: Option<char>,
    pub signal: Option<f64>, pub p_value: Option<f64>, pub q_value: Option<f64>, pub summit: Option<i64>, pub line: usize }

/// The text of a file, gunzipped when it is gzip (by its first two bytes, not its name).
pub fn read_text(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let raw = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::MultiGzDecoder::new(&bytes[..]).read_to_end(&mut out).map_err(|e| format!("{path}: not readable gzip: {e}"))?;
        out
    } else { bytes };
    String::from_utf8(raw).map_err(|e| format!("{path}: not text: {e}"))
}

fn num(f: &[&str], i: usize) -> Option<f64> { f.get(i).and_then(|x| x.trim().parse::<f64>().ok()).filter(|v| *v != -1.0) }

pub fn parse(text: &str) -> (Vec<Peak>, Vec<(usize, String)>) {
    let (mut peaks, mut unread) = (Vec::new(), Vec::new());
    for (i, line) in text.lines().enumerate() {
        let l = line.trim_end_matches(['\r', '\n']);
        if l.trim().is_empty() || l.starts_with("track") || l.starts_with("browser") || l.starts_with('#') { continue; }
        let f: Vec<&str> = l.split('\t').collect();
        let (Some(start), Some(end)) = (f.get(1).and_then(|x| x.trim().parse::<u64>().ok()), f.get(2).and_then(|x| x.trim().parse::<u64>().ok())) else { unread.push((i + 1, "not `chrom<TAB>start<TAB>end…`".into())); continue };
        if f[0].trim().is_empty() || end < start { unread.push((i + 1, "empty chromosome or end before start".into())); continue; }
        // -1 is narrowPeak's "not stated" for signal / p / q / summit
        peaks.push(Peak { chrom: f[0].trim().to_string(), start, end, name: f.get(3).map(|n| n.trim()).filter(|n| !n.is_empty() && *n != ".").map(String::from),
            score: num(&f, 4), strand: f.get(5).and_then(|s| s.trim().chars().next()).filter(|c| *c == '+' || *c == '-'),
            signal: num(&f, 6), p_value: num(&f, 7), q_value: num(&f, 8), summit: f.get(9).and_then(|x| x.trim().parse::<i64>().ok()).filter(|v| *v >= 0), line: i + 1 });
    }
    (peaks, unread)
}

/// Pairs (indices) of peaks on the same chromosome whose half-open intervals [start, end) overlap, by sweeping each chromosome in start order.
pub fn overlaps(peaks: &[Peak]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..peaks.len()).collect();
    order.sort_by(|a, b| (&peaks[*a].chrom, peaks[*a].start, peaks[*a].end).cmp(&(&peaks[*b].chrom, peaks[*b].start, peaks[*b].end)));
    let mut out = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    let mut chrom = "";
    for &i in &order {
        if peaks[i].chrom != chrom { chrom = &peaks[i].chrom; active.clear(); }
        active.retain(|j| peaks[*j].end > peaks[i].start);
        for &j in &active { if peaks[i].start < peaks[j].end && peaks[j].start < peaks[i].end { out.push((j.min(i), j.max(i))); } }
        active.push(i);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn narrowpeak_fields_and_not_stated_values() {
        let (p, u) = super::parse("chr1\t10\t20\t.\t1000\t.\t196.3\t-1\t4.6\t5\nbad\nchr2\t5\t3\n");
        assert_eq!(p.len(), 1); assert_eq!(u.len(), 2);
        assert_eq!((p[0].start, p[0].end, p[0].signal, p[0].p_value, p[0].q_value, p[0].summit, p[0].name.clone()), (10, 20, Some(196.3), None, Some(4.6), Some(5), None));
    }
    #[test]
    fn overlap_is_per_chromosome_and_half_open() {
        let (p, _) = super::parse("chr1\t0\t10\nchr1\t5\t15\nchr1\t15\t20\nchr2\t5\t8\n");
        assert_eq!(super::overlaps(&p), vec![(0, 1)]);
    }
}
