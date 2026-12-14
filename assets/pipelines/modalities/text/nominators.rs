//! Pattern NOMINATORS for entities the grammar traversal does not propose: e-mail addresses, web addresses, telephone numbers and dates,
//! with their character positions. A match is only a candidate: a yes/no judgement decides whether it is one.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate { pub kind: &'static str, pub text: String, pub start: usize, pub end: usize }

const MONTH: &str = "(?:January|February|March|April|May|June|July|August|September|October|November|December|Jan|Feb|Mar|Apr|Jun|Jul|Aug|Sept|Sep|Oct|Nov|Dec)";

fn patterns() -> &'static [(&'static str, Regex)] {
    static P: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    P.get_or_init(|| {
        let re = |s: String| Regex::new(&s).expect("fixed pattern");
        vec![
            // the order is the precedence: a later pattern never takes characters an earlier one matched
            ("URL", re(r#"(?i)\b(?:https?://|ftp://|www\.)[^\s<>"'`]+"#.to_string())),
            ("EMAIL", re(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,}\b".to_string())),
            ("DATE", re(format!(r"\b(?:\d{{4}}-\d{{2}}-\d{{2}}|\d{{1,2}}[/.]\d{{1,2}}[/.]\d{{4}}|\d{{1,2}}(?:st|nd|rd|th)?\s+{MONTH}\.?(?:,?\s+\d{{4}})?|{MONTH}\.?\s+\d{{1,2}}(?:st|nd|rd|th)?(?:,?\s+\d{{4}})?|{MONTH}\.?\s+\d{{4}})\b"))),
            // 8–15 digits, grouped by spaces, dots, dashes or brackets (E.164 allows 15)
            ("PHONE", re(r"(?:\+\d{1,3}[ .-]?)?(?:\(\d{1,4}\)[ .-]?)?\b\d{2,5}(?:[ .-]\d{2,5}){1,5}\b|\+\d{8,15}\b".to_string())),
        ]
    })
}

pub fn nominate(text: &str) -> Vec<Candidate> {
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<Candidate> = Vec::new();
    for (kind, re) in patterns() {
        for m in re.find_iter(text) {
            let mut s = m.as_str();
            if *kind == "URL" {   // the sentence's own punctuation is not part of the address
                s = s.trim_end_matches(['.', ',', ';', ':', '!', '?']);
                while s.ends_with(')') && s.matches(')').count() > s.matches('(').count() { s = &s[..s.len() - 1]; }
            }
            if *kind == "PHONE" {
                let digits = s.chars().filter(char::is_ascii_digit).count();
                if !(8..=15).contains(&digits) { continue; }
            }
            let (a, b) = (m.start(), m.start() + s.len());
            if s.is_empty() || taken.iter().any(|&(x, y)| a < y && x < b) { continue; }
            taken.push((a, b));
            out.push(Candidate { kind, text: s.to_string(), start: text[..a].chars().count(), end: text[..b].chars().count() });
        }
    }
    out.sort_by_key(|c| c.start);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_kind_with_positions() {
        let t = "Écrire à jo.doe+x@mail.example.org or see (https://example.org/a_(b)). Call +44 20 7946 0958 on 3 March 2026, 2026-12-14 or March 2026.";
        let c = nominate(t);
        let got: Vec<(&str, &str)> = c.iter().map(|c| (c.kind, c.text.as_str())).collect();
        assert_eq!(got, [("EMAIL", "jo.doe+x@mail.example.org"), ("URL", "https://example.org/a_(b)"), ("PHONE", "+44 20 7946 0958"), ("DATE", "3 March 2026"), ("DATE", "2026-12-14"), ("DATE", "March 2026")]);
        for x in &c { assert_eq!(t.chars().skip(x.start).take(x.end - x.start).collect::<String>(), x.text); }
    }
    #[test]
    fn numbers_that_are_not_phones_or_dates() {
        assert!(nominate("version 1.2.3, pages 10-12, 1500 samples, ratio 3.14159").is_empty());
    }
}
