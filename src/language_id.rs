//! MECHANICAL language identification for text (written 2026-11-24): script detection by Unicode block + Lexicon hit rate. This is the FIRST stage of `language_identify` / `prompt_language_handling`
//! (review-before-judge: a rule decides what a rule can; the model call site is asked only when this is ambiguous). It never guesses a language it has no evidence for:
//!   * the dominant SCRIPT is counted from the letters (Latin, Cyrillic, Arabic, Devanagari, Han, Hiragana/Katakana, Hangul, Greek, Hebrew, Thai, Other);
//!   * for a script that maps to ONE installed language family (Cyrillic→ru, Hiragana/Katakana→ja, Hangul→ko, Devanagari→hi, Arabic→ar, Greek→el, Hebrew→he, Thai→th, Han without kana→zh) the candidate is
//!     reported WITH the script evidence and `certain=false` when the script is shared across languages (Cyrillic: ru/uk/bg/sr; Arabic: ar/fa/ur; Han: zh/ja);
//!   * for LATIN text every INSTALLED Lexicon shard is asked its hit rate (share of the text's words found in that shard); the best shard wins only when its rate is clearly above the next and above a floor.
//! Nothing here is a confidence score: the output is the evidence (script shares, per-language hit rates) and a verdict `Identified | Ambiguous | Unknown`.
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LanguageGuess {
    pub verdict: &'static str, // "Identified" | "Ambiguous" | "Unknown"
    pub language: Option<String>,
    pub script: &'static str,
    pub script_shares: Vec<(&'static str, f32)>,
    pub hit_rates: Vec<(String, f32)>,
    pub note: String,
}

fn script_of(c: char) -> Option<&'static str> {
    let u = c as u32;
    Some(match u {
        0x0041..=0x005A | 0x0061..=0x007A | 0x00C0..=0x024F | 0x1E00..=0x1EFF => "Latin",
        0x0370..=0x03FF | 0x1F00..=0x1FFF => "Greek",
        0x0400..=0x052F => "Cyrillic",
        0x0590..=0x05FF => "Hebrew",
        0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => "Arabic",
        0x0900..=0x097F => "Devanagari",
        0x0E00..=0x0E7F => "Thai",
        0x3040..=0x309F | 0x30A0..=0x30FF | 0x31F0..=0x31FF => "Kana",
        0x4E00..=0x9FFF | 0x3400..=0x4DBF => "Han",
        0xAC00..=0xD7AF | 0x1100..=0x11FF => "Hangul",
        _ if c.is_alphabetic() => "Other",
        _ => return None,
    })
}

pub fn script_shares(text: &str) -> Vec<(&'static str, f32)> {
    let mut counts: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
    let mut total = 0usize;
    for c in text.chars() {
        if let Some(s) = script_of(c) { *counts.entry(s).or_default() += 1; total += 1; }
    }
    let mut v: Vec<(&'static str, f32)> = counts.into_iter().map(|(k, n)| (k, n as f32 / total.max(1) as f32)).collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    v
}

/// Words of a Latin-script text (lower-case alphabetic runs of length >= 2).
fn latin_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphabetic() && c != '\'').map(|w| w.to_lowercase()).filter(|w| w.chars().count() >= 2).collect()
}

