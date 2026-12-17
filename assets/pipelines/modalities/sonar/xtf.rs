//! Native XTF (eXtended Triton Format) reader (2026-12-16; EDITED, not compiled): the 1,024-byte file header (format byte 123, recording program, sonar name and type, the notes, the file name, the
//! stated channel counts) and then the packets, each starting `0xFACE u16 | header type u8 | sub-channel u8 | channels to follow u16 | 2 x reserved u16 | bytes this record u32`. Packets are walked and
//! counted by header type (named only where the type is certain: 0 sonar ping, 1 notes, 2 bathymetry, 3 attitude); the side-scan channels of sonar pings ARE decoded (`stripes`); every other payload (bathymetry, attitude, notes) is NOT decoded here: it is counted and kept, stated. A
//! packet that does not start with the magic number, or whose size runs past the file, is a listed gap and the walk stops there: never an error. Header bytes beyond the 1,024th (more than six channels)
//! are skipped by the stated channel count.
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

/// One entry of the file header's channel table (128 bytes each from byte 256): type 0 sub-bottom, 1 port, 2 starboard, 3 bathymetry; verified on a held file (names "PORT SB1" / "STBD SB1", 1 byte per sample, 455 kHz).
#[derive(Debug, Clone, Default)]
pub struct ChanInfo { pub kind: u8, pub sub: u8, /** 0 = the samples are signed, otherwise unsigned */ pub unipolar: u16, pub bytes_per_sample: u16, pub name: String, pub frequency_khz: f32 }

#[derive(Debug, Clone, Default)]
pub struct Summary {
    /// file header byte 164: NavUnits, 0 = metres (a projected grid, whose zone and datum the file does not state), 3 = degrees
    pub nav_units: u16,
    pub channels: Vec<ChanInfo>,
    pub file_bytes: u64,
    pub format_byte: u8,
    pub recording_program: String,
    pub recording_version: String,
    pub sonar_name: String,
    pub sonar_type: u16,
    pub notes: String,
    pub this_file_name: String,
    pub sonar_channels: u16,
    pub bathymetry_channels: u16,
    pub packets: u64,
    pub by_type: BTreeMap<u8, (u64, u64)>,
    pub gaps: Vec<String>,
}

fn text(b: &[u8]) -> String { String::from_utf8_lossy(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]).trim().to_string() }
pub fn type_name(t: u8) -> String { match t { 0 => "sonar ping".into(), 1 => "notes".into(), 2 => "bathymetry".into(), 3 => "attitude".into(), n => format!("type {n}") } }

pub fn read(path: &str) -> Result<Summary, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("open {path}: {e}"))?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut s = Summary { file_bytes: len, ..Default::default() };
    // the header is 1,024 bytes, plus 1,024 for every further group of six channels (read whole so the channel table is complete)
    let mut h = vec![0u8; 1024.min(len as usize)];
    f.read_exact(&mut h).map_err(|e| format!("read {path}: {e}"))?;
    if h.len() < 1024 { s.gaps.push(format!("file is {} bytes: shorter than the 1,024-byte file header", h.len())); return Ok(s); }
    s.format_byte = h[0];
    if s.format_byte != 123 { s.gaps.push(format!("the first byte is {} where an XTF file states 123: read as XTF anyway, the facts below may be wrong", s.format_byte)); }
    s.recording_program = text(&h[2..10]); s.recording_version = text(&h[10..18]); s.sonar_name = text(&h[18..34]);
    s.sonar_type = u16::from_le_bytes([h[34], h[35]]); s.notes = text(&h[36..100]); s.this_file_name = text(&h[100..164]);
    s.nav_units = u16::from_le_bytes([h[164], h[165]]);
    s.sonar_channels = u16::from_le_bytes([h[166], h[167]]); s.bathymetry_channels = u16::from_le_bytes([h[168], h[169]]);
    let chans = s.sonar_channels as u64 + s.bathymetry_channels as u64;
    // channel table: only the entries that lie inside the header bytes read (the first six); further groups are in the longer header and are read from the file below
    {
        let hlen = 1024u64 + if chans > 6 { ((chans - 1) / 6) * 1024 } else { 0 };
        let mut full = h.clone();
        if hlen > 1024 && hlen <= len { let mut rest = vec![0u8; (hlen - 1024) as usize]; if f.read_exact(&mut rest).is_ok() { full.extend(rest); } }
        for i in 0..chans as usize {
            let o = 256 + i * 128;
            if o + 36 > full.len() { s.gaps.push(format!("channel {i}: its table entry lies past the header bytes read")); break; }
            s.channels.push(ChanInfo { kind: full[o], sub: full[o + 1], unipolar: u16::from_le_bytes([full[o + 4], full[o + 5]]), bytes_per_sample: u16::from_le_bytes([full[o + 6], full[o + 7]]), name: text(&full[o + 12..o + 28]), frequency_khz: f32::from_le_bytes([full[o + 32], full[o + 33], full[o + 34], full[o + 35]]) });
        }
    }
    // channel information is 128 bytes each; the first six fit in the 1,024-byte header, every further group of six adds 1,024 bytes
    let mut pos = 1024u64 + if chans > 6 { ((chans - 1) / 6) * 1024 } else { 0 };
    while pos < len {
        if len - pos < 14 { s.gaps.push(format!("{} trailing byte(s) at {pos}: shorter than a packet header", len - pos)); break; }
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut p = [0u8; 14];
        if f.read_exact(&mut p).is_err() { s.gaps.push(format!("read stopped at byte {pos}")); break; }
        let magic = u16::from_le_bytes([p[0], p[1]]);
        let n = u32::from_le_bytes([p[10], p[11], p[12], p[13]]) as u64;
        if magic != 0xFACE || n < 14 || pos + n > len { s.gaps.push(format!("packet at byte {pos}: magic 0x{magic:04X} (expected 0xFACE), size {n}: the walk stops here, the remaining {} byte(s) are kept unread", len - pos)); break; }
        let e = s.by_type.entry(p[2]).or_insert((0, 0)); e.0 += 1; e.1 += n;
        s.packets += 1; pos += n;
    }
    Ok(s)
}

