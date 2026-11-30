//! IPA phone rendering for the Voice Box (written 2026-11-24). The engine's unit table was ARPAbet-only, so the native Lexicons imported from WikiPron (es, fr, de, pt, ru, ar, hi, ja, zh — IPA) rendered as
//! SILENCE: `phone_units` ended in `_ => {}` and dropped every IPA symbol without a word (found when a Spanish sentence came out 0.32 s long). Now: every IPA token is parsed (modifiers stripped, length /
//! nasalisation / aspiration / tone noted), mapped to the same Klatt-style units from articulatory features, and ANYTHING not rendered is counted and reported — never dropped silently.
//! Formant targets are textbook cardinal-vowel / place-of-articulation values (see docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md); they are starting points to be replaced by measured per-language
//! baselines, not claims of naturalness.
use super::*;
use std::collections::BTreeMap;

// 2026-11-30 (test pass): the notes were ONE process-wide static; a synthesis on another thread (parallel tests, and concurrent requests in
// serve mode) called reset_notes() and wiped this thread's notes mid-synthesis (found as a flaky test). Synthesis and take_notes run on the
// same thread (no await between them in main.rs), so the notes are THREAD-LOCAL: each synthesis sees exactly its own notes.
thread_local! {
    static UNRENDERED: std::cell::RefCell<BTreeMap<String, usize>> = std::cell::RefCell::new(BTreeMap::new());
    static APPROX: std::cell::RefCell<BTreeMap<String, usize>> = std::cell::RefCell::new(BTreeMap::new());
}
/// Chao tone level (1..5) of a tone token: superscript digits ¹..⁵ and tone letters ˩˨˧˦˥; other tone punctuation (⁻ ⁽ ⁾) has no level
pub fn tone_level(tok: &str) -> Option<u8> {
    let mut it = tok.chars();
    let c = it.next()?;
    if it.next().is_some() { return None; }
    match c { '¹' | '˩' => Some(1), '²' | '˨' => Some(2), '³' | '˧' => Some(3), '⁴' | '˦' => Some(4), '⁵' | '˥' => Some(5), _ => None }
}
/// true when the token is a vowel carrying nasalisation (combining tilde or a precomposed nasal vowel)
pub fn is_nasalised(tok: &str) -> bool {
    parse(tok).nasal
}
pub fn note_approx(what: &str) {
    note(&APPROX, what.to_string());
}
pub fn note_unrendered(sym: &str) {
    note(&UNRENDERED, sym.to_string());
}
pub fn reset_notes() {
    UNRENDERED.with(|m| m.borrow_mut().clear());
    APPROX.with(|m| m.borrow_mut().clear());
}
/// (symbols not rendered at all, approximations) of the synthesis since the last reset
pub fn take_notes() -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    (UNRENDERED.with(|m| std::mem::take(&mut *m.borrow_mut())), APPROX.with(|m| std::mem::take(&mut *m.borrow_mut())))
}
fn note(map: &'static std::thread::LocalKey<std::cell::RefCell<BTreeMap<String, usize>>>, what: String) {
    map.with(|m| *m.borrow_mut().entry(what).or_insert(0) += 1);
}

struct Parsed {
    base: String,
    long: bool,
    nasal: bool,
    aspirated: bool,
    ignored: Vec<char>,
}

fn parse(tok: &str) -> Parsed {
    let (mut base, mut long, mut nasal, mut asp, mut ignored) = (String::new(), false, false, false, vec![]);
    for c in tok.chars() {
        match c {
            'ː' | 'ˑ' => long = true,
            'ʰ' | 'ʱ' => asp = true,
            '\u{0303}' => nasal = true,
            'ã' => { base.push('a'); nasal = true }
            'ẽ' => { base.push('e'); nasal = true }
            'ĩ' => { base.push('i'); nasal = true }
            'õ' => { base.push('o'); nasal = true }
            'ũ' => { base.push('u'); nasal = true }
            'ä' => base.push('a'),
            '⁰' | '¹' | '²' | '³' | '⁴' | '⁵' | '⁶' | '⁷' | '⁸' | '⁹' | '⁻' | '⁽' | '⁾' | '˥' | '˦' | '˧' | '˨' | '˩' => {} // tone letters: prosody, handled as an empty base below
            'ˈ' | 'ˌ' | '\u{0361}' | '\u{035C}' | '‿' => {}
            c if ('\u{0300}'..='\u{036F}').contains(&c) => ignored.push(c), // other combining marks (dental, advanced/retracted, devoiced …): place refinements ignored, reported as approximation
            'ʲ' | 'ʷ' | 'ˤ' | 'ᵊ' | 'ˀ' | '̃' => ignored.push(c),
            c => base.push(c),
        }
    }
    Parsed { base, long, nasal, aspirated: asp, ignored }
}

