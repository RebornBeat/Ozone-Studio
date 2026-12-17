//! Native ASTM E57 header and XML reader (2026-12-16; EDITED, not compiled): the 48-byte header (signature `ASTM-E57`, version, stated file length, XML offset and length, page size) and the XML section, read through the
//! page layer the standard defines (every page of `page size` bytes ends in a 4-byte checksum that is not payload; the XML section is read across pages). Read as stated: the scans (`points` compressed vectors) with
//! their stated record counts and the names of the fields of their prototype (cartesianX, colorRed, intensity, ...). 2D images are not counted (a count from the XML needs the element tree, not a text scan: stated). The binary point data itself is NOT decoded here (the bit-packed
//! codecs are a separate reader): the counts and fields are what the XML states. A stated length that is not the file's, a page checksum that is not verified (we do not compute CRC-32C here: stated, so a corrupted file is NOT
//! detected by this reader), an unreadable XML or an XML length of 0: each is a listed gap and the facts that could be read are still returned: never an error.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub file_bytes: u64,
    pub version: (u32, u32),
    pub stated_file_length: u64,
    pub xml_offset: u64,
    pub xml_length: u64,
    pub page_size: u64,
    pub scans: Vec<Scan>,
    pub gaps: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scan { pub record_count: u64, pub fields: Vec<String> }

fn u32_at(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn u64_at(b: &[u8], o: usize) -> u64 { let mut x = [0u8; 8]; x.copy_from_slice(&b[o..o + 8]); u64::from_le_bytes(x) }

/// the XML text out of the paged file: payload of each page (page size minus the 4-byte checksum), starting at the stated offset
pub fn xml_text(b: &[u8], offset: u64, length: u64, page: u64) -> Option<String> {
    if page <= 4 || length == 0 { return None; }
    let (mut out, mut need, mut p, mut within) = (Vec::with_capacity(length as usize), length as usize, (offset / page) as usize, (offset % page) as usize);
    let ps = page as usize;
    while need > 0 {
        let s = p * ps;
        if s >= b.len() { break; }
        let end = (s + ps - 4).min(b.len());
        if s + within >= end { break; }
        let take = (end - (s + within)).min(need);
        out.extend_from_slice(&b[s + within..s + within + take]);
        need -= take; p += 1; within = 0;
    }
    Some(String::from_utf8_lossy(&out).to_string())
}

/// scans from the XML: each `<points ... recordCount="N">` with the tag names directly inside its `<prototype>`
pub fn scans_of(xml: &str) -> Vec<Scan> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<points ") {
        let tail = &rest[i..];
        let tag_end = tail.find('>').unwrap_or(tail.len());
        let tag = &tail[..tag_end];
        let record_count = tag.find("recordCount=\"").and_then(|k| { let v = &tag[k + 13..]; v[..v.find('"')?].parse::<u64>().ok() }).unwrap_or(0);
        let mut fields = Vec::new();
        if let (Some(a), Some(b)) = (tail.find("<prototype"), tail.find("</prototype>")) {
            if a < b {
                let proto = &tail[a..b];
                let mut depth = 0i32;
                for part in proto.split('<').skip(1) {
                    let name: String = part.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':').collect();
                    if part.starts_with('/') { depth -= 1; continue; }
                    let selfclose = part.split('>').next().map_or(false, |t| t.ends_with('/'));
                    if depth == 1 && name != "prototype" { fields.push(name.clone()); }
                    if name == "prototype" { depth = 1; continue; }
                    if !selfclose { depth += 1; }
                }
            }
        }
        out.push(Scan { record_count, fields });
        rest = &tail[tag_end.max(1)..];
    }
    out
}