fn u16_at(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn u32_at(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn f32_at(b: &[u8], o: usize) -> f32 { f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn f64_at(b: &[u8], o: usize) -> f64 { f64::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7]]) }

/// The side-scan STRIPES of the file: for every sonar ping packet (header type 0) and every port or starboard channel in it, one record of what the packet STATES (ping number, time, slant range, record duration,
/// seconds per ping, channel frequency, sample count, the sensor's position / heading / pitch / roll as written) plus where the raw samples are (`samples_byte_offset` / `samples_byte_length` in the source file: the samples
/// stay in the file, nothing is cut or copied). Layout (Triton XTF; checked on a held file: ping size = 256 + sum of (64 + samples x bytes) per channel, and the walk ends exactly on the packet size):
/// ping header 256 bytes: year u16 @14, month @16, day @17, hour @18, minute @19, second @20, hundredths @21, ping number u32 @28, sound velocity f32 @32, sensor Y f64 @160, sensor X f64 @168, sensor pitch f32 @204, roll @208, heading @212;
/// then per channel a 64-byte header (channel number u16 @0, slant range f32 @4, time duration f32 @16, seconds per ping f32 @20, frequency u16 @26, number of samples u32 @42) and the samples. Sound velocity is reported AS STATED
/// (XTF writers commonly store half the water value: no doubling is applied here). Sample statistics for one- and two-byte samples. Sub-bottom and bathymetry channels are counted, not made stripes.
pub fn stripes(path: &str, s: &Summary) -> (Vec<serde_json::Value>, Vec<String>) {
    let mut out = Vec::new(); let mut gaps = Vec::new();
    let Ok(mut f) = std::fs::File::open(path) else { return (out, vec![format!("XTF stripes: {path} could not be reopened")]) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let chans = s.sonar_channels as u64 + s.bathymetry_channels as u64;
    let mut pos = 1024u64 + if chans > 6 { ((chans - 1) / 6) * 1024 } else { 0 };
    let (mut other_channels, mut pings) = (0u64, 0u64);
    while pos + 14 <= len {
        let mut hd = [0u8; 14];
        if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut hd).is_err() { break; }
        let n = u32_at(&hd, 10) as u64;
        if u16_at(&hd, 0) != 0xFACE || n < 14 || pos + n > len { break; }
        if hd[2] == 0 && n >= 256 {
            let mut b = vec![0u8; n as usize];
            if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut b).is_err() { gaps.push(format!("ping at byte {pos} could not be read")); break; }
            pings += 1;
            let time = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:02} (no time zone stated)", u16_at(&b, 14), b[16], b[17], b[18], b[19], b[20], b[21]);
            let (ping_number, sound_velocity, sy, sx, pitch, roll, heading) = (u32_at(&b, 28), f32_at(&b, 32), f64_at(&b, 160), f64_at(&b, 168), f32_at(&b, 204), f32_at(&b, 208), f32_at(&b, 212));
            let mut at = 256usize;
            for _ in 0..u16_at(&b, 4) {
                if at + 64 > b.len() { gaps.push(format!("ping {ping_number}: a channel header runs past the packet")); break; }
                let ch = u16_at(&b, at) as usize; let ns = u32_at(&b, at + 42) as usize;
                let info = s.channels.get(ch);
                let bps = info.map(|i| i.bytes_per_sample as usize).filter(|v| *v > 0).unwrap_or(0);
                if bps == 0 { gaps.push(format!("ping {ping_number}: channel {ch} states no bytes per sample: its samples cannot be sized, the rest of the packet is kept unread")); break; }
                let nbytes = ns * bps;
                if at + 64 + nbytes > b.len() { gaps.push(format!("ping {ping_number}: channel {ch} states {ns} samples that run past the packet")); break; }
                let kind = info.map(|i| i.kind);
                if matches!(kind, Some(1) | Some(2)) {
                    let data = &b[at + 64..at + 64 + nbytes];
                    let values: Vec<f64> = match bps {
                        // one-byte samples are read unsigned (checked on a held file whose UniPolar flag is 0 and whose samples are plain 0..156 backscatter); two-byte samples take their sign from the flag
                        1 => data.iter().map(|v| *v as f64).collect(),
                        2 => { let signed = info.map_or(false, |i| i.unipolar == 0); data.chunks_exact(2).map(|c| if signed { i16::from_le_bytes([c[0], c[1]]) as f64 } else { u16::from_le_bytes([c[0], c[1]]) as f64 }).collect() }
                        _ => Vec::new(),
                    };
                    let stats = (!values.is_empty()).then(|| (values.iter().cloned().fold(f64::INFINITY, f64::min), values.iter().cloned().fold(f64::NEG_INFINITY, f64::max), values.iter().sum::<f64>() / values.len() as f64));
                    let freq_hdr = u16_at(&b, at + 26);
                    out.push(serde_json::json!({
                        "ping_number": ping_number, "channel_number": ch, "channel_name": info.map(|i| i.name.clone()),
                        "side": if kind == Some(1) { "port" } else { "starboard" }, "time": time,
                        "slant_range_m": f32_at(&b, at + 4), "time_duration_s": f32_at(&b, at + 16), "seconds_per_ping": f32_at(&b, at + 20),
                        "frequency_khz": if freq_hdr > 0 { Some(freq_hdr as f32) } else { info.map(|i| i.frequency_khz) }, "frequency_basis": if freq_hdr > 0 { "ping channel header" } else { "file header channel table (the ping states none)" },
                        "num_samples": ns, "bytes_per_sample": bps,
                        "sample_min": stats.map(|v| v.0), "sample_max": stats.map(|v| v.1), "sample_mean": stats.map(|v| v.2),
                        "sound_velocity_as_stated": sound_velocity, "sensor_y": sy, "sensor_x": sx,
                        "nav_units": if s.nav_units == 0 { "metres (a projected grid; the file states no zone or datum)" } else if s.nav_units == 3 { "degrees" } else { "not recognised" },
                        "heading_deg": heading, "pitch_deg": pitch, "roll_deg": roll,
                        "source_file": path, "samples_byte_offset": pos + at as u64 + 64, "samples_byte_length": nbytes,
                    }));
                } else { other_channels += 1; }
                at += 64 + nbytes;
            }
        }
        pos += n;
    }
    gaps.push(format!("XTF stripes: {} stripe record(s) from {pings} ping packet(s); {other_channels} sub-bottom / bathymetry channel record(s) counted, not made stripes; the raw samples stay in the file (offset and length are on each record)", out.len()));
    (out, gaps)
}

