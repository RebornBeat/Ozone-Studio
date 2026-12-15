//! A1–A3 NATIVE SPEECH RECOGNITION (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). What Whisper does (audio → words with times), built from what Ozone
//! already holds on the graph: the OWN ALIGNER's acoustic model (per-phone Gaussians over 13 mel-cepstra, tied left-to-right sub-states, durations — `align.rs`), the
//! LEXICON as the pronunciation dictionary (every alternate pronunciation kept), and a word BIGRAM language model counted from the graph's transcripts (word
//! `Precedes` edges / transcript order — built by tools/voicebox-presentation/build_graph_lm.py). Decoder: frame-synchronous Viterbi token passing over a Lexicon
//! PREFIX TREE (shared phone prefixes share states), optional SIL between words, LM applied at word ends, beam pruning.
//! HONEST LIMITS (stated, not hidden): context-independent phone models (the SPSS context trees are the next acoustic model — same interface); bigram LM with
//! interpolated absolute discounting (d = 0.75, a published smoothing method, not tuned here); words outside the Lexicon cannot be recognised (they are REPORTED as the
//! recogniser's vocabulary gap by the evaluation, never guessed letter-by-letter). The beam and LM weight are SEARCH settings returned with every result (with the number of
//! tokens pruned), not data caps. No confidence scores: the output is the best path; evaluation is yes/no per word against a reference.
use std::collections::HashMap;
use super::align;

/// Word bigram LM with interpolated absolute discounting: P(w|v) = max(c(v,w) − d, 0)/c(v) + d·N1+(v·)/c(v) · P(w); P(w) = (c(w) + 1)/(N + V) (add-one unigram floor so every Lexicon word is reachable).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Lm { pub unigram: HashMap<String, u64>, pub bigram: HashMap<String, HashMap<String, u64>>, pub total: u64, #[serde(default)] pub source: String }
impl Lm {
    pub fn logp(&self, prev: Option<&str>, w: &str, vocab: usize) -> f64 {
        let d = 0.75;
        let pu = (*self.unigram.get(w).unwrap_or(&0) as f64 + 1.0) / (self.total as f64 + vocab.max(1) as f64);
        let Some(v) = prev else { return pu.ln() };
        let Some(row) = self.bigram.get(v) else { return pu.ln() };
        let cv: u64 = row.values().sum(); if cv == 0 { return pu.ln(); }
        let cvw = *row.get(w).unwrap_or(&0) as f64;
        let p = (cvw - d).max(0.0) / cv as f64 + d * row.len() as f64 / cv as f64 * pu;
        p.max(1e-300).ln()
    }
}

struct Node { phone: String, children: Vec<usize>, words: Vec<String> }
/// Prefix tree over every pronunciation of every Lexicon word (alternates included).
fn build_tree(lex: &HashMap<String, Vec<Vec<String>>>) -> Vec<Node> {
    let mut t = vec![Node { phone: String::new(), children: vec![], words: vec![] }];
    for (w, prons) in lex { for pr in prons {
        if pr.is_empty() { continue; }
        let mut cur = 0usize;
        for ph in pr {
            let nx = t[cur].children.iter().copied().find(|&c| t[c].phone == *ph);
            cur = match nx { Some(c) => c, None => { t.push(Node { phone: ph.clone(), children: vec![], words: vec![] }); let id = t.len() - 1; t[cur].children.push(id); id } };
        }
        if !t[cur].words.contains(w) { t[cur].words.push(w.clone()); }
    } }
    t
}

#[derive(Clone)]
struct Tok { score: f64, node: usize, sub: usize, prev_word: Option<usize>, hist: usize, phone_start: usize }
#[derive(Clone)]
struct Hist { word: String, start: usize, end: usize, prev: Option<usize>, phones: Vec<(String, usize, usize)> }

#[derive(Debug, Clone, serde::Serialize)]
pub struct RecWord { pub word: String, pub start_ms: f64, pub end_ms: f64, pub phones: Vec<(String, f64, f64)> }
#[derive(Debug, Clone, serde::Serialize)]
pub struct RecResult { pub words: Vec<RecWord>, pub text: String, pub frames: usize, /// A6: the best path's total log-likelihood per frame (a MEASURED quantity — acoustic + weighted LM — used to compare languages' models on the same audio; not a confidence)
    pub path_loglik_per_frame: f64, pub beam: f64, pub lm_weight: f64, pub word_penalty: f64, pub tokens_pruned: u64, pub vocabulary: usize, pub note: String }

