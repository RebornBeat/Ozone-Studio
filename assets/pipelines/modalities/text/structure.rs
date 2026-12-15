//! LEGACY — COMPARISON ONLY (operator ruling 2026-11-30, docs/GRAPH_PATH_DIVERGENCE_REVIEW_2026-11-30.md §8). This is NOT the text analysis:
//! the text graph is the pipeline's `Analyze` → `CreateGraph`, built through its call sites (text_sentence_list, text_paragraph, text_entities,
//! text_sentence_relationships …). This file is a port of the graph tool's old STATIC extractor; it builds no graph and no host path calls it.
//! It is kept for the recorded legacy comparison (static vs call-site graphs on the same files), then retired under the register's gate.
//! NATIVE DOCUMENT STRUCTURE (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — a faithful PORT of the graph tool's text extractor
//! (`tools/graph-mcp/extractors/text.py`; that file becomes text_legacy.py for comparison) so measurement is native and the extractor only
//! maps. Deterministic, no model: Document > Section (markdown headings, CHAPTER lines, ALL-CAPS heading lines; a short chapter title joins the
//! next non-empty line) > Paragraph (blank-line separated) > Sentence (readability.rs splitter: after . ! ? + whitespace + capital / digit).
//! Per sentence: a discourse CUE at its start (connective lexicon — a RULE, English, listed in `rules`), the first DEFINITION pattern match
//! ("X is a/an/the Y", "refers to", "means", "called", "defined as"; term of <= 5 words), CITATIONS ([n], (Author, 2019), (Author et al.,
//! 2019), doi:, URLs) and ENTITIES (capitalised runs not at the sentence start, with of/the/de/von/van joiners; years 1500–2099). Entity
//! pairs sharing >= 2 sentences become co-occurrences (the extractor's nomination rule). Readability over the whole text (readability.rs).
//! Nothing is capped: every section, paragraph, sentence, entity and pair is returned.
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

const CUES: &[(&str, &[&str])] = &[
    ("Contrasts", &["however", "but", "although", "though", "whereas", "yet", "nevertheless", "on the other hand", "in contrast", "instead"]),
    ("Causes", &["because", "therefore", "thus", "hence", "consequently", "as a result", "so"]),
    ("Elaborates", &["for example", "for instance", "in particular", "specifically", "that is", "in other words"]),
    ("Supports", &["moreover", "furthermore", "in addition", "also", "besides", "similarly", "likewise"]),
    ("Follows", &["first", "second", "third", "then", "next", "finally", "afterwards", "subsequently"]),
    ("Conditions", &["if", "unless", "otherwise", "provided that"]),
];

fn cue(sent: &str) -> Option<(&'static str, &'static str)> {
    let low = sent.to_lowercase(); let low = low.trim_start_matches(|c: char| matches!(c, '"' | '\'' | '(' | '[' | ' '));
    for (rel, cs) in CUES {
        let mut v: Vec<&str> = cs.to_vec(); v.sort_by_key(|c| std::cmp::Reverse(c.len()));
        for c in v { if low.starts_with(&format!("{c} ")) || low.starts_with(&format!("{c},")) { return Some((rel, c)); } }
    }
    None
}

