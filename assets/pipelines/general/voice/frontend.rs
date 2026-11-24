//! THE VOICE BOX'S TEXT FRONT-END (operator 2026-11-17: "how would it work without a front-end? the pronunciation lexicon, stress, phrasing …").
//!
//! Without a front-end the Voice Box cannot know HOW a word is said, WHICH syllable is stressed, or WHERE a phrase breathes — letters are not sounds. This module is
//! the linguistic half of the Intent Interpreter (guide §3): text → prosodic phrases of words → phonemes with lexical stress. The acoustic half (`avb.rs::plan`)
//! turns that into VOICE_STATE(t).
//!
//! WHAT IT DOES
//!   1. NORMALISE: numbers (integers, decimals, years, ordinals, percent, currency) and common abbreviations become words.
//!   2. PRONOUNCE: through the host's NATIVE Lexicon (graphed linguistic data of the text modality — `src/lexicon.rs`; ARPAbet with lexical stress 0/1/2 and a word class
//!      function/content, per language). The front-end embeds NO dictionary. Words the Lexicon does not know fall to a letter-to-sound fallback (approximate, flagged `oov`,
//!      and recorded by the host as a new capture).
//!   3. PHRASE: prosodic phrases split at punctuation; each word is classed FUNCTION (closed class → reduced, unaccented) or CONTENT; each phrase's content words get
//!      pitch accents on their primary-stressed syllable and the LAST content word carries the nuclear accent; phrase ends are typed (statement / question / continuation).
//!
//! WHAT IT DOES NOT YET DO (honest): syntactic phrasing from the sentence's grammar (the text modality already extracts subject/verb/object/modifiers and discourse
//! relations — feeding those as phrase/focus hints is the cross-modal next step, see `Hints`), homograph disambiguation (the first dictionary pronunciation is used),
//! compound-word splitting, non-English text.

use std::collections::HashMap;

