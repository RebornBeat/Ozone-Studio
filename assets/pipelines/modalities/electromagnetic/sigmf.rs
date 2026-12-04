//! NATIVE SigMF READER (written 2026-12-03; EDITED, not compiled, not tested): a `.sigmf-meta` JSON file states the sample type, rate and centre frequency of its
//! `.sigmf-data` file, so nothing about the capture has to be assumed. Complex types cf32_le, ci16_le, ci8 and cu8; integer types are scaled to ±1 full scale.

#[derive(Debug)]
pub struct Meta { pub datatype: String, pub sample_rate_hz: f64, pub center_freq_hz: Option<f64>, pub datetime: Option<String> }

pub fn parse_meta(text: &str) -> Result<Meta, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let g = &v["global"];
    let datatype = g["core:datatype"].as_str().ok_or("global core:datatype is missing")?.to_string();
    let sample_rate_hz = g["core:sample_rate"].as_f64().filter(|r| *r > 0.0).ok_or("global core:sample_rate is missing")?;
    let capture = &v["captures"][0];
    Ok(Meta { datatype, sample_rate_hz, center_freq_hz: capture["core:frequency"].as_f64(), datetime: capture["core:datetime"].as_str().map(String::from) })
}

pub fn samples(datatype: &str, bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    Ok(match datatype {
        "cf32_le" => bytes.chunks_exact(8).map(|c| (f32::from_le_bytes([c[0], c[1], c[2], c[3]]), f32::from_le_bytes([c[4], c[5], c[6], c[7]]))).collect(),
        "ci16_le" => bytes.chunks_exact(4).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0, i16::from_le_bytes([c[2], c[3]]) as f32 / 32768.0)).collect(),
        "ci8" => bytes.chunks_exact(2).map(|c| (c[0] as i8 as f32 / 128.0, c[1] as i8 as f32 / 128.0)).collect(),
        "cu8" => bytes.chunks_exact(2).map(|c| ((c[0] as f32 - 128.0) / 128.0, (c[1] as f32 - 128.0) / 128.0)).collect(),
        other => return Err(format!("sample type `{other}` is not read (cf32_le, ci16_le, ci8, cu8 are)")),
    })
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
        assert!(samples("rf64", &[]).is_err());
        assert!(parse_meta("{}").is_err());
    }
}
