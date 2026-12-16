//! SCALP ELECTRODE NAMES (2026-12-15): the international 10-20 / 10-10 system names an electrode by the cortical area under it (the letters) and the side (the digit: odd = left,
//! even = right, `z` = midline). That is a STATED convention, not a measurement: a recording whose channels are named this way states where they are; one that is not
//! (a device channel such as `CH1`, `EXG1`, an `EEG 3` index) states nothing and gets nothing. Reference and mastoid electrodes (A1, A2, M1, M2, Nz) are named for what they
//! are, not placed on a lobe. Used by the EEG and BCI pipelines for the channel -> region edges.

#[derive(Debug, Clone, PartialEq)]
pub struct Placement { pub label: String, pub region: &'static str, pub hemisphere: &'static str }

/// The cleaned electrode name: recorder decorations removed ("EEG ", "-REF", "-LE", trailing dots and spaces of fixed-width formats).
pub fn clean(raw: &str) -> String {
    let mut s = raw.trim().trim_end_matches('.').trim().to_string();
    for p in ["EEG ", "eeg ", "EEG-", "EEG_"] { if let Some(r) = s.strip_prefix(p) { s = r.to_string(); } }
    if let Some(i) = s.find(['-', '_', ' ']) { s.truncate(i); }
    s.trim_end_matches('.').to_string()
}

/// Where the 10-10 name places the electrode, or None when the name is not one of the system's (nothing is guessed).
pub fn place(raw: &str) -> Option<Placement> {
    let name = clean(raw);
    if name.is_empty() { return None; }
    let lower = name.to_ascii_lowercase();
    // reference electrodes and the nasion / inion landmarks are not cortical placements
    match lower.as_str() {
        "nz" => return Some(Placement { label: name, region: "nasion (landmark)", hemisphere: "midline" }),
        "iz" => return Some(Placement { label: name, region: "inion (landmark, occipital midline)", hemisphere: "midline" }),
        "a1" | "m1" => return Some(Placement { label: name, region: "left mastoid / earlobe (reference)", hemisphere: "left" }),
        "a2" | "m2" => return Some(Placement { label: name, region: "right mastoid / earlobe (reference)", hemisphere: "right" }),
        _ => {}
    }
    // longest prefix first: Fp, AF, FC, FT, CP, TP, PO before F, C, T, P, O
    let prefixes: &[(&str, &'static str)] = &[("fp", "frontal pole"), ("af", "anterior frontal"), ("fc", "fronto-central"), ("ft", "fronto-temporal"), ("cp", "centro-parietal"), ("tp", "temporo-parietal"),
        ("po", "parieto-occipital"), ("f", "frontal"), ("c", "central"), ("t", "temporal"), ("p", "parietal"), ("o", "occipital")];
    let (prefix, region) = prefixes.iter().find(|(p, _)| lower.starts_with(p))?;
    let rest = &lower[prefix.len()..];
    let hemisphere = match rest {
        "z" => "midline",
        r if r.len() <= 2 && r.chars().all(|c| c.is_ascii_digit()) && !r.is_empty() => if r.chars().last().and_then(|c| c.to_digit(10)).map_or(false, |d| d % 2 == 1) { "left" } else { "right" },
        _ => return None,
    };
    Some(Placement { label: name, region, hemisphere })
}

/// The electrode at the mirror position across the midline (2026-12-16): the 10-20 / 10-10 pairs number the hemispheres 1-2, 3-4, 5-6, 7-8, 9-10 (an odd number is left, the next even one is its right counterpart),
/// so F3 <-> F4, T7 <-> T8, Fp1 <-> Fp2, T9 <-> T10. A midline (`z`), reference or landmark electrode has none; a name that is not the system's has none (nothing is guessed). Returns the CLEANED name.
pub fn homologue(raw: &str) -> Option<String> {
    let p = place(raw)?;
    if p.hemisphere != "left" && p.hemisphere != "right" { return None; }
    let name = &p.label;
    let split = name.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = name.split_at(split);
    let n: u32 = digits.parse().ok()?;
    let mirror = if n % 2 == 1 { n + 1 } else { n.checked_sub(1)? };
    if mirror == 0 { return None; }
    let out = format!("{letters}{mirror}");
    place(&out).filter(|q| q.region == p.region).map(|_| out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_system_names_are_placed() {
        assert_eq!(place("Fc5.").map(|p| (p.region, p.hemisphere)), Some(("fronto-central", "left")));
        assert_eq!(place("O1..").map(|p| (p.region, p.hemisphere)), Some(("occipital", "left")));
        assert_eq!(place("EEG Oz-REF").map(|p| (p.region, p.hemisphere)), Some(("occipital", "midline")));
        assert_eq!(place("Fp2").map(|p| (p.region, p.hemisphere)), Some(("frontal pole", "right")));
        assert_eq!(place("CP4").map(|p| (p.region, p.hemisphere)), Some(("centro-parietal", "right")));
        assert_eq!(place("T10").map(|p| (p.region, p.hemisphere)), Some(("temporal", "right")));
        assert_eq!(place("Iz").map(|p| p.hemisphere), Some("midline"));
    }
    #[test] fn a_name_that_is_not_the_systems_places_nothing() {
        for n in ["CH1", "EXG3", "EEG 3", "Status", "", "Fx", "Cz9x"] { assert!(place(n).is_none(), "{n}"); }
    }
    #[test] fn left_and_right_electrodes_mirror_each_other() {
        assert_eq!(homologue("F3").as_deref(), Some("F4")); assert_eq!(homologue("F4").as_deref(), Some("F3"));
        assert_eq!(homologue("Fp1").as_deref(), Some("Fp2")); assert_eq!(homologue("T9").as_deref(), Some("T10")); assert_eq!(homologue("T10").as_deref(), Some("T9"));
        assert_eq!(homologue("EEG O1-REF").as_deref(), Some("O2"));
    }
    #[test] fn midline_reference_and_unnamed_electrodes_have_no_mirror() {
        for n in ["Cz", "Fz", "Oz", "A1", "M2", "Nz", "CH1", "EXG1", ""] { assert!(homologue(n).is_none(), "{n}"); }
    }
}