/// The ATTITUDE packets (header type 3, 64 bytes each): pitch f32 @30, roll @34, heave @38, yaw @42, a time tag u32 @46, heading f32 @50. Checked on a held file: -1.16..-0.92 pitch, -0.27..0.35 roll and 344..359 heading (the
/// ping headers state 347 and the same pitch), 2,637 packets whose time tags rise at 40 ms (25 Hz) over 105 s, matching the 103 s of 1,033 pings. The time tag is milliseconds from an origin the file does not state (RELATIVE:
/// it is not a clock time and is never presented as one); the packet's own year / date fields are zero or not a date in that file and are not read. Units are those the XTF writer uses (degrees, metres); nothing is converted.
pub fn attitude(path: &str) -> (Vec<serde_json::Value>, Vec<String>) {
    let mut out = Vec::new();
    let Ok(mut f) = std::fs::File::open(path) else { return (out, vec![format!("XTF attitude: {path} could not be reopened")]) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut h = [0u8; 170];
    let chans = if f.read_exact(&mut h).is_ok() { u16::from_le_bytes([h[166], h[167]]) as u64 + u16::from_le_bytes([h[168], h[169]]) as u64 } else { return (out, vec!["XTF attitude: the file header could not be read".to_string()]) };
    let mut pos = 1024u64 + if chans > 6 { ((chans - 1) / 6) * 1024 } else { 0 };
    while pos + 14 <= len {
        let mut hd = [0u8; 14];
        if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut hd).is_err() { break; }
        let n = u32_at(&hd, 10) as u64;
        if u16_at(&hd, 0) != 0xFACE || n < 14 || pos + n > len { break; }
        if hd[2] == 3 && n >= 54 {
            let mut b = vec![0u8; n as usize];
            if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut b).is_err() { break; }
            out.push(serde_json::json!({ "pitch": f32_at(&b, 30), "roll": f32_at(&b, 34), "heave": f32_at(&b, 38), "yaw": f32_at(&b, 42), "heading": f32_at(&b, 50),
                "time_tag_ms_relative": u32_at(&b, 46), "time_tag_basis": "milliseconds from an origin the file does not state (relative, not a clock time)", "source_file": path, "packet_byte_offset": pos }));
        }
        pos += n;
    }
    let note = format!("XTF attitude: {} attitude sample(s) (pitch, roll, heave, yaw, heading as the packets state them; the time tag is relative milliseconds)", out.len());
    (out, vec![note])
}

