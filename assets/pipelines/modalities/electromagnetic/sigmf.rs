//! NATIVE SigMF READER (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): a `.sigmf-meta` JSON file states the sample type, rate and centre frequency of its
//! `.sigmf-data` file, so nothing about the capture has to be assumed. Every core sample type: real or complex, float
//! or integer of 8 / 16 / 32 (and float 64) bits, either byte order; integer types are scaled to ±1 full scale. `core:num_channels` streams are interleaved.

#[derive(Debug)]
pub struct Meta { pub datatype: String, pub sample_rate_hz: f64, pub center_freq_hz: Option<f64>, pub datetime: Option<String>, pub channels: usize }

pub fn parse_meta(text: &str) -> Result<Meta, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let g = &v["global"];
    let datatype = g["core:datatype"].as_str().ok_or("global core:datatype is missing")?.to_string();
    let sample_rate_hz = g["core:sample_rate"].as_f64().filter(|r| *r > 0.0).ok_or("global core:sample_rate is missing")?;
    let capture = &v["captures"][0];
    Ok(Meta { datatype, sample_rate_hz, center_freq_hz: capture["core:frequency"].as_f64(), datetime: capture["core:datetime"].as_str().map(String::from), channels: g["core:num_channels"].as_u64().unwrap_or(1).max(1) as usize })
}

/// Is the type real-valued (one number per sample)?
pub fn is_real(datatype: &str) -> bool { datatype.starts_with('r') }

/// Samples as (I, Q); a real type gives Q = 0. A file that is not a whole number of samples is an error.
pub fn samples(datatype: &str, bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    let unknown = || format!("sample type `{datatype}` is not a SigMF core type");
    let (kind, order) = datatype.split_once('_').map_or((datatype, ""), |x| x);
    let complex = match kind.as_bytes().first() { Some(b'c') => true, Some(b'r') => false, _ => return Err(unknown()) };
    let number = kind.get(1..).ok_or_else(unknown)?;
    let size = match number { "i8" | "u8" => 1, "i16" | "u16" => 2, "i32" | "u32" | "f32" => 4, "f64" => 8, _ => return Err(unknown()) };
    let big = match order { "le" => false, "be" => true, "" if size == 1 => false, _ => return Err(unknown()) };
    let one = |c: &[u8]| -> f32 {
        let mut w = [0u8; 8];
        w[..size].copy_from_slice(c);
        if big { w[..size].reverse(); }
        match number {
            "i8" => w[0] as i8 as f32 / 128.0,
            "u8" => (w[0] as f32 - 128.0) / 128.0,
            "i16" => i16::from_le_bytes([w[0], w[1]]) as f32 / 32768.0,
            "u16" => (u16::from_le_bytes([w[0], w[1]]) as f32 - 32768.0) / 32768.0,
            "i32" => i32::from_le_bytes([w[0], w[1], w[2], w[3]]) as f32 / 2147483648.0,
            "u32" => ((u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as f64 - 2147483648.0) / 2147483648.0) as f32,
            "f32" => f32::from_le_bytes([w[0], w[1], w[2], w[3]]),
            _ => f64::from_le_bytes(w) as f32,
        }
    };
    let width = if complex { 2 * size } else { size };
    if bytes.len() % width != 0 { return Err(format!("{} bytes is not a whole number of {datatype} samples", bytes.len())); }
    Ok(bytes.chunks_exact(width).map(|c| (one(&c[..size]), if complex { one(&c[size..]) } else { 0.0 })).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meta_and_integer_samples() {
        let m = parse_meta(r#"{"global":{"core:datatype":"ci16_le","core:sample_rate":1000000},"captures":[{"core:frequency":915000000}]}"#).unwrap();
        assert_eq!((m.sample_rate_hz, m.center_freq_hz), (1e6, Some(915e6)));
        let s = samples(&m.datatype, &[0x00, 0x40, 0x00, 0xc0]).unwrap();
        assert_eq!(s, vec![(0.5, -0.5)]);
        assert_eq!(samples("ri16_le", &[0x00, 0x40]).unwrap(), vec![(0.5, 0.0)]);
        assert_eq!(samples("ci16_be", &[0x40, 0x00, 0xc0, 0x00]).unwrap(), vec![(0.5, -0.5)]);
        assert!(samples("rf16_le", &[]).is_err());
        assert!(samples("ci16_le", &[0, 0, 0]).is_err());
        assert!(parse_meta("{}").is_err());
    }
}