pub fn read(path: &str) -> Result<Summary, String> {
    let b = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
    let mut s = Summary { file_bytes: b.len() as u64, ..Default::default() };
    if b.len() < 48 || &b[..8] != b"ASTM-E57" { s.gaps.push("no `ASTM-E57` signature / 48-byte header: nothing is read, the file is kept as it is".into()); return Ok(s); }
    s.version = (u32_at(&b, 8), u32_at(&b, 12));
    s.stated_file_length = u64_at(&b, 16); s.xml_offset = u64_at(&b, 24); s.xml_length = u64_at(&b, 32); s.page_size = u64_at(&b, 40);
    if s.stated_file_length != s.file_bytes { s.gaps.push(format!("the header states a file length of {} bytes, the file is {}", s.stated_file_length, s.file_bytes)); }
    match xml_text(&b, s.xml_offset, s.xml_length, s.page_size) {
        None => s.gaps.push("the XML section is empty or the page size is invalid: no scan facts are readable".into()),
        Some(x) => { s.scans = scans_of(&x);  if s.scans.is_empty() { s.gaps.push("the XML states no scan (`points`) element".into()); } }
    }
    s.gaps.push("page checksums are not verified by this reader: a corrupted file is not detected here".into());
    Ok(s)
}

/// One prototype field as far as decoding needs it: how many bits a record takes in its bytestream and how to turn them into a number.
#[derive(Debug, Clone, PartialEq)]
enum Coding { Double, Single, Int { min: i128, bits: u32, scale: f64, offset: f64 } }

fn attribute(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let v = &tag[tag.find(&key)? + key.len()..];
    Some(v[..v.find('"')?].to_string())
}

fn coding_of(tag: &str) -> Option<Coding> {
    let bits_for = |min: i128, max: i128| 128 - ((max - min) as u128).leading_zeros();
    match attribute(tag, "type")?.as_str() {
        "Float" => Some(if attribute(tag, "precision").as_deref() == Some("single") { Coding::Single } else { Coding::Double }),
        kind @ ("Integer" | "ScaledInteger") => {
            let min = attribute(tag, "minimum").and_then(|v| v.parse::<i128>().ok()).unwrap_or(i64::MIN as i128);
            let max = attribute(tag, "maximum").and_then(|v| v.parse::<i128>().ok()).unwrap_or(i64::MAX as i128);
            let scaled = kind == "ScaledInteger";
            let num = |k: &str, d: f64| if scaled { attribute(tag, k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d) } else { d };
            Some(Coding::Int { min, bits: bits_for(min, max), scale: num("scale", 1.0), offset: num("offset", 0.0) })
        }
        _ => None,
    }
}

/// Value of record `i` of one bytestream: E57's default bit-pack codec (values packed least significant bit first, continuing across bytes and packets). None past the end of the stream.
fn value_at(stream: &[u8], c: &Coding, i: usize) -> Option<f64> {
    match c {
        Coding::Double => stream.get(i * 8..i * 8 + 8).map(|b| { let mut x = [0u8; 8]; x.copy_from_slice(b); f64::from_le_bytes(x) }),
        Coding::Single => stream.get(i * 4..i * 4 + 4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64),
        Coding::Int { min, bits, scale, offset } => {
            let first = i.checked_mul(*bits as usize)?;
            if first + *bits as usize > stream.len() * 8 { return None; }
            let mut raw: u128 = 0;
            for k in 0..*bits as usize { let bit = first + k; raw |= (((stream[bit / 8] >> (bit % 8)) & 1) as u128) << k; }
            Some((min + raw as i128) as f64 * scale + offset)
        }
    }
}

