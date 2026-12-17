//! 2026-12-16: what a WAV file STATES about when and where it was recorded. Read only when present and parsing; a file is never refused
//! for lacking or garbling it (the answer is then None and nothing is invented).
//!
//! * `bext` chunk, EBU Tech 3285 (Broadcast Wave Format): Description[256], Originator[32], OriginatorReference[32], OriginationDate[10]
//!   `yyyy-mm-dd`, OriginationTime[8] `hh-mm-ss` (colons are accepted too: files in the wild write them). The chunk states NO time zone,
//!   so none is assumed: the string carries no offset.
//! * `guan` chunk, GUANO (Grand Unified Acoustic Notation Ontology): UTF-8 text, one `Key: Value` per line. `Timestamp:` is ISO 8601
//!   (with an offset when the recorder knew it); `Loc Position:` is `latitude longitude` in decimal degrees (WGS84).
//!
//! When both state a time, GUANO wins: it can carry the offset that `bext` cannot.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WavMeta { pub recorded_at: Option<String>, pub position: Option<[f64; 2]>, pub notes: Vec<String> }

/// the chunks of a RIFF/WAVE file as (id, body), tolerating a truncated last chunk
fn chunks(b: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" { return out; }
    let mut pos = 12usize;
    while pos + 8 <= b.len() {
        let id = [b[pos], b[pos + 1], b[pos + 2], b[pos + 3]];
        let n = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let start = pos + 8;
        let end = start.saturating_add(n).min(b.len());
        out.push((id, &b[start..end]));
        pos = start.saturating_add(n).saturating_add(n & 1); // chunks are word aligned
    }
    out
}

fn digits(s: &str, n: usize) -> Option<u32> { if s.len() == n && s.bytes().all(|c| c.is_ascii_digit()) { s.parse().ok() } else { None } }

fn bext_time(body: &[u8]) -> Option<String> {
    let text = |a: usize, z: usize| body.get(a..z).map(|s| String::from_utf8_lossy(s).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string());
    let (d, t) = (text(320, 330)?, text(330, 338)?);
    let dp: Vec<&str> = d.split('-').collect();
    let tp: Vec<&str> = t.split(|c| c == '-' || c == ':').collect();
    if dp.len() != 3 || tp.len() != 3 { return None; }
    let (y, mo, da) = (digits(dp[0], 4)?, digits(dp[1], 2)?, digits(dp[2], 2)?);
    let (h, mi, s) = (digits(tp[0], 2)?, digits(tp[1], 2)?, digits(tp[2], 2)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) || h > 23 || mi > 59 || s > 60 { return None; }
    Some(format!("{y:04}-{mo:02}-{da:02}T{h:02}:{mi:02}:{s:02}"))
}

fn guano(body: &[u8]) -> (Option<String>, Option<[f64; 2]>) {
    let text = String::from_utf8_lossy(body);
    let (mut ts, mut pos) = (None, None);
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if k == "Timestamp" && ts.is_none() && v.len() >= 10 && digits(&v[..4], 4).is_some() && v.as_bytes()[4] == b'-' { ts = Some(v.to_string()); }
        if k == "Loc Position" && pos.is_none() {
            let p: Vec<f64> = v.split_whitespace().filter_map(|x| x.trim_end_matches(',').parse().ok()).collect();
            if p.len() == 2 && p[0].is_finite() && p[1].is_finite() && p[0].abs() <= 90.0 && p[1].abs() <= 180.0 { pos = Some([p[0], p[1]]); }
        }
    }
    (ts, pos)
}