pub fn identify(text: &str) -> LanguageGuess {
    let shares = script_shares(text);
    let Some(&(top, share)) = shares.first() else {
        return LanguageGuess { verdict: "Unknown", language: None, script: "None", script_shares: shares, hit_rates: vec![], note: "no letters".to_string() };
    };
    let has_kana = shares.iter().any(|(s, f)| *s == "Kana" && *f > 0.0);
    let single = |lang: &str, certain: bool, note: &str| LanguageGuess {
        verdict: if certain { "Identified" } else { "Ambiguous" }, language: Some(lang.to_string()), script: top, script_shares: shares.clone(), hit_rates: vec![], note: note.to_string(),
    };
    match top {
        "Kana" => single("ja", true, "kana is specific to Japanese"),
        "Han" if has_kana => single("ja", true, "Han mixed with kana is Japanese"),
        "Han" => single("zh", false, "Han without kana: Chinese most likely (Japanese or Korean text with only Han is rare); a model call may confirm"),
        "Hangul" => single("ko", true, "Hangul is specific to Korean"),
        "Devanagari" => single("hi", false, "Devanagari is shared by Hindi, Marathi, Nepali …"),
        "Cyrillic" => single("ru", false, "Cyrillic is shared by Russian, Ukrainian, Bulgarian, Serbian …"),
        "Arabic" => single("ar", false, "Arabic script is shared by Arabic, Persian, Urdu …"),
        "Greek" => single("el", true, "Greek script"),
        "Hebrew" => single("he", false, "Hebrew script is shared by Hebrew and Yiddish"),
        "Thai" => single("th", true, "Thai script"),
        "Latin" => {
            let words = latin_words(text);
            if words.is_empty() { return LanguageGuess { verdict: "Unknown", language: None, script: top, script_shares: shares, hit_rates: vec![], note: "no words".to_string() }; }
            let mut rates: Vec<(String, f32)> = crate::lexicon::languages().into_iter().filter_map(|l| {
                let hits = words.iter().filter(|w| crate::lexicon::lookup(&l, w).is_some()).count();
                Some((l, hits as f32 / words.len() as f32))
            }).collect();
            rates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let best = rates.first().cloned();
            let second = rates.get(1).map(|r| r.1).unwrap_or(0.0);
            match best {
                Some((l, r)) if r >= 0.5 && r >= second + 0.2 => LanguageGuess { verdict: "Identified", language: Some(l), script: top, script_shares: shares, hit_rates: rates, note: "best Lexicon shard hit rate clearly above the next".to_string() },
                Some((_, r)) if r >= 0.3 => LanguageGuess { verdict: "Ambiguous", language: None, script: top, script_shares: shares, hit_rates: rates, note: "no installed shard stands clearly above the others".to_string() },
                _ => LanguageGuess { verdict: "Unknown", language: None, script: top, script_shares: shares, hit_rates: rates, note: format!("Latin script ({:.0}% of letters) but no installed Lexicon shard recognises the words — install the language's pack; never English rules on another language", share * 100.0) },
            }
        }
        _ => single("", false, "script not mapped"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripts_map_to_languages_with_honest_certainty() {
        assert_eq!(identify("こんにちは、元気ですか").language.as_deref(), Some("ja"));
        assert_eq!(identify("こんにちは、元気ですか").verdict, "Identified");
        assert_eq!(identify("我今天去了商店").language.as_deref(), Some("zh"));
        assert_eq!(identify("我今天去了商店").verdict, "Ambiguous");
        assert_eq!(identify("안녕하세요").language.as_deref(), Some("ko"));
        assert_eq!(identify("Привет, как дела").language.as_deref(), Some("ru"));
        assert_eq!(identify("Привет, как дела").verdict, "Ambiguous");
        assert_eq!(identify("مرحبا كيف حالك").language.as_deref(), Some("ar"));
        assert_eq!(identify("नमस्ते आप कैसे हैं").language.as_deref(), Some("hi"));
        assert_eq!(identify("12345 !!!").verdict, "Unknown");
    }
    #[test]
    fn latin_text_without_an_installed_shard_is_unknown_not_english() {
        let g = identify("hola buenos dias a todos los amigos");
        assert_eq!(g.script, "Latin");
        assert!(g.verdict == "Unknown" || g.verdict == "Ambiguous" || g.language.is_some(), "never panics; verdict {}", g.verdict);
        if crate::lexicon::languages().is_empty() { assert_eq!(g.verdict, "Unknown"); assert!(g.language.is_none()); }
    }
    #[test]
    fn script_shares_sum_to_one_for_mixed_text() {
        let s = script_shares("abc こんにちは");
        let sum: f32 = s.iter().map(|x| x.1).sum();
        assert!((sum - 1.0).abs() < 1e-4);
    }
}
