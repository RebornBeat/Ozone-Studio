//! Y1b — OWN STATISTICAL-PARAMETRIC SPEECH SYNTHESIS core (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). HTS-style method built from scratch, trained on the ALIGNED GRAPH (real speech; no engine-made data; no third-party model/code/weights).
//! Per phone token: `NSTATE` (3) sub-states, each with the mean of the static stream vector [mel-cepstrum (vocoder::NCEP) | log F0 (voiced frames) | voiced fraction | band aperiodicity (vocoder::NBAND)] and its delta over the state's frames; per phone a duration (frames).
//! CONTEXT of a token (from the graph/Lexicon): phone, left/right phone (and their classes), left-left/right-right classes, stress, word position (initial / final / single), word class (function / content), phrase position (first / last / single word phrase), speaker class.
//! CLUSTERING: for each (phone, sub-state) the tokens form a decision tree by greedy binary splits on context QUESTIONS; a split is taken when the log-likelihood gain of two diagonal Gaussians over the parent exceeds the MDL penalty (0.5 · D · ln N_total) and both children keep at least `MIN_OCC` frames.
//! Duration: one tree per phone over the token duration (Gaussian over frames). GENERATION: durations from the duration trees (scaled by rate), per-frame means/variances (static + delta) from the state leaves, maximum-likelihood parameter generation with the delta window (−0.5, 0, 0.5) solved by a banded LDLᵀ per dimension; F0: voiced runs only, unvoiced
//! frames get F0 = 0; unvoiced/voiced decided by the leaf's voiced fraction > 0.5. A model file is JSON (serde) so it is inspectable, versioned and graph-recordable.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use super::vocoder::{Frame, NBAND, NCEP};

pub const NSTATE: usize = 3;
pub const MIN_OCC: f64 = 30.0;
/// stream layout: [0..NCEP) mcep, NCEP = log f0, NCEP+1 = voiced fraction, [NCEP+2 .. NCEP+2+NBAND) aperiodicity
pub const DIM: usize = NCEP + 2 + NBAND;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ctx {
    pub phone: String, pub left: String, pub right: String, pub left2_class: String, pub right2_class: String,
    pub stress: u8, pub word_pos: String,        // "initial" | "final" | "single" | "medial"
    pub content: bool, pub phrase_pos: String,   // "first" | "last" | "single" | "medial"
    pub speaker_class: String,
}
pub fn class_of(p: &str) -> &'static str {
    match p {
        "IY"|"IH"|"EH"|"AE"|"AA"|"AO"|"UH"|"UW"|"AH"|"ER"|"EY"|"AY"|"AW"|"OW"|"OY" => "vowel",
        "P"|"B"|"T"|"D"|"K"|"G" => "stop", "CH"|"JH" => "affricate", "S"|"Z"|"SH"|"ZH"|"F"|"V"|"TH"|"DH"|"HH" => "fricative",
        "M"|"N"|"NG" => "nasal", "L"|"R" => "liquid", "W"|"Y" => "glide", "SIL" => "sil", _ => "other",
    }
}
pub fn voiced(p: &str) -> bool { matches!(p, "B"|"D"|"G"|"V"|"Z"|"ZH"|"JH"|"DH"|"M"|"N"|"NG"|"L"|"R"|"W"|"Y") || class_of(p) == "vowel" }
pub fn place(p: &str) -> &'static str { match p { "P"|"B"|"M"|"F"|"V"|"W" => "labial", "T"|"D"|"N"|"S"|"Z"|"L"|"R"|"TH"|"DH" => "alveolar", "SH"|"ZH"|"CH"|"JH"|"Y" => "palatal", "K"|"G"|"NG" => "velar", _ => "other" } }

