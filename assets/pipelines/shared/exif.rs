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
    let gps_ifd: std::cell::Cell<Option<usize>> = std::cell::Cell::new(None);   // 2026-12-15: the GPS IFD pointer (tag 0x8825)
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
                0x8825 => {
                    if let Some(v) = u32at(voff) {
                        gps_ifd.set(Some(v as usize));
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
    // GPS (2026-12-15): a position the file STATES, as signed decimal degrees (degrees + minutes / 60 + seconds / 3600; S and W negative), and an altitude in metres
    // (AltitudeRef 1 = below sea level). Absent when the file states none; a value outside the physical range or a rational with a zero denominator is not reported
    // as a position (a note says why), never clamped or guessed.
    if let Some(off) = gps_ifd.get() {
        let rat = |o: usize| -> Option<f64> { let n = u32at(o)? as f64; let d = u32at(o + 4)? as f64; if d == 0.0 { None } else { Some(n / d) } };
        let dms = |voff: usize, typ: u16, count: usize| -> Option<f64> {
            if typ != 5 || count != 3 { return None; }
            let p = u32at(voff)? as usize;
            Some(rat(p)? + rat(p + 8)? / 60.0 + rat(p + 16)? / 3600.0)
        };
        let n = u16at(off).map(|n| (n as usize).min(64)).unwrap_or(0);
        let (mut lat_ref, mut lon_ref, mut lat, mut lon, mut alt, mut alt_below) = (None::<String>, None::<String>, None::<f64>, None::<f64>, None::<f64>, false);
        for k in 0..n {
            let e = off + 2 + k * 12;
            let (tag, typ, count) = match (u16at(e), u16at(e + 2), u32at(e + 4)) { (Some(a), Some(b2), Some(c)) => (a, b2, c as usize), _ => break };
            let voff = e + 8;
            match tag {
                1 => lat_ref = ascii(count, voff),
                2 => lat = dms(voff, typ, count),
                3 => lon_ref = ascii(count, voff),
                4 => lon = dms(voff, typ, count),
                5 => alt_below = t.get(voff).copied() == Some(1),
                6 => if typ == 5 { alt = u32at(voff).and_then(|p| rat(p as usize)); },
                _ => {}
            }
        }
        if let (Some(la), Some(lo)) = (lat, lon) {
            let la = if lat_ref.as_deref().map(|r| r.trim().eq_ignore_ascii_case("S")).unwrap_or(false) { -la } else { la };
            let lo = if lon_ref.as_deref().map(|r| r.trim().eq_ignore_ascii_case("W")).unwrap_or(false) { -lo } else { lo };
            if la.abs() <= 90.0 && lo.abs() <= 180.0 {
                out.insert("gps_latitude".to_string(), Value::from(la));
                out.insert("gps_longitude".to_string(), Value::from(lo));
                if let Some(a) = alt { out.insert("gps_altitude_m".to_string(), Value::from(if alt_below { -a } else { a })); }
            } else {
                out.insert("gps_note".to_string(), Value::String(format!("the GPS block states {la}, {lo}: outside the physical range, not reported as a position")));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    // The expected values are worked out from the degrees / minutes / seconds the file states, not copied from the reader:
    // zenmuse_xtr.jpg states 20 deg 13 min 58.0667 s S, 43 deg 29 min 28.954 s W.
    #[test] fn a_stated_gps_position_is_read_as_signed_decimal_degrees() {
        let p = std::path::Path::new(&std::env::var("HOME").unwrap_or_default()).join("ozone-data/real/thermal/camera/zenmuse_xtr.jpg");
        let Ok(b) = std::fs::read(&p) else { eprintln!("{} not held: this check did not run", p.display()); return };
        let e = super::parse_exif(&b);
        let want_lat = -(20.0 + 13.0 / 60.0 + 58.0667 / 3600.0); let want_lon = -(43.0 + 29.0 / 60.0 + 28.954 / 3600.0);
        let (la, lo) = (e["gps_latitude"].as_f64().unwrap(), e["gps_longitude"].as_f64().unwrap());
        assert!((la - want_lat).abs() < 1e-9 && (lo - want_lon).abs() < 1e-9, "{la} {lo} vs {want_lat} {want_lon}");
    }
    #[test] fn a_file_with_no_gps_block_reports_no_position() {
        let p = std::path::Path::new(&std::env::var("HOME").unwrap_or_default()).join("ozone-data/real/image/vitruvian_man.jpg");
        let Ok(b) = std::fs::read(&p) else { eprintln!("{} not held: this check did not run", p.display()); return };
        let e = super::parse_exif(&b); assert!(!e.contains_key("gps_latitude") && !e.contains_key("gps_longitude"));
    }
}