/// One phoneme: ARPAbet symbol without the stress digit, and the lexical stress (0 none, 1 primary, 2 secondary; 0 for consonants).
#[derive(Debug, Clone, PartialEq)]
pub struct Ph {
    pub sym: String,
    pub stress: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub phones: Vec<Ph>,
    /// content word (accentable) vs function word (reduced)
    pub content: bool,
    /// 0 none, 1 pitch accent, 2 nuclear accent (the last content word of a phrase)
    pub accent: u8,
    /// true when the pronunciation came from the letter-to-sound fallback, not the lexicon
    pub oov: bool,
    /// a cross-modal hint marked this word as the focus of its phrase (it takes the nuclear accent)
    pub focus: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhraseEnd {
    Statement,
    Question,
    Continuation,
    Exclamation,
    /// no closing punctuation
    Open,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub words: Vec<Word>,
    pub end: PhraseEnd,
    /// pause after the phrase, ms at rate 1.0
    pub pause_ms: f32,
}

/// Optional structure hints from other modalities (the text modality's grammar graph, the response graph): word indexes (within the whole utterance) that carry
/// FOCUS, and extra phrase boundaries after those word indexes. Reserved for the cross-modal step; empty hints change nothing.
#[derive(Debug, Clone, Default)]
pub struct Hints {
    pub focus_words: Vec<usize>,
    pub boundaries_after: Vec<usize>,
}

/// One resolved word as the host's native Lexicon returns it: phones (ARPAbet with stress digits, space separated) and the word class (`function`/`content`).
#[derive(Debug, Clone)]
pub struct DictEntry {
    pub phones: String,
    pub function: bool,
}

/// word (lower-case) → entry. Supplied by the CALLER (the host's graphed Lexicon via `/lexicon/resolve`; tests supply their own). The front-end embeds NO
/// dictionary: a word missing from it falls to the letter-to-sound fallback and is flagged `oov`.
pub type Dict = HashMap<String, DictEntry>;

fn parse_phones(s: &str) -> Vec<Ph> {
    s.split_whitespace()
        .map(|p| {
            let (sym, stress) = match p.chars().last() {
                Some(c) if c.is_ascii_digit() => (&p[..p.len() - 1], c.to_digit(10).unwrap_or(0) as u8),
                // IPA stress marks lead the token: ˈ primary (1), ˌ secondary (2) — the Lexicons of the other languages mark stress this way
                _ if p.starts_with('ˈ') => (&p['ˈ'.len_utf8()..], 1),
                _ if p.starts_with('ˌ') => (&p['ˌ'.len_utf8()..], 2),
                _ => (p, 0),
            };
            Ph { sym: sym.to_string(), stress }
        })
        .collect()
}

/// The words (normalised, lower-case, in reading order, de-duplicated) a caller must resolve through the Lexicon before [`analyze`].
pub fn normalized_words(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        for w in expand_token(tok) {
            if seen.insert(w.clone()) {
                out.push(w);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// normalisation
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn below_thousand(n: u64, out: &mut Vec<String>) {
    if n >= 100 {
        out.push(ONES[(n / 100) as usize].to_string());
        out.push("hundred".to_string());
    }
    let r = n % 100;
    if r == 0 {
        return;
    }
    if r < 20 {
        out.push(ONES[r as usize].to_string());
    } else {
        out.push(TENS[(r / 10) as usize].to_string());
        if r % 10 != 0 {
            out.push(ONES[(r % 10) as usize].to_string());
        }
    }
}

/// An integer as English words (0 .. 999 999 999 999).
pub fn number_words(n: u64) -> Vec<String> {
    if n == 0 {
        return vec!["zero".to_string()];
    }
    let mut out = Vec::new();
    for (div, name) in [(1_000_000_000u64, "billion"), (1_000_000, "million"), (1_000, "thousand")] {
        if n >= div {
            below_thousand((n / div) % 1000, &mut out);
            out.push(name.to_string());
        }
    }
    let r = n % 1000;
    if r > 0 {
        below_thousand(r, &mut out);
    }
    out
}

fn ordinal_word(w: &str) -> String {
    match w {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        w if w.ends_with('y') => format!("{}ieth", &w[..w.len() - 1]),
        w => format!("{w}th"),
    }
}

/// Expand one raw token (no spaces) into zero or more spoken words.
fn expand_token(tok: &str) -> Vec<String> {
    let t = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '$' && c != '%' && c != '.' && c != '\'' && c != '-');
    if t.is_empty() {
        return Vec::new();
    }
    let lower = t.to_lowercase();
    let abbr = match lower.trim_end_matches('.') {
        "dr" => Some("doctor"),
        "mr" => Some("mister"),
        "mrs" => Some("missus"),
        "ms" => Some("miz"),
        "vs" => Some("versus"),
        "etc" => Some("et cetera"),
        "e.g" => Some("for example"),
        "i.e" => Some("that is"),
        "approx" => Some("approximately"),
        _ => None,
    };
    if let Some(a) = abbr {
        return a.split(' ').map(String::from).collect();
    }
    // currency / percent / numbers
    let (neg, body) = match lower.strip_prefix('-') {
        Some(r) if r.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) => (true, r.to_string()),
        _ => (false, lower.clone()),
    };
    let currency = body.starts_with('$');
    let body = body.trim_start_matches('$').to_string();
    let percent = body.ends_with('%');
    let body = body.trim_end_matches('%').trim_end_matches('.').to_string();
    for suffix in ["st", "nd", "rd", "th"] {
        if let Some(num) = body.strip_suffix(suffix) {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = num.parse::<u64>() {
                    let mut w = number_words(n);
                    if let Some(last) = w.pop() {
                        w.push(ordinal_word(&last));
                    }
                    return w;
                }
            }
        }
    }
    if !body.is_empty() && body.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') && body.chars().any(|c| c.is_ascii_digit()) {
        let clean: String = body.chars().filter(|c| *c != ',').collect();
        let mut out: Vec<String> = Vec::new();
        if neg {
            out.push("minus".to_string());
        }
        let (int_part, frac) = match clean.split_once('.') {
            Some((i, f)) => (i.to_string(), Some(f.to_string())),
            None => (clean.clone(), None),
        };
        if let Ok(n) = int_part.parse::<u64>() {
            // a plain 4-digit number 1100..2099 with no currency/percent/decimals is read as a year: "twenty twenty six"
            if frac.is_none() && !currency && !percent && int_part.len() == 4 && (1100..=2099).contains(&n) && n % 100 != 0 {
                number_words(n / 100).into_iter().for_each(|w| out.push(w));
                let r = n % 100;
                if r < 10 {
                    out.push("oh".to_string());
                }
                number_words(r).into_iter().for_each(|w| out.push(w));
            } else {
                out.extend(number_words(n));
            }
            if let Some(f) = frac {
                out.push("point".to_string());
                for d in f.chars().filter(|c| c.is_ascii_digit()) {
                    out.push(ONES[d.to_digit(10).unwrap_or(0) as usize].to_string());
                }
            }
            if currency {
                out.push(if n == 1 { "dollar".to_string() } else { "dollars".to_string() });
            }
            if percent {
                out.push("percent".to_string());
            }
            return out;
        }
    }
    // words, hyphenated words are split; underscores and dots inside identifiers split into words
    let pieces: Vec<String> = lower
        .split(|c: char| c == '-' || c == '_' || c == '.' || c == '/')
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if pieces.len() > 1 {
        // a hyphenated / dotted token: each piece is expanded on its own (dates like 2026-11-15 become words, not three unknown "words")
        return pieces.iter().flat_map(|p| if p.chars().any(|c| c.is_ascii_digit()) { expand_token(p) } else { vec![p.clone()] }).collect();
    }
    pieces
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// out-of-vocabulary fallback: letters → ARPAbet (approximate)
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

fn oov_phones(w: &str) -> Vec<Ph> {
    let c: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
    let mut out: Vec<Ph> = Vec::new();
    let mut i = 0;
    let at = |k: usize| c.get(k).copied().unwrap_or('\0');
    let mut first_vowel = true;
    let mut push = |out: &mut Vec<Ph>, sym: &str, vowel: bool| {
        let stress = if vowel {
            let s = if first_vowel { 1 } else { 0 };
            first_vowel = false;
            s
        } else {
            0
        };
        out.push(Ph { sym: sym.to_string(), stress });
    };
    while i < c.len() {
        let (a, b) = (c[i], at(i + 1));
        match (a, b) {
            ('t', 'h') => { push(&mut out, "TH", false); i += 2; continue; }
            ('s', 'h') => { push(&mut out, "SH", false); i += 2; continue; }
            ('c', 'h') => { push(&mut out, "CH", false); i += 2; continue; }
            ('n', 'g') => { push(&mut out, "NG", false); i += 2; continue; }
            ('p', 'h') => { push(&mut out, "F", false); i += 2; continue; }
            ('q', 'u') => { push(&mut out, "K", false); push(&mut out, "W", false); i += 2; continue; }
            ('e', 'e') | ('e', 'a') => { push(&mut out, "IY", true); i += 2; continue; }
            ('o', 'o') => { push(&mut out, "UW", true); i += 2; continue; }
            ('o', 'u') | ('o', 'w') => { push(&mut out, "AW", true); i += 2; continue; }
            ('a', 'i') | ('a', 'y') => { push(&mut out, "EY", true); i += 2; continue; }
            ('o', 'i') | ('o', 'y') => { push(&mut out, "OY", true); i += 2; continue; }
            (x, y) if x == y && !"aeiou".contains(x) => { i += 1; continue; }
            _ => {}
        }
        match a {
            'a' => push(&mut out, "AE", true),
            'e' => {
                if !(i + 1 == c.len() && c.len() > 2) {
                    push(&mut out, "EH", true)
                }
            }
            'i' => push(&mut out, "IH", true),
            'o' => push(&mut out, "AA", true),
            'u' => push(&mut out, "AH", true),
            'y' if i == 0 => push(&mut out, "Y", false),
            'y' => push(&mut out, "IH", true),
            'w' => push(&mut out, "W", false),
            'l' => push(&mut out, "L", false),
            'r' => push(&mut out, "R", false),
            'm' => push(&mut out, "M", false),
            'n' => push(&mut out, "N", false),
            'v' => push(&mut out, "V", false),
            'z' => push(&mut out, "Z", false),
            'j' => push(&mut out, "JH", false),
            'g' => push(&mut out, if matches!(b, 'e' | 'i' | 'y') { "JH" } else { "G" }, false),
            'b' => push(&mut out, "B", false),
            'd' => push(&mut out, "D", false),
            'p' => push(&mut out, "P", false),
            't' => push(&mut out, "T", false),
            'k' => push(&mut out, "K", false),
            'c' => {
                if matches!(b, 'e' | 'i' | 'y') {
                    push(&mut out, "S", false)
                } else {
                    push(&mut out, "K", false)
                }
            }
            'q' => push(&mut out, "K", false),
            'x' => {
                push(&mut out, "K", false);
                push(&mut out, "S", false);
            }
            'f' => push(&mut out, "F", false),
            's' => push(&mut out, "S", false),
            'h' => push(&mut out, "HH", false),
            _ => {}
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// function words and phrasing
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// A reduced pronunciation for an unaccented FUNCTION word (class from the Lexicon): lexical stress is dropped, and a short full vowel in a monosyllable becomes a
/// schwa (long vowels and diphthongs stay). Rule on PHONES, not a word list.
fn reduce(phones: &mut [Ph]) {
    let vowels = phones.iter().filter(|p| matches!(p.sym.as_str(), "AH" | "AE" | "EH" | "IH" | "IY" | "UW" | "UH" | "AA" | "AO" | "ER" | "OW" | "EY" | "AY" | "AW" | "OY")).count();
    for p in phones.iter_mut() {
        p.stress = 0;
    }
    if vowels == 1 {
        if let Some(v) = phones.iter_mut().find(|p| matches!(p.sym.as_str(), "AE" | "EH" | "IH" | "UH" | "AA" | "AO")) {
            v.sym = "AH".to_string();
        }
    }
}

/// ARPAbet for the NAME of a letter (used to spell acronyms).
fn letter_name(c: char) -> &'static str {
    match c.to_ascii_lowercase() {
        'a' => "EY", 'b' => "B IY", 'c' => "S IY", 'd' => "D IY", 'e' => "IY", 'f' => "EH F", 'g' => "JH IY", 'h' => "EY CH", 'i' => "AY", 'j' => "JH EY", 'k' => "K EY",
        'l' => "EH L", 'm' => "EH M", 'n' => "EH N", 'o' => "OW", 'p' => "P IY", 'q' => "K Y UW", 'r' => "AA R", 's' => "EH S", 't' => "T IY", 'u' => "Y UW", 'v' => "V IY",
        'w' => "D AH B AH L Y UW", 'x' => "EH K S", 'y' => "W AY", 'z' => "Z IY", _ => "",
    }
}

/// An acronym is SPELLED: each letter by name, the last letter carrying the primary stress.
fn spell_phones(w: &str) -> Vec<Ph> {
    let letters: Vec<char> = w.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let mut out = Vec::new();
    for (i, c) in letters.iter().enumerate() {
        let last = i + 1 == letters.len();
        let mut first_vowel_done = false;
        for sym in letter_name(*c).split_whitespace() {
            let vowel = matches!(sym, "IY" | "IH" | "EH" | "AE" | "AA" | "AO" | "UH" | "UW" | "AH" | "ER" | "EY" | "AY" | "AW" | "OW" | "OY");
            let stress = if vowel && !first_vowel_done { if last { 1 } else { 2 } } else { 0 };
            if vowel {
                first_vowel_done = true;
            }
            out.push(Ph { sym: sym.to_string(), stress });
        }
    }
    out
}

fn has_vowel_letter(w: &str) -> bool {
    w.chars().any(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y'))
}

fn make_word(raw: &str, dict: &Dict) -> Word {
    make_word_ex(raw, dict, false)
}

fn make_word_ex(raw: &str, dict: &Dict, acronym: bool) -> Word {
    let lw = raw.to_lowercase();
    let (mut phones, oov, func) = match dict.get(&lw) {
        Some(e) => (parse_phones(&e.phones), false, e.function),
        // not in the Lexicon: an ALL-CAPS token or a vowel-less one (amt, mcp) is an acronym and is spelled; anything else uses the letter-to-sound fallback
        None if acronym || (!has_vowel_letter(&lw) && lw.chars().all(|c| c.is_ascii_alphabetic()) && lw.len() >= 2) => (spell_phones(&lw), true, false),
        None => (oov_phones(&lw), true, false),
    };
    if func {
        reduce(&mut phones);
    }
    Word { text: lw, phones, content: !func, accent: 0, oov, focus: false }
}

/// Text → prosodic phrases of words with phonemes, stress, accents and typed phrase ends. `hints` (cross-modal structure) may force extra boundaries / focus.
pub fn analyze(text: &str, hints: &Hints, dict: &Dict) -> Vec<Phrase> {
    let mut phrases: Vec<Phrase> = Vec::new();
    let mut cur: Vec<Word> = Vec::new();
    let mut word_index = 0usize;
    let mut flush = |cur: &mut Vec<Word>, end: PhraseEnd, phrases: &mut Vec<Phrase>| {
        if cur.is_empty() {
            return;
        }
        // accents: every content word's primary stress; the last content word is the nuclear accent
        // a FOCUS hint (cross-modal structure) takes the nuclear accent; otherwise the last content word does
        let nuclear = cur.iter().rposition(|w| w.focus).or_else(|| cur.iter().rposition(|w| w.content));
        for (i, w) in cur.iter_mut().enumerate() {
            if w.content || w.focus {
                w.accent = if Some(i) == nuclear { 2 } else { 1 };
            }
        }
        let pause_ms = match end {
            PhraseEnd::Statement | PhraseEnd::Question | PhraseEnd::Exclamation => 320.0,
            PhraseEnd::Continuation => 170.0,
            PhraseEnd::Open => 0.0,
        };
        phrases.push(Phrase { words: std::mem::take(cur), end, pause_ms });
    };
    let mut buf = String::new();
    let mut tokens: Vec<(String, Option<char>)> = Vec::new(); // (word chars, punctuation that follows)
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !buf.is_empty() {
                tokens.push((std::mem::take(&mut buf), None));
            }
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        tokens.push((buf, None));
    }
    for (tok, _) in tokens {
        // trailing sentence/clause punctuation ends a phrase after this token's words
        let trailing = tok.chars().rev().find(|c| !c.is_alphanumeric() && *c != '%' && *c != '\'' && *c != '"' && *c != ')' && *c != ']');
        let ends_with_punct = tok.chars().last().map(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '—' | '–')).unwrap_or(false);
        // a '.' inside a number or identifier is not a sentence end; only a final '.' counts (and not for single-letter/abbreviation tokens)
        let end = if ends_with_punct {
            match trailing {
                Some('?') => Some(PhraseEnd::Question),
                Some('!') => Some(PhraseEnd::Exclamation),
                Some('.') => {
                    let core = tok.trim_end_matches('.').to_lowercase();
                    if matches!(core.as_str(), "dr" | "mr" | "mrs" | "ms" | "vs" | "etc" | "e.g" | "i.e") { None } else { Some(PhraseEnd::Statement) }
                }
                Some(',') | Some(';') | Some(':') | Some('—') | Some('–') => Some(PhraseEnd::Continuation),
                _ => None,
            }
        } else {
            None
        };
        let acro = tok.trim_matches(|c: char| !c.is_alphanumeric()).len() >= 2 && tok.trim_matches(|c: char| !c.is_alphanumeric()).chars().all(|c| c.is_ascii_uppercase());
        for w in expand_token(&tok) {
            let mut word = make_word_ex(&w, dict, acro);
            if hints.focus_words.contains(&word_index) {
                word.focus = true;
            }
            cur.push(word);
            if hints.boundaries_after.contains(&word_index) {
                flush(&mut cur, PhraseEnd::Continuation, &mut phrases);
            }
            word_index += 1;
        }
        if let Some(e) = end {
            flush(&mut cur, e, &mut phrases);
        }
    }
    flush(&mut cur, PhraseEnd::Open, &mut phrases);
    phrases
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(entries: &[(&str, &str, bool)]) -> Dict {
        entries.iter().map(|(w, p, f)| (w.to_string(), DictEntry { phones: p.to_string(), function: *f })).collect()
    }

    fn syms(w: &Word) -> String {
        w.phones.iter().map(|p| if p.stress > 0 { format!("{}{}", p.sym, p.stress) } else { p.sym.clone() }).collect::<Vec<_>>().join(" ")
    }

    fn sample() -> Dict {
        dict(&[("hello", "HH AH0 L OW1", false), ("the", "DH AH0", true), ("cat", "K AE1 T", false), ("i", "AY1", true), ("am", "AE1 M", true), ("noticing", "N OW1 T AH0 S IH0 NG", false), ("same", "S EY1 M", false), ("signal", "S IH1 G N AH0 L", false), ("again", "AH0 G EH1 N", false), ("and", "AE1 N D", true), ("it", "IH1 T", true), ("has", "HH AE1 Z", true), ("not", "N AA1 T", true), ("settled", "S EH1 T AH0 L D", false), ("why", "W AY1", false)])
    }

    #[test]
    fn dictionary_phonemes_keep_their_lexical_stress() {
        let ph = analyze("hello", &Hints::default(), &sample());
        assert_eq!(syms(&ph[0].words[0]), "HH AH L OW1");
        assert!(!ph[0].words[0].oov);
    }

    #[test]
    fn numbers_years_ordinals_and_abbreviations_become_words() {
        assert_eq!(number_words(42).join(" "), "forty two");
        assert_eq!(number_words(1_234_567).join(" "), "one million two hundred thirty four thousand five hundred sixty seven");
        let t = |s: &str| analyze(s, &Hints::default(), &Dict::new()).iter().flat_map(|p| p.words.iter().map(|w| w.text.clone())).collect::<Vec<_>>().join(" ");
        assert_eq!(t("in 2026"), "in twenty twenty six");
        assert_eq!(t("3rd"), "third");
        assert_eq!(t("50%"), "fifty percent");
        assert_eq!(t("$5"), "five dollars");
        assert_eq!(t("Dr. Smith"), "doctor smith");
        assert_eq!(t("3.5"), "three point five");
        assert_eq!(normalized_words("in 2026 in"), vec!["in", "twenty", "twenty", "six"].into_iter().map(String::from).collect::<Vec<_>>().into_iter().fold(Vec::new(), |mut v: Vec<String>, w| { if !v.contains(&w) { v.push(w) } v }), "unique, normalised, reading order");
    }

    #[test]
    fn phrases_split_at_punctuation_with_typed_ends_and_a_nuclear_accent() {
        let p = analyze("I am noticing the same signal again, and it has not settled. Why?", &Hints::default(), &sample());
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].end, PhraseEnd::Continuation);
        assert_eq!(p[1].end, PhraseEnd::Statement);
        assert_eq!(p[2].end, PhraseEnd::Question);
        let last = p[0].words.iter().rev().find(|w| w.content).unwrap();
        assert_eq!(last.text, "again");
        assert_eq!(last.accent, 2);
        assert!(p[0].words.iter().filter(|w| !w.content).all(|w| w.accent == 0));
        assert_eq!(p[0].words.iter().filter(|w| w.accent == 2).count(), 1);
    }

