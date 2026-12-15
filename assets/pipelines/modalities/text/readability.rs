//! NATIVE TEXT STATISTICS + READABILITY (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14).
//! Ported BEFORE removal from two sources so nothing is lost:
//!   * general pipeline 20 TextAnalysis (`calculate_stats`, `calculate_readability`, `count_syllables`): counts, averages, Flesch reading ease,
//!     Flesch–Kincaid grade, Gunning Fog, ARI;
//!   * the graph tool's text extractor (`tools/graph-mcp/extractors/text.py`): its sentence split, word pattern, syllable rule
//!     (the "-le" / "-ee" exceptions) and MATTR over a 50-word window.
//! Changes from the sources (stated): values are reported RAW. Pipeline 20 clamped Flesch reading ease to 0..100 and floored the grades at 0;
//! that hid real out-of-range text, so it is not done here. The formulas are the published ones; the syllable count is an ENGLISH orthographic
//! heuristic (vowel groups), named in `basis`, not a pronunciation. A text with no words gives counts only (no formula is evaluated on zero).
//! Language detection from pipeline 20 (a five-language word list defaulting to English) is NOT ported: an invented default; language
//! identification belongs to the Lexicon / LID path.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Readability {
    pub characters: usize,
    pub words: usize,
    pub sentences: usize,
    pub paragraphs: usize,
    pub syllables: usize,
    /// words of three or more syllables (Gunning Fog's "complex words")
    pub complex_words: usize,
    pub avg_sentence_length_words: Option<f64>,
    pub avg_word_length_chars: Option<f64>,
    pub flesch_reading_ease: Option<f64>,
    pub flesch_kincaid_grade: Option<f64>,
    pub gunning_fog: Option<f64>,
    pub automated_readability_index: Option<f64>,
    /// moving-average type–token ratio over 50-word windows (plain type–token ratio when the text is shorter than one window, stated in `basis`)
    pub mattr_50: Option<f64>,
    pub basis: Vec<String>,
}

fn is_word_start(c: char) -> bool { c.is_ascii_alphabetic() }
fn is_word_char(c: char) -> bool { c.is_ascii_alphabetic() || c == '\'' || c == '-' }

/// Words as `[A-Za-z][A-Za-z'\-]*` (the extractor's pattern).
pub fn words(s: &str) -> Vec<&str> {
    let mut out = Vec::new(); let b: Vec<(usize, char)> = s.char_indices().collect(); let mut i = 0;
    while i < b.len() {
        if is_word_start(b[i].1) {
            let st = b[i].0; let mut j = i + 1; while j < b.len() && is_word_char(b[j].1) { j += 1; }
            let en = if j < b.len() { b[j].0 } else { s.len() }; out.push(&s[st..en]); i = j;
        } else { i += 1; }
    }
    out
}

/// Vowel groups, minus a silent final "e" (not "-le" / "-ee"), at least 1.
pub fn syllables(w: &str) -> usize {
    let w: String = w.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_lowercase()).collect();
    if w.is_empty() { return 0; }
    let v = |c: char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
    let (mut n, mut prev) = (0usize, false);
    for c in w.chars() { let iv = v(c); if iv && !prev { n += 1; } prev = iv; }
    if w.ends_with('e') && !w.ends_with("le") && !w.ends_with("ee") && n > 1 { n -= 1; }
    n.max(1)
}

/// Sentences: a split after . ! ? (plus closing quotes / brackets) followed by whitespace and an opening quote / capital / digit.
pub fn sentences(text: &str) -> Vec<&str> {
    let c: Vec<(usize, char)> = text.char_indices().collect(); let mut out = Vec::new(); let mut start = 0usize; let mut i = 0;
    while i < c.len() {
        if matches!(c[i].1, '.' | '!' | '?') {
            let mut j = i + 1; while j < c.len() && matches!(c[j].1, '"' | '\'' | ')' | ']') { j += 1; }
            let mut k = j; while k < c.len() && c[k].1.is_whitespace() { k += 1; }
            let mut m = k; while m < c.len() && matches!(c[m].1, '"' | '\'' | '(' | '[') { m += 1; }
            if k > j && m < c.len() && (c[m].1.is_uppercase() || c[m].1.is_ascii_digit()) {
                let end = if j < c.len() { c[j].0 } else { text.len() };
                let s = text[start..end].trim(); if !s.is_empty() { out.push(s); }
                start = c[k].0; i = k; continue;
            }
        }
        i += 1;
    }
    let s = text[start..].trim(); if !s.is_empty() { out.push(s); }
    out
}

pub fn mattr(ws: &[String], win: usize) -> Option<f64> {
    if ws.is_empty() { return None; }
    if ws.len() < win { return Some(ws.iter().collect::<std::collections::HashSet<_>>().len() as f64 / ws.len() as f64); }
    // sliding window with counts: O(n)
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for w in &ws[..win] { *counts.entry(w.as_str()).or_insert(0) += 1; }
    let mut sum = counts.len() as f64 / win as f64; let n = ws.len() - win + 1;
    for i in 1..n {
        let out = ws[i - 1].as_str(); let e = counts.get_mut(out).unwrap(); *e -= 1; if *e == 0 { counts.remove(out); }
        *counts.entry(ws[i + win - 1].as_str()).or_insert(0) += 1;
        sum += counts.len() as f64 / win as f64;
    }
    Some(sum / n as f64)
}

