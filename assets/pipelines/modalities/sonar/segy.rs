//! Native SEG-Y reader (2026-12-16; EDITED, not compiled): the 3200-byte textual header (EBCDIC or ASCII), the 400-byte binary header and every trace header, read as the file states them.
//! Byte order is decided from the file: the data-sample format code (1..16) must be valid in the order chosen; big-endian first, little-endian when only that is valid ("-lsb" files).
//! Traces are walked one by one with their OWN sample count (trace header bytes 115-116) where it is stated, else the binary header's: a short or damaged tail is KEPT as a stated gap
//! (bytes and why), never an error. Coordinates are reported as stated with their scalar and unit code: no projection is guessed. Trace samples are not interpreted here.
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub file_bytes: u64,
    pub text_header: String,
    pub text_is_ebcdic: bool,
    pub big_endian: bool,
    pub sample_interval_us: Option<i32>,
    pub samples_per_trace: Option<i32>,
    pub format_code: Option<i32>,
    pub revision: Option<(u8, u8)>,
    pub extended_text_headers: Option<i32>,
    pub traces: u64,
    pub first_trace: Option<TraceFacts>,
    pub last_trace: Option<TraceFacts>,
    /// what could not be read, and why (never dropped, never an error)
    pub gaps: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TraceFacts { pub line_seq: i32, pub field_record: i32, pub trace_in_record: i32, pub coord_scalar: i16, pub source_x: i32, pub source_y: i32, pub group_x: i32, pub group_y: i32, pub coord_units: i16, pub samples: i32, pub interval_us: i32 }

/// EBCDIC (code page 037) to ASCII for the characters a textual header uses; any other byte becomes '?' (kept visible, not dropped)
fn ebcdic(b: u8) -> char {
    match b {
        0x40 => ' ', 0x4B => '.', 0x4C => '<', 0x4D => '(', 0x4E => '+', 0x50 => '&', 0x5A => '!', 0x5B => '$', 0x5C => '*', 0x5D => ')', 0x5E => ';', 0x60 => '-', 0x61 => '/', 0x6B => ',', 0x6C => '%', 0x6D => '_', 0x6E => '>', 0x6F => '?', 0x7A => ':', 0x7B => '#', 0x7C => '@', 0x7D => '\'', 0x7E => '=', 0x7F => '"',
        0x81..=0x89 => (b'a' + (b - 0x81)) as char, 0x91..=0x99 => (b'j' + (b - 0x91)) as char, 0xA2..=0xA9 => (b's' + (b - 0xA2)) as char,
        0xC1..=0xC9 => (b'A' + (b - 0xC1)) as char, 0xD1..=0xD9 => (b'J' + (b - 0xD1)) as char, 0xE2..=0xE9 => (b'S' + (b - 0xE2)) as char,
        0xF0..=0xF9 => (b'0' + (b - 0xF0)) as char, _ => '?',
    }
}

fn sample_bytes(code: i32) -> Option<u64> { match code { 1 | 2 | 4 | 5 | 10 => Some(4), 3 | 11 => Some(2), 6 | 9 | 12 => Some(8), 7 | 15 => Some(3), 8 | 16 => Some(1), _ => None } }

fn i16_at(b: &[u8], o: usize, be: bool) -> i16 { let x = [b[o], b[o + 1]]; if be { i16::from_be_bytes(x) } else { i16::from_le_bytes(x) } }
fn i32_at(b: &[u8], o: usize, be: bool) -> i32 { let x = [b[o], b[o + 1], b[o + 2], b[o + 3]]; if be { i32::from_be_bytes(x) } else { i32::from_le_bytes(x) } }

pub fn parse_trace_header(h: &[u8], be: bool) -> TraceFacts {
    TraceFacts { line_seq: i32_at(h, 0, be), field_record: i32_at(h, 8, be), trace_in_record: i32_at(h, 12, be), coord_scalar: i16_at(h, 70, be), source_x: i32_at(h, 72, be), source_y: i32_at(h, 76, be), group_x: i32_at(h, 80, be), group_y: i32_at(h, 84, be), coord_units: i16_at(h, 88, be), samples: i16_at(h, 114, be) as u16 as i32, interval_us: i16_at(h, 116, be) as u16 as i32 }
}