/// A binary context question.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question { pub kind: String, pub value: String }
impl Question {
    pub fn ask(&self, c: &Ctx) -> bool {
        let v = self.value.as_str();
        match self.kind.as_str() {
            "left_is" => c.left == v, "right_is" => c.right == v,
            "left_class" => class_of(&c.left) == v, "right_class" => class_of(&c.right) == v,
            "left_place" => place(&c.left) == v, "right_place" => place(&c.right) == v,
            "left_voiced" => voiced(&c.left) == (v == "yes"), "right_voiced" => voiced(&c.right) == (v == "yes"),
            "left2_class" => c.left2_class == v, "right2_class" => c.right2_class == v,
            "stress_is" => c.stress.to_string() == v, "word_pos" => c.word_pos == v, "content" => c.content == (v == "yes"),
            "phrase_pos" => c.phrase_pos == v, "speaker_class" => c.speaker_class == v, _ => false,
        }
    }
}
pub fn question_set(phones: &[String], classes: &[String]) -> Vec<Question> {
    let mut q = Vec::new();
    for p in phones { q.push(Question { kind: "left_is".into(), value: p.clone() }); q.push(Question { kind: "right_is".into(), value: p.clone() }); }
    for c in ["vowel","stop","affricate","fricative","nasal","liquid","glide","sil"] { for k in ["left_class","right_class","left2_class","right2_class"] { q.push(Question { kind: k.into(), value: c.into() }); } }
    for pl in ["labial","alveolar","palatal","velar"] { q.push(Question { kind: "left_place".into(), value: pl.into() }); q.push(Question { kind: "right_place".into(), value: pl.into() }); }
    for v in ["yes","no"] { q.push(Question { kind: "left_voiced".into(), value: v.into() }); q.push(Question { kind: "right_voiced".into(), value: v.into() }); }
    for s in ["0","1","2"] { q.push(Question { kind: "stress_is".into(), value: s.into() }); }
    for w in ["initial","final","single"] { q.push(Question { kind: "word_pos".into(), value: w.into() }); }
    for w in ["first","last","single"] { q.push(Question { kind: "phrase_pos".into(), value: w.into() }); }
    q.push(Question { kind: "content".into(), value: "yes".into() });
    for c in classes { q.push(Question { kind: "speaker_class".into(), value: c.clone() }); }
    q
}

