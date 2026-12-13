//! Y1c — SPSS pipeline: OWN statistical-parametric speech synthesis (written 2026-11-25; EDITED, not yet compiled or tested). Actions (JSON on `--input` or stdin, result JSON on stdout):
//!   Train {graph_ids, phones_cache, out_dir, classes?, sexmap?, exclude_speakers?, model_id?}  — reads the ALIGNED speech graphs (Recording › Phone/Word with start/end ms), analyses every recording with the own vocoder, writes per-phone token records to disk (streaming; ~1.8 KB/token),
//!       then builds the per-phone state trees + duration trees (shared/spss.rs) and writes `<out_dir>/model.json`. Real speech only: tokens whose words have no real Lexicon entry were never aligned (gap), held-out speakers are excluded by name.
//!   Speak {text, model, language?, speaker_class?, rate?, out?}  — text → the voice front-end (shared with the formant engine: Lexicon words, stress, phrasing) → phone specs with context → generate → vocoder → WAV. A word with no real Lexicon entry is a reported ERROR (no letter-to-sound).
//!   Describe {model}  — model metadata (id, tokens, phones, tree sizes). Provenance in every result: `engine: "statistical-parametric"`, model id, training tokens.
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Read, Write};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

#[path = "../../shared/acoustics.rs"]
#[allow(dead_code)]
mod acoustics;
#[path = "../../shared/vocoder.rs"]
#[allow(dead_code)]
mod vocoder;
#[path = "../../shared/spss.rs"]
#[allow(dead_code)]
mod spss;
#[path = "../voice/frontend.rs"]
#[allow(dead_code)]
mod frontend;

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Action {
    Train { graph_ids: Vec<u64>, phones_cache: String, out_dir: String, #[serde(default)] classes: Option<String>, #[serde(default)] sexmap: Option<String>, #[serde(default)] exclude_speakers: Option<String>, #[serde(default)] model_id: Option<String> },
    Speak { text: String, model: String, #[serde(default)] language: Option<String>, #[serde(default)] speaker_class: Option<String>, #[serde(default)] rate: Option<f64>, #[serde(default)] out: Option<String> },
    Describe { model: String },
}
#[derive(Deserialize)]
struct Input { action: Action }

fn data_dir() -> String { std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()) }
fn home_ozone() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("ozone-data") }
fn under_ozone(p: &str) -> Result<std::path::PathBuf, String> { let pb = std::path::PathBuf::from(p); if pb.starts_with(home_ozone()) { Ok(pb) } else { Err(format!("{p} must be under ~/ozone-data")) } }

// ---- training records on disk: [u32 ctx_len][ctx json][f32 frames][NSTATE × (f32 n, DIM s, DIM q, DIM ds, DIM dq)] -------------------------------------------------------------------
fn write_record(w: &mut impl Write, ctx: &spss::Ctx, frames: usize, st: &[spss::Stats; spss::NSTATE]) -> std::io::Result<()> {
    let c = serde_json::to_vec(ctx).unwrap_or_default(); w.write_all(&(c.len() as u32).to_le_bytes())?; w.write_all(&c)?; w.write_all(&(frames as f32).to_le_bytes())?;
    for s in st { w.write_all(&(s.n as f32).to_le_bytes())?; for v in s.s.iter().chain(&s.q).chain(&s.ds).chain(&s.dq) { w.write_all(&(*v as f32).to_le_bytes())?; } }
    Ok(())
}
fn read_record(r: &mut impl Read) -> Option<(spss::Ctx, f64, Vec<spss::Stats>)> {
    let mut b4 = [0u8; 4]; r.read_exact(&mut b4).ok()?; let mut c = vec![0u8; u32::from_le_bytes(b4) as usize]; r.read_exact(&mut c).ok()?;
    let ctx: spss::Ctx = serde_json::from_slice(&c).ok()?; r.read_exact(&mut b4).ok()?; let frames = f32::from_le_bytes(b4) as f64;
    let mut sts = Vec::new();
    for _ in 0..spss::NSTATE {
        r.read_exact(&mut b4).ok()?; let n = f32::from_le_bytes(b4) as f64; let mut rd = |len: usize| -> Option<Vec<f64>> { let mut v = Vec::with_capacity(len); for _ in 0..len { r.read_exact(&mut b4).ok()?; v.push(f32::from_le_bytes(b4) as f64); } Some(v) };
        let (s, q, ds, dq) = (rd(spss::DIM)?, rd(spss::DIM)?, rd(spss::DIM)?, rd(spss::DIM)?); sts.push(spss::Stats { n, s, q, ds, dq });
    }
    Some((ctx, frames, sts))
}