pub fn structure(raw: &str) -> Value {
    let head = Regex::new(r"^\s*(?:#{1,6}\s+.+|CHAPTER\s+[IVXLC\d]+\b.*|Chapter\s+[IVXLC\d]+\b.*|[A-Z][A-Z0-9 ,.'\-:]{3,60})\s*$").unwrap();
    let chap = Regex::new(r"^(CHAPTER|Chapter)\s+[IVXLC\d]+\b").unwrap();
    let defs: Vec<Regex> = [r"\b([A-Z][\w\- ]{1,40}?|[a-z][\w\-]{2,30}) (?:is|are) (?:a|an|the) ([^.;]{3,80})", r"\b([\w\- ]{2,40}?) refers to ([^.;]{3,80})",
        r"\b([\w\- ]{2,40}?) means ([^.;]{3,80})", r"\b([\w\- ]{2,40}?),? (?:also )?called ([^.;,]{2,40})", r"\b([\w\- ]{2,40}?) (?:is|are) defined as ([^.;]{3,80})"]
        .iter().map(|p| Regex::new(p).unwrap()).collect();
    let cits: Vec<Regex> = [r"\[(\d{1,3}(?:[,–\-\s]\s*\d{1,3})*)\]", r"\(([A-Z][A-Za-z\-]+(?: et al\.| and [A-Z][A-Za-z\-]+)?,? (?:19|20)\d\d[a-z]?)\)", r"(?i)\b(doi:\s*10\.\d{4,9}/\S+)", r"(https?://[^\s)>\]]+)"]
        .iter().map(|p| Regex::new(p).unwrap()).collect();
    let ent = Regex::new(r"\b([A-Z][a-z]+(?:\s+(?:of|the|de|von|van)?\s*[A-Z][a-z]+)*)\b").unwrap();
    let year = Regex::new(r"\b(1[5-9]\d\d|20\d\d)\b").unwrap();

    // sections + paragraphs (the extractor's line rules)
    let lines: Vec<&str> = raw.lines().collect();
    let mut secs: Vec<(String, Vec<String>)> = vec![("(start)".to_string(), Vec::new())];
    let mut buf: Vec<String> = Vec::new();
    let flush = |secs: &mut Vec<(String, Vec<String>)>, buf: &mut Vec<String>| { if !buf.is_empty() { if let Some(l) = secs.last_mut() { l.1.push(buf.join(" ")); } buf.clear(); } };
    let mut i = 0;
    while i < lines.len() {
        let ln = lines[i]; let s = ln.trim(); i += 1;
        let is_chapter = chap.is_match(s);
        let looks_head = head.is_match(ln) && s.chars().count() < 80 && (s.starts_with('#') || is_chapter || (s.chars().any(|c| c.is_alphabetic()) && s == s.to_uppercase() && !s.ends_with('.')));
        if looks_head {
            flush(&mut secs, &mut buf);
            let mut title = s.trim_start_matches('#').trim().to_string();
            if is_chapter && title.chars().count() < 14 && i < lines.len() {
                let mut j = i; while j < lines.len() && lines[j].trim().is_empty() { j += 1; }
                if j < lines.len() { let nxt = lines[j].trim(); if !nxt.is_empty() && nxt.chars().count() < 60 && !nxt.ends_with('.') && !head.is_match(lines[j]) { title = format!("{title} {nxt}"); i = j + 1; } }
            }
            secs.push((title, Vec::new()));
        } else if s.is_empty() { flush(&mut secs, &mut buf); } else { buf.push(s.to_string()); }
    }
    flush(&mut secs, &mut buf);
    let secs: Vec<(String, Vec<String>)> = secs.into_iter().filter(|x| !x.1.is_empty()).collect();

    let mut ents: BTreeMap<String, usize> = BTreeMap::new();
    let mut sent_ents: Vec<Vec<String>> = Vec::new();
    let (mut n_sent, mut n_def, mut n_cite, mut n_rel) = (0usize, 0usize, 0usize, 0usize);
    let mut cites_all: BTreeMap<String, usize> = BTreeMap::new();
    let mut out_secs = Vec::new();
    for (title, paras) in &secs {
        let mut out_paras = Vec::new();
        for p in paras {
            let mut out_sents = Vec::new();
            for sent in crate::readability::sentences(p) {
                n_sent += 1;
                let c = cue(sent); if c.is_some() && n_sent > 1 { n_rel += 1; }
                let def = defs.iter().find_map(|rx| rx.captures(sent).filter(|m| m[1].split_whitespace().count() <= 5).map(|m| (m[1].trim().to_string(), m[2].trim().to_string())));
                if def.is_some() { n_def += 1; }
                let mut cs = Vec::new();
                for rx in &cits { for m in rx.captures_iter(sent) { let k = m[1].trim().to_string(); *cites_all.entry(k.clone()).or_insert(0) += 1; cs.push(k); n_cite += 1; } }
                // entities: capitalised runs NOT at the sentence start and not right after a sentence end inside the text (Rust regex has no lookbehind: checked by hand)
                let mut found: Vec<String> = Vec::new();
                for m in ent.find_iter(sent) {
                    if m.start() == 0 { continue; }
                    let before = sent[..m.start()].trim_end();
                    if before.ends_with(['.', '!', '?']) && sent[..m.start()].len() > before.len() { continue; }
                    if m.as_str().chars().count() > 2 && !found.iter().any(|f| f == m.as_str()) { found.push(m.as_str().to_string()); }
                }
                for y in year.find_iter(sent) { if !found.iter().any(|f| f == y.as_str()) { found.push(y.as_str().to_string()); } }
                for e in &found { *ents.entry(e.clone()).or_insert(0) += 1; }
                sent_ents.push(found.clone());
                out_sents.push(json!({"text": sent, "words": crate::readability::words(sent).len(), "cue": c.map(|(r, w)| json!({"relation": r, "connective": w})),
                    "definition": def.map(|(t, d)| json!({"term": t, "definition": d})), "citations": cs, "entities": found}));
            }
            out_paras.push(json!({"text": p, "words": crate::readability::words(p).len(), "sentences": out_sents}));
        }
        out_secs.push(json!({"title": title, "paragraphs": out_paras}));
    }
    let mut co: HashMap<(String, String), usize> = HashMap::new();
    for l in &sent_ents { for a in 0..l.len() { for b in (a + 1)..l.len() { let (x, y) = if l[a] < l[b] { (l[a].clone(), l[b].clone()) } else { (l[b].clone(), l[a].clone()) }; *co.entry((x, y)).or_insert(0) += 1; } } }
    let mut pairs: Vec<Value> = co.into_iter().filter(|(_, n)| *n >= 2).map(|((a, b), n)| json!({"a": a, "b": b, "sentences": n})).collect();
    pairs.sort_by(|x, y| y["sentences"].as_u64().cmp(&x["sentences"].as_u64()));
    json!({
        "sections": out_secs, "entities": ents, "citations": cites_all, "entity_cooccurrence": pairs,
        "counts": {"sections": secs.len(), "sentences": n_sent, "definitions": n_def, "citations": n_cite, "discourse_relations": n_rel, "entities": ents.len()},
        "readability": crate::readability::measure(raw),
        "rules": "cue-phrase connectives (English lexicon); capitalised-run entities + years; definition / citation patterns; co-occurrence pairs sharing >= 2 sentences — RULES, not judgements",
        "not_computed": ["coreference", "argument-unit classification", "true NER classes", "language identification", "summarisation"]
    })
}