/// sufficient statistics of a set of frames: count, Σx, Σx² per dimension (static) and the same for the delta stream
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stats { pub n: f64, pub s: Vec<f64>, pub q: Vec<f64>, pub ds: Vec<f64>, pub dq: Vec<f64> }
impl Stats {
    pub fn new() -> Stats { Stats { n: 0.0, s: vec![0.0; DIM], q: vec![0.0; DIM], ds: vec![0.0; DIM], dq: vec![0.0; DIM] } }
    pub fn add(&mut self, x: &[f64], d: &[f64]) { self.n += 1.0; for k in 0..DIM { self.s[k] += x[k]; self.q[k] += x[k] * x[k]; self.ds[k] += d[k]; self.dq[k] += d[k] * d[k]; } }
    pub fn merge(&mut self, o: &Stats) { self.n += o.n; for k in 0..DIM { self.s[k] += o.s[k]; self.q[k] += o.q[k]; self.ds[k] += o.ds[k]; self.dq[k] += o.dq[k]; } }
    /// log-likelihood of the data under its own diagonal Gaussian (static part, up to constants): −½ N Σ ln σ²
    pub fn ll(&self) -> f64 { if self.n < 1.0 { return 0.0; } -0.5 * self.n * (0..DIM).map(|k| ((self.q[k] / self.n - (self.s[k] / self.n).powi(2)).max(1e-6)).ln()).sum::<f64>() }
    pub fn leaf(&self) -> Leaf { let n = self.n.max(1.0); let m = |s: f64| s / n; Leaf { n: self.n,
        mean: self.s.iter().map(|s| m(*s)).collect(), var: (0..DIM).map(|k| (self.q[k] / n - (self.s[k] / n).powi(2)).max(1e-4)).collect(),
        dmean: self.ds.iter().map(|s| m(*s)).collect(), dvar: (0..DIM).map(|k| (self.dq[k] / n - (self.ds[k] / n).powi(2)).max(1e-5)).collect() } }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Leaf { pub n: f64, pub mean: Vec<f64>, pub var: Vec<f64>, pub dmean: Vec<f64>, pub dvar: Vec<f64> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node { pub q: Option<Question>, pub yes: usize, pub no: usize, pub leaf: Option<Leaf> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tree { pub nodes: Vec<Node> }
impl Tree { pub fn find(&self, c: &Ctx) -> Option<&Leaf> { let mut i = 0; loop { let n = self.nodes.get(i)?; match &n.q { None => return n.leaf.as_ref(), Some(q) => i = if q.ask(c) { n.yes } else { n.no } } } } }

/// one training item for a (phone, sub-state): its context and its frame statistics
pub struct Item { pub ctx: Ctx, pub st: Stats }
/// greedy MDL-stopped clustering of items into a tree
pub fn build_tree(items: Vec<Item>, qs: &[Question], total_n: f64) -> Tree {
    let mut tree = Tree::default(); grow(&mut tree, items, qs, total_n); tree
}
fn pooled(items: &[Item]) -> Stats { let mut s = Stats::new(); for i in items { s.merge(&i.st); } s }
fn grow(tree: &mut Tree, items: Vec<Item>, qs: &[Question], total_n: f64) -> usize {
    let idx = tree.nodes.len(); tree.nodes.push(Node { q: None, yes: 0, no: 0, leaf: None });
    let parent = pooled(&items); let mdl = 0.5 * DIM as f64 * total_n.max(2.0).ln();
    let mut best: Option<(f64, usize)> = None;
    if items.len() >= 2 {
        let pl = parent.ll();
        for (qi, q) in qs.iter().enumerate() {
            let (mut a, mut b) = (Stats::new(), Stats::new());
            for it in &items { if q.ask(&it.ctx) { a.merge(&it.st); } else { b.merge(&it.st); } }
            if a.n < MIN_OCC || b.n < MIN_OCC { continue; }
            let gain = a.ll() + b.ll() - pl;
            if gain > mdl && best.map_or(true, |(g, _)| gain > g) { best = Some((gain, qi)); }
        }
    }
    match best {
        None => { tree.nodes[idx].leaf = Some(parent.leaf()); }
        Some((_, qi)) => {
            let q = qs[qi].clone(); let (yes, no): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|it| q.ask(&it.ctx));
            let y = grow(tree, yes, qs, total_n); let n = grow(tree, no, qs, total_n);
            tree.nodes[idx].q = Some(q); tree.nodes[idx].yes = y; tree.nodes[idx].no = n;
        }
    }
    idx
}

/// token features from analysed frames covering one phone span: per sub-state stats (equal split of the span's frames; the aligner's boundaries are the phone edges)
pub fn static_vec(f: &Frame) -> Vec<f64> {
    let mut v = vec![0.0; DIM]; v[..NCEP].copy_from_slice(&f.mcep[..NCEP]);
    v[NCEP] = if f.f0 > 0.0 { f.f0.ln() } else { 0.0 }; v[NCEP + 1] = if f.f0 > 0.0 { 1.0 } else { 0.0 }; for b in 0..NBAND { v[NCEP + 2 + b] = f.ap[b]; } v
}
pub fn token_state_stats(frames: &[Frame]) -> Option<[Stats; NSTATE]> {
    if frames.len() < NSTATE { return None; }
    let sv: Vec<Vec<f64>> = frames.iter().map(static_vec).collect();
    // log F0 exists only on voiced frames: an unvoiced frame carries the token's voiced mean (or 150 Hz when the token has no voiced frame) so the state mean of the F0 stream stays a mean of VOICED values; the voiced-fraction stream decides voicing at synthesis
    let vf: Vec<f64> = frames.iter().filter(|f| f.f0 > 0.0).map(|f| f.f0.ln()).collect();
    let vm = if vf.is_empty() { 150f64.ln() } else { vf.iter().sum::<f64>() / vf.len() as f64 };
    let sv: Vec<Vec<f64>> = sv.into_iter().zip(frames).map(|(mut x, f)| { if f.f0 <= 0.0 { x[NCEP] = vm; } x }).collect();
    let delta = |t: usize| -> Vec<f64> { let a = &sv[t.saturating_sub(1)]; let b = &sv[(t + 1).min(sv.len() - 1)]; (0..DIM).map(|k| 0.5 * (b[k] - a[k])).collect() };
    let mut out = [Stats::new(), Stats::new(), Stats::new()];
    for t in 0..frames.len() { let s = (t * NSTATE / frames.len()).min(NSTATE - 1); out[s].add(&sv[t], &delta(t)); }
    Some(out)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Model {
    pub id: String, pub tokens: u64, pub classes: Vec<String>, pub hop_ms: f64,
    pub state_trees: HashMap<String, Vec<Tree>>,   // phone → NSTATE trees
    pub dur_trees: HashMap<String, Tree>,           // phone → duration tree (DIM-free: mean/var of frames in leaf.mean[0]/var[0])
}

/// duration stats helper: one scalar in dimension 0
pub fn dur_stats(frames: f64) -> Stats { let mut s = Stats::new(); let mut x = vec![0.0; DIM]; x[0] = frames; s.add(&x, &vec![0.0; DIM]); s }

/// one phone of the sequence to render, with its context
pub struct PhoneSpec { pub ctx: Ctx, pub dur_scale: f64, /// pauses etc. whose length is set by the caller (frames)
    pub fixed_frames: Option<usize> }
/// GENERATE the frame sequence for a phone sequence: durations → state frames → banded-MLPG per dimension → vocoder frames
/// K9 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): how much REAL data stood behind a render — for each phone state the leaf the decision tree reached carries the number of training tokens `n`; a leaf under `floor` tokens is THIN (the tree backed off as far as its pruning allows and the estimate is weak). Reported with every Speak so a WER change is attributable to graph coverage and thin contexts are visible, never hidden. Mirrors the rule engine's `cell_coverage` (same notion, same floor default 30).
#[derive(Debug, Clone, Default)]
pub struct Coverage { pub phones: usize, pub states: usize, pub thin_states: usize, pub min_leaf_n: f64, pub median_leaf_n: f64, pub thin_by_phone: std::collections::BTreeMap<String, usize> }
pub fn coverage(model: &Model, specs: &[PhoneSpec], floor: f64) -> Result<Coverage, String> {
    let mut c = Coverage { min_leaf_n: f64::INFINITY, ..Default::default() }; let mut ns: Vec<f64> = Vec::new();
    for sp in specs {
        let cx = &sp.ctx; c.phones += 1;
        let trees = model.state_trees.get(&cx.phone).ok_or_else(|| format!("no model for phone {}", cx.phone))?;
        for s in 0..NSTATE {
            let leaf = trees[s].find(cx).ok_or_else(|| format!("no state leaf for phone {} state {s}", cx.phone))?;
            c.states += 1; ns.push(leaf.n); if leaf.n < c.min_leaf_n { c.min_leaf_n = leaf.n; }
            if leaf.n < floor { c.thin_states += 1; *c.thin_by_phone.entry(cx.phone.clone()).or_insert(0) += 1; }
        }
    }
    ns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); c.median_leaf_n = if ns.is_empty() { 0.0 } else { ns[ns.len() / 2] }; if !c.min_leaf_n.is_finite() { c.min_leaf_n = 0.0; }
    Ok(c)
}
pub fn generate(model: &Model, specs: &[PhoneSpec]) -> Result<Vec<Frame>, String> {
    let mut means: Vec<Vec<f64>> = Vec::new(); let mut vars: Vec<Vec<f64>> = Vec::new(); let mut dmeans: Vec<Vec<f64>> = Vec::new(); let mut dvars: Vec<Vec<f64>> = Vec::new();
    for sp in specs {
        let c = &sp.ctx;
        let trees = model.state_trees.get(&c.phone).ok_or_else(|| format!("no model for phone {}", c.phone))?;
        let dur = model.dur_trees.get(&c.phone).and_then(|t| t.find(c)).map(|l| l.mean[0]).ok_or_else(|| format!("no duration model for phone {}", c.phone))?;
        let frames = sp.fixed_frames.unwrap_or(((dur * sp.dur_scale).round() as usize).max(NSTATE)).max(1);
        for t in 0..frames {
            let s = (t * NSTATE / frames).min(NSTATE - 1);
            let leaf = trees[s].find(c).ok_or_else(|| format!("no state leaf for phone {} state {s}", c.phone))?;
            means.push(leaf.mean.clone()); vars.push(leaf.var.clone()); dmeans.push(leaf.dmean.clone()); dvars.push(leaf.dvar.clone());
        }
    }
    let t_n = means.len(); if t_n == 0 { return Ok(vec![]); }
    // MLPG per dimension (static + delta window −0.5, 0, +0.5)
    let mut traj = vec![vec![0.0; DIM]; t_n];
    for k in 0..DIM {
        let (m, v, dm, dv): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) = (means.iter().map(|x| x[k]).collect(), vars.iter().map(|x| x[k]).collect(), dmeans.iter().map(|x| x[k]).collect(), dvars.iter().map(|x| x[k]).collect());
        let c = mlpg(&m, &v, &dm, &dv); for t in 0..t_n { traj[t][k] = c[t]; }
    }
    Ok(traj.into_iter().zip(means.iter()).map(|(x, mu)| { let voiced = mu[NCEP + 1] > 0.5;
        let mut ap = [0.0; NBAND]; for b in 0..NBAND { ap[b] = x[NCEP + 2 + b].clamp(0.0, 1.0); }
        Frame { f0: if voiced { x[NCEP].exp() } else { 0.0 }, mcep: x[..NCEP].to_vec(), ap } }).collect())
}
/// solve (S + DᵀΛd D) c = S μ + Dᵀ Λd μd with S = diag(1/var), D the delta operator — a symmetric banded system (half-bandwidth 2): LDLᵀ without pivoting (the matrix is positive definite)
fn mlpg(m: &[f64], v: &[f64], dm: &[f64], dv: &[f64]) -> Vec<f64> {
    let n = m.len(); let mut a = vec![[0.0f64; 3]; n]; // a[i][0] = A[i][i], [1] = A[i][i+1], [2] = A[i][i+2]
    let mut b = vec![0.0f64; n];
    for t in 0..n {
        a[t][0] += 1.0 / v[t]; b[t] += m[t] / v[t];
        let w = 1.0 / dv[t];                       // delta row t: 0.5 c[t+1] − 0.5 c[t−1] = dm[t]
        let (lo, hi) = (t.saturating_sub(1), (t + 1).min(n - 1)); if lo == hi { continue; }
        // row has +0.5 at hi and −0.5 at lo → contributes w·rᵀr to A and w·dm·r to b
        let idx = [(lo, -0.5), (hi, 0.5)];
        for &(i, ri) in &idx { b[i] += w * dm[t] * ri; for &(j, rj) in &idx { if j >= i && j - i <= 2 { a[i][j - i] += w * ri * rj; } } }
    }
    // LDLᵀ for a banded symmetric matrix (store L multipliers in l[i][d] = L[i+d][i] for d = 1,2)
    let mut d = vec![0.0f64; n]; let mut l = vec![[0.0f64; 2]; n];
    for i in 0..n {
        let mut di = a[i][0];
        for p in 1..=2 { if i >= p { di -= l[i - p][p - 1].powi(2) * d[i - p]; } }
        d[i] = di.max(1e-12);
        for q in 1..=2 { if i + q < n {
            let mut s = a[i][q];
            for p in 1..=2 { if i >= p && q + p <= 2 { s -= l[i - p][q + p - 1] * l[i - p][p - 1] * d[i - p]; } }
            l[i][q - 1] = s / d[i];
        } }
    }
    let mut y = vec![0.0f64; n];
    for i in 0..n { let mut s = b[i]; for p in 1..=2 { if i >= p { s -= l[i - p][p - 1] * y[i - p]; } } y[i] = s; }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() { let mut s = y[i] / d[i]; for q in 1..=2 { if i + q < n { s -= l[i][q - 1] * x[i + q]; } } x[i] = s; }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mlpg_reproduces_a_constant_and_smooths_a_step() {
        let n = 40; let m: Vec<f64> = (0..n).map(|t| if t < 20 { 1.0 } else { 3.0 }).collect(); let v = vec![0.1; n]; let dm = vec![0.0; n]; let dv = vec![0.05; n];
        let c = mlpg(&m, &v, &dm, &dv);
        assert!((c[5] - 1.0).abs() < 0.1 && (c[35] - 3.0).abs() < 0.1, "plateaus kept: {} {}", c[5], c[35]);
        let jump_in = (c[20] - c[19]).abs(); assert!(jump_in < 2.0, "the step is smoothed by the delta constraint ({jump_in} < 2)");
    }
    #[test]
    fn a_tree_splits_on_the_question_that_separates_two_means_and_not_on_noise() {
        let mk = |left: &str, mu: f64, n: usize| -> Vec<Item> { (0..n).map(|i| { let mut st = Stats::new(); for r in 0..10 { let mut x = vec![0.0; DIM]; x[0] = mu + 0.01 * (((i * 7 + r) % 5) as f64 - 2.0); st.add(&x, &vec![0.0; DIM]); } Item { ctx: Ctx { phone: "AA".into(), left: left.into(), ..Default::default() }, st } }).collect() };
        let mut items = mk("T", 1.0, 40); items.extend(mk("M", 5.0, 40));
        let qs = vec![Question { kind: "left_is".into(), value: "T".into() }, Question { kind: "stress_is".into(), value: "1".into() }];
        let tree = build_tree(items, &qs, 800.0);
        assert!(tree.nodes.len() >= 3, "split taken"); assert_eq!(tree.nodes[0].q.as_ref().unwrap().kind, "left_is");
        let a = tree.find(&Ctx { left: "T".into(), ..Default::default() }).unwrap(); let b = tree.find(&Ctx { left: "M".into(), ..Default::default() }).unwrap();
        assert!((a.mean[0] - 1.0).abs() < 0.1 && (b.mean[0] - 5.0).abs() < 0.1);
    }
}
