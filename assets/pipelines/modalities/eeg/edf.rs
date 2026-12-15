//! NATIVE EDF / EDF+ / BDF READER (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14). STREAMING (capless handled properly): the header is parsed once,
//! samples are read RECORD BY RECORD only for the time span asked (`read_span`), so memory is bounded by the span — never by the recording (a 24 h, 64-channel
//! file is never loaded whole). Layout (published EDF / EDF+ / BDF specification):
//!   256-byte fixed header (version, patient, recording, start date/time, header bytes, reserved "EDF+C"/"EDF+D", record count, record duration, signal count),
//!   per-signal fields stored field-by-field for all signals (label 16, transducer 80, physical dimension 8, physical min/max 8+8, digital min/max 8+8,
//!   prefiltering 80, samples per record 8, reserved 32), then data records: per record, per signal, `samples` values — EDF 16-bit LE two's complement,
//!   BDF 24-bit (version byte 0xFF + "BIOSEMI"). Physical = (digital − dmin)·(pmax − pmin)/(dmax − dmin) + pmin. A record count of −1 is taken from the file size
//!   (stated). "EDF Annotations" signals are NOT data: their TAL lists become annotations (read by streaming every record's annotation bytes only).
use std::io::{Read, Seek, SeekFrom};

pub struct SignalInfo { pub label: String, pub unit: String, pub fs: f64, pub prefilter: String, pub transducer: String, pub spr: usize, pub is_annotation: bool, k: f64, dmin: f64, pmin: f64 }
pub struct Edf { /// the 80-byte local recording identification field
    pub recording_field: String, pub path: String, pub bdf: bool, pub plus: Option<String>, pub start: String, pub record_s: f64, pub records: usize, pub signals: Vec<SignalInfo>, pub notes: Vec<String>, hdr: usize, rec_bytes: usize, offs: Vec<usize> }

fn field(b: &[u8], a: usize, n: usize) -> String { String::from_utf8_lossy(&b[a..a + n]).trim().to_string() }

/// Parse the header only (reads 256 + 256·ns bytes).
pub fn open(path: &str) -> Result<Edf, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let size = f.metadata().map_err(|e| e.to_string())?.len() as usize;
    let mut b = vec![0u8; 256]; f.read_exact(&mut b).map_err(|_| format!("{path}: shorter than an EDF header"))?;
    let bdf = b[0] == 0xFF && &b[1..8] == b"BIOSEMI";
    if !bdf && field(&b, 0, 8) != "0" { return Err(format!("{path}: not EDF/BDF (version field {:?})", field(&b, 0, 8))); }
    let hdr: usize = field(&b, 184, 8).parse().map_err(|_| format!("{path}: bad header-bytes field"))?;
    let reserved = field(&b, 192, 44); let plus = if reserved.starts_with("EDF+") || reserved.starts_with("BDF+") { Some(reserved[..5].to_string()) } else { None };
    let mut records: i64 = field(&b, 236, 8).parse().map_err(|_| format!("{path}: bad record-count field"))?;
    let record_s: f64 = field(&b, 244, 8).parse().map_err(|_| format!("{path}: bad record-duration field"))?;
    let ns: usize = field(&b, 252, 4).parse().map_err(|_| format!("{path}: bad signal-count field"))?;
    if hdr != 256 + ns * 256 { return Err(format!("{path}: header size {hdr} does not match {ns} signals")); }
    let mut sh = vec![0u8; ns * 256]; f.read_exact(&mut sh).map_err(|_| format!("{path}: truncated signal headers"))?;
    let col = |off: usize, w: usize, i: usize| field(&sh, off * ns + w * i, w);
    let (o_tr, o_dim, o_pmin, o_pmax, o_dmin, o_dmax, o_pre, o_ns) = (16, 96, 104, 112, 120, 128, 136, 216);
    let mut signals = Vec::with_capacity(ns); let mut notes = Vec::new();
    for i in 0..ns {
        let spr: usize = col(o_ns, 8, i).parse().map_err(|_| format!("{path}: signal {i}: bad samples-per-record"))?;
        let p = |o: usize| col(o, 8, i).parse::<f64>().map_err(|_| format!("{path}: signal {i}: bad min/max field"));
        let (pmin, pmax, dmin, dmax) = (p(o_pmin)?, p(o_pmax)?, p(o_dmin)?, p(o_dmax)?);
        if dmax == dmin { return Err(format!("{path}: signal {i}: digital min equals max")); }
        let label = col(0, 16, i);
        signals.push(SignalInfo { is_annotation: label.ends_with("Annotations"), label, unit: col(o_dim, 8, i), fs: if record_s > 0.0 { spr as f64 / record_s } else { f64::NAN }, prefilter: col(o_pre, 80, i), transducer: col(o_tr, 80, i), spr, k: (pmax - pmin) / (dmax - dmin), dmin, pmin });
    }
    let bps = if bdf { 3 } else { 2 }; let rec_bytes: usize = signals.iter().map(|s| s.spr).sum::<usize>() * bps;
    let mut offs = Vec::with_capacity(ns); let mut o = 0; for s in &signals { offs.push(o); o += s.spr * bps; }
    let avail = size.saturating_sub(hdr) / rec_bytes.max(1);
    if records < 0 { records = avail as i64; notes.push(format!("record count was -1 (unknown): {avail} records taken from the file size")); }
    let mut records = records as usize;
    if records > avail { notes.push(format!("header states {records} records, the file holds {avail}: {avail} readable (truncated file)")); records = avail; }
    Ok(Edf { recording_field: field(&b, 88, 80), path: path.to_string(), bdf, plus, start: format!("{} {}", field(&b, 168, 8), field(&b, 176, 8)), record_s, records, signals, notes, hdr, rec_bytes, offs })
}

