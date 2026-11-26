//! NATIVE protein sequence properties (written 2026-11-25; EDITED, not compiled, not tested) — a port of the Biopython ProtParam METHODS so the Biopython path can be
//! removed without dropping anything. Constants are the published tables those methods use (IUPAC average amino-acid masses; Kyte & Doolittle 1982 hydropathy; the
//! Bjellqvist-type pK set with terminal corrections used by EMBOSS / Biopython IsoelectricPoint). Non-standard letters are counted in `unknown` and left out of every sum
//! (never replaced). The helix/turn/sheet fractions reproduce Biopython's COMPOSITION PROXY (V I Y F W L / N P G S / E M A L) and are labelled as such by the caller.
pub struct Props { pub length: usize, pub unknown: usize, pub molecular_weight: f64, pub isoelectric_point: f64, pub gravy: f64, pub aromaticity: f64, pub helix: f64, pub turn: f64, pub sheet: f64 }
fn avg_mass(c: char) -> Option<f64> { Some(match c { 'A' => 89.0932, 'C' => 121.1582, 'D' => 133.1027, 'E' => 147.1293, 'F' => 165.1891, 'G' => 75.0666, 'H' => 155.1546, 'I' => 131.1729, 'K' => 146.1876, 'L' => 131.1729, 'M' => 149.2113, 'N' => 132.1179, 'P' => 115.1305, 'Q' => 146.1445, 'R' => 174.201, 'S' => 105.0926, 'T' => 119.1192, 'V' => 117.1463, 'W' => 204.2252, 'Y' => 181.1885, _ => return None }) }
fn kd(c: char) -> f64 { match c { 'A' => 1.8, 'R' => -4.5, 'N' => -3.5, 'D' => -3.5, 'C' => 2.5, 'Q' => -3.5, 'E' => -3.5, 'G' => -0.4, 'H' => -3.2, 'I' => 4.5, 'L' => 3.8, 'K' => -3.9, 'M' => 1.9, 'F' => 2.8, 'P' => -1.6, 'S' => -0.8, 'T' => -0.7, 'W' => -0.9, 'Y' => -1.3, 'V' => 4.2, _ => 0.0 } }
fn charge(seq: &[char], ph: f64) -> f64 {
    let pos = |pk: f64| 1.0 / (1.0 + 10f64.powf(ph - pk)); let neg = |pk: f64| -1.0 / (1.0 + 10f64.powf(pk - ph));
    let nterm_pk = match seq.first() { Some('A') => 7.59, Some('M') => 7.0, Some('S') => 6.93, Some('P') => 8.36, Some('T') => 6.82, Some('V') => 7.44, Some('E') => 7.7, _ => 9.0 };
    let cterm_pk = match seq.last() { Some('D') => 4.55, Some('E') => 4.75, _ => 2.0 };
    let mut q = pos(nterm_pk) + neg(cterm_pk);
    for &c in seq { q += match c { 'K' => pos(10.0), 'R' => pos(12.0), 'H' => pos(5.98), 'D' => neg(4.05), 'E' => neg(4.45), 'C' => neg(9.0), 'Y' => neg(10.0), _ => 0.0 }; }
    q
}
pub fn props(raw: &str) -> Props {
    let all: Vec<char> = raw.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect();
    let seq: Vec<char> = all.iter().copied().filter(|c| avg_mass(*c).is_some()).collect();
    let n = seq.len(); let unknown = all.len() - n;
    if n == 0 { return Props { length: 0, unknown, molecular_weight: f64::NAN, isoelectric_point: f64::NAN, gravy: f64::NAN, aromaticity: f64::NAN, helix: f64::NAN, turn: f64::NAN, sheet: f64::NAN }; }
    let mw = seq.iter().map(|c| avg_mass(*c).unwrap()).sum::<f64>() - 18.01528 * (n as f64 - 1.0);
    let (mut lo, mut hi) = (0.0f64, 14.0f64); for _ in 0..100 { let mid = (lo + hi) / 2.0; if charge(&seq, mid) > 0.0 { lo = mid; } else { hi = mid; } if hi - lo < 1e-4 { break; } }
    let frac = |set: &str| seq.iter().filter(|c| set.contains(**c)).count() as f64 / n as f64;
    Props { length: n, unknown, molecular_weight: (mw * 100.0).round() / 100.0, isoelectric_point: ((lo + hi) / 2.0 * 100.0).round() / 100.0, gravy: seq.iter().map(|c| kd(*c)).sum::<f64>() / n as f64, aromaticity: frac("FWY"), helix: frac("VIYFWL"), turn: frac("NPGS"), sheet: frac("EMAL") }
}
/// Every FASTA record (header id = first word after '>'); sequence lines concatenated; no cap.
pub fn parse_fasta(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() { let l = line.trim_end(); if let Some(h) = l.strip_prefix('>') { out.push((h.split_whitespace().next().unwrap_or("").to_string(), String::new())); } else if let Some(last) = out.last_mut() { last.1.push_str(l.trim()); } }
    out
}