/// The cartesian points of every scan in the file, as each scan states them (a scan's `pose` is not applied, and the notes say so). Points flagged by `cartesianInvalidState` are counted and left out.
/// Layout (ASTM E2807, checked on two held files): a CompressedVector section header (id 1; logical length @8, data physical offset @16), then data packets (type 1: length-1 u16 @2, stream count u16 @4, one u16 length per stream, then the streams).
pub fn points(path: &str) -> Result<(Vec<[f64; 3]>, Vec<String>), String> {
    let b = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
    if b.len() < 48 || &b[..8] != b"ASTM-E57" { return Err("no ASTM-E57 header".to_string()); }
    let (xml_offset, xml_length, page) = (u64_at(&b, 24), u64_at(&b, 32), u64_at(&b, 40));
    if page <= 4 { return Err(format!("page size {page} is not valid")); }
    let xml = xml_text(&b, xml_offset, xml_length, page).ok_or("the XML section is empty")?;
    let logical: Vec<u8> = b.chunks(page as usize).flat_map(|p| p[..p.len().min(page as usize - 4)].iter().copied()).collect();
    let to_logical = |physical: u64| (physical - 4 * (physical / page)) as usize;
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut invalid = 0usize;
    let mut rest = xml.as_str();
    let mut scan = 0usize;
    while let Some(i) = rest.find("<points ") {
        let tail = &rest[i..];
        rest = &tail[1..];
        scan += 1;
        let Some(tag_end) = tail.find('>') else { break };
        let tag = &tail[..tag_end];
        let (Some(offset), Some(count)) = (attribute(tag, "fileOffset").and_then(|v| v.parse::<u64>().ok()), attribute(tag, "recordCount").and_then(|v| v.parse::<usize>().ok())) else { notes.push(format!("scan {scan}: no fileOffset or recordCount")); continue };
        let (Some(a), Some(z)) = (tail.find("<prototype"), tail.find("</prototype>")) else { notes.push(format!("scan {scan}: no prototype")); continue };
        let mut fields: Vec<(String, Option<Coding>)> = Vec::new();
        for part in tail[a..z].split('<').skip(2) {
            if part.starts_with('/') { continue; }
            let t = part.split('>').next().unwrap_or("");
            fields.push((t.split_whitespace().next().unwrap_or("").to_string(), coding_of(t)));
        }
        let index = |n: &str| fields.iter().position(|f| f.0 == n);
        let (Some(ix), Some(iy), Some(iz)) = (index("cartesianX"), index("cartesianY"), index("cartesianZ")) else { notes.push(format!("scan {scan}: no cartesianX / Y / Z fields (a spherical scan is not converted)")); continue };
        let sec = to_logical(offset);
        if sec + 32 > logical.len() || logical[sec] != 1 { notes.push(format!("scan {scan}: no CompressedVector section at its stated offset")); continue; }
        let end = (sec + u64_at(&logical, sec + 8) as usize).min(logical.len());
        let mut pos = to_logical(u64_at(&logical, sec + 16));
        let mut streams: Vec<Vec<u8>> = vec![Vec::new(); fields.len()];
        while pos + 6 <= end {
            let len = u16::from_le_bytes([logical[pos + 2], logical[pos + 3]]) as usize + 1;
            if logical[pos] == 1 {
                let n = u16::from_le_bytes([logical[pos + 4], logical[pos + 5]]) as usize;
                let mut q = pos + 6 + 2 * n;
                for s in 0..n {
                    let l = u16::from_le_bytes([logical[pos + 6 + 2 * s], logical[pos + 7 + 2 * s]]) as usize;
                    if q + l > logical.len() || s >= streams.len() { break; }
                    streams[s].extend_from_slice(&logical[q..q + l]);
                    q += l;
                }
            }
            pos += len;
        }
        let coded = |k: usize, r: usize| fields[k].1.as_ref().and_then(|c| value_at(&streams[k], c, r));
        let flag = index("cartesianInvalidState");
        let mut read = 0usize;
        for r in 0..count {
            let (Some(x), Some(y), Some(zv)) = (coded(ix, r), coded(iy, r), coded(iz, r)) else { break };
            read += 1;
            if flag.and_then(|k| coded(k, r)).unwrap_or(0.0) != 0.0 { invalid += 1; continue; }
            out.push([x, y, zv]);
        }
        if read < count { notes.push(format!("scan {scan}: {read} of the {count} stated records could be decoded")); }
    }
    if invalid > 0 { notes.push(format!("{invalid} point(s) are flagged invalid by the file and left out")); }
    if scan > 0 { notes.push("coordinates are as each scan states them: scan poses are not applied".to_string()); }
    Ok((out, notes))
}