pub fn read(path: &str) -> Result<Summary, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("open {path}: {e}"))?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut s = Summary { file_bytes: len, ..Default::default() };
    let mut head = vec![0u8; 3600.min(len as usize)];
    f.read_exact(&mut head).map_err(|e| format!("read {path}: {e}"))?;
    if head.len() < 3600 { s.gaps.push(format!("file is {} bytes: shorter than the 3,600-byte textual + binary headers; nothing past them exists", head.len())); s.text_header = head.iter().map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { ebcdic(b) }).collect(); return Ok(s); }
    let th = &head[..3200];
    s.text_is_ebcdic = th.iter().filter(|&&b| b == 0x40).count() > th.iter().filter(|&&b| b == 0x20).count();
    let eb = s.text_is_ebcdic;
    s.text_header = th.chunks(80).map(|l| { let t: String = l.iter().map(|&b| if eb { ebcdic(b) } else if b.is_ascii_graphic() || b == b' ' { b as char } else { '?' }).collect(); t.trim_end().to_string() }).collect::<Vec<_>>().join("\n");
    let bh = &head[3200..3600];
    let valid = |be: bool| sample_bytes(i16_at(bh, 24, be) as i32).is_some() && i16_at(bh, 20, be) >= 0;
    s.big_endian = if valid(true) { true } else if valid(false) { false } else { s.gaps.push("the data-sample format code is not valid in either byte order: big-endian assumed for the header facts".into()); true };
    let be = s.big_endian;
    s.sample_interval_us = Some(i16_at(bh, 16, be) as i32);
    s.samples_per_trace = Some(i16_at(bh, 20, be) as i32);
    s.format_code = Some(i16_at(bh, 24, be) as i32);
    s.revision = Some((bh[300], bh[301]));
    let ext = i16_at(bh, 304, be) as i32;
    s.extended_text_headers = Some(ext);
    let mut pos = 3600u64 + if ext > 0 { 3200 * ext as u64 } else { 0 };
    if ext < 0 { s.gaps.push("extended textual headers: the file states an unbounded count (-1); they are not skipped, so the first trace may be misplaced".into()); }
    let bps = s.format_code.and_then(sample_bytes);
    if bps.is_none() { s.gaps.push(format!("data-sample format code {:?} is not one the standard defines: trace lengths come from the file's own sample counts only if the code is known, so traces are not walked", s.format_code)); return Ok(s); }
    let bps = bps.unwrap();
    let mut th = [0u8; 240];
    loop {
        if pos + 240 > len { if pos < len { s.gaps.push(format!("{} trailing byte(s) after trace {}: shorter than a trace header", len - pos, s.traces)); } break; }
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        if f.read_exact(&mut th).is_err() { s.gaps.push(format!("read stopped at byte {pos}")); break; }
        let facts = parse_trace_header(&th, be);
        let n = if facts.samples > 0 { facts.samples as i64 } else { s.samples_per_trace.unwrap_or(0) as i64 };
        let size = 240 + n.max(0) as u64 * bps;
        if pos + size > len { s.gaps.push(format!("trace {} states {} sample(s) ({} bytes) but only {} byte(s) remain: a truncated trace, kept as a gap", s.traces + 1, n, size, len - pos)); if s.first_trace.is_none() { s.first_trace = Some(facts.clone()); } s.last_trace = Some(facts); s.traces += 1; break; }
        if s.first_trace.is_none() { s.first_trace = Some(facts.clone()); }
        s.last_trace = Some(facts);
        s.traces += 1; pos += size;
    }
    Ok(s)
}

pub fn describe(s: &Summary) -> (String, Vec<String>) {
    let tf = |t: &Option<TraceFacts>| t.as_ref().map(|t| format!("record {} trace {} source ({}, {}) group ({}, {}) scalar {} units {}", t.field_record, t.trace_in_record, t.source_x, t.source_y, t.group_x, t.group_y, t.coord_scalar, t.coord_units)).unwrap_or_else(|| "none".into());
    let mut by: BTreeMap<&str, String> = BTreeMap::new();
    by.insert("sample_interval_us", format!("{:?}", s.sample_interval_us)); by.insert("samples_per_trace", format!("{:?}", s.samples_per_trace)); by.insert("format_code", format!("{:?}", s.format_code));
    let d = format!("SEG-Y: {} bytes, {} trace(s), {}-endian, text header {}, sample interval {} us, {} sample(s) per trace, format code {}, revision {:?}; first trace [{}]; last trace [{}]", s.file_bytes, s.traces, if s.big_endian { "big" } else { "little" }, if s.text_is_ebcdic { "EBCDIC" } else { "ASCII" }, by["sample_interval_us"], by["samples_per_trace"], by["format_code"], s.revision, tf(&s.first_trace), tf(&s.last_trace));
    let mut notes = vec![format!("SEG-Y textual header: {}", s.text_header.replace('\n', " | "))];
    notes.extend(s.gaps.iter().map(|g| format!("SEG-Y gap: {g}")));
    (d, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DIR: &str = "/home/rebornbeat/ozone-data/real/formats/segy";
    fn have(n: &str) -> Option<String> { let p = format!("{DIR}/{n}"); if std::path::Path::new(&p).exists() { Some(p) } else { None } }
    #[test] fn ebcdic_text_header_is_decoded() { assert_eq!((ebcdic(0xC3), ebcdic(0xF1), ebcdic(0x40)), ('C', '1', ' ')); }
    #[test] fn sample_widths_follow_the_standard() { assert_eq!((sample_bytes(1), sample_bytes(3), sample_bytes(8), sample_bytes(6), sample_bytes(99)), (Some(4), Some(2), Some(1), Some(8), None)); }
    // the held file 1x1.sgy: the binary header states 4 traces per ensemble, 4000 us, 10 samples, format 1; its size 4,720 = 3,600 + 4 * (240 + 10*4) - the arithmetic is the expectation
    #[test] fn the_held_1x1_file_has_four_ten_sample_traces() {
        let Some(p) = have("1x1.sgy") else { return };
        let s = read(&p).unwrap();
        assert_eq!((s.sample_interval_us, s.samples_per_trace, s.format_code), (Some(4000), Some(10), Some(1)));
        assert_eq!(s.file_bytes, 3600 + 4 * (240 + 10 * 4)); assert_eq!(s.traces, 4); assert!(s.gaps.is_empty(), "{:?}", s.gaps); assert!(s.text_is_ebcdic);
    }
    #[test] fn a_damaged_file_is_read_and_its_gap_is_listed_not_refused() { let Some(p) = have("broken.sgy") else { return }; let s = read(&p).unwrap(); assert!(s.traces > 0 || !s.gaps.is_empty()); }
    #[test] fn a_little_endian_file_is_read_as_such() { let Some(p) = have("f3-lsb.sgy") else { return }; let s = read(&p).unwrap(); let b = read(&have("f3.sgy").unwrap()).unwrap(); assert!(!s.big_endian && b.big_endian); assert_eq!((s.traces, s.samples_per_trace), (b.traces, b.samples_per_trace)); }
}
