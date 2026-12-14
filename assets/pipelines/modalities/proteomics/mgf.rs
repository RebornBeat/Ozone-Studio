//! NATIVE MGF (Mascot Generic Format) READER (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): the spectra a file holds — title, precursor m/z (`PEPMASS`), `CHARGE`,
//! `RTINSECONDS` and the peak list. It identifies NOTHING: no peptide, protein or quantity is derived from spectra here. Unreadable lines and unclosed blocks are listed.

#[derive(Debug, Clone, Default)]
pub struct Spectrum { pub title: Option<String>, pub precursor_mz: Option<f64>, pub charge: Option<String>, pub rt_seconds: Option<f64>, pub peaks: Vec<(f64, f64)>, pub line: usize }

pub fn parse(text: &str) -> (Vec<Spectrum>, Vec<(usize, String)>) {
    let mut out = Vec::new();
    let mut unread = Vec::new();
    let mut open: Option<Spectrum> = None;
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') || l.starts_with('!') || l.starts_with('/') { continue; }
        if l == "BEGIN IONS" {
            if let Some(s) = open.replace(Spectrum { line: i + 1, ..Default::default() }) { unread.push((s.line, "block without END IONS".to_string())); }
            continue;
        }
        if l == "END IONS" {
            match open.take() { Some(s) => out.push(s), None => unread.push((i + 1, "END IONS without BEGIN IONS".to_string())) }
            continue;
        }
        // parameters outside a block are search settings, not spectra
        let Some(s) = open.as_mut() else { continue };
        if let Some((key, value)) = l.split_once('=') {
            match key {
                "TITLE" => s.title = Some(value.to_string()),
                "PEPMASS" => s.precursor_mz = value.split_whitespace().next().and_then(|v| v.parse().ok()),
                "CHARGE" => s.charge = Some(value.to_string()),
                "RTINSECONDS" => s.rt_seconds = value.parse().ok(),
                _ => {}
            }
            continue;
        }
        let mut f = l.split_whitespace();
        match (f.next().and_then(|v| v.parse::<f64>().ok()), f.next().and_then(|v| v.parse::<f64>().ok())) {
            (Some(mz), Some(intensity)) => s.peaks.push((mz, intensity)),
            _ => unread.push((i + 1, "not a `m/z intensity` peak line".to_string())),
        }
    }
    if let Some(s) = open { unread.push((s.line, "block without END IONS".to_string())); }
    (out, unread)
}

/// What can be measured from the file itself.
pub fn summary(spectra: &[Spectrum], unread: &[(usize, String)]) -> serde_json::Value {
    let range = |v: Vec<f64>| (!v.is_empty()).then(|| [v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)]);
    let mut charges: std::collections::BTreeMap<String, usize> = Default::default();
    for s in spectra { *charges.entry(s.charge.clone().unwrap_or_else(|| "not stated".to_string())).or_insert(0) += 1; }
    serde_json::json!({
        "format": "MGF",
        "spectra": spectra.len(),
        "peaks": spectra.iter().map(|s| s.peaks.len()).sum::<usize>(),
        "precursor_mz_range": range(spectra.iter().filter_map(|s| s.precursor_mz).collect()),
        "retention_time_s_range": range(spectra.iter().filter_map(|s| s.rt_seconds).collect()),
        "spectra_by_charge": charges,
        "unread": unread.iter().map(|(l, why)| serde_json::json!({ "line": l, "reason": why })).collect::<Vec<_>>(),
        "not_done": "no peptide or protein identification and no quantification: that needs a search engine and a sequence database"
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn spectra_peaks_and_listed_problems() {
        let t = "COM=run\nBEGIN IONS\nTITLE=s1\nPEPMASS=500.25 1000\nCHARGE=2+\nRTINSECONDS=61.5\n100.1 10\n200.2 20\nbad\nEND IONS\nBEGIN IONS\nPEPMASS=700\n";
        let (s, u) = super::parse(t);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].title.as_deref(), s[0].precursor_mz, s[0].charge.as_deref(), s[0].peaks.len()), (Some("s1"), Some(500.25), Some("2+"), 2));
        assert_eq!(u.len(), 2);
        let v = super::summary(&s, &u);
        assert_eq!(v["peaks"], 2);
        assert_eq!(v["precursor_mz_range"][0], 500.25);
    }
}