pub fn describe(s: &Summary) -> (String, Vec<String>) {
    let sc: Vec<String> = s.scans.iter().enumerate().map(|(i, c)| format!("scan {}: {} point(s), fields [{}]", i + 1, c.record_count, c.fields.join(", "))).collect();
    let d = format!("E57 {}.{}: {} bytes, {} scan(s) [{}], XML {} bytes at {}, page {} bytes; cartesian points are decoded separately (`points`)", s.version.0, s.version.1, s.file_bytes, s.scans.len(), sc.join("; "), s.xml_length, s.xml_offset, s.page_size);
    (d, s.gaps.iter().map(|g| format!("E57 gap: {g}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: &str = "/home/rebornbeat/ozone-data/real/formats/e57";
    #[test] fn the_xml_is_read_across_the_page_checksums() {
        // a 16-byte page: 12 payload bytes + 4 checksum; the XML "abcdefghijklmnopqrstuvwx" (24 bytes) at offset 0 spans two pages
        let mut b = Vec::new(); b.extend_from_slice(b"abcdefghijkl"); b.extend_from_slice(&[0xFF; 4]); b.extend_from_slice(b"mnopqrstuvwx"); b.extend_from_slice(&[0xEE; 4]);
        assert_eq!(xml_text(&b, 0, 24, 16).unwrap(), "abcdefghijklmnopqrstuvwx");
        assert_eq!(xml_text(&b, 4, 16, 16).unwrap(), "efghijklmnopqrst");   // starts inside the first page
    }
    #[test] fn the_scan_record_count_and_prototype_fields_come_from_the_xml() {
        let x = "<points type=\"CompressedVector\" fileOffset=\"48\" recordCount=\"7680\"><prototype type=\"Structure\"><cartesianX type=\"Float\"/><cartesianY type=\"Float\"/><colorRed type=\"Integer\" minimum=\"0\" maximum=\"255\"/></prototype><codecs/></points>";
        assert_eq!(scans_of(x), vec![Scan { record_count: 7680, fields: vec!["cartesianX".into(), "cartesianY".into(), "colorRed".into()] }]);
    }
    // the bunny files state 30,571 points each (read by an independent script through the same page layer)
    #[test] fn the_held_bunny_files_state_30571_points_with_cartesian_fields() {
        for n in ["reference/bunnyDouble.e57", "reference/bunnyInt32.e57"] {
            let p = format!("{D}/{n}"); if !std::path::Path::new(&p).exists() { continue; }
            let s = read(&p).unwrap(); assert_eq!(s.scans.len(), 1, "{n}"); assert_eq!(s.scans[0].record_count, 30571); assert!(s.scans[0].fields.iter().any(|f| f == "cartesianX"), "{:?}", s.scans[0].fields); assert_eq!(s.stated_file_length, s.file_bytes);
        }
    }
    #[test] fn the_held_bunny_points_decode_to_their_bounds() {
        for n in ["reference/bunnyDouble.e57", "reference/bunnyInt32.e57"] {
            let p = format!("{D}/{n}"); if !std::path::Path::new(&p).exists() { continue; }
            let (pts, notes) = points(&p).unwrap();
            assert!(!pts.is_empty() && pts.len() <= 30571, "{n}: {notes:?}");
            let lo = pts.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
            let hi = pts.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
            // bounds of cartesianX read from bunnyDouble.e57 by an independent script
            if n.contains("Double") { assert!((lo + 0.094689).abs() < 1e-6 && (hi - 0.061009).abs() < 1e-6, "{lo} {hi}"); }
        }
    }
    #[test] fn bit_packed_integers_are_read_least_significant_bit_first() {
        let c = Coding::Int { min: 0, bits: 3, scale: 1.0, offset: 0.0 };
        let s = [0b1101_0001u8, 0b0000_0001];
        assert_eq!((value_at(&s, &c, 0), value_at(&s, &c, 1), value_at(&s, &c, 2), value_at(&s, &c, 5)), (Some(1.0), Some(2.0), Some(7.0), None));
    }
    #[test] fn a_file_with_a_wrong_stated_length_is_read_and_the_gap_is_listed() { let p = format!("{D}/self/InvalidFileLength.e57"); if !std::path::Path::new(&p).exists() { return; } let s = read(&p).unwrap(); assert!(s.gaps.iter().any(|g| g.contains("states a file length") || g.contains("XML"))); }
}