struct RecTok { ph: String, start_ms: f64, end_ms: f64, word: Option<usize>, idx_in_word: usize }
struct Rec { id: String, audio: String, speaker: String, toks: Vec<RecTok>, words: Vec<String> }
fn load_graph_records(ids: &[u64]) -> Result<Vec<Rec>, String> {
    let mut out = Vec::new();
    for gid in ids {
        let g: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/graphs/structured_{gid}.json", data_dir())).map_err(|e| format!("graph {gid}: {e}"))?).map_err(|e| e.to_string())?;
        let nodes: HashMap<u64, &Value> = g["nodes"].as_array().ok_or("no nodes")?.iter().filter_map(|n| Some((n["node_id"].as_u64()?, n))).collect();
        let (mut rec_ph, mut word_ph, mut spk_of, mut rec_words): (HashMap<u64, Vec<u64>>, HashMap<u64, u64>, HashMap<u64, String>, HashMap<u64, Vec<u64>>) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        for e in g["edges"].as_array().ok_or("no edges")? {
            if e["edge_type"] != "Contains" { continue; }
            let (a, b) = (e["from_node"].as_u64().unwrap_or(0), e["to_node"].as_u64().unwrap_or(0)); let (Some(na), Some(nb)) = (nodes.get(&a), nodes.get(&b)) else { continue };
            match (na["node_type"].as_str(), nb["node_type"].as_str()) {
                (Some("Recording"), Some("Phone")) => rec_ph.entry(a).or_default().push(b), (Some("Word"), Some("Phone")) => { word_ph.insert(b, a); }
                (Some("Speaker"), Some("Recording")) => { spk_of.insert(b, na["name"].as_str().unwrap_or("").to_string()); } (Some("Recording"), Some("Word")) => rec_words.entry(a).or_default().push(b), _ => {}
            }
        }
        for (rid, mut pids) in rec_ph {
            let r = nodes[&rid]; pids.sort_by_key(|p| nodes[p]["properties"]["index"].as_u64().unwrap_or(0));
            let mut wlist = rec_words.get(&rid).cloned().unwrap_or_default(); wlist.sort_by_key(|w| nodes[w]["properties"]["index"].as_u64().unwrap_or(0));
            let words: Vec<String> = wlist.iter().map(|w| nodes[w]["name"].as_str().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase()).collect();
            let widx: HashMap<u64, usize> = wlist.iter().enumerate().map(|(i, w)| (*w, i)).collect(); let mut counter: HashMap<usize, usize> = HashMap::new();
            let toks = pids.iter().map(|p| { let n = nodes[p]; let w = word_ph.get(p).and_then(|wn| widx.get(wn)).copied(); let i = w.map(|w| { let c = counter.entry(w).or_insert(0); let v = *c; *c += 1; v }).unwrap_or(0);
                RecTok { ph: n["name"].as_str().unwrap_or("").to_string(), start_ms: n["properties"]["start_ms"].as_f64().unwrap_or(0.0), end_ms: n["properties"]["end_ms"].as_f64().unwrap_or(0.0), word: w, idx_in_word: i } }).collect();
            out.push(Rec { id: r["name"].as_str().unwrap_or("").to_string(), audio: r["properties"]["audio_path"].as_str().unwrap_or("").to_string(), speaker: spk_of.get(&rid).cloned().unwrap_or_default(), toks, words });
        }
    }
    Ok(out)
}

