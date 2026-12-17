//! Native Kongsberg KMALL reader (2026-12-16; EDITED, not compiled): the file is a sequence of datagrams, each `numBytesDgm u32 | dgmType [4 ascii] | version u8 | systemID u8 | echoSounderID u16 |
//! time_sec u32 | time_nanosec u32 | ... | numBytesDgm u32` (little-endian). Read here: every datagram's type, size and time as stated, counted by type, with the first and last time and the
//! text of the installation / runtime datagrams (#IIP, #IOP), which the file states in clear. #MRZ (multibeam range and depth) is decoded by `swaths` (2026-12-17; offsets checked against the four held files,
//! datagram versions 0 and 2, every #MRZ closing to the byte). Water column and the other datagrams are counted and kept, not decoded: stated. A size that is impossible, or a closing size that differs from the opening one, is a listed gap and the walk stops at the damage: never an error.
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub file_bytes: u64,
    pub datagrams: u64,
    pub by_type: BTreeMap<String, (u64, u64)>,
    pub first_time_s: Option<f64>,
    pub last_time_s: Option<f64>,
    pub echo_sounder_ids: Vec<u16>,
    /// the clear text of the first #IIP (installation) and #IOP (runtime) datagram
    pub installation_text: Option<String>,
    pub runtime_text: Option<String>,
    pub gaps: Vec<String>,
}

pub fn read(path: &str) -> Result<Summary, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("open {path}: {e}"))?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut s = Summary { file_bytes: len, ..Default::default() };
    let mut pos = 0u64;
    while pos < len {
        if len - pos < 20 { s.gaps.push(format!("{} trailing byte(s) at {pos}: shorter than a datagram header", len - pos)); break; }
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut h = [0u8; 20];
        if f.read_exact(&mut h).is_err() { s.gaps.push(format!("read stopped at byte {pos}")); break; }
        let n = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let ty = String::from_utf8_lossy(&h[4..8]).to_string();
        if n < 24 || pos + n > len || !ty.starts_with('#') {
            s.gaps.push(format!("datagram at byte {pos} states {n} byte(s) and type {ty:?}: impossible or past the end of the file; the walk stops here and the remaining {} byte(s) are kept unread", len - pos));
            break;
        }
        let sounder = u16::from_le_bytes([h[10], h[11]]);
        let t = u32::from_le_bytes([h[12], h[13], h[14], h[15]]) as f64 + u32::from_le_bytes([h[16], h[17], h[18], h[19]]) as f64 * 1e-9;
        if !s.echo_sounder_ids.contains(&sounder) { s.echo_sounder_ids.push(sounder); }
        s.first_time_s = Some(s.first_time_s.map_or(t, |x| x.min(t)));
        s.last_time_s = Some(s.last_time_s.map_or(t, |x| x.max(t)));
        let e = s.by_type.entry(ty.clone()).or_insert((0, 0)); e.0 += 1; e.1 += n;
        // the closing size repeats the opening one
        let mut tail = [0u8; 4];
        f.seek(SeekFrom::Start(pos + n - 4)).map_err(|e| e.to_string())?;
        if f.read_exact(&mut tail).is_ok() && u32::from_le_bytes(tail) as u64 != n { s.gaps.push(format!("datagram {} ({ty}) at byte {pos}: the closing size {} differs from the opening {n}", s.datagrams + 1, u32::from_le_bytes(tail))); }
        if (ty == "#IIP" && s.installation_text.is_none()) || (ty == "#IOP" && s.runtime_text.is_none()) {
            // after the common header: numBytesCmnPart u16, info u16, status u16 (6 bytes) then the text
            let mut body = vec![0u8; (n as usize).saturating_sub(24 + 6)];
            f.seek(SeekFrom::Start(pos + 20 + 6)).map_err(|e| e.to_string())?;
            if f.read_exact(&mut body).is_ok() { let t: String = body.iter().take_while(|&&b| b != 0).map(|&b| if b.is_ascii() { b as char } else { '?' }).collect(); if ty == "#IIP" { s.installation_text = Some(t); } else { s.runtime_text = Some(t); } }
        }
        s.datagrams += 1; pos += n;
    }
    Ok(s)
}

/// One #MRZ datagram as a swath record: the ping's stated time, position and heading, and every sounding not marked rejected as [along-track x m, across-track y m, depth z m] from the reference point.
/// Every length used to step through the datagram is read from the datagram (part sizes, sounding size), so a later version with longer parts still reads. None when the parts do not fit the datagram.
pub fn mrz(d: &[u8]) -> Option<serde_json::Value> {
    let u16_at = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let f32_at = |o: usize| u32_at(o).map(f32::from_bits);
    let f64_at = |o: usize| d.get(o..o + 8).map(|b| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]));
    if u16_at(20)? != 1 || u16_at(22)? != 1 { return None; } // a datagram split over partitions is not one ping
    let info = 24 + u16_at(24)?;
    let info_len = u16_at(info)?;
    if info_len < 140 { return None; }
    let rx = info + info_len + u16_at(info + 92)? * u16_at(info + 94)?;
    let (rx_len, main, valid, stride) = (u16_at(rx)?, u16_at(rx + 2)?, u16_at(rx + 4)?, u16_at(rx + 6)?);
    let (extra, classes, class_len) = (u16_at(rx + 26)?, u16_at(rx + 28)?, u16_at(rx + 30)?);
    let first = rx + rx_len + classes * class_len;
    if stride < 108 || first + (main + extra) * stride > d.len() { return None; }
    let mut soundings: Vec<[f32; 3]> = Vec::new();
    let mut rejected = 0usize;
    for i in 0..main + extra {
        let q = first + i * stride;
        if d[q + 3] == 2 { rejected += 1; continue; }
        soundings.push([f32_at(q + 104)?, f32_at(q + 100)?, f32_at(q + 96)?]);
    }
    let z: Vec<f32> = soundings.iter().map(|s| s[2]).filter(|v| v.is_finite()).collect();
    let fold = |f: fn(f32, f32) -> f32| z.iter().copied().reduce(f);
    let (lat, lon) = (f64_at(info + 124)?, f64_at(info + 132)?);
    let placed = lat.abs() <= 90.0 && lon.abs() <= 180.0; // the format states 200 where no position was available
    Some(serde_json::json!({
        "time_s": u32_at(12)? as f64 + u32_at(16)? as f64 * 1e-9,
        "ping": u16_at(26)?,
        "latitude": placed.then_some(lat),
        "longitude": placed.then_some(lon),
        "heading_deg": f32_at(info + 96)?,
        "valid_soundings_stated": valid,
        "rejected_soundings": rejected,
        "depth_min_m": fold(f32::min),
        "depth_max_m": fold(f32::max),
        "soundings_xyz_m": soundings,
    }))
}

