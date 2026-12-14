//! NATIVE BRAINVISION READER (written 2026-11-27; compiled and tested; checked on public sample files 2026-12-14) — BrainVision Core Data Format 1.0 (Brain Products):
//! Section names are matched whatever their case (recorders write `[Common infos]`).
//! a text header `.vhdr` (INI-like: [Common Infos], [Binary Infos], [Channel Infos]), a marker file `.vmrk` ([Marker Infos]) and a binary
//! data file `.eeg`. Read: DataFile / MarkerFile names, NumberOfChannels, SamplingInterval (µs → Hz), DataOrientation MULTIPLEXED
//! (sample-major) or VECTORIZED (channel-major), BinaryFormat INT_16 / INT_32 / IEEE_FLOAT_32, per channel `Chn=<name>,<reference>,
//! <resolution>,<unit>` (value = raw × resolution; an empty resolution is 1 per the spec; `\1` in a name is a comma). Markers: `Mkn=<type>,
//! <description>,<position (1-based sample)>,<size>,<channel (0 = all)>[,<date>]` — every marker kept. Data is read SPAN BY SPAN with seeks
//! (constant memory; no whole-file load). DataFormat ASCII is not read (stated, not guessed).
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

/// Recorders differ in the case of section names.
fn canonical_section(name: &str) -> String {
    ["Common Infos", "Binary Infos", "Channel Infos", "Marker Infos", "ASCII Infos", "Coordinates"].iter().find(|s| s.eq_ignore_ascii_case(name)).map_or_else(|| name.to_string(), |s| s.to_string())
}

#[derive(Debug, Clone)]
pub struct Channel { pub name: String, pub reference: String, pub resolution: f64, pub unit: String }
#[derive(Debug, Clone)]
pub struct Marker { pub kind: String, pub description: String, pub position: u64, pub size: u64, pub channel: u32, pub date: Option<String> }
#[derive(Debug, Clone)]
pub struct Bv { pub data_path: String, pub fs: f64, pub channels: Vec<Channel>, pub markers: Vec<Marker>, pub n_samples: u64, pub multiplexed: bool, pub fmt: String, pub notes: Vec<String> }

fn ini(text: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new(); let mut sec = String::new();
    for l in text.lines() {
        let l = l.trim(); if l.is_empty() || l.starts_with(';') { continue; }
        if l.starts_with('[') && l.ends_with(']') { sec = canonical_section(&l[1..l.len() - 1]); continue; }
        if let Some((k, v)) = l.split_once('=') { out.entry(sec.clone()).or_default().insert(k.trim().to_string(), v.trim().to_string()); }
    }
    out
}
fn sample_bytes(fmt: &str) -> Option<u64> { match fmt { "INT_16" => Some(2), "INT_32" | "IEEE_FLOAT_32" => Some(4), _ => None } }

