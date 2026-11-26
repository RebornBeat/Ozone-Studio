//! NATIVE EDF / EDF+ / BDF READER (written 2026-11-26; EDITED, not compiled, not tested). The EEG workspace link path refused every .edf / .bdf (Analyze was the
//! honest "not implemented"); this reads them from the published layout:
//!   256-byte fixed header (version, patient, recording, start date/time, header bytes, reserved "EDF+C"/"EDF+D", record count, record duration, signal count),
//!   then per-signal fields stored field-by-field for all signals (label 16, transducer 80, physical dimension 8, physical min/max 8+8, digital min/max 8+8,
//!   prefiltering 80, samples per record 8, reserved 32), then data records: per record, per signal, `samples` values — EDF 16-bit little-endian two's
//!   complement, BDF 24-bit (version byte 0xFF + "BIOSEMI").
//! Physical value = (digital − dmin) · (pmax − pmin) / (dmax − dmin) + pmin. A record count of −1 is taken from the file size (stated). "EDF Annotations" signals
//! are NOT data: their time-stamped annotation lists (TAL: +onset[\x15duration]\x14text\x14…\x00) become events. Every record and every sample is read (no caps);
//! signals with different rates are kept with their own rate.
pub struct Signal { pub label: String, pub unit: String, pub fs: f64, pub prefilter: String, pub transducer: String, pub data: Vec<f64> }
pub struct Edf { pub bdf: bool, pub plus: Option<String>, pub start: String, pub record_s: f64, pub records: usize, pub signals: Vec<Signal>, pub annotations: Vec<(f64, Option<f64>, String)>, pub notes: Vec<String> }

fn field(b: &[u8], a: usize, n: usize) -> String { String::from_utf8_lossy(&b[a..a + n]).trim().to_string() }

pub fn read(path: &str) -> Result<Edf, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 256 { return Err(format!("{path}: shorter than an EDF header")); }
    let bdf = b[0] == 0xFF && &b[1..8] == b"BIOSEMI";
    if !bdf && field(&b, 0, 8) != "0" { return Err(format!("{path}: not EDF/BDF (version field {:?})", field(&b, 0, 8))); }
    let hdr: usize = field(&b, 184, 8).parse().map_err(|_| format!("{path}: bad header-bytes field"))?;
    let reserved = field(&b, 192, 44); let plus = if reserved.starts_with("EDF+") || reserved.starts_with("BDF+") { Some(reserved[..5].to_string()) } else { None };
    let mut records: i64 = field(&b, 236, 8).parse().map_err(|_| format!("{path}: bad record-count field"))?;
    let record_s: f64 = field(&b, 244, 8).parse().map_err(|_| format!("{path}: bad record-duration field"))?;
    let ns: usize = field(&b, 252, 4).parse().map_err(|_| format!("{path}: bad signal-count field"))?;
    if b.len() < 256 + ns * 256 || hdr != 256 + ns * 256 { return Err(format!("{path}: header size {hdr} does not match {ns} signals")); }
    let col = |off: usize, w: usize, i: usize| field(&b, 256 + off * ns + w * i, w);
    // offsets (in units of ns) of each per-signal field: label 16, transducer 80, dim 8, pmin 8, pmax 8, dmin 8, dmax 8, prefilter 80, samples 8, reserved 32
    let (o_tr, o_dim, o_pmin, o_pmax, o_dmin, o_dmax, o_pre, o_ns) = (16, 96, 104, 112, 120, 128, 136, 216);
    let mut spr = Vec::with_capacity(ns); let mut scale = Vec::with_capacity(ns); let mut signals = Vec::with_capacity(ns); let mut notes = Vec::new();
    for i in 0..ns {
        let n: usize = col(o_ns, 8, i).parse().map_err(|_| format!("{path}: signal {i}: bad samples-per-record"))?;
        let p = |o: usize| col(o, 8, i).parse::<f64>().map_err(|_| format!("{path}: signal {i}: bad min/max field"));
        let (pmin, pmax, dmin, dmax) = (p(o_pmin)?, p(o_pmax)?, p(o_dmin)?, p(o_dmax)?);
        if dmax == dmin { return Err(format!("{path}: signal {i}: digital min equals max")); }
        spr.push(n); scale.push(((pmax - pmin) / (dmax - dmin), dmin, pmin));
        signals.push(Signal { label: col(0, 16, i), unit: col(o_dim, 8, i), fs: if record_s > 0.0 { n as f64 / record_s } else { f64::NAN }, prefilter: col(o_pre, 80, i), transducer: col(o_tr, 80, i), data: Vec::new() });
    }
    let bps = if bdf { 3 } else { 2 }; let rec_bytes: usize = spr.iter().sum::<usize>() * bps;
    let avail = (b.len() - hdr) / rec_bytes.max(1);
    if records < 0 { records = avail as i64; notes.push(format!("record count was -1 (unknown): {avail} records taken from the file size")); }
    let records = records as usize;
    if records > avail { notes.push(format!("header states {records} records, the file holds {avail}: {avail} read (truncated file)")); }
    let records = records.min(avail);
    let mut annotations = Vec::new();
    for r in 0..records {
        let mut off = hdr + r * rec_bytes;
        for i in 0..ns {
            let n = spr[i]; let raw = &b[off..off + n * bps]; off += n * bps;
            if signals[i].label.ends_with("Annotations") { parse_tal(raw, &mut annotations); continue; }
            let (k, dmin, pmin) = scale[i];
            for c in raw.chunks_exact(bps) {
                let d = if bdf { let v = (c[0] as i32) | ((c[1] as i32) << 8) | ((c[2] as i32) << 16); if v & 0x80_0000 != 0 { v - 0x100_0000 } else { v } } else { i16::from_le_bytes([c[0], c[1]]) as i32 };
                signals[i].data.push((d as f64 - dmin) * k + pmin);
            }
        }
    }
    Ok(Edf { bdf, plus, start: format!("{} {}", field(&b, 168, 8), field(&b, 176, 8)), record_s, records, signals, annotations, notes })
}

/// Time-stamped annotation lists of an EDF+ "EDF Annotations" signal: +onset[\x15duration]\x14text\x14[text\x14…]\x00 (the first, text-less TAL of a record is its time-keeping stamp)
fn parse_tal(raw: &[u8], out: &mut Vec<(f64, Option<f64>, String)>) {
    for tal in raw.split(|&c| c == 0).filter(|t| !t.is_empty()) {
        let parts: Vec<&[u8]> = tal.split(|&c| c == 0x14).collect();
        let head = String::from_utf8_lossy(parts[0]).to_string();
        let mut hp = head.splitn(2, '\u{15}');
        let onset = hp.next().and_then(|x| x.trim().parse::<f64>().ok());
        let dur = hp.next().and_then(|x| x.trim().parse::<f64>().ok());
        if let Some(on) = onset { for t in parts.iter().skip(1) { let s = String::from_utf8_lossy(t).trim().to_string(); if !s.is_empty() { out.push((on, dur, s)); } } }
    }
}