/// Every #MRZ ping of the file, in file order, and what could not be read.
pub fn swaths(path: &str) -> (Vec<serde_json::Value>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    let Ok(mut f) = std::fs::File::open(path) else { return (out, notes) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let (mut pos, mut unread) = (0u64, 0usize);
    while pos + 20 <= len {
        let mut h = [0u8; 8];
        if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut h).is_err() { break; }
        let n = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) as u64;
        if n < 24 || pos + n > len || h[4] != b'#' { break; } // `read` lists the damage
        if &h[4..8] == b"#MRZ" {
            let mut d = vec![0u8; n as usize];
            if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut d).is_err() { break; }
            match mrz(&d) { Some(v) => out.push(v), None => unread += 1 }
        }
        pos += n;
    }
    let soundings: usize = out.iter().map(|v| v["soundings_xyz_m"].as_array().map_or(0, Vec::len)).sum();
    if !out.is_empty() { notes.push(format!("KMALL soundings: {} ping(s) decoded from #MRZ, {soundings} sounding(s) not marked rejected, each as x, y, z in metres from the reference point", out.len())); }
    if unread > 0 { notes.push(format!("KMALL: {unread} #MRZ datagram(s) are split or their parts do not fit their stated size: counted, not decoded")); }
    (out, notes)
}

pub fn describe(s: &Summary) -> (String, Vec<String>) {
    let types: Vec<String> = s.by_type.iter().map(|(k, (c, b))| format!("{k} x{c} ({b} bytes)")).collect();
    let d = format!("KMALL: {} bytes, {} datagram(s) [{}], echo sounder id(s) {:?}, time {:?} - {:?} s (UTC epoch seconds as stated); #MRZ soundings are decoded separately, other payloads are counted", s.file_bytes, s.datagrams, types.join(", "), s.echo_sounder_ids, s.first_time_s, s.last_time_s);
    let mut notes = Vec::new();
    if let Some(t) = &s.installation_text { notes.push(format!("KMALL installation (#IIP): {}", t.replace('\n', " | "))); }
    if let Some(t) = &s.runtime_text { notes.push(format!("KMALL runtime (#IOP): {}", t.replace('\n', " | "))); }
    notes.extend(s.gaps.iter().map(|g| format!("KMALL gap: {g}")));
    (d, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    const F: &str = "/home/rebornbeat/ozone-data/real/formats/sonar/0007_20190513_154724_ASVBEN.kmall";
    // the held file starts with a #IIP datagram of 0x041e = 1,054 bytes. CORRECTED 2026-12-16 (the first version of this test claimed 0x5cd9918c = 1557434764 s, 2019-05-09, a hand-decoding slip the real file contradicted: the reader returned 1557762443).
    // The independent check is the file's own NAME: 0007_20190513_154724 = 2019-05-13 15:47:24 UTC = 1557762444 s; the first datagram is stamped within the second before it, so floor = 1557762443. The reader was right, the expected value was wrong.
    #[test] fn the_held_file_opens_with_its_installation_datagram_of_1054_bytes() {
        if !std::path::Path::new(F).exists() { return; }
        let s = read(F).unwrap();
        assert!(s.datagrams > 1); assert_eq!(s.by_type.get("#IIP").map(|x| x.1 / x.0), Some(1054)); assert_eq!(s.first_time_s.map(|t| t.floor() as u64), Some(1_557_762_443));
        assert!(s.installation_text.as_deref().unwrap_or("").contains("EM2040"), "{:?}", s.installation_text);
    }
    // counts measured independently in Python on the same file, 2026-12-17
    #[test] fn the_held_file_has_472_pings_and_159931_soundings_near_thunder_bay() {
        if !std::path::Path::new(F).exists() { return; }
        let (pings, _) = swaths(F);
        assert_eq!(pings.len(), 472);
        assert_eq!(pings.iter().map(|p| p["soundings_xyz_m"].as_array().map_or(0, Vec::len)).sum::<usize>(), 159_931);
        assert!(pings.iter().all(|p| p["latitude"].as_f64().map_or(false, |v| (45.4..45.5).contains(&v))));
    }
    #[test] fn a_file_with_no_gap_has_every_byte_in_a_datagram() { if !std::path::Path::new(F).exists() { return; } let s = read(F).unwrap(); if s.gaps.is_empty() { assert_eq!(s.by_type.values().map(|x| x.1).sum::<u64>(), s.file_bytes); } }
}