    #[test]
    fn function_words_come_from_the_lexicon_class_and_are_reduced() {
        let p = analyze("the cat", &Hints::default(), &sample());
        let the = &p[0].words[0];
        assert!(!the.content && the.phones.iter().all(|x| x.stress == 0));
        let am = analyze("am", &Hints::default(), &sample());
        assert_eq!(am[0].words[0].phones.iter().find(|x| x.sym == "AH").is_some(), true, "a short vowel in a function monosyllable becomes a schwa");
        // with NO dictionary every word is content and OOV — the front-end invents no word list
        let none = analyze("the cat", &Hints::default(), &Dict::new());
        assert!(none[0].words.iter().all(|w| w.content && w.oov && !w.phones.is_empty()));
    }

    #[test]
    fn hints_force_boundaries_and_focus() {
        let h = Hints { focus_words: vec![1], boundaries_after: vec![0] };
        let p = analyze("quiet voice here", &h, &Dict::new());
        assert_eq!(p.len(), 2, "a boundary after word 0");
        assert!(p[1].words[0].accent == 2, "the focused word carries the nuclear accent");
    }

    #[test]
    fn dates_are_spoken_as_numbers_and_acronyms_are_spelled() {
        assert_eq!(normalized_words("2026-11-15").join(" "), "twenty six eleven fifteen", "the lookup list is unique, in reading order");
        let spoken = analyze("2026-11-15", &Hints::default(), &Dict::new()).iter().flat_map(|p| p.words.iter().map(|w| w.text.clone())).collect::<Vec<_>>().join(" ");
        assert_eq!(spoken, "twenty twenty six eleven fifteen", "the spoken sequence is complete");
        let p = analyze("the AMT and mcp", &Hints::default(), &dict(&[("the", "DH AH0", true), ("and", "AE1 N D", true)]));
        let amt = p[0].words.iter().find(|w| w.text == "amt").unwrap();
        assert_eq!(amt.phones.iter().filter(|x| x.stress > 0).count(), 3, "three spelled letters, each with a vowel");
        assert_eq!(amt.phones.last().map(|x| x.sym.as_str()), Some("IY"), "A-M-T ends on the name of T");
        let mcp = p[0].words.iter().find(|w| w.text == "mcp").unwrap();
        assert!(mcp.oov && mcp.phones.len() >= 6, "a vowel-less word is spelled too");
    }
}