fn vowel_formants(b: &str) -> Option<(f32, f32, f32, f32)> {
    // (F1, F2, F3, ms)
    Some(match b {
        "i" => (270.0, 2290.0, 3010.0, 120.0),
        "y" => (270.0, 1900.0, 2400.0, 120.0),
        "ɪ" => (390.0, 1990.0, 2550.0, 95.0),
        "ʏ" => (330.0, 1750.0, 2250.0, 95.0),
        "e" => (420.0, 2100.0, 2650.0, 110.0),
        "ø" => (400.0, 1500.0, 2300.0, 110.0),
        "ɛ" => (530.0, 1840.0, 2480.0, 110.0),
        "œ" => (530.0, 1400.0, 2300.0, 110.0),
        "æ" => (660.0, 1720.0, 2410.0, 130.0),
        "a" => (730.0, 1400.0, 2500.0, 120.0),
        "ɑ" => (730.0, 1090.0, 2440.0, 130.0),
        "ɒ" => (600.0, 900.0, 2400.0, 130.0),
        "ɔ" => (570.0, 840.0, 2410.0, 130.0),
        "o" => (420.0, 850.0, 2300.0, 120.0),
        "ʊ" => (440.0, 1020.0, 2240.0, 95.0),
        "u" => (300.0, 870.0, 2240.0, 120.0),
        "ɯ" => (300.0, 1300.0, 2200.0, 120.0),
        "ɨ" => (300.0, 1700.0, 2300.0, 110.0),
        "ʉ" => (300.0, 1500.0, 2200.0, 110.0),
        "ɵ" => (380.0, 1300.0, 2200.0, 110.0),
        "ə" => (500.0, 1500.0, 2500.0, 65.0),
        "ɘ" => (450.0, 1700.0, 2500.0, 85.0),
        "ɜ" => (550.0, 1450.0, 2500.0, 100.0),
        "ɐ" => (650.0, 1350.0, 2500.0, 90.0),
        "ʌ" => (640.0, 1190.0, 2390.0, 95.0),
        "ɤ" => (450.0, 1100.0, 2400.0, 110.0),
        "ɚ" | "ɝ" => (490.0, 1350.0, 1690.0, 120.0),
        _ => return None,
    })
}

pub fn is_vowel(tok: &str) -> bool {
    vowel_formants(&parse(tok).base).is_some()
}

