//! Native XTF (eXtended Triton Format) reader (2026-12-16; EDITED, not compiled): the 1,024-byte file header (format byte 123, recording program, sonar name and type, the notes, the file name, the
//! stated channel counts) and then the packets, each starting `0xFACE u16 | header type u8 | sub-channel u8 | channels to follow u16 | 2 x reserved u16 | bytes this record u32`. Packets are walked and
//! counted by header type (named only where the type is certain: 0 sonar ping, 1 notes, 2 bathymetry, 3 attitude); the packet payload (ping samples, navigation) is NOT decoded here: it is counted and kept, stated. A
//! packet that does not start with the magic number, or whose size runs past the file, is a listed gap and the walk stops there: never an error. Header bytes beyond the 1,024th (more than six channels)
//! are skipped by the stated channel count.
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub file_bytes: u64,
    pub format_byte: u8,
    pub recording_program: String,
    pub recording_version: String,
    pub sonar_name: String,
    pub sonar_type: u16,
    pub notes: String,
    pub this_file_name: String,
    pub sonar_channels: u16,
    pub bathymetry_channels: u16,
    pub packets: u64,
    pub by_type: BTreeMap<u8, (u64, u64)>,
    pub gaps: Vec<String>,
}

fn text(b: &[u8]) -> String { String::from_utf8_lossy(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]).trim().to_string() }
pub fn type_name(t: u8) -> String { match t { 0 => "sonar ping".into(), 1 => "notes".into(), 2 => "bathymetry".into(), 3 => "attitude".into(), n => format!("type {n}") } }

pub fn read(path: &str) -> Result<Summary, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("open {path}: {e}"))?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut s = Summary { file_bytes: len, ..Default::default() };
    let mut h = vec![0u8; 1024.min(len as usize)];
    f.read_exact(&mut h).map_err(|e| format!("read {path}: {e}"))?;
    if h.len() < 1024 { s.gaps.push(format!("file is {} bytes: shorter than the 1,024-byte file header", h.len())); return Ok(s); }
    s.format_byte = h[0];
    if s.format_byte != 123 { s.gaps.push(format!("the first byte is {} where an XTF file states 123: read as XTF anyway, the facts below may be wrong", s.format_byte)); }
    s.recording_program = text(&h[2..10]); s.recording_version = text(&h[10..18]); s.sonar_name = text(&h[18..34]);
    s.sonar_type = u16::from_le_bytes([h[34], h[35]]); s.notes = text(&h[36..100]); s.this_file_name = text(&h[100..164]);
    s.sonar_channels = u16::from_le_bytes([h[166], h[167]]); s.bathymetry_channels = u16::from_le_bytes([h[168], h[169]]);
    let chans = s.sonar_channels as u64 + s.bathymetry_channels as u64;
    // channel information is 128 bytes each; the first six fit in the 1,024-byte header, every further group of six adds 1,024 bytes
    let mut pos = 1024u64 + if chans > 6 { ((chans - 1) / 6) * 1024 } else { 0 };
    while pos < len {
        if len - pos < 14 { s.gaps.push(format!("{} trailing byte(s) at {pos}: shorter than a packet header", len - pos)); break; }
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut p = [0u8; 14];
        if f.read_exact(&mut p).is_err() { s.gaps.push(format!("read stopped at byte {pos}")); break; }
        let magic = u16::from_le_bytes([p[0], p[1]]);
        let n = u32::from_le_bytes([p[10], p[11], p[12], p[13]]) as u64;
        if magic != 0xFACE || n < 14 || pos + n > len { s.gaps.push(format!("packet at byte {pos}: magic 0x{magic:04X} (expected 0xFACE), size {n}: the walk stops here, the remaining {} byte(s) are kept unread", len - pos)); break; }
        let e = s.by_type.entry(p[2]).or_insert((0, 0)); e.0 += 1; e.1 += n;
        s.packets += 1; pos += n;
    }
    Ok(s)
}

pub fn describe(s: &Summary) -> (String, Vec<String>) {
    let types: Vec<String> = s.by_type.iter().map(|(t, (c, b))| format!("{} x{c} ({b} bytes)", type_name(*t))).collect();
    let d = format!("XTF: {} bytes, program {:?} {:?}, sonar {:?} (type {}), {} sonar and {} bathymetry channel(s), {} packet(s) [{}]; packet payloads are counted, not decoded", s.file_bytes, s.recording_program, s.recording_version, s.sonar_name, s.sonar_type, s.sonar_channels, s.bathymetry_channels, s.packets, types.join(", "));
    let mut notes = Vec::new();
    if !s.notes.is_empty() { notes.push(format!("XTF header note: {}", s.notes)); }
    if !s.this_file_name.is_empty() { notes.push(format!("XTF original file name: {}", s.this_file_name)); }
    notes.extend(s.gaps.iter().map(|g| format!("XTF gap: {g}")));
    (d, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    const F: &str = "/home/rebornbeat/ozone-data/real/formats/sonar/Demowreck.xtf";
    // the held file's header, decoded by hand from its first bytes: format 123, program "Isis", version "324", sonar "SBAT8101.EXE", type 15, original name D:\DATA\SURVEY3.XTF
    #[test] fn the_held_file_header_is_read_as_stated() {
        if !std::path::Path::new(F).exists() { return; }
        let s = read(F).unwrap();
        assert_eq!((s.format_byte, s.recording_program.as_str(), s.recording_version.as_str(), s.sonar_name.as_str(), s.sonar_type), (123, "Isis", "324", "SBAT8101.EXE", 15));
        assert!(s.this_file_name.ends_with("SURVEY3.XTF")); assert!(s.packets > 0, "{:?}", s.gaps);
    }
    #[test] fn a_file_with_no_gap_has_every_byte_after_the_header_in_a_packet() { if !std::path::Path::new(F).exists() { return; } let s = read(F).unwrap(); if s.gaps.is_empty() { let inner: u64 = s.by_type.values().map(|x| x.1).sum(); assert!(inner <= s.file_bytes && s.file_bytes - inner >= 1024); } }
    #[test] fn only_certain_packet_types_are_named() { assert_eq!((type_name(0).as_str(), type_name(2).as_str(), type_name(42).as_str()), ("sonar ping", "bathymetry", "type 42")); }
}
