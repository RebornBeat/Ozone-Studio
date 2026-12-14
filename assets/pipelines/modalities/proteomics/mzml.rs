//! NATIVE mzML reader (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14), on the shared XML reader: the spectra a file DECLARES — MS level, scan start time, selected
//! precursor m/z and charge, number of array elements (`defaultArrayLength`). The binary m/z / intensity arrays are NOT decoded and cvParams reached only through a
//! `referenceableParamGroupRef` are not resolved (both stated in the result). Nothing is identified or quantified.

use crate::xml::{parse_xml, El};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spectrum { pub id: String, pub ms_level: Option<u32>, pub rt_seconds: Option<f64>, pub precursor_mz: Option<f64>, pub charge: Option<i32>, pub points: Option<u64> }

/// The first cvParam with this accession anywhere under `e`.
fn cv<'a>(e: &'a El, accession: &str) -> Option<&'a El> {
    let mut all = Vec::new();
    e.descendants("cvParam", &mut all);
    all.into_iter().find(|p| p.attr("accession") == Some(accession))
}

pub fn parse(text: &str) -> Result<Vec<Spectrum>, String> {
    let root = parse_xml(text)?;
    let name = root.name.rsplit(':').next().unwrap_or(&root.name);
    if name != "mzML" && name != "indexedmzML" { return Err(format!("root element is <{}>, not <mzML>", root.name)); }
    let mut found = Vec::new();
    root.descendants("spectrum", &mut found);
    let value = |p: Option<&El>| p.and_then(|p| p.attr("value")).and_then(|v| v.parse::<f64>().ok());
    Ok(found
        .into_iter()
        .map(|s| {
            let time = cv(s, "MS:1000016");
            // the unit is stated on the parameter: minutes or seconds; anything else is left absent
            let rt_seconds = value(time).and_then(|t| match time.and_then(|p| p.attr("unitName")) { Some("minute") => Some(t * 60.0), Some("second") => Some(t), _ => None });
            Spectrum {
                id: s.attr("id").unwrap_or("").to_string(),
                // pre-1.0 draft layouts state the level on the element and the array length on <data>
                ms_level: value(cv(s, "MS:1000511")).map(|v| v as u32).or_else(|| s.attr("msLevel").and_then(|v| v.parse().ok())),
                rt_seconds,
                precursor_mz: value(cv(s, "MS:1000744")),
                charge: value(cv(s, "MS:1000041")).map(|v| v as i32),
                points: s.attr("defaultArrayLength").and_then(|v| v.parse().ok()).or_else(|| {
                    let mut arrays = Vec::new();
                    s.descendants("binaryDataArray", &mut arrays);
                    arrays.iter().find_map(|d| d.attr("arrayLength")).and_then(|v| v.parse().ok())
                }),
            }
        })
        .collect())
}

pub fn summary(spectra: &[Spectrum]) -> serde_json::Value {
    let range = |v: Vec<f64>| (!v.is_empty()).then(|| [v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)]);
    let mut levels: std::collections::BTreeMap<String, usize> = Default::default();
    for s in spectra { *levels.entry(s.ms_level.map(|l| l.to_string()).unwrap_or_else(|| "not stated".to_string())).or_insert(0) += 1; }
    serde_json::json!({
        "format": "mzML",
        "spectra": spectra.len(),
        "spectra_by_ms_level": levels,
        "array_points_declared": spectra.iter().filter_map(|s| s.points).sum::<u64>(),
        "precursor_mz_range": range(spectra.iter().filter_map(|s| s.precursor_mz).collect()),
        "retention_time_s_range": range(spectra.iter().filter_map(|s| s.rt_seconds).collect()),
        "not_done": "binary m/z and intensity arrays are not decoded; referenceable parameter groups are not resolved; nothing is identified or quantified"
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn declared_spectra_are_read() {
        let x = r#"<?xml version="1.0"?><indexedmzML><mzML><run><spectrumList count="2">
<spectrum id="scan=1" defaultArrayLength="10"><cvParam accession="MS:1000511" name="ms level" value="1"/><scanList><scan><cvParam accession="MS:1000016" value="0.5" unitName="minute"/></scan></scanList></spectrum>
<spectrum id="scan=2" defaultArrayLength="4"><cvParam accession="MS:1000511" value="2"/><precursorList><precursor><selectedIonList><selectedIon><cvParam accession="MS:1000744" value="445.5"/><cvParam accession="MS:1000041" value="2"/></selectedIon></selectedIonList></precursor></precursorList></spectrum>
</spectrumList></run></mzML></indexedmzML>"#;
        let s = super::parse(x).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].ms_level, s[0].rt_seconds, s[0].points), (Some(1), Some(30.0), Some(10)));
        assert_eq!((s[1].precursor_mz, s[1].charge, s[1].rt_seconds), (Some(445.5), Some(2), None));
        assert_eq!(super::summary(&s)["array_points_declared"], 14);
        assert!(super::parse("<x/>").is_err());
    }
}
