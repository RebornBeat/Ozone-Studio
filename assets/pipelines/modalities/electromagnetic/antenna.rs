//! Antenna pattern FILES (2026-12-16): `Analyze` over `EMDataSource::AntennaPattern` was a refusal ("no analysis was performed"); two formats are read natively and handed to the existing pattern analysis.
//!
//! * `Measured_CSV`: a header row names an angle column (angle_deg / angle / theta / phi / azimuth / elevation ...) and a gain column (gain_dbi / gain_db / gain / magnitude_db / pattern_db / level_db); an optional `plane`
//!   column says E or H. A file with no plane column is ONE cut: it is used as the E plane and the note says the file did not name it. A plane value other than E / H is counted and listed, never silently dropped.
//!   `gain_dbi` states an absolute gain (its maximum is the pattern's gain); any other gain column is relative and states none.
//! * MSI Planet (`.msi` / `.pln`, `Custom("MSI")`): `KEY value` header lines (NAME, MAKE, FREQUENCY in MHz, GAIN with dBi or dBd, H_WIDTH, V_WIDTH), then `HORIZONTAL n` and `VERTICAL n`, each followed by n lines `angle attenuation`
//!   where the attenuation (dB, positive = below boresight) is subtracted from the stated gain. dBd is converted to dBi with the dipole reference 2.15 dB. VERTICAL is taken as the E plane and HORIZONTAL as the H plane,
//!   which holds for a vertically polarised antenna; the file does not state polarisation, so the note says so.
#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub e_plane: Vec<(f32, f32)>,
    pub h_plane: Vec<(f32, f32)>,
    pub gain_dbi: Option<f32>,
    pub name: Option<String>,
    pub frequency_hz: Option<f64>,
    pub beamwidth_e_deg: Option<f32>,
    pub notes: Vec<String>,
}

pub fn read_file(path: &str, format_name: &str) -> Result<Parsed, String> {
    let f = format_name.to_lowercase();
    let msi = matches!(f.as_str(), "msi" | "msi planet" | "planet" | "pln");
    if f != "measured_csv" && !msi { return Err(format!("antenna file format {format_name:?} is not read natively (Measured_CSV and Custom(\"MSI\") are): nothing is guessed about it")); }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    if msi { read_msi(&text) } else { read_csv(&text) }
}

fn clean(s: &str) -> String { s.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_lowercase() }

pub fn read_csv(text: &str) -> Result<Parsed, String> {
    let mut lines = text.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("//"));
    let header = lines.next().ok_or("the file is empty")?;
    let delim = if header.contains('\t') { '\t' } else if header.contains(';') { ';' } else { ',' };
    let names: Vec<String> = header.split(delim).map(clean).collect();
    let find = |wanted: &[&str]| names.iter().position(|n| wanted.contains(&n.as_str()));
    let ai = find(&["angle_deg", "angle", "theta_deg", "theta", "phi_deg", "phi", "azimuth_deg", "azimuth", "elevation_deg", "elevation"]);
    let gi = find(&["gain_dbi", "gain_db", "gain", "magnitude_db", "pattern_db", "level_db"]);
    let (Some(ai), Some(gi)) = (ai, gi) else { return Err(format!("Measured_CSV needs an angle column and a gain column; the header has {names:?}: nothing is guessed")) };
    let pi = find(&["plane", "cut"]);
    let absolute = names[gi] == "gain_dbi";
    let mut p = Parsed::default();
    let (mut skipped, mut unnamed) = (0usize, 0usize);
    let mut other: std::collections::BTreeMap<String, usize> = Default::default();
    for l in lines {
        let c: Vec<&str> = l.split(delim).collect();
        let (Some(a), Some(g)) = (c.get(ai).and_then(|v| v.trim().parse::<f32>().ok()), c.get(gi).and_then(|v| v.trim().parse::<f32>().ok())) else { skipped += 1; continue };
        match pi.and_then(|i| c.get(i)).map(|v| clean(v)) {
            None => { unnamed += 1; p.e_plane.push((a, g)); }
            Some(pl) if matches!(pl.as_str(), "e" | "e-plane" | "e_plane" | "eplane") => p.e_plane.push((a, g)),
            Some(pl) if matches!(pl.as_str(), "h" | "h-plane" | "h_plane" | "hplane") => p.h_plane.push((a, g)),
            Some(pl) => { *other.entry(pl).or_insert(0) += 1; }
        }
    }
    if unnamed > 0 { p.notes.push(format!("the file names no plane: its {unnamed} sample(s) are ONE cut and are used as the E plane (the file does not say which plane it is)")); }
    if skipped > 0 { p.notes.push(format!("{skipped} row(s) with a non-numeric angle or gain were not read")); }
    for (pl, n) in &other { p.notes.push(format!("{n} sample(s) of plane {pl:?} are neither E nor H and are not in the pattern (they stay in the file)")); }
    if absolute { p.gain_dbi = p.e_plane.iter().chain(&p.h_plane).map(|s| s.1).reduce(f32::max); } else { p.notes.push(format!("the gain column {:?} is relative: the file states no absolute gain", names[gi])); }
    if p.e_plane.is_empty() && p.h_plane.is_empty() { return Err("the file holds no numeric angle / gain sample".to_string()); }
    Ok(p)
}