pub fn read(bytes: &[u8]) -> WavMeta {
    let mut m = WavMeta::default();
    for (id, body) in chunks(bytes) {
        if &id == b"bext" {
            match bext_time(body) {
                Some(t) => { m.notes.push(format!("recording time read from the bext chunk (no time zone stated): {t}")); if m.recorded_at.is_none() { m.recorded_at = Some(t); } }
                None => if !body.is_empty() { m.notes.push("a bext chunk is present but states no readable origination date/time: no recording time taken from it".to_string()); },
            }
        } else if &id == b"guan" {
            let (ts, pos) = guano(body);
            if let Some(t) = ts { m.notes.push(format!("recording time read from the GUANO chunk: {t}")); m.recorded_at = Some(t); }
            if let Some(p) = pos { m.notes.push(format!("recording position read from the GUANO chunk: {} {}", p[0], p[1])); m.position = Some(p); }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn riff(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = b"WAVE".to_vec();
        for (id, c) in chunks { body.extend_from_slice(*id); body.extend_from_slice(&(c.len() as u32).to_le_bytes()); body.extend_from_slice(c); if c.len() % 2 == 1 { body.push(0); } }
        let mut f = b"RIFF".to_vec(); f.extend_from_slice(&(body.len() as u32).to_le_bytes()); f.extend(body); f
    }
    fn bext(date: &str, time: &str) -> Vec<u8> {
        let mut c = vec![0u8; 256 + 32 + 32];           // Description, Originator, OriginatorReference (Tech 3285)
        c.extend_from_slice(date.as_bytes()); c.extend_from_slice(time.as_bytes());
        c.extend_from_slice(&[0u8; 8]);                  // TimeReference etc. follow in the real chunk
        c
    }
    #[test] fn bext_date_time_offsets_per_the_spec() {
        let m = read(&riff(&[(b"bext", bext("2017-04-05", "00-20-00"))]));
        assert_eq!(m.recorded_at.as_deref(), Some("2017-04-05T00:20:00")); // no zone invented
        assert!(m.position.is_none());
    }
    #[test] fn bext_colon_separated_time_is_read_too() {
        assert_eq!(read(&riff(&[(b"bext", bext("2020-12-31", "23:59:59"))])).recorded_at.as_deref(), Some("2020-12-31T23:59:59"));
    }
    #[test] fn bext_with_garbage_gives_nothing_and_a_note() {
        let m = read(&riff(&[(b"bext", bext("not-a-date", "xx-yy-zz"))]));
        assert!(m.recorded_at.is_none()); assert_eq!(m.notes.len(), 1);
        assert!(read(&riff(&[(b"bext", bext("2017-13-05", "00-20-00"))])).recorded_at.is_none()); // month 13 does not exist
    }
    #[test] fn guano_timestamp_and_position() {
        let g = b"GUANO|Version: 1.0\nTimestamp: 2017-04-05T00:20:00-07:00\nLoc Position: 40.7128 -74.0060\n".to_vec();
        let m = read(&riff(&[(b"guan", g)]));
        assert_eq!(m.recorded_at.as_deref(), Some("2017-04-05T00:20:00-07:00"));
        assert_eq!(m.position, Some([40.7128, -74.0060]));
    }
    #[test] fn guano_wins_over_bext_for_the_time_and_an_out_of_range_position_is_dropped() {
        let g = b"Timestamp: 2017-04-05T07:20:00+00:00\nLoc Position: 123.0 10.0\n".to_vec();
        let m = read(&riff(&[(b"bext", bext("2017-04-05", "00-20-00")), (b"guan", g)]));
        assert_eq!(m.recorded_at.as_deref(), Some("2017-04-05T07:20:00+00:00"));
        assert!(m.position.is_none());                    // latitude 123 does not exist
    }
    #[test] fn no_chunks_or_not_a_wav_is_none_never_an_error() {
        assert_eq!(read(b"not a wav at all"), WavMeta::default());
        assert_eq!(read(&riff(&[(b"fmt ", vec![0u8; 16])])), WavMeta::default());
    }
    #[test] fn odd_sized_chunk_padding_is_skipped() {
        let m = read(&riff(&[(b"junk", vec![1u8; 3]), (b"guan", b"Timestamp: 2018-01-02T03:04:05\n".to_vec())]));
        assert_eq!(m.recorded_at.as_deref(), Some("2018-01-02T03:04:05"));
    }
}