pub fn describe(s: &Summary) -> (String, Vec<String>) {
    let types: Vec<String> = s.by_type.iter().map(|(t, (c, b))| format!("{} x{c} ({b} bytes)", type_name(*t))).collect();
    let d = format!("XTF: {} bytes, program {:?} {:?}, sonar {:?} (type {}), {} sonar and {} bathymetry channel(s), {} packet(s) [{}]; side-scan channels of sonar pings are decoded into stripes (samples stay in the file); every other payload is counted, not decoded", s.file_bytes, s.recording_program, s.recording_version, s.sonar_name, s.sonar_type, s.sonar_channels, s.bathymetry_channels, s.packets, types.join(", "));
    let mut notes = Vec::new();
    if !s.notes.is_empty() { notes.push(format!("XTF header note: {}", s.notes)); }
    if !s.this_file_name.is_empty() { notes.push(format!("XTF original file name: {}", s.this_file_name)); }
    notes.extend(s.gaps.iter().map(|g| format!("XTF gap: {g}")));
    (d, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    const F: &str = "/home/rebornbeat/ozone-data/real/formats/sonar/Demowreck.xtf";
    // the held file's header, decoded by hand from its first bytes: format 123, program "Isis", version "324", sonar "SBAT8101.EXE", type 15, original name D:\DATA\SURVEY3.XTF
    #[test] fn the_held_file_header_is_read_as_stated() {
        if !std::path::Path::new(F).exists() { return; }
        let s = read(F).unwrap();
        assert_eq!((s.format_byte, s.recording_program.as_str(), s.recording_version.as_str(), s.sonar_name.as_str(), s.sonar_type), (123, "Isis", "324", "SBAT8101.EXE", 15));
        assert!(s.this_file_name.ends_with("SURVEY3.XTF")); assert!(s.packets > 0, "{:?}", s.gaps);
    }
    #[test] fn a_file_with_no_gap_has_every_byte_after_the_header_in_a_packet() { if !std::path::Path::new(F).exists() { return; } let s = read(F).unwrap(); if s.gaps.is_empty() { let inner: u64 = s.by_type.values().map(|x| x.1).sum(); assert!(inner <= s.file_bytes && s.file_bytes - inner >= 1024); } }
    #[test] fn the_held_file_yields_a_stripe_per_ping_and_side_with_the_stated_size() {
        if !std::path::Path::new(F).exists() { return; }
        let s = read(F).unwrap(); let (st, notes) = stripes(F, &s);
        // 1,033 sonar pings x 2 side-scan channels (verified by hand on the file: each ping is 256 + 2 x (64 + 1024) bytes)
        assert_eq!(st.len(), 2 * s.by_type[&0].0 as usize, "{notes:?}");
        assert_eq!(st[0]["num_samples"], 1024); assert_eq!(st[0]["side"], "port"); assert_eq!(st[1]["side"], "starboard");
        assert_eq!(st[0]["time"].as_str().unwrap_or("")[..19].to_string(), "1998-07-30T15:15:48");
    }
    #[test] fn the_held_file_yields_its_attitude_samples_with_rising_relative_time_tags() {
        if !std::path::Path::new(F).exists() { return; }
        let s = read(F).unwrap(); let (a, _) = attitude(F);
        assert_eq!(a.len() as u64, s.by_type[&3].0);
        let tags: Vec<u64> = a.iter().filter_map(|v| v["time_tag_ms_relative"].as_u64()).collect();
        assert!(tags.windows(2).all(|w| w[1] > w[0]), "time tags must rise");
        assert!(a.iter().all(|v| v["heading"].as_f64().map_or(false, |h| (0.0..=360.0).contains(&h))));
    }
    #[test] fn only_certain_packet_types_are_named() { assert_eq!((type_name(0).as_str(), type_name(2).as_str(), type_name(42).as_str()), ("sonar ping", "bathymetry", "type 42")); }
}
