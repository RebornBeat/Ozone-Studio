//! Native reader for FLIR radiometric JPEG: the FFF block in the APP1 segments holds the raw sensor counts and the camera's calibration
//! constants (record layout as ExifTool documents it). Temperature by the standard radiometric equation (window, reflected and atmospheric
//! terms). Every constant comes from the file; a missing record is an error.

pub struct Flir { pub width: u32, pub height: u32, pub temps_k: Vec<f32>, pub constants: serde_json::Value }

fn fff_block(jpeg: &[u8]) -> Result<Vec<u8>, String> {
    let mut parts: std::collections::BTreeMap<u8, &[u8]> = Default::default();
    let mut expected = 0usize;
    let mut i = 2;
    if jpeg.get(..2) != Some(&[0xFF, 0xD8]) { return Err("not a JPEG".into()); }
    while i + 4 <= jpeg.len() && jpeg[i] == 0xFF && jpeg[i + 1] != 0xDA {
        let len = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
        let seg = jpeg.get(i + 4..i + 2 + len).ok_or("truncated JPEG segment")?;
        // "FLIR\0", 0x01, part number, last part number
        if jpeg[i + 1] == 0xE1 && seg.len() > 8 && &seg[..5] == b"FLIR\0" { parts.insert(seg[6], &seg[8..]); expected = seg[7] as usize + 1; }
        i += 2 + len;
    }
    if parts.is_empty() { return Err("no FLIR segment: not a radiometric FLIR JPEG".into()); }
    if parts.len() != expected { return Err(format!("{} of {expected} FLIR segments present", parts.len())); }
    Ok(parts.values().flat_map(|p| p.iter().copied()).collect())
}

pub fn read(path: &str) -> Result<Flir, String> {
    let f = fff_block(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?)?;
    // the header's byte order: the one in which the version (at 0x14) reads 100..200
    let big = f.get(0x14..0x18).map(|b| (100..200).contains(&u32::from_be_bytes([b[0], b[1], b[2], b[3]]))).ok_or("truncated FFF")?;
    let be32 = |o: usize| f.get(o..o + 4).map(|b| { let w = [b[0], b[1], b[2], b[3]]; (if big { u32::from_be_bytes(w) } else { u32::from_le_bytes(w) }) as usize }).ok_or_else(|| "truncated FFF".to_string());
    if f.get(..4) != Some(b"FFF\0") { return Err("FLIR block is not an FFF file".into()); }
    let (dir, count) = (be32(0x18)?, be32(0x1c)?);
    let (mut raw, mut info) = (None, None);
    for n in 0..count {
        let e = dir + n * 32;
        let kind = f.get(e..e + 2).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) }).ok_or("truncated record directory")?;
        let (off, len) = (be32(e + 12)?, be32(e + 16)?);
        let body = f.get(off..off + len).ok_or("record outside the block")?;
        match kind { 1 => raw = Some(body), 0x20 => info = Some(body), _ => {} }
    }
    let raw = raw.ok_or("no raw data record")?;
    let little = raw.len() >= 32 && u16::from_le_bytes([raw[0], raw[1]]) == 2;
    if raw.len() < 32 { return Err("short raw record".into()); }
    let info = info.ok_or("no camera information record")?;

    let image_bytes = raw.get(32..).ok_or("short raw record")?;
    let dim = |o: usize| -> u32 { let w = [raw[o], raw[o + 1]]; (if little { u16::from_le_bytes(w) } else { u16::from_be_bytes(w) }) as u32 };
    let (width, height) = (dim(2), dim(4));
    let png = image_bytes.starts_with(&[0x89, b'P']);
    // either the samples themselves (width × height × 2 bytes) or a PNG of them, whose samples FLIR writes byte-swapped
    let counts: Vec<u16> = if png {
        let decoded = image::load_from_memory(image_bytes).map_err(|e| format!("raw thermal image: {e}"))?.into_luma16();
        if decoded.dimensions() != (width, height) { return Err("raw thermal image size differs from its record".into()); }
        decoded.pixels().map(|p| p.0[0].swap_bytes()).collect()
    } else {
        let n = width as usize * height as usize * 2;
        let samples = image_bytes.get(..n).ok_or_else(|| format!("raw thermal data is neither a PNG nor {width}×{height} samples"))?;
        samples.chunks_exact(2).map(|w| if little { u16::from_le_bytes([w[0], w[1]]) } else { u16::from_be_bytes([w[0], w[1]]) }).collect()
    };

    // a record starts with a byte-order word that reads 2 in its own order
    let le = info.get(..2).map(|b| u16::from_le_bytes([b[0], b[1]]) == 2).ok_or("short camera record")?;
    let word = |o: usize| -> Result<[u8; 4], String> { info.get(o..o + 4).map(|b| if le { [b[0], b[1], b[2], b[3]] } else { [b[3], b[2], b[1], b[0]] }).ok_or_else(|| "short camera record".to_string()) };
    let fl = |o: usize| word(o).map(|b| f32::from_le_bytes(b) as f64);
    let (e, d, t_refl, t_atm, t_win, irt, rh) = (fl(0x20)?, fl(0x24)?, fl(0x28)? - 273.15, fl(0x2c)? - 273.15, fl(0x30)? - 273.15, fl(0x34)?, fl(0x3c)?);
    let (r1, b, fc) = (fl(0x58)?, fl(0x5c)?, fl(0x60)?);
    let (a1, a2, b1, b2, x) = (fl(0x70)?, fl(0x74)?, fl(0x78)?, fl(0x7c)?, fl(0x80)?);
    let o = i32::from_le_bytes(word(0x308)?) as f64;
    let r2 = fl(0x30c)?;
    let rh = if rh > 2.0 { rh / 100.0 } else { rh };
    if !(e > 0.0 && e <= 1.0 && irt > 0.0 && r1 > 0.0 && r2 > 0.0 && b > 0.0) { return Err("calibration constants are out of range".into()); }

    let h2o = rh * (1.5587 + 0.06939 * t_atm - 0.00027816 * t_atm * t_atm + 0.00000068455 * t_atm.powi(3)).exp();
    let tau = {
        let s = (d / 2.0).sqrt();
        x * (-s * (a1 + b1 * h2o.sqrt())).exp() + (1.0 - x) * (-s * (a2 + b2 * h2o.sqrt())).exp()
    };   // each side of the window: the path is split in two
    let raw_of = |t: f64| r1 / (r2 * ((b / (t + 273.15)).exp() - fc)) - o;
    let background = (1.0 - e) / e * raw_of(t_refl)
        + (1.0 - tau) / e / tau * raw_of(t_atm)
        + (1.0 - irt) / e / tau / irt * raw_of(t_win)
        + (1.0 - tau) / e / tau / irt / tau * raw_of(t_atm);
    let temps_k = counts.iter().map(|&count| {
        let v = count as f64;
        let object = v / e / tau / irt / tau - background;
        (b / (r1 / (r2 * (object + o)) + fc).ln()) as f32
    }).collect();
    Ok(Flir { width, height, temps_k, constants: serde_json::json!({
        "emissivity": e, "object_distance_m": d, "reflected_temp_c": t_refl, "atmosphere_temp_c": t_atm, "window_transmission": irt,
        "relative_humidity": rh, "planck": { "r1": r1, "r2": r2, "b": b, "f": fc, "o": o }, "atmospheric_transmission": tau }) })
}
