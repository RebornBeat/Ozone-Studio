//! EXIF tags of a JPEG / TIFF (moved from the image pipeline 2026-12-14 so the thermal pipeline reads the same way).

use serde_json::Value;

/// Minimal EXIF reader (TIFF IFD0 + Exif IFD). Returns only tags actually present.
pub fn parse_exif(b: &[u8]) -> std::collections::BTreeMap<String, Value> {
    let mut out = std::collections::BTreeMap::new();
    // locate APP1 "Exif\0\0"
    let mut i = 2usize;
    let mut tiff: Option<&[u8]> = None;
    while i + 4 <= b.len() && b[0] == 0xFF && b[1] == 0xD8 {
        if b[i] != 0xFF {
            break;
        }
        let m = b[i + 1];
        if m == 0xDA || m == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        let end = (i + 2 + len).min(b.len());
        if m == 0xE1 && end >= i + 10 && &b[i + 4..i + 10] == b"Exif\0\0" {
            tiff = Some(&b[i + 10..end]);
            break;
        }
        i = end;
    }
    let t = match tiff {
        Some(t) if t.len() >= 8 => t,
        _ => return out,
    };
    let le = match &t[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return out,
    };
    let u16at = |o: usize| -> Option<u16> { t.get(o..o + 2).map(|s| if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) }) };
    let u32at = |o: usize| -> Option<u32> { t.get(o..o + 4).map(|s| if le { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) }) };
    if u16at(2) != Some(42) {
        return out;
    }
    let ascii = |count: usize, voff: usize| -> Option<String> {
        let start = if count <= 4 { voff } else { u32at(voff)? as usize };
        let raw = t.get(start..start.checked_add(count)?)?;
        let s: String = raw.iter().take_while(|c| **c != 0).map(|c| *c as char).collect(); // 2026-12-01: was cut at 120 characters
        Some(s)
    };
    let mut exif_ifd: Option<usize> = None;
    let mut read_ifd = |off: usize, out: &mut std::collections::BTreeMap<String, Value>, exif_ifd: &mut Option<usize>| {
        let n = match u16at(off) {
            Some(n) => (n as usize).min(64),
            None => return,
        };
        for k in 0..n {
            let e = off + 2 + k * 12;
            let (tag, typ, count) = match (u16at(e), u16at(e + 2), u32at(e + 4)) {
                (Some(a), Some(b2), Some(c)) => (a, b2, c as usize),
                _ => return,
            };
            let voff = e + 8;
            let short = || if typ == 3 { u16at(voff).map(|v| v as u64) } else if typ == 4 { u32at(voff).map(|v| v as u64) } else { None };
            match tag {
                0x0112 => {
                    if let Some(v) = short() {
                        out.insert("orientation".to_string(), Value::from(v));
                    }
                }
                0x010F => {
                    if let Some(s) = ascii(count, voff) {
                        out.insert("make".to_string(), Value::String(s));
                    }
                }
                0x0110 => {
                    if let Some(s) = ascii(count, voff) {
                        out.insert("model".to_string(), Value::String(s));
                    }
                }
                0x0131 => {
                    if let Some(s) = ascii(count, voff) {
                        out.insert("software".to_string(), Value::String(s));
                    }
                }
                0x0132 => {
                    if let Some(s) = ascii(count, voff) {
                        out.insert("datetime".to_string(), Value::String(s));
                    }
                }
                0x9003 => {
                    if let Some(s) = ascii(count, voff) {
                        out.insert("datetime_original".to_string(), Value::String(s));
                    }
                }
                0xA001 => {
                    if let Some(v) = short() {
                        out.insert("color_space".to_string(), Value::from(v));
                    }
                }
                0xA002 => {
                    if let Some(v) = short() {
                        out.insert("pixel_x_dimension".to_string(), Value::from(v));
                    }
                }
                0xA003 => {
                    if let Some(v) = short() {
                        out.insert("pixel_y_dimension".to_string(), Value::from(v));
                    }
                }
                0x8769 => {
                    if let Some(v) = u32at(voff) {
                        *exif_ifd = Some(v as usize);
                    }
                }
                _ => {}
            }
        }
    };
    if let Some(ifd0) = u32at(4) {
        read_ifd(ifd0 as usize, &mut out, &mut exif_ifd);
    }
    if let Some(off) = exif_ifd {
        let mut dummy = None;
        read_ifd(off, &mut out, &mut dummy);
    }
    out
}