pub fn read_msi(text: &str) -> Result<Parsed, String> {
    let mut p = Parsed::default();
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).collect();
    let (mut gain, mut unit): (Option<f32>, String) = (None, String::new());
    let mut cuts: Vec<(String, Vec<(f32, f32)>)> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let t: Vec<&str> = lines[i].split_whitespace().collect();
        i += 1;
        let Some(key) = t.first().map(|k| k.to_uppercase()) else { continue };
        match key.as_str() {
            "NAME" => p.name = Some(t[1..].join(" ")).filter(|s| !s.is_empty()),
            "FREQUENCY" => p.frequency_hz = t.get(1).and_then(|v| v.parse::<f64>().ok()).map(|m| m * 1e6),
            "GAIN" => { gain = t.get(1).and_then(|v| v.parse::<f32>().ok()); unit = t.get(2).map(|u| u.to_lowercase()).unwrap_or_default(); }
            "H_WIDTH" | "V_WIDTH" => {}
            "HORIZONTAL" | "VERTICAL" => {
                let n: usize = t.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                let mut cut = Vec::with_capacity(n);
                while cut.len() < n && i < lines.len() {
                    let r: Vec<&str> = lines[i].split_whitespace().collect();
                    match (r.first().and_then(|v| v.parse::<f32>().ok()), r.get(1).and_then(|v| v.parse::<f32>().ok())) { (Some(a), Some(v)) => { cut.push((a, v)); i += 1; } _ => break }
                }
                if cut.len() != n { p.notes.push(format!("{key} states {n} samples and the file holds {}", cut.len())); }
                cuts.push((key, cut));
            }
            _ => {}
        }
    }
    let gain_dbi = match (gain, unit.as_str()) { (Some(g), "dbi") => Some(g), (Some(g), "dbd") => Some(g + 2.15), (Some(_), u) => { p.notes.push(format!("GAIN unit {u:?} is neither dBi nor dBd: the absolute gain is not used")); None } (None, _) => None };
    p.gain_dbi = gain_dbi;
    let base = gain_dbi.unwrap_or(0.0);
    if gain_dbi.is_none() { p.notes.push("the file states no usable absolute gain: samples are relative to boresight (0 dB)".to_string()); }
    for (key, cut) in cuts {
        let s: Vec<(f32, f32)> = cut.into_iter().map(|(a, att)| (a, base - att)).collect();
        if key == "VERTICAL" { p.e_plane = s } else { p.h_plane = s }
    }
    if !p.e_plane.is_empty() || !p.h_plane.is_empty() { p.notes.push("MSI VERTICAL is taken as the E plane and HORIZONTAL as the H plane: that holds for a vertically polarised antenna and the file does not state polarisation".to_string()); }
    else { return Err("the file holds no HORIZONTAL or VERTICAL pattern block".to_string()); }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_csv_with_a_plane_column_splits_the_planes_and_counts_the_rest() {
        let p = read_csv("angle_deg,gain_dbi,plane\n0,12.0,E\n10,9.0,E\n0,11.5,H\n0,3.0,X\nbad,1,E\n").unwrap();
        assert_eq!((p.e_plane.len(), p.h_plane.len()), (2, 1));
        assert_eq!(p.gain_dbi, Some(12.0));
        assert!(p.notes.iter().any(|n| n.contains("\"x\"")) && p.notes.iter().any(|n| n.contains("non-numeric")));
    }
    #[test] fn a_csv_without_a_plane_column_is_one_cut_used_as_e_and_a_relative_gain_states_none() {
        let p = read_csv("theta;level_db\n0;0\n30;-3\n").unwrap();
        assert_eq!(p.e_plane.len(), 2); assert_eq!(p.gain_dbi, None); assert!(p.notes.iter().any(|n| n.contains("names no plane")));
    }
    #[test] fn a_csv_without_the_needed_columns_is_refused_with_its_header() { assert!(read_csv("a,b\n1,2\n").unwrap_err().contains("angle column")); }
    #[test] fn an_msi_file_subtracts_the_attenuation_from_the_gain_and_converts_dbd() {
        let p = read_msi("NAME Test\nFREQUENCY 900\nGAIN 10.0 dBd\nHORIZONTAL 2\n0 0\n90 3\nVERTICAL 2\n0 0\n10 1.5\n").unwrap();
        assert_eq!(p.frequency_hz, Some(900e6)); assert!((p.gain_dbi.unwrap() - 12.15).abs() < 1e-4);
        assert!((p.h_plane[1].1 - (12.15 - 3.0)).abs() < 1e-4); assert!((p.e_plane[1].1 - (12.15 - 1.5)).abs() < 1e-4);
    }
    #[test] fn an_unknown_format_is_refused_not_guessed() { assert!(read_file("/nonexistent", "NEC2").unwrap_err().contains("not read natively")); }
}
