//! NATIVE GDF 2.x READER (written 2026-11-27; compiled and tested; checked on public sample files 2026-12-14) — General Data Format for biosignals, version 2 (BioSig / Schlögl,
//! "GDF — a general data format for biosignals", arXiv cs/0608052, and the BioSig GDF 2.x header table). Layout read:
//!   fixed header (256 bytes): version "GDF 2.xx" at 0; header length in 256-byte blocks u16 @184; number of records i64 @236; record duration
//!   = u32 numerator @244 / u32 denominator @248 (s); number of signals u16 @252 (all little-endian);
//!   variable header (256 bytes per signal, field-major: every signal's field 1, then every signal's field 2 …): label 16, transducer 80,
//!   physical dimension 6, dimension code u16, physical min f64, physical max f64, digital min f64, digital max f64, prefilter text 68,
//!   lowpass f32, highpass f32, notch f32, samples per record u32, data type u32, sensor xyz 3×f32, impedance / reserved 20;
//!   data: records, each holding every signal's `spr` samples of its type (1 int8, 2 uint8, 3 int16, 4 uint16, 5 int32, 6 uint32, 7 int64,
//!   16 float32, 17 float64); physical = (digital − digmin) · (physmax − physmin) / (digmax − digmin) + physmin;
//!   event table after the data: mode u8 (1 or 3), number of events u24, event sample rate f32, positions u32×N (1-based samples), types u16×N,
//!   and for mode 3 channels u16×N, durations u32×N.
//! Data are read RECORD SPANS at a time (seek; constant memory). GDF 1.x (below 1.90) is read by its own header length, limit types and event table.
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone)]
pub struct Sig { pub label: String, pub transducer: String, pub unit: String, pub fs: f64, pub spr: usize, pub dtype: u32, pub scale: f64, pub offset: f64, pub prefilter: String }
#[derive(Debug, Clone)]
pub struct Gdf { pub path: String, pub version: String, pub data_start: u64, pub records: u64, pub record_s: f64, pub signals: Vec<Sig>, pub record_bytes: u64, pub events: Vec<(f64, u16, Option<u16>, Option<f64>)>, pub notes: Vec<String> }