/// LEGACY-labelled path (2026-11-30): sentences from the STATIC splitter above (the graph-tool extractor's rule). The host text analysis does not
/// use this — it measures over its own call-site sentences with `measure_sentences` (GRAPH_PATH_DIVERGENCE_REVIEW §8).
pub fn measure(text: &str) -> Readability {
    measure_sentences(&sentences(text), text, "sentences: split after . ! ? followed by whitespace and a capital / digit (graph-tool text extractor rule — LEGACY static path)")
}

/// 2026-11-30: the published readability FORMULAS over sentences GIVEN by the caller (the host text pipeline passes the sentences its call site
/// `text_sentence_list` produced). A measurement only: it never decides where a sentence ends. `text` is used for the character / paragraph counts.
pub fn measure_sentences(sents: &[&str], text: &str, sentence_basis: &str) -> Readability {
    let ws: Vec<&str> = sents.iter().flat_map(|s| words(s)).collect();
    let syl: Vec<usize> = ws.iter().map(|w| syllables(w)).collect();
    let (w, s) = (ws.len(), sents.len());
    let y: usize = syl.iter().sum(); let complex = syl.iter().filter(|&&n| n >= 3).count();
    let letters: usize = ws.iter().map(|x| x.chars().filter(|c| c.is_ascii_alphabetic()).count()).sum();
    let paragraphs = text.split("\n\n").filter(|p| !p.trim().is_empty()).count();
    let mut r = Readability { characters: text.chars().count(), words: w, sentences: s, paragraphs, syllables: y, complex_words: complex, ..Default::default() };
    r.basis = vec![
        sentence_basis.to_string(),
        "words: [A-Za-z][A-Za-z'-]*; syllables: English orthographic vowel groups minus a silent final e (not -le / -ee), at least 1 — a heuristic, not pronunciation".into(),
        "formulas (published): FRE 206.835 − 1.015·W/S − 84.6·Syl/W; FKGL 0.39·W/S + 11.8·Syl/W − 15.59; Fog 0.4·(W/S + 100·complex/W); ARI 4.71·letters/W + 0.5·W/S − 21.43; values RAW (not clamped)".into(),
    ];
    if w > 0 && s > 0 {
        let (wf, sf, yf) = (w as f64, s as f64, y as f64);
        r.avg_sentence_length_words = Some(wf / sf);
        r.avg_word_length_chars = Some(letters as f64 / wf);
        r.flesch_reading_ease = Some(206.835 - 1.015 * wf / sf - 84.6 * yf / wf);
        r.flesch_kincaid_grade = Some(0.39 * wf / sf + 11.8 * yf / wf - 15.59);
        r.gunning_fog = Some(0.4 * (wf / sf + 100.0 * complex as f64 / wf));
        r.automated_readability_index = Some(4.71 * letters as f64 / wf + 0.5 * wf / sf - 21.43);
    } else {
        r.basis.push("no words or no sentences: counts only, no formula evaluated".into());
    }
    let lw: Vec<String> = ws.iter().map(|x| x.to_lowercase()).collect();
    r.mattr_50 = mattr(&lw, 50);
    if !lw.is_empty() && lw.len() < 50 { r.basis.push(format!("MATTR: {} words < one 50-word window → plain type–token ratio", lw.len())); }
    r
}

/// Deterministic whitespace normalization (ported 2026-11-26 from pipeline 20 `normalize_text`; the model-based CleanChunk stays separate):
/// no-break / en / em spaces → space, zero-width space removed, CRLF / CR → LF, runs of spaces / tabs → one space, every line trimmed, runs of
/// blank lines → ONE blank line (paragraph breaks KEPT: the source's newline rule collapsed every "\n\n" and lost paragraphs — fixed, stated).
pub fn normalize_whitespace(text: &str) -> String {
    let t = text.replace("\r\n", "\n").replace('\r', "\n").replace(['\u{00A0}', '\u{2002}', '\u{2003}'], " ").replace('\u{200B}', "");
    let mut out: Vec<String> = Vec::new(); let mut blank = false;
    for line in t.split('\n') {
        let l = line.split([' ', '\t']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        if l.is_empty() { if !blank && !out.is_empty() { out.push(String::new()); } blank = true; } else { out.push(l); blank = false; }
    }
    while out.last().map_or(false, |l| l.is_empty()) { out.pop(); }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_and_formulas() {
        let r = measure("The cat sat on the mat. It was a sunny day.\n\nThen it slept.");
        assert_eq!((r.sentences, r.words, r.paragraphs), (3, 14, 2));
        assert!(r.flesch_reading_ease.is_some() && r.mattr_50.is_some());
        assert_eq!(syllables("table"), 2); assert_eq!(syllables("make"), 1); assert_eq!(syllables("agree"), 2);
    }
    #[test]
    fn normalize_keeps_paragraphs() { assert_eq!(normalize_whitespace("  a\u{00A0} b\r\n\r\n\r\n c\u{200B}d  \n"), "a b\n\ncd"); }
    #[test]
    fn empty_text_has_no_formula() { let r = measure(""); assert_eq!(r.words, 0); assert!(r.flesch_reading_ease.is_none()); }
    #[test]
    fn mattr_window_matches_naive() {
        let ws: Vec<String> = (0..120).map(|i| format!("w{}", i % 37)).collect();
        let naive: f64 = (0..=ws.len() - 50).map(|i| ws[i..i + 50].iter().collect::<std::collections::HashSet<_>>().len() as f64 / 50.0).sum::<f64>() / (ws.len() - 49) as f64;
        assert!((mattr(&ws, 50).unwrap() - naive).abs() < 1e-12);
    }
}