/// Decode one utterance. `frames` = align::mfcc_frames output; `model` = the aligner's phone model (must contain SIL and every phone used by the Lexicon entries that are kept).
pub fn decode(frames: &[[f64; align::DIM]], model: &align::Model, lex: &HashMap<String, Vec<Vec<String>>>, lm: &Lm, beam: f64, lm_weight: f64, word_penalty: f64) -> Result<RecResult, String> {
    let sil = model.phones.get("SIL").ok_or("the acoustic model has no SIL phone")?;
    // keep only pronunciations whose phones the model knows (the rest are reported, not guessed)
    let mut kept: HashMap<String, Vec<Vec<String>>> = HashMap::new(); let mut dropped_prons = 0usize;
    for (w, ps) in lex { for p in ps { if p.iter().all(|x| model.phones.contains_key(x)) { kept.entry(w.clone()).or_default().push(p.clone()); } else { dropped_prons += 1; } } }
    if kept.is_empty() { return Err("no Lexicon pronunciation uses only phones the acoustic model knows".into()); }
    let tree = build_tree(&kept); let vocab = kept.len();
    let words_idx: Vec<String> = { let mut v: Vec<String> = kept.keys().cloned().collect(); v.sort(); v };
    let widx: HashMap<&str, usize> = words_idx.iter().enumerate().map(|(i, w)| (w.as_str(), i)).collect();
    let trans = |p: &align::PhoneModel, ph: &str| { let d = (p.dur_frames / align::states_of(ph) as f64).max(1.05); ((1.0 - 1.0 / d).ln(), (1.0 / d).ln()) };
    let mut hists: Vec<Hist> = Vec::new(); let mut pruned: u64 = 0;
    // token at the tree root's children = entering a word; node 0 = "between words" (SIL loop) state
    let mut toks: Vec<Tok> = vec![Tok { score: 0.0, node: 0, sub: 0, prev_word: None, hist: usize::MAX, phone_start: 0 }];
    let mut phone_trace: HashMap<(usize, usize, Option<usize>), Vec<(String, usize, usize)>> = HashMap::new();
    for (t, f) in frames.iter().enumerate() {
        // Viterbi recombination: one token per (tree node, sub-state, previous word) — the bigram context — keeping the best history
        let mut next: HashMap<(usize, usize, Option<usize>), (Tok, Vec<(String, usize, usize)>)> = HashMap::new();
        let push = |tk: Tok, tr: Vec<(String, usize, usize)>, next: &mut HashMap<(usize, usize, Option<usize>), (Tok, Vec<(String, usize, usize)>)>| {
            let key = (tk.node, tk.sub, tk.prev_word);
            match next.get(&key) { Some((o, _)) if o.score >= tk.score => {} _ => { next.insert(key, (tk, tr)); } }
        };
        for tk in &toks {
            let tr = phone_trace.get(&(tk.node, tk.sub, tk.prev_word)).cloned().unwrap_or_default();
            if tk.node == 0 {
                // silence loop between words, and entry into every first phone
                let (ls, lm_) = trans(sil, "SIL");
                push(Tok { score: tk.score + ls + align::phone_ll(f, sil), ..tk.clone() }, tr.clone(), &mut next);
                for &c in &tree[0].children { let pm = &model.phones[&tree[c].phone]; push(Tok { score: tk.score + lm_ + align::phone_ll(f, pm), node: c, sub: 0, phone_start: t, ..tk.clone() }, tr.clone(), &mut next); }
                continue;
            }
            let ph = &tree[tk.node].phone; let pm = &model.phones[ph]; let ns = align::states_of(ph); let (ls, lm_) = trans(pm, ph);
            // stay
            push(Tok { score: tk.score + ls + align::phone_ll(f, pm), ..tk.clone() }, tr.clone(), &mut next);
            if tk.sub + 1 < ns { push(Tok { score: tk.score + lm_ + align::phone_ll(f, pm), sub: tk.sub + 1, ..tk.clone() }, tr.clone(), &mut next); continue; }
            // leaving the last sub-state of this phone: into child phones, and (if words end here) a word end
            let mut tr2 = tr.clone(); tr2.push((ph.clone(), tk.phone_start, t));
            for &c in &tree[tk.node].children { let cm = &model.phones[&tree[c].phone]; push(Tok { score: tk.score + lm_ + align::phone_ll(f, cm), node: c, sub: 0, phone_start: t, ..tk.clone() }, tr2.clone(), &mut next); }
            for w in &tree[tk.node].words {
                let prev = tk.prev_word.map(|i| words_idx[i].as_str());
                let s = tk.score + lm_ + lm_weight * lm.logp(prev, w, vocab) + word_penalty;
                let start = tr2.first().map(|x| x.1).unwrap_or(tk.phone_start);
                hists.push(Hist { word: w.clone(), start, end: t, prev: if tk.hist == usize::MAX { None } else { Some(tk.hist) }, phones: tr2.clone() });
                let h = hists.len() - 1; let wi = widx.get(w.as_str()).copied();
                push(Tok { score: s + align::phone_ll(f, sil), node: 0, sub: 0, prev_word: wi, hist: h, phone_start: t }, vec![], &mut next);
            }
        }
        // beam
        let best = next.values().map(|(k, _)| k.score).fold(f64::NEG_INFINITY, f64::max);
        let before = next.len() as u64;
        toks = Vec::with_capacity(next.len()); phone_trace.clear();
        for ((n, s, pw), (tk, tr)) in next { if tk.score >= best - beam { phone_trace.insert((n, s, pw), tr); toks.push(tk); } }
        pruned += before - toks.len() as u64;
    }
    // final: best token that is between words (a completed word sequence)
    let fin = toks.iter().filter(|t| t.node == 0).max_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal)).ok_or("no complete word sequence survived the beam (widen `beam`)")?;
    let hop = align::hop_ms();
    let mut out = Vec::new(); let mut h = if fin.hist == usize::MAX { None } else { Some(fin.hist) };
    while let Some(i) = h { let x = &hists[i]; out.push(RecWord { word: x.word.clone(), start_ms: x.start as f64 * hop, end_ms: (x.end + 1) as f64 * hop, phones: x.phones.iter().map(|(p, a, b)| (p.clone(), *a as f64 * hop, (*b + 1) as f64 * hop)).collect() }); h = x.prev; }
    out.reverse();
    let text = out.iter().map(|w| w.word.clone()).collect::<Vec<_>>().join(" ");
    Ok(RecResult { words: out, text, frames: frames.len(), path_loglik_per_frame: fin.score / frames.len().max(1) as f64, beam, lm_weight, word_penalty, tokens_pruned: pruned, vocabulary: vocab, note: format!("context-independent phone models; bigram LM ({}); {} pronunciations unusable (phones unknown to the acoustic model)", if lm.source.is_empty() { "unnamed" } else { lm.source.as_str() }, dropped_prons) })
}