fn train(graph_ids: &[u64], cache_p: &str, out_dir: &str, classes_p: Option<&str>, sexmap_p: Option<&str>, excl_p: Option<&str>, model_id: Option<&str>) -> Result<Value, String> {
    let out = under_ozone(out_dir)?; std::fs::create_dir_all(out.join("items")).map_err(|e| e.to_string())?;
    let cache: HashMap<String, String> = serde_json::from_str(&std::fs::read_to_string(cache_p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let classes: HashMap<String, String> = classes_p.and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let sexmap: HashMap<String, String> = sexmap_p.and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let excl: HashSet<String> = excl_p.and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).map(|v| v.into_iter().collect()).unwrap_or_default();
    let mut writers: HashMap<String, std::io::BufWriter<std::fs::File>> = HashMap::new();
    let (mut tokens, mut skipped_rec, mut used_rec, mut total_frames) = (0u64, 0usize, 0usize, 0f64); let mut phone_set: HashSet<String> = HashSet::new(); let mut cls_set: HashSet<String> = HashSet::new();
    for gid in graph_ids {   // STREAMING: one graph container's records in memory at a time (a 100 h corpus is 38 containers)
    let recs = load_graph_records(&[*gid])?;
    for r in &recs {
        if excl.contains(&r.speaker) { continue; }
        let Ok(bytes) = std::fs::read(&r.audio) else { skipped_rec += 1; continue }; let Ok(m) = acoustics::decode(bytes) else { skipped_rec += 1; continue };
        let frames = vocoder::analyze(&m.x, m.sr); if frames.len() < 4 { skipped_rec += 1; continue }; used_rec += 1;
        let sc = sexmap.get(&r.speaker).cloned().unwrap_or_else(|| "unknown".to_string()); cls_set.insert(sc.clone());
        // phrase structure per word from the silence slots between words
        let n_w = r.words.len(); let mut starts = vec![false; n_w]; let mut ends = vec![false; n_w]; if n_w > 0 { starts[0] = true; ends[n_w - 1] = true; }
        for (i, t) in r.toks.iter().enumerate() { if t.ph == "SIL" && t.end_ms - t.start_ms >= 100.0 && i > 0 && i + 1 < r.toks.len() { if let (Some(a), Some(b)) = (r.toks[i - 1].word, r.toks[i + 1].word) { ends[a] = true; starts[b] = true; } } }
        let wlen: HashMap<usize, usize> = r.toks.iter().filter_map(|t| t.word.map(|w| (w, 1usize))).fold(HashMap::new(), |mut m, (w, c)| { *m.entry(w).or_insert(0) += c; m });
        for (i, t) in r.toks.iter().enumerate() {
            let (a, b) = ((t.start_ms / 5.0).round() as usize, ((t.end_ms / 5.0).round() as usize).min(frames.len())); if b <= a + 2 { continue; }
            let Some(st) = spss::token_state_stats(&frames[a..b]) else { continue };
            let lex: Vec<&str> = t.word.and_then(|w| cache.get(&r.words[w])).map(|s| s.split_whitespace().collect()).unwrap_or_default();
            let stress = lex.get(t.idx_in_word).and_then(|p| p.chars().last()).and_then(|c| c.to_digit(10)).unwrap_or(0) as u8;
            let near = |d: isize| -> String { let j = i as isize + d; if j < 0 || j as usize >= r.toks.len() { "SIL".to_string() } else { r.toks[j as usize].ph.clone() } };
            let (wp, pp) = match t.word { Some(w) => { let l = wlen.get(&w).copied().unwrap_or(1); (if l == 1 { "single" } else if t.idx_in_word == 0 { "initial" } else if t.idx_in_word + 1 == l { "final" } else { "medial" }, match (starts[w], ends[w]) { (true, true) => "single", (true, false) => "first", (false, true) => "last", _ => "medial" }) } None => ("medial", "medial") };
            let ctx = spss::Ctx { phone: t.ph.clone(), left: near(-1), right: near(1), left2_class: spss::class_of(&near(-2)).to_string(), right2_class: spss::class_of(&near(2)).to_string(), stress, word_pos: wp.to_string(),
                content: t.word.map(|w| classes.get(&r.words[w]).map(|c| c != "function").unwrap_or(true)).unwrap_or(true), phrase_pos: pp.to_string(), speaker_class: sc.clone() };
            phone_set.insert(t.ph.clone());
            let w = match writers.entry(t.ph.clone()) { std::collections::hash_map::Entry::Occupied(o) => o.into_mut(), std::collections::hash_map::Entry::Vacant(v) => v.insert(std::io::BufWriter::new(std::fs::File::create(out.join("items").join(format!("{}.bin", t.ph))).map_err(|e| e.to_string())?)) };
            write_record(w, &ctx, b - a, &st).map_err(|e| e.to_string())?; tokens += 1; total_frames += (b - a) as f64;
        }
    }
    }
    for (_, mut w) in writers { w.flush().map_err(|e| e.to_string())?; }
    // stage 2: per phone, build the trees (one phone's records in memory at a time)
    let phones: Vec<String> = { let mut v: Vec<String> = phone_set.into_iter().collect(); v.sort(); v }; let cls: Vec<String> = { let mut v: Vec<String> = cls_set.into_iter().collect(); v.sort(); v };
    let qs = spss::question_set(&phones, &cls); let mut model = spss::Model { id: model_id.unwrap_or("spss-1").to_string(), tokens, classes: cls.clone(), hop_ms: 5.0, ..Default::default() };
    for ph in &phones {
        let mut rd = std::io::BufReader::new(std::fs::File::open(out.join("items").join(format!("{ph}.bin"))).map_err(|e| e.to_string())?);
        let mut per_state: Vec<Vec<spss::Item>> = (0..spss::NSTATE).map(|_| Vec::new()).collect(); let mut durs: Vec<spss::Item> = Vec::new();
        while let Some((ctx, frames, sts)) = read_record(&mut rd) { for (s, st) in sts.into_iter().enumerate() { per_state[s].push(spss::Item { ctx: ctx.clone(), st }); } durs.push(spss::Item { ctx, st: spss::dur_stats(frames) }); }
        let total = total_frames.max(2.0);
        let trees: Vec<spss::Tree> = per_state.into_iter().map(|items| spss::build_tree(items, &qs, total)).collect(); model.state_trees.insert(ph.clone(), trees); model.dur_trees.insert(ph.clone(), spss::build_tree(durs, &qs, total));
    }
    std::fs::write(out.join("model.json"), serde_json::to_vec(&model).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(json!({ "engine": "statistical-parametric", "model": out.join("model.json"), "model_id": model.id, "tokens": tokens, "recordings_used": used_rec, "recordings_skipped": skipped_rec, "phones": phones.len(), "speaker_classes": cls, "held_out_speakers_excluded": excl.len() }))
}

fn voice_env(k: &str) -> Option<String> { std::env::var(k).ok().filter(|v| !v.is_empty()) }
async fn fetch_lexicon(language: &str, words: &[String]) -> Result<frontend::Dict, String> {
    if words.is_empty() { return Ok(frontend::Dict::new()); }
    let host = voice_env("OZONE_HOST").unwrap_or_else(|| "http://127.0.0.1:50051".to_string());
    let mut req = reqwest::Client::new().post(format!("{host}/lexicon/resolve")).json(&json!({ "language": language, "words": words, "context": "spss:speak" }));
    if let Some(tok) = voice_env("OZONE_INTERNAL_TOKEN") { req = req.header("x-oz-internal", tok); }
    let v: Value = req.timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| format!("host unreachable: {e}"))?.json().await.map_err(|e| format!("bad reply: {e}"))?;
    if v["success"].as_bool() != Some(true) { return Err(v["error"].as_str().unwrap_or("the Lexicon refused").to_string()); }
    let mut d = frontend::Dict::new();
    if let Some(m) = v["words"].as_object() { for (w, r) in m { if let Some(ph) = r["phones"].as_str() { d.insert(w.clone(), frontend::DictEntry { phones: ph.to_string(), function: r["class"].as_str() == Some("function") }); } } }
    Ok(d)
}
fn wav_bytes(x: &[f32], sr: u32) -> Vec<u8> {
    let pcm: Vec<i16> = x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect(); let n = pcm.len() * 2; let mut b = Vec::with_capacity(44 + n);
    b.extend_from_slice(b"RIFF"); b.extend_from_slice(&((36 + n) as u32).to_le_bytes()); b.extend_from_slice(b"WAVEfmt "); b.extend_from_slice(&16u32.to_le_bytes()); b.extend_from_slice(&1u16.to_le_bytes()); b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&sr.to_le_bytes()); b.extend_from_slice(&(sr * 2).to_le_bytes()); b.extend_from_slice(&2u16.to_le_bytes()); b.extend_from_slice(&16u16.to_le_bytes()); b.extend_from_slice(b"data"); b.extend_from_slice(&(n as u32).to_le_bytes());
    for s in pcm { b.extend_from_slice(&s.to_le_bytes()); } b
}
async fn speak(text: &str, model_p: &str, language: &str, speaker_class: &str, rate: f64, out: Option<&str>) -> Result<Value, String> {
    let model: spss::Model = serde_json::from_slice(&std::fs::read(model_p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let dict = fetch_lexicon(language, &frontend::normalized_words(text)).await?; let phrases = frontend::analyze(text, &frontend::Hints::default(), &dict);
    let oov: Vec<String> = phrases.iter().flat_map(|p| p.words.iter()).filter(|w| w.oov).map(|w| w.text.clone()).collect();
    if !oov.is_empty() { return Err(format!("words with no real Lexicon entry (this renderer never guesses pronunciations): {}", oov.join(", "))); }
    let mut specs: Vec<spss::PhoneSpec> = Vec::new(); let np = phrases.len();
    specs.push(spss::PhoneSpec { ctx: spss::Ctx { phone: "SIL".into(), speaker_class: speaker_class.into(), ..Default::default() }, dur_scale: 1.0, fixed_frames: Some(20) });
    for (pi, ph) in phrases.iter().enumerate() {
        let pp = match (pi == 0, pi + 1 == np) { (true, true) => "single", (true, false) => "first", (false, true) => "last", _ => "medial" };
        for w in &ph.words { let n = w.phones.len(); for (i, p) in w.phones.iter().enumerate() {
            let near = |d: isize| -> String { let j = i as isize + d; if j >= 0 && (j as usize) < n { w.phones[j as usize].sym.clone() } else { "SIL".to_string() } };
            specs.push(spss::PhoneSpec { ctx: spss::Ctx { phone: p.sym.clone(), left: near(-1), right: near(1), left2_class: spss::class_of(&near(-2)).into(), right2_class: spss::class_of(&near(2)).into(), stress: p.stress,
                word_pos: if n == 1 { "single" } else if i == 0 { "initial" } else if i + 1 == n { "final" } else { "medial" }.into(), content: w.content, phrase_pos: pp.into(), speaker_class: speaker_class.into() }, dur_scale: 1.0 / rate.max(0.3), fixed_frames: None }); } }
        specs.push(spss::PhoneSpec { ctx: spss::Ctx { phone: "SIL".into(), speaker_class: speaker_class.into(), ..Default::default() }, dur_scale: 1.0, fixed_frames: Some(((ph.pause_ms as f64 / rate.max(0.3)) / 5.0).round().max(8.0) as usize) });
    }
    let floor = std::env::var("OZONE_SPSS_CELL_FLOOR").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(30.0); let cov = spss::coverage(&model, &specs, floor)?; let frames = spss::generate(&model, &specs)?; let audio = vocoder::synthesize(&frames); let wav = wav_bytes(&audio, vocoder::SR);
    if let Some(o) = out { std::fs::write(under_ozone(o)?, &wav).map_err(|e| e.to_string())?; }
    use base64::Engine as _;
    Ok(json!({ "cell_coverage": { "floor_tokens": floor, "phones": cov.phones, "states": cov.states, "thin_states": cov.thin_states, "thin_share": if cov.states > 0 { cov.thin_states as f64 / cov.states as f64 } else { 0.0 }, "min_leaf_tokens": cov.min_leaf_n, "median_leaf_tokens": cov.median_leaf_n, "thin_by_phone": cov.thin_by_phone }, "engine": "statistical-parametric", "model_id": model.id, "training_tokens": model.tokens, "audio_base64": base64::engine::general_purpose::STANDARD.encode(&wav), "sample_rate": vocoder::SR, "seconds": audio.len() as f64 / vocoder::SR as f64, "frames": frames.len(), "error": null }))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect(); let mut input = String::new();
    let mut i = 1; while i < args.len() { if args[i] == "--input" && i + 1 < args.len() { input = args[i + 1].strip_prefix('@').and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| args[i + 1].clone()) /* `@path`: an input over 100 KB is staged in a file by the host */; i += 2; } else { i += 1; } }
    if input.is_empty() { let _ = std::io::stdin().lock().read_to_string(&mut input); }
    let res: Result<Value, String> = match serde_json::from_str::<Input>(&input) {
        Err(e) => Err(format!("bad input: {e}")),
        Ok(inp) => match inp.action {
            Action::Train { graph_ids, phones_cache, out_dir, classes, sexmap, exclude_speakers, model_id } => train(&graph_ids, &phones_cache, &out_dir, classes.as_deref(), sexmap.as_deref(), exclude_speakers.as_deref(), model_id.as_deref()),
            Action::Speak { text, model, language, speaker_class, rate, out } => speak(&text, &model, language.as_deref().unwrap_or("en"), speaker_class.as_deref().unwrap_or("unknown"), rate.unwrap_or(1.0), out.as_deref()).await,
            Action::Describe { model } => std::fs::read(&model).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<spss::Model>(&b).map_err(|e| e.to_string())).map(|m| json!({ "engine": "statistical-parametric", "model_id": m.id, "tokens": m.tokens, "phones": m.state_trees.len(), "classes": m.classes, "state_tree_nodes": m.state_trees.values().flatten().map(|t| t.nodes.len()).sum::<usize>() })),
        },
    };
    match res { Ok(v) => println!("{}", json!({ "success": true, "result": v })), Err(e) => println!("{}", json!({ "success": false, "error": e })) }
}
