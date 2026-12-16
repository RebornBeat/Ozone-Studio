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

pub fn describe(s: &Summary) -> (String, Vec<String>) {
    let sc: Vec<String> = s.scans.iter().enumerate().map(|(i, c)| format!("scan {}: {} point(s), fields [{}]", i + 1, c.record_count, c.fields.join(", "))).collect();
    let d = format!("E57 {}.{}: {} bytes, {} scan(s) [{}], XML {} bytes at {}, page {} bytes; point data is not decoded here", s.version.0, s.version.1, s.file_bytes, s.scans.len(), sc.join("; "), s.xml_length, s.xml_offset, s.page_size);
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
    #[test] fn a_file_with_a_wrong_stated_length_is_read_and_the_gap_is_listed() { let p = format!("{D}/self/InvalidFileLength.e57"); if !std::path::Path::new(&p).exists() { return; } let s = read(&p).unwrap(); assert!(s.gaps.iter().any(|g| g.contains("states a file length") || g.contains("XML"))); }
}