pub fn open(vhdr: &str) -> Result<Bv, String> {
    let text = String::from_utf8_lossy(&std::fs::read(vhdr).map_err(|e| format!("{vhdr}: {e}"))?).to_string();
    let h = ini(&text);
    let common = h.get("Common Infos").ok_or_else(|| format!("{vhdr}: no [Common Infos] section — not a BrainVision header"))?;
    let dir = std::path::Path::new(vhdr).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let data_path = dir.join(common.get("DataFile").ok_or("no DataFile in [Common Infos]")?).to_string_lossy().to_string();
    if common.get("DataFormat").map(|s| s.as_str()).unwrap_or("BINARY") != "BINARY" { return Err(format!("{vhdr}: DataFormat {} is not read (only BINARY; stated, not guessed)", common["DataFormat"])); }
    let nch: usize = common.get("NumberOfChannels").and_then(|s| s.parse().ok()).ok_or("NumberOfChannels missing or not a number")?;
    let si: f64 = common.get("SamplingInterval").and_then(|s| s.parse().ok()).ok_or("SamplingInterval missing or not a number")?;
    if !(si > 0.0) { return Err("SamplingInterval must be positive".into()); }
    let multiplexed = common.get("DataOrientation").map(|s| s.as_str()).unwrap_or("MULTIPLEXED") == "MULTIPLEXED";
    let fmt = h.get("Binary Infos").and_then(|b| b.get("BinaryFormat")).cloned().unwrap_or_else(|| "INT_16".into());
    let sb = sample_bytes(&fmt).ok_or_else(|| format!("BinaryFormat {fmt} is not read (INT_16 / INT_32 / IEEE_FLOAT_32)"))?;
    let ci = h.get("Channel Infos").cloned().unwrap_or_default();
    let mut notes = Vec::new();
    let channels: Vec<Channel> = (1..=nch).map(|k| {
        let raw = ci.get(&format!("Ch{k}")).cloned().unwrap_or_default();
        if raw.is_empty() { notes.push(format!("Ch{k}: no channel line (name ch{k}, resolution 1 per the spec)")); }
        let p: Vec<String> = raw.split(',').map(|x| x.replace("\\1", ",")).collect();
        Channel { name: p.first().filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| format!("ch{k}")), reference: p.get(1).cloned().unwrap_or_default(),
            resolution: p.get(2).and_then(|s| s.trim().parse().ok()).unwrap_or(1.0), unit: p.get(3).cloned().unwrap_or_else(|| "µV".into()) }
    }).collect();
    let size = std::fs::metadata(&data_path).map_err(|e| format!("{data_path}: {e}"))?.len();
    let frame = sb * nch as u64; let n_samples = size / frame.max(1);
    if size % frame.max(1) != 0 { notes.push(format!("data file size {size} is not a whole number of {frame}-byte frames: the trailing {} bytes are not read", size % frame)); }
    let mut markers = Vec::new();
    if let Some(mf) = common.get("MarkerFile") {
        let mp = dir.join(mf);
        match std::fs::read(&mp) {
            Ok(b) => { let m = ini(&String::from_utf8_lossy(&b));
                for (k, v) in m.get("Marker Infos").cloned().unwrap_or_default() {
                    if !k.starts_with("Mk") { continue; }
                    let p: Vec<String> = v.split(',').map(|x| x.replace("\\1", ",")).collect();
                    match p.get(2).and_then(|s| s.trim().parse::<u64>().ok()) {
                        Some(pos) => markers.push(Marker { kind: p.first().cloned().unwrap_or_default(), description: p.get(1).cloned().unwrap_or_default(), position: pos,
                            size: p.get(3).and_then(|s| s.trim().parse().ok()).unwrap_or(1), channel: p.get(4).and_then(|s| s.trim().parse().ok()).unwrap_or(0), date: p.get(5).cloned() }),
                        None => notes.push(format!("marker {k}: no readable position ({v}) — reported, not placed")),
                    }
                } }
            Err(e) => notes.push(format!("marker file {}: {e}", mp.display())),
        }
        markers.sort_by_key(|m| m.position);
    }
    Ok(Bv { data_path, fs: 1e6 / si, channels, markers, n_samples, multiplexed, fmt, notes })
}

impl Bv {
    pub fn duration_s(&self) -> f64 { self.n_samples as f64 / self.fs }
    /// samples [a, b) of every channel, scaled by each channel's resolution
    pub fn read_span(&self, a: u64, b: u64) -> Result<Vec<Vec<f64>>, String> {
        let (a, b) = (a.min(self.n_samples), b.min(self.n_samples)); let n = (b - a) as usize; let nch = self.channels.len() as u64;
        let sb = sample_bytes(&self.fmt).unwrap_or(2);
        let mut f = std::fs::File::open(&self.data_path).map_err(|e| format!("{}: {e}", self.data_path))?;
        let dec = |x: &[u8]| -> f64 { match self.fmt.as_str() { "INT_16" => i16::from_le_bytes([x[0], x[1]]) as f64, "INT_32" => i32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f64, _ => f32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f64 } };
        let mut out = vec![Vec::with_capacity(n); nch as usize];
        if self.multiplexed {
            f.seek(SeekFrom::Start(a * nch * sb)).map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; n * (nch * sb) as usize]; f.read_exact(&mut buf).map_err(|e| format!("{}: {e}", self.data_path))?;
            for s in 0..n { for c in 0..nch as usize { let o = (s * nch as usize + c) * sb as usize; out[c].push(dec(&buf[o..o + sb as usize]) * self.channels[c].resolution); } }
        } else {
            for c in 0..nch as usize {
                f.seek(SeekFrom::Start((c as u64 * self.n_samples + a) * sb)).map_err(|e| e.to_string())?;
                let mut buf = vec![0u8; n * sb as usize]; f.read_exact(&mut buf).map_err(|e| format!("{}: {e}", self.data_path))?;
                for s in 0..n { let o = s * sb as usize; out[c].push(dec(&buf[o..o + sb as usize]) * self.channels[c].resolution); }
            }
        }
        Ok(out)
    }
}