/// Render one IPA token into units. Returns false when the token is not an IPA phone this table knows (the caller reports it).
pub fn units(tok: &str, out: &mut Vec<Unit>) -> bool {
    let p = parse(tok);
    for c in &p.ignored { note(&APPROX, format!("modifier U+{:04X} on {}", *c as u32, tok)); }
    let b = p.base.as_str();
    if b.is_empty() {
        // tone letters / superscript tone digits / linking marks: prosody, not a segment
        note(&APPROX, format!("{tok}: tone/prosodic mark without a level — not rendered"));
        return true;
    }
    if let Some((f1, f2, f3, ms)) = vowel_formants(b) {
        let ms = if p.long { ms * 1.5 } else { ms };
        out.push(vowel(f1, f2, f3, ms));
        if p.nasal { note(&APPROX, format!("{tok}: nasalisation approximated with the nasal-consonant notch (no vowel-specific nasal formants)")); }
        return true;
    }
    let asp = |out: &mut Vec<Unit>, c: f32| { if abl("vot") { out.push(aspiration(c)); } };
    match b {
        // stops
        "p" => { out.extend(burst(800.0, false)); if p.aspirated || true { asp(out, 800.0); } }
        "b" => out.extend(burst(800.0, true)),
        "t" | "ʈ" => { out.extend(burst(4000.0, false)); asp(out, 4000.0); }
        "d" | "ɖ" => out.extend(burst(3500.0, true)),
        "k" => { out.extend(burst(2000.0, false)); asp(out, 2000.0); }
        "g" | "ɡ" => out.extend(burst(1800.0, true)),
        "c" => { out.extend(burst(3000.0, false)); asp(out, 3000.0); }
        "ɟ" => out.extend(burst(2800.0, true)),
        "q" => out.extend(burst(1200.0, false)),
        "ɢ" => out.extend(burst(1100.0, true)),
        "ʔ" => out.push(Unit { ms: 40.0, ..SIL }),
        // affricates (the tie bar is stripped by `parse`)
        "ts" => { out.extend(burst(4000.0, false)); out.push(fric(7000.0, 0.9, false, 70.0)); }
        "dz" => { out.extend(burst(3500.0, true)); out.push(fric(5200.0, 0.4, true, 60.0)); }
        "tʃ" => { out.extend(burst(3500.0, false)); out.push(fric(3200.0, 0.7, false, 70.0)); }
        "dʒ" => { out.extend(burst(3000.0, true)); out.push(fric(3200.0, 0.5, true, 60.0)); }
        "tɕ" => { out.extend(burst(3800.0, false)); out.push(fric(5500.0, 0.8, false, 80.0)); }
        "dʑ" => { out.extend(burst(3300.0, true)); out.push(fric(5200.0, 0.4, true, 70.0)); }
        "ʈʂ" | "tʂ" => { out.extend(burst(3000.0, false)); out.push(fric(3000.0, 0.8, false, 80.0)); }
        "dʐ" | "ɖʐ" => { out.extend(burst(2800.0, true)); out.push(fric(3000.0, 0.5, true, 70.0)); }
        "pf" => { out.extend(burst(800.0, false)); out.push(fric(4500.0, 0.22, false, 60.0)); }
        // nasals
        "m" => out.push(cons_voiced([250.0, 1100.0, 2200.0], 0.5, 80.0)),
        "n" => out.push(cons_voiced([250.0, 1500.0, 2500.0], 0.5, 75.0)),
        "ɱ" => out.push(cons_voiced([250.0, 1300.0, 2300.0], 0.5, 75.0)),
        "ɳ" => out.push(cons_voiced([250.0, 1700.0, 2500.0], 0.5, 75.0)),
        "ɲ" => out.push(cons_voiced([250.0, 2000.0, 2800.0], 0.5, 80.0)),
        "ŋ" => out.push(cons_voiced([250.0, 2000.0, 2700.0], 0.5, 85.0)),
        "ɴ" => out.push(cons_voiced([250.0, 1000.0, 2000.0], 0.5, 85.0)),
        // liquids and glides
        "l" => out.push(cons_voiced([360.0, 1300.0, 2500.0], 0.7, 70.0)),
        "ɫ" => out.push(cons_voiced([360.0, 1100.0, 2500.0], 0.7, 75.0)),
        "ɭ" => out.push(cons_voiced([360.0, 1400.0, 2200.0], 0.7, 70.0)),
        "ʎ" => out.push(cons_voiced([300.0, 2000.0, 3000.0], 0.65, 75.0)),
        "ɾ" => out.push(cons_voiced([300.0, 1400.0, 2500.0], 0.45, 28.0)),
        "ɽ" => out.push(cons_voiced([300.0, 1300.0, 2000.0], 0.45, 30.0)),
        "r" | "ʀ" => { // trill ≈ three quick closures
            for _ in 0..2 { out.push(cons_voiced([300.0, 1400.0, 2500.0], 0.35, 22.0)); out.push(cons_voiced([310.0, 1300.0, 2500.0], 0.7, 28.0)); }
        }
        "ɹ" | "ɻ" => out.push(cons_voiced([310.0, 1060.0, 1380.0], 0.7, 70.0)),
        "ʋ" => out.push(cons_voiced([300.0, 1000.0, 2200.0], 0.55, 60.0)),
        "w" => out.push(cons_voiced([300.0, 610.0, 2200.0], 0.55, 65.0)),
        "ɰ" => out.push(cons_voiced([300.0, 1200.0, 2300.0], 0.55, 60.0)),
        "j" => out.push(cons_voiced([280.0, 2200.0, 3000.0], 0.55, 60.0)),
        "ɥ" => out.push(cons_voiced([280.0, 1900.0, 2300.0], 0.55, 60.0)),
        // fricatives
        "f" => out.push(if abl("fric") { fric(4500.0, 0.22, false, 85.0) } else { fric(1300.0, 0.4, false, 85.0) }),
        "v" => out.push(fric(1200.0, 0.3, true, 75.0)),
        "θ" => out.push(if abl("fric") { fric(5000.0, 0.18, false, 85.0) } else { fric(1800.0, 0.45, false, 85.0) }),
        "ð" => out.push(fric(1800.0, 0.3, true, 60.0)),
        "s" => out.push(if abl("fric") { fric(7000.0, 0.9, false, 100.0) } else { fric(5500.0, 0.55, false, 90.0) }),
        "z" => out.push(fric(5200.0, 0.4, true, 85.0)),
        "ʃ" => out.push(if abl("fric") { fric(3400.0, 0.95, false, 110.0) } else { fric(3200.0, 0.7, false, 100.0) }),
        "ʒ" => out.push(fric(3200.0, 0.5, true, 90.0)),
        "ɕ" => out.push(fric(5500.0, 0.8, false, 100.0)),
        "ʑ" => out.push(fric(5200.0, 0.4, true, 85.0)),
        "ʂ" => out.push(fric(3000.0, 0.9, false, 105.0)),
        "ʐ" => out.push(fric(3000.0, 0.5, true, 90.0)),
        "x" => out.push(fric(1800.0, 0.5, false, 90.0)),
        "ɣ" => out.push(fric(1500.0, 0.3, true, 70.0)),
        "χ" => out.push(fric(1400.0, 0.5, false, 90.0)),
        "ʁ" => out.push(fric(2200.0, 0.35, true, 70.0)),
        "ç" => out.push(fric(4000.0, 0.5, false, 90.0)),
        "ʝ" => out.push(fric(4000.0, 0.3, true, 75.0)),
        "h" => out.push(Unit { f: [500.0, 1500.0, 2500.0], amp: 0.0, voicing: 0.0, noise: (1500.0, 0.3), ms: 60.0, accent: false }),
        "ɦ" => out.push(Unit { f: [500.0, 1500.0, 2500.0], amp: 0.3, voicing: 0.6, noise: (1500.0, 0.2), ms: 60.0, accent: false }),
        "β" => out.push(fric(900.0, 0.2, true, 70.0)),
        "ɸ" => out.push(fric(900.0, 0.25, false, 80.0)),
        "ħ" => out.push(fric(1100.0, 0.45, false, 90.0)),
        "ʕ" => out.push(fric(900.0, 0.3, true, 80.0)),
        "ɮ" => out.push(fric(3000.0, 0.3, true, 80.0)),
        _ => return false,
    }
    if p.aspirated && !matches!(b, "p" | "t" | "k" | "c") { asp(out, 1800.0); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spanish_word_renders_to_units_and_nothing_is_dropped_silently() {
        reset_notes();
        let mut out = vec![];
        for t in "t a m o s".split_whitespace() { assert!(units(t, &mut out), "{t}"); }
        assert!(out.len() >= 7, "{}", out.len());
        let (u, _) = take_notes();
        assert!(u.is_empty());
    }
    #[test]
    fn modifiers_are_stripped_and_reported_as_approximations() {
        reset_notes();
        let mut out = vec![];
        assert!(units("ẽ", &mut out) && units("iː", &mut out) && units("t͡ɕ", &mut out) && units("⁵", &mut out) && units("ˈa", &mut out));
        let (_, a) = take_notes();
        assert!(a.keys().any(|k| k.contains("nasalisation")) && a.keys().any(|k| k.contains("tone")));
        assert!(is_vowel("ẽ") && is_vowel("iː") && !is_vowel("tɕ"));
    }
    #[test]
    fn unknown_symbol_is_not_rendered_and_says_so() {
        let mut out = vec![];
        assert!(!units("☃", &mut out));
        assert!(out.is_empty());
    }
}
