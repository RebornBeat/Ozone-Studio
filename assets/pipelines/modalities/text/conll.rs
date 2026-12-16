//! Native CoNLL-style token / label reader (2026-12-16; EDITED, not compiled): the format WNUT-17 and the Emerging Entities files use: one token per line, `token<TAB>label`, a blank line between
//! sentences, labels in BIO (`B-person`, `I-person`, `O`). Read as the file states them:
//!   * a label field may hold SEVERAL candidate labels separated by commas (the held test file does: `B-corporation,B-person`): all are KEPT, never one picked; a span that starts on a token with more than
//!     one candidate is marked `ambiguous` and left for review (the confetti doctrine),
//!   * an `I-x` that continues nothing starts a span of its own and is counted as an orphan (kept, listed), never dropped,
//!   * a line with no label field keeps its token with no label and is listed as a gap; nothing is refused.
//! Spans are character offsets in the sentence text (tokens joined by one space). The reader is the GOLD side of a calibration: it states what the annotators marked, not what is right (labels are human-made and can be wrong).
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct Sentence { pub tokens: Vec<String>, pub labels: Vec<Vec<String>> }
#[derive(Debug, Clone, PartialEq)]
pub struct Span { pub entity_type: String, pub first_token: usize, pub last_token: usize, pub start: usize, pub end: usize, pub text: String, pub ambiguous: bool, pub orphan_start: bool }
#[derive(Debug, Clone, Default)]
pub struct Corpus { pub sentences: Vec<Sentence>, pub gaps: Vec<String> }

pub fn parse(text: &str) -> Corpus {
    let mut c = Corpus::default();
    let mut cur = Sentence::default();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() { if !cur.tokens.is_empty() { c.sentences.push(std::mem::take(&mut cur)); } continue; }
        let mut parts = line.splitn(2, '\t');
        let tok = parts.next().unwrap_or("").to_string();
        let lab: Vec<String> = match parts.next() { Some(l) if !l.trim().is_empty() => l.trim().split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), _ => { c.gaps.push(format!("line {}: token {:?} has no label field: kept unlabelled", i + 1, tok)); Vec::new() } };
        cur.tokens.push(tok); cur.labels.push(lab);
    }
    if !cur.tokens.is_empty() { c.sentences.push(cur); }
    c
}

impl Sentence {
    pub fn text(&self) -> String { self.tokens.join(" ") }
    fn offsets(&self) -> Vec<(usize, usize)> { let mut o = Vec::new(); let mut p = 0usize; for t in &self.tokens { let n = t.chars().count(); o.push((p, p + n)); p += n + 1; } o }
    /// every span of every entity type present (a token with several candidate labels takes part in each type's scan)
    pub fn spans(&self) -> Vec<Span> {
        let types: BTreeSet<String> = self.labels.iter().flatten().filter_map(|l| l.split_once('-').map(|(_, t)| t.to_string())).collect();
        let off = self.offsets(); let text: Vec<char> = self.text().chars().collect();
        let mut out = Vec::new();
        for t in &types {
            let (b, i) = (format!("B-{t}"), format!("I-{t}"));
            let mut open: Option<(usize, bool, bool)> = None; // first token, ambiguous, orphan
            for k in 0..=self.tokens.len() {
                let has_b = k < self.tokens.len() && self.labels[k].contains(&b);
                let has_i = k < self.tokens.len() && self.labels[k].contains(&i);
                if open.is_some() && has_i && !has_b { continue; }
                if let Some((first, amb, orph)) = open.take() {
                    let (s, e) = (off[first].0, off[k - 1].1);
                    out.push(Span { entity_type: t.clone(), first_token: first, last_token: k - 1, start: s, end: e, text: text[s..e].iter().collect(), ambiguous: amb, orphan_start: orph });
                }
                if has_b || has_i { open = Some((k, self.labels[k].len() > 1, !has_b)); }
            }
        }
        out.sort_by_key(|s| (s.first_token, s.entity_type.clone()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: &str = "/home/rebornbeat/ozone-data/real/formats/text";
    #[test] fn a_bio_sentence_gives_its_spans_with_character_offsets() {
        let c = parse("Barack\tB-person\nObama\tI-person\nvisited\tO\nParis\tB-location\n.\tO\n\nNo\tO\n");
        assert_eq!(c.sentences.len(), 2); let sp = c.sentences[0].spans();
        assert_eq!(sp.len(), 2); assert_eq!((sp[0].entity_type.as_str(), sp[0].text.as_str(), sp[0].start, sp[0].end), ("person", "Barack Obama", 0, 12)); assert_eq!((sp[1].text.as_str(), sp[1].start), ("Paris", 21));
    }
    #[test] fn several_candidate_labels_are_kept_and_the_span_is_marked_ambiguous() {
        let c = parse("Apple\tB-corporation,B-product\nrocks\tO\n"); let sp = c.sentences[0].spans();
        assert_eq!(sp.len(), 2); assert!(sp.iter().all(|s| s.ambiguous)); assert_eq!(c.sentences[0].labels[0].len(), 2);
    }
    #[test] fn an_orphan_inside_label_starts_a_span_and_is_flagged_not_dropped() { let sp = parse("York\tI-location\n").sentences[0].spans(); assert_eq!(sp.len(), 1); assert!(sp[0].orphan_start); }
    #[test] fn a_token_with_no_label_is_kept_and_listed_never_refused() { let c = parse("word\n"); assert_eq!(c.sentences[0].tokens, vec!["word".to_string()]); assert_eq!(c.gaps.len(), 1); }
    // expected counts computed independently (a separate script over the same files): sentences, tokens and B-spans
    #[test] fn the_held_wnut17_training_file_has_the_independently_counted_totals() {
        let p = format!("{D}/wnut17train.conll"); let Ok(t) = std::fs::read_to_string(&p) else { return };
        let c = parse(&t); assert_eq!(c.sentences.len(), 3394); assert_eq!(c.sentences.iter().map(|s| s.tokens.len()).sum::<usize>(), 62730); assert!(c.gaps.is_empty());
        assert_eq!(c.sentences.iter().flat_map(|s| s.spans()).count(), 1975);
    }
    #[test] fn the_held_dev_file_and_the_multilabel_test_file() {
        let Ok(t) = std::fs::read_to_string(format!("{D}/emerging.dev.conll")) else { return }; let c = parse(&t);
        assert_eq!((c.sentences.len(), c.sentences.iter().flat_map(|s| s.spans()).count()), (1009, 836));
        let Ok(t) = std::fs::read_to_string(format!("{D}/emerging.test.conll")) else { return }; let c = parse(&t);
        assert_eq!((c.sentences.len(), c.sentences.iter().map(|s| s.tokens.len()).sum::<usize>()), (1287, 23394));
        assert!(c.sentences.iter().flat_map(|s| s.spans()).any(|s| s.ambiguous), "the test file carries multi-label tokens");
    }
}