fn tsize(t: u32) -> Option<u64> { Some(match t { 1 | 2 => 1, 3 | 4 => 2, 5 | 6 | 16 => 4, 7 | 17 => 8, _ => return None }) }
fn txt(b: &[u8]) -> String { String::from_utf8_lossy(b).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string() }
fn u16le(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn u32le(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn f64le(b: &[u8], o: usize) -> f64 { f64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }

pub fn open(path: &str) -> Result<Gdf, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut h = vec![0u8; 256]; f.read_exact(&mut h).map_err(|e| format!("{path}: header: {e}"))?;
    let version = txt(&h[0..8]);
    if !version.starts_with("GDF") { return Err(format!("{path}: not a GDF file (version field '{version}')")); }
    let vnum: f64 = version.trim_start_matches("GDF").trim().parse().unwrap_or(0.0);
    if vnum <= 0.0 { return Err(format!("{path}: unreadable GDF version '{version}'")); }
    // below 1.90 (GDF 1.x): the header length is in bytes (i64) and the digital limits are i64; from 1.90 on the 2.x layout applies
    let old = vnum < 1.9;
    let header_bytes = if old { i64::from_le_bytes(h[184..192].try_into().unwrap()).max(0) as u64 } else { u16le(&h, 184) as u64 * 256 }; let records = i64::from_le_bytes(h[236..244].try_into().unwrap());
    let (num, den) = (u32le(&h, 244) as f64, u32le(&h, 248) as f64);
    let ns = u16le(&h, 252) as usize;
    if ns == 0 { return Err(format!("{path}: no signals")); }
    let record_s = if den > 0.0 { num / den } else { return Err(format!("{path}: record duration denominator is 0")) };
    let mut v = vec![0u8; 256 * ns]; f.read_exact(&mut v).map_err(|e| format!("{path}: variable header: {e}"))?;
    let mut notes = Vec::new(); let mut sigs = Vec::with_capacity(ns);
    // field offsets (field-major blocks of size×ns); the unit text is 8 bytes in 1.x, 6 (then a unit code) from 1.90 on
    let unit_len = if old { 8 } else { 6 };
    let (o_lab, o_tr, o_dim) = (0, 16 * ns, 96 * ns); let o_pmin = 104 * ns; let o_pmax = 112 * ns; let o_dmin = 120 * ns; let o_dmax = 128 * ns;
    let o_pre = 136 * ns; let o_spr = 216 * ns; let o_typ = 220 * ns;
    for k in 0..ns {
        let limit = |at: usize| if old { i64::from_le_bytes(v[at..at + 8].try_into().unwrap()) as f64 } else { f64le(&v, at) };
        let (pmin, pmax, dmin, dmax) = (f64le(&v, o_pmin + 8 * k), f64le(&v, o_pmax + 8 * k), limit(o_dmin + 8 * k), limit(o_dmax + 8 * k));
        let spr = u32le(&v, o_spr + 4 * k) as usize; let dtype = u32le(&v, o_typ + 4 * k);
        if tsize(dtype).is_none() { return Err(format!("{path}: signal {k} has data type {dtype}, which is not read (1–7, 16, 17 are)")); }
        let scale = if dmax != dmin { (pmax - pmin) / (dmax - dmin) } else { notes.push(format!("signal {k}: digital min = max — scale 1 (raw values)")); 1.0 };
        sigs.push(Sig { label: txt(&v[o_lab + 16 * k..o_lab + 16 * (k + 1)]), transducer: txt(&v[o_tr + 80 * k..o_tr + 80 * (k + 1)]), unit: txt(&v[o_dim + unit_len * k..o_dim + unit_len * (k + 1)]),
            fs: spr as f64 / record_s, spr, dtype, scale, offset: pmin - dmin * scale, prefilter: txt(&v[o_pre + 68 * k..o_pre + 68 * (k + 1)]) });
    }
    let data_start = header_bytes;
    let record_bytes: u64 = sigs.iter().map(|s| s.spr as u64 * tsize(s.dtype).unwrap()).sum();
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let records = if records < 0 { notes.push("number of records is -1 (unknown) in the header: derived from the file size".into()); (size.saturating_sub(data_start)) / record_bytes.max(1) } else { records as u64 };
    // event table
    let mut events = Vec::new(); let ev_at = data_start + records * record_bytes;
    if size > ev_at + 8 {
        f.seek(SeekFrom::Start(ev_at)).map_err(|e| e.to_string())?;
        let mut eh = [0u8; 8]; f.read_exact(&mut eh).map_err(|e| e.to_string())?;
        let mode = eh[0];
        // before 1.94: rate as u24, then the count as u32; from 1.94 on: count as u24, then the rate as f32
        let u24 = (eh[1] as usize) | ((eh[2] as usize) << 8) | ((eh[3] as usize) << 16);
        let (n, efs) = if vnum < 1.94 { (u32le(&eh, 4) as usize, u24 as f64) } else { (u24, f32::from_le_bytes([eh[4], eh[5], eh[6], eh[7]]) as f64) };
        // a stated rate of 0 means the sampling rate of the signals
        let efs = if efs > 0.0 { efs } else { sigs.first().map_or(0.0, |s| s.fs) };
        let per = if mode == 3 { 12 } else { 6 };
        let mut b = vec![0u8; n * per];
        if f.read_exact(&mut b).is_ok() && efs > 0.0 {
            for i in 0..n {
                let pos = u32le(&b, 4 * i) as f64; let typ = u16le(&b, 4 * n + 2 * i);
                let (ch, du) = if mode == 3 { (Some(u16le(&b, 6 * n + 2 * i)), Some(u32le(&b, 8 * n + 4 * i) as f64 / efs)) } else { (None, None) };
                events.push(((pos - 1.0) / efs, typ, ch, du));
            }
        } else { notes.push(format!("event table at byte {ev_at} could not be read whole (mode {mode}, {n} events, rate {efs}) — reported, not guessed")); }
    }
    Ok(Gdf { path: path.to_string(), version, data_start, records, record_s, signals: sigs, record_bytes, events, notes })
}

impl Gdf {
    pub fn duration_s(&self) -> f64 { self.records as f64 * self.record_s }
    /// every signal's physical samples for the whole records covering [t0, t1) (record granularity, stated)
    pub fn read_span(&self, t0: f64, t1: f64) -> Result<Vec<Vec<f64>>, String> {
        let r0 = (t0 / self.record_s).floor().max(0.0) as u64; let r1 = ((t1 / self.record_s).ceil() as u64).min(self.records);
        let mut f = std::fs::File::open(&self.path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(self.data_start + r0 * self.record_bytes)).map_err(|e| e.to_string())?;
        let mut out: Vec<Vec<f64>> = self.signals.iter().map(|s| Vec::with_capacity(s.spr * (r1 - r0) as usize)).collect();
        let mut rec = vec![0u8; self.record_bytes as usize];
        for _ in r0..r1 {
            f.read_exact(&mut rec).map_err(|e| format!("{}: {e}", self.path))?;
            let mut o = 0usize;
            for (k, s) in self.signals.iter().enumerate() {
                let w = tsize(s.dtype).unwrap() as usize;
                for _ in 0..s.spr {
                    let b = &rec[o..o + w];
                    let d = match s.dtype { 1 => b[0] as i8 as f64, 2 => b[0] as f64, 3 => i16::from_le_bytes([b[0], b[1]]) as f64, 4 => u16::from_le_bytes([b[0], b[1]]) as f64,
                        5 => i32::from_le_bytes(b.try_into().unwrap()) as f64, 6 => u32::from_le_bytes(b.try_into().unwrap()) as f64, 7 => i64::from_le_bytes(b.try_into().unwrap()) as f64,
                        16 => f32::from_le_bytes(b.try_into().unwrap()) as f64, _ => f64::from_le_bytes(b.try_into().unwrap()) };
                    out[k].push(d * s.scale + s.offset); o += w;
                }
            }
        }
        Ok(out)
    }
}