impl Edf {
    pub fn duration_s(&self) -> f64 { self.records as f64 * self.record_s }
    /// Physical samples of every DATA signal (annotation signals excluded) for records [r0, r1) — streamed; memory = the span only.
    pub fn read_records(&self, r0: usize, r1: usize) -> Result<Vec<Vec<f64>>, String> {
        let (r0, r1) = (r0.min(self.records), r1.min(self.records)); let bps = if self.bdf { 3 } else { 2 };
        let mut f = std::fs::File::open(&self.path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start((self.hdr + r0 * self.rec_bytes) as u64)).map_err(|e| e.to_string())?;
        let mut out: Vec<Vec<f64>> = self.signals.iter().map(|s| Vec::with_capacity(if s.is_annotation { 0 } else { s.spr * (r1 - r0) })).collect();
        let mut rec = vec![0u8; self.rec_bytes];
        for _ in r0..r1 {
            f.read_exact(&mut rec).map_err(|e| format!("{}: {e}", self.path))?;
            for (i, s) in self.signals.iter().enumerate() {
                if s.is_annotation { continue; }
                for c in rec[self.offs[i]..self.offs[i] + s.spr * bps].chunks_exact(bps) {
                    let d = if self.bdf { let v = (c[0] as i32) | ((c[1] as i32) << 8) | ((c[2] as i32) << 16); if v & 0x80_0000 != 0 { v - 0x100_0000 } else { v } } else { i16::from_le_bytes([c[0], c[1]]) as i32 };
                    out[i].push((d as f64 - s.dmin) * s.k + s.pmin);
                }
            }
        }
        Ok(out)
    }
    /// Samples of every data signal for the time span [t0, t1) s (whole records covering it, then trimmed per signal to the exact sample range).
    pub fn read_span(&self, t0: f64, t1: f64) -> Result<Vec<Vec<f64>>, String> {
        if !(self.record_s > 0.0) { return Err("record duration is 0 — samples cannot be placed in time".into()); }
        let r0 = (t0.max(0.0) / self.record_s).floor() as usize; let r1 = ((t1 / self.record_s).ceil() as usize).max(r0);
        let raw = self.read_records(r0, r1)?; let base = r0 as f64 * self.record_s;
        Ok(raw.into_iter().zip(&self.signals).map(|(v, s)| { if s.is_annotation { return v; } let a = ((t0 - base) * s.fs).floor().max(0.0) as usize; let b = (((t1 - base) * s.fs).floor() as usize).min(v.len()); v[a.min(b)..b].to_vec() }).collect())
    }
    /// Every EDF+ annotation (onset s, duration s, text) — streams each record and reads only the annotation-signal bytes.
    pub fn annotations(&self) -> Result<Vec<(f64, Option<f64>, String)>, String> {
        let ann: Vec<usize> = (0..self.signals.len()).filter(|&i| self.signals[i].is_annotation).collect();
        let mut out = Vec::new(); if ann.is_empty() { return Ok(out); }
        let bps = if self.bdf { 3 } else { 2 };
        let mut f = std::fs::File::open(&self.path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(self.hdr as u64)).map_err(|e| e.to_string())?;
        let mut rec = vec![0u8; self.rec_bytes];
        for _ in 0..self.records { f.read_exact(&mut rec).map_err(|e| e.to_string())?; for &i in &ann { parse_tal(&rec[self.offs[i]..self.offs[i] + self.signals[i].spr * bps], &mut out); } }
        Ok(out)
    }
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

/// EDF+ `local recording identification`: `Startdate dd-MMM-yyyy <admin code> <technician> <equipment>`; `X` means not stated. Only that layout is read.
pub fn recording_equipment(field: &str) -> Option<String> {
    let t: Vec<&str> = field.split_whitespace().collect();
    (t.len() >= 5 && t[0] == "Startdate" && t[4] != "X").then(|| t[4].replace('_', " "))
}

#[cfg(test)]
mod equipment_tests {
    #[test]
    fn equipment_is_the_fifth_subfield_or_absent() {
        assert_eq!(super::recording_equipment("Startdate 02-MAR-2002 PSG-1234 NN Telemetry_03"), Some("Telemetry 03".to_string()));
        assert_eq!(super::recording_equipment("Startdate 02-MAR-2002 X X X"), None);
        assert_eq!(super::recording_equipment("free text"), None);
    }
}
