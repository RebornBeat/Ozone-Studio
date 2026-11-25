//! THE NATIVE LEXICON (docs/LEXICON_AND_EARS_ARCHITECTURE_2026-11-17.md) — the text modality's linguistic dictionary as GRAPHED data.
//!
//! Operator 2026-11-17: the dictionary must not be a file inside the voice pipeline; it is linguistic data of the text modality: graphed, hit-tracked by the
//! consciousness like every container, multi-language, open to new captures, cross-modal.
//!
//!   * SHARD (cold, bulk): `<data_dir>/lexicon/<lang>/entries.tsv` — `word<TAB>phones<TAB>notation<TAB>source`. Imported on first use from the shipped sources in
//!     `assets/lexicon/<lang>/` (English: the CMU Pronouncing Dictionary, BSD-style licence kept beside it). 135 k entries are NOT 135 k containers.
//!   * CLASSES: `<data_dir>/lexicon/<lang>/classes.tsv` (`word<TAB>function`) imported from `function_words.txt` — language DATA, not code.
//!   * LEARNED overlay: `<data_dir>/lexicon/<lang>/learned.tsv` — corrections / heard / proposed pronunciations; they OUTRANK the shard.
//!   * LEXEME containers (hot): `ContainerType::Lexeme`, materialised the first time a word is actually resolved (spoken, seen, heard). Keywords make them
//!     searchable (`word`, `lang:xx`, `lexeme`, class); every resolved lookup records a HIT (`keyword_program::record_event("lexeme_use", …)`).
//!   * Unknown word = a NEW CAPTURE: recorded in `captures.jsonl` for review (never silently dropped, never invented here).
//!
//! A language with no shard is an HONEST miss (`languages()` says what is installed) — English rules are never applied to another language.

use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::orchestrator::StoreAccess;

fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("lexicon")
}

fn lang_dir(lang: &str) -> PathBuf {
    data_dir().join(clean_lang(lang))
}

fn clean_lang(l: &str) -> String {
    let c: String = l.trim().to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(12).collect();
    if c.is_empty() { "en".to_string() } else { c }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// One pronunciation as stored: phones separated by spaces (ARPAbet with stress digits for `arpabet`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Pron {
    pub phones: String,
    pub notation: String,
    pub source: String,
}

struct Shard {
    entries: HashMap<String, Pron>,
    classes: HashMap<String, String>,
    learned: HashMap<String, Pron>,
    /// Z6 (EDITED 2026-11-25, uncompiled/untested): ALTERNATE pronunciations kept from the source dictionaries (CMUdict `word(2)`, WikiPron repeated words). Real speech uses variants (the → DH AH / DH IY, reductions); dropping them forced alignments and the front-end onto one variant
    alternates: HashMap<String, Vec<Pron>>,
}

fn shards() -> &'static Mutex<HashMap<String, Arc<Shard>>> {
    static S: OnceLock<Mutex<HashMap<String, Arc<Shard>>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

fn read_tsv(path: &Path) -> Vec<Vec<String>> {
    std::fs::read_to_string(path).unwrap_or_default().lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| l.split('\t').map(String::from).collect()).collect()
}

fn load_shard(lang: &str) -> Shard {
    let d = lang_dir(lang);
    let mut entries = HashMap::new();
    for r in read_tsv(&d.join("entries.tsv")) {
        if r.len() >= 4 {
            entries.insert(r[0].clone(), Pron { phones: r[1].clone(), notation: r[2].clone(), source: r[3].clone() });
        }
    }
    let mut classes = HashMap::new();
    for r in read_tsv(&d.join("classes.tsv")) {
        if r.len() >= 2 {
            classes.insert(r[0].clone(), r[1].clone());
        }
    }
    let mut learned = HashMap::new();
    for r in read_tsv(&d.join("learned.tsv")) {
        if r.len() >= 4 {
            learned.insert(r[0].clone(), Pron { phones: r[1].clone(), notation: r[2].clone(), source: r[3].clone() });
        }
    }
    let mut alternates: HashMap<String, Vec<Pron>> = HashMap::new();
    for r in read_tsv(&d.join("alternates.tsv")) {
        if r.len() >= 4 {
            alternates.entry(r[0].clone()).or_default().push(Pron { phones: r[1].clone(), notation: r[2].clone(), source: r[3].clone() });
        }
    }
    Shard { entries, classes, learned, alternates }
}

/// Import a CMU-format dictionary (`word PH1 PH2 …`, `word(2)` alternates skipped — the first pronunciation is kept) as the shard for `lang`. Returns entries written.
pub fn import_cmudict(lang: &str, source: &Path, source_name: &str) -> Result<usize, String> {
    let text = std::fs::read_to_string(source).map_err(|e| format!("cannot read {}: {e}", source.display()))?;
    let d = lang_dir(lang);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut out = String::with_capacity(text.len());
    let mut alt = String::new();
    let mut seen = std::collections::HashSet::new();
    let mut seen_alt = std::collections::HashSet::new();
    let mut n = 0usize;
    for line in text.lines() {
        let line = match line.find(" #") {
            Some(i) => &line[..i],
            None => line,
        };
        let Some((w, p)) = line.split_once(' ') else { continue };
        if let Some(i) = w.find('(') {
            // an alternate pronunciation `word(2)`: kept in alternates.tsv under the base word (distinct pronunciations only)
            let base = &w[..i];
            if seen_alt.insert(format!("{base}\t{}", p.trim())) {
                alt.push_str(&format!("{base}\t{}\tarpabet\t{source_name}\n", p.trim()));
            }
            continue;
        }
        if !seen.insert(w.to_string()) {
            continue;
        }
        out.push_str(&format!("{w}\t{}\tarpabet\t{source_name}\n", p.trim()));
        n += 1;
    }
    std::fs::write(d.join("entries.tsv"), out).map_err(|e| e.to_string())?;
    std::fs::write(d.join("alternates.tsv"), alt).map_err(|e| e.to_string())?;
    register_language(lang, source_name, n);
    shards().lock().unwrap_or_else(|e| e.into_inner()).remove(&clean_lang(lang));
    Ok(n)
}

/// Import a WikiPron-format dictionary (`word<TAB>space-separated IPA`, written 2026-11-23, NOT yet built/tested) as the shard for `lang`. WikiPron mines Wiktionary (code Apache-2.0;
/// the DATA carries Wiktionary's own terms — record the source name with its licence). Several lines for one word are alternate pronunciations: the FIRST is kept (like
/// `import_cmudict`). Words are lower-cased; a line without a tab or with an empty pronunciation is skipped and counted in the returned skip total. Notation column = `ipa`.
/// Returns (entries written, lines skipped).
pub fn import_wikipron(lang: &str, source: &Path, source_name: &str) -> Result<(usize, usize), String> {
    let text = std::fs::read_to_string(source).map_err(|e| format!("cannot read {}: {e}", source.display()))?;
    let d = lang_dir(lang);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut out = String::with_capacity(text.len());
    let mut alt = String::new();
    let mut seen_alt = std::collections::HashSet::new();
    let mut seen = std::collections::HashSet::new();
    let (mut n, mut skipped) = (0usize, 0usize);
    for line in text.lines() {
        let Some((w, p)) = line.split_once('\t') else { skipped += 1; continue };
        let (w, p) = (w.trim().to_lowercase(), p.trim());
        if w.is_empty() || p.is_empty() || w.contains('\t') { skipped += 1; continue }
        if !seen.insert(w.clone()) {
            // Z6: a repeated headword is an ALTERNATE pronunciation — kept (distinct ones only), not dropped
            if seen_alt.insert(format!("{w}\t{p}")) { alt.push_str(&format!("{w}\t{p}\tipa\t{source_name}\n")); }
            continue;
        }
        out.push_str(&format!("{w}\t{p}\tipa\t{source_name}\n"));
        n += 1;
    }
    std::fs::write(d.join("entries.tsv"), out).map_err(|e| e.to_string())?;
    std::fs::write(d.join("alternates.tsv"), alt).map_err(|e| e.to_string())?;
    register_language(lang, source_name, n);
    shards().lock().unwrap_or_else(|e| e.into_inner()).remove(&clean_lang(lang));
    Ok((n, skipped))
}

/// LANGUAGE PROFILE (graph data stored beside the shard as `profile.json`; written 2026-11-23, NOT yet built/tested): what the engine and the text front-end must know about a language
/// beyond its words — `script` (Latn, Hani, Jpan, Arab, Deva, Cyrl …), `direction` ("ltr"/"rtl"), `segmentation` ("spaces" | "none" for zh/ja), `tone` (true for tonal languages),
/// `pitch_accent` (true for Japanese-like), `phoneme_inventory` (list), `notation` ("arpabet" | "ipa" | "pinyin" | "kana"), `number_words`, `abbreviations`, `notes`. Unknown keys are kept.
pub fn set_language_profile(lang: &str, profile: &serde_json::Value) -> Result<(), String> {
    if !profile.is_object() { return Err("a language profile must be a JSON object".to_string()); }
    let d = lang_dir(lang);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("profile.json"), serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
pub fn language_profile(lang: &str) -> Option<serde_json::Value> {
    std::fs::read_to_string(lang_dir(lang).join("profile.json")).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// Import a class list (one word per line, `#` comments) as `classes.tsv` with the given class name (e.g. `function`).
pub fn import_classes(lang: &str, source: &Path, class: &str) -> Result<usize, String> {
    let text = std::fs::read_to_string(source).map_err(|e| format!("cannot read {}: {e}", source.display()))?;
    let d = lang_dir(lang);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut out = String::new();
    let mut n = 0;
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        out.push_str(&format!("{}\t{class}\n", l.to_lowercase()));
        n += 1;
    }
    std::fs::write(d.join("classes.tsv"), out).map_err(|e| e.to_string())?;
    shards().lock().unwrap_or_else(|e| e.into_inner()).remove(&clean_lang(lang));
    Ok(n)
}

fn register_language(lang: &str, source: &str, entries: usize) {
    let path = data_dir().join("languages.json");
    let mut m: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    m.insert(clean_lang(lang), json!({ "source": source, "entries": entries, "imported_at": now_secs() }));
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(path, serde_json::to_string_pretty(&m).unwrap_or_default());
}

/// Installed languages (what has a shard) — an unlisted language is an honest miss.
pub fn languages() -> Vec<String> {
    let m: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(data_dir().join("languages.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    m.keys().cloned().collect()
}

/// The shard for `lang`, importing the shipped source from `assets/lexicon/<lang>/` the first time it is needed. `None` = no such language installed or shipped.
fn shard(lang: &str) -> Option<Arc<Shard>> {
    let key = clean_lang(lang);
    if let Some(s) = shards().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Some(s.clone());
    }
    if !lang_dir(&key).join("entries.tsv").exists() {
        let src = crate::bootstrap::BootstrapManager::resolve_assets_dir().join("lexicon").join(&key);
        let dict = src.join("cmudict.dict");
        if dict.exists() {
            match import_cmudict(&key, &dict, "cmudict") {
                Ok(n) => tracing::info!(language = %key, entries = n, "lexicon: shard imported from the shipped source"),
                Err(e) => tracing::warn!(language = %key, error = %e, "lexicon: shard import failed"),
            }
            let fw = src.join("function_words.txt");
            if fw.exists() {
                let _ = import_classes(&key, &fw, "function");
            }
        } else {
            return None;
        }
    }
    let s = Arc::new(load_shard(&key));
    shards().lock().unwrap_or_else(|e| e.into_inner()).insert(key, s.clone());
    Some(s)
}

/// A word's pronunciation: learned overlay first, then the shard. Pure lookup (no hit, no container).
pub fn lookup(lang: &str, word: &str) -> Option<Pron> {
    let s = shard(lang)?;
    let w = word.trim().to_lowercase();
    s.learned.get(&w).or_else(|| s.entries.get(&w)).cloned()
}

/// Z6: ALL pronunciations of a word, primary first (learned overlay, else the shard entry), then the distinct alternates from the source dictionary. Empty = unknown word.
pub fn variants(lang: &str, word: &str) -> Vec<Pron> {
    let Some(s) = shard(lang) else { return vec![] };
    let w = word.trim().to_lowercase();
    let mut out: Vec<Pron> = Vec::new();
    if let Some(p) = s.learned.get(&w).or_else(|| s.entries.get(&w)) { out.push(p.clone()); }
    if let Some(a) = s.alternates.get(&w) { for p in a { if !out.iter().any(|q| q.phones == p.phones) { out.push(p.clone()); } } }
    out
}

/// V8 (written 2026-11-24; EDITED, not yet compiled or tested): SEGMENT a string of a language written WITHOUT spaces (profile `segmentation: none` — Japanese, Chinese) into Lexicon words by
/// LONGEST MATCH over the language's own shard (headwords + learned overlay), scanning left to right with a maximum word length of 8 characters. Characters no entry starts with become
/// single-character words and are returned in `unknown` (never guessed, never dropped). Whitespace and punctuation are boundaries. `None` = the language has no shard.
pub fn segment(lang: &str, text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let s = shard(lang)?;
    let has = |w: &str| s.learned.contains_key(w) || s.entries.contains_key(w);
    let (mut words, mut unknown): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut run: Vec<char> = Vec::new();
    let mut flush = |run: &mut Vec<char>, words: &mut Vec<String>, unknown: &mut Vec<String>| {
        let mut i = 0;
        while i < run.len() {
            let max = (run.len() - i).min(8);
            let mut took = 0;
            for l in (1..=max).rev() {
                let cand: String = run[i..i + l].iter().collect();
                if has(&cand.to_lowercase()) { took = l; break; }
            }
            if took == 0 { took = 1; unknown.push(run[i].to_string()); }
            words.push(run[i..i + took].iter().collect());
            i += took;
        }
        run.clear();
    };
    for c in text.chars() {
        if c.is_whitespace() || c.is_ascii_punctuation() || "。、，．！？「」『』（）・：；".contains(c) { flush(&mut run, &mut words, &mut unknown); } else { run.push(c); }
    }
    flush(&mut run, &mut words, &mut unknown);
    Some((words, unknown))
}

/// `function` or `content` (None = the language has no shard).
pub fn class_of(lang: &str, word: &str) -> Option<&'static str> {
    let s = shard(lang)?;
    Some(if s.classes.get(&word.trim().to_lowercase()).map(String::as_str) == Some("function") { "function" } else { "content" })
}

/// TEXT-MODALITY CLASS API (queue "Lexicon class API", written 2026-11-22, NOT yet built/tested): `Some(true)` = the word is a FUNCTION word in `lang` per the graphed Lexicon, `Some(false)` = content
/// word, `None` = no Lexicon shard for the language (the caller then uses its baseline list, flagged as a fallback — never English rules on another language). This is the one place that
/// replaces the static STOPWORD lists (zsei/search.rs, orchestrator/request_terms.rs; the text and math pipelines call /lexicon/resolve instead).
pub fn is_function_word(lang: &str, word: &str) -> Option<bool> {
    class_of(lang, word).map(|c| c == "function")
}

/// The same verdict for hot loops: resolve the language shard ONCE, then test many words without re-locking or touching the filesystem. `None` = no shard for the language.
pub struct FunctionWords(Arc<Shard>);
impl FunctionWords {
    pub fn is_function(&self, word: &str) -> bool {
        self.0.classes.get(&word.trim().to_lowercase()).map(String::as_str) == Some("function")
    }
}
pub fn function_words(lang: &str) -> Option<FunctionWords> {
    shard(lang).map(FunctionWords)
}

/// Record a corrected / heard / proposed pronunciation; it outranks the shard. Appends `learned.tsv` and refreshes the cached shard.
pub fn record_learned(lang: &str, word: &str, phones: &str, notation: &str, source: &str) -> Result<(), String> {
    let w = word.trim().to_lowercase();
    if w.is_empty() || phones.trim().is_empty() || w.contains('\t') || phones.contains('\t') {
        return Err("a learned pronunciation needs a word and phones (no tabs)".to_string());
    }
    let d = lang_dir(lang);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(d.join("learned.tsv")).map_err(|e| e.to_string())?;
    writeln!(f, "{w}\t{}\t{notation}\t{source}", phones.trim()).map_err(|e| e.to_string())?;
    shards().lock().unwrap_or_else(|e| e.into_inner()).remove(&clean_lang(lang));
    Ok(())
}

fn record_capture(lang: &str, word: &str, context: &str) {
    use std::io::Write;
    let d = lang_dir(lang);
    let _ = std::fs::create_dir_all(&d);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("captures.jsonl")) {
        let _ = writeln!(f, "{}", json!({ "at": now_secs(), "word": word, "reason": "not in the lexicon", "context": context }));
    }
}

fn ledger_path(lang: &str) -> PathBuf {
    lang_dir(lang).join("materialized.json")
}

/// Result of resolving one word.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Resolved {
    pub phones: Option<String>,
    pub notation: Option<String>,
    pub source: Option<String>,
    pub class: Option<String>,
    pub lexeme_container: Option<u64>,
    /// Z6: the alternate pronunciations (phones strings) besides the primary one
    pub variants: Vec<String>,
}

/// Resolve words for use (speaking, text analysis, hearing): lookup + class + a HIT per resolved word + the Lexeme container materialised on first use +
/// a NEW CAPTURE record for each unknown word. `context` is a short note of why (e.g. `voice:speak`).
pub async fn resolve_words(store: &Arc<dyn StoreAccess>, lang: &str, words: &[String], context: &str) -> BTreeMap<String, Resolved> {
    let key = clean_lang(lang);
    let mut ledger: BTreeMap<String, u64> = std::fs::read_to_string(ledger_path(&key)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut ledger_changed = false;
    let mut out = BTreeMap::new();
    for raw in words {
        let w = raw.trim().to_lowercase();
        if w.is_empty() || out.contains_key(&w) {
            continue;
        }
        let pron = lookup(&key, &w);
        let class = class_of(&key, &w).map(String::from);
        if pron.is_none() {
            record_capture(&key, &w, context);
            out.insert(w, Resolved { phones: None, notation: None, source: None, class, lexeme_container: None, variants: vec![] });
            continue;
        }
        let p = pron.unwrap();
        // materialise the Lexeme on first use (or recreate a dead container), then record the hit against it
        let mut cid = ledger.get(&w).copied();
        if let Some(id) = cid {
            if !matches!(store.get_container(id).await, Ok(Some(_))) {
                cid = None;
            }
        }
        if cid.is_none() {
            let keywords = vec![w.clone(), format!("lang:{key}"), "lexeme".to_string(), class.clone().unwrap_or_else(|| "content".to_string())];
            let container = json!({
                "container_type": "Lexeme",
                "metadata": { "name": format!("lexeme:{key}:{w}"), "description": format!("{w} ({key}) /{}/", p.phones), "created_by": "lexicon" },
                "context": { "keywords": keywords, "topics": ["lexicon", "pronunciation"] },
                "storage": { "language": key, "surface": w, "pronunciations": [{ "phones": p.phones, "notation": p.notation, "source": p.source }], "class": class }
            });
            if let Ok(id) = store.create_container(0, container).await {
                ledger.insert(w.clone(), id);
                ledger_changed = true;
                cid = Some(id);
            }
        }
        if let Some(id) = cid {
            crate::keyword_program::record_event("lexeme_use", id, &[w.clone()], json!({ "lang": key, "context": context }));
        }
        let alt: Vec<String> = variants(&key, &w).into_iter().skip(1).map(|v| v.phones).collect();
        out.insert(w, Resolved { phones: Some(p.phones), notation: Some(p.notation), source: Some(p.source), class, lexeme_container: cid, variants: alt });
    }
    if ledger_changed {
        let _ = std::fs::create_dir_all(lang_dir(&key));
        let _ = std::fs::write(ledger_path(&key), serde_json::to_string_pretty(&ledger).unwrap_or_default());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // the tests share process-global env (data dir / assets): run them one at a time
    static GUARD: Mutex<()> = Mutex::new(());

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lexicon-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn wikipron_import_keeps_the_first_pronunciation_lowercases_and_counts_skips_and_profiles_round_trip() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let d = tmp("wp");
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &d);
        let src = d.join("wp.tsv");
        std::fs::write(&src, "Hola\to l a\nhola\tx x\nbroken line\n\tnoword\ngato\tɡ a t o\n").unwrap();
        let (n, skipped) = import_wikipron("es", &src, "wikipron-test").unwrap();
        assert_eq!(n, 2); assert_eq!(skipped, 2);
        assert_eq!(lookup("es", "HOLA").unwrap().phones, "o l a");
        set_language_profile("es", &serde_json::json!({"script": "Latn", "direction": "ltr", "tone": false})).unwrap();
        assert_eq!(language_profile("es").unwrap()["script"], "Latn");
        assert!(set_language_profile("es", &serde_json::json!("not an object")).is_err());
    }

    #[test]
    fn function_word_class_api_uses_the_shard_and_reports_no_shard_as_none() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let d = tmp("fw");
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &d);
        let src = d.join("mini.dict");
        std::fs::write(&src, "the DH AH0
photosynthesis F OW2 T OW0 S IH1 N TH AH0 S AH0 S
").unwrap();
        let fw = d.join("fw.txt");
        std::fs::write(&fw, "the\n").unwrap();
        import_cmudict("yy", &src, "test").unwrap();
        import_classes("yy", &fw, "function").unwrap();
        assert_eq!(is_function_word("yy", "the"), Some(true));
        assert_eq!(is_function_word("yy", "Photosynthesis"), Some(false));
        let f = function_words("yy").expect("shard installed");
        assert!(f.is_function(" The ") && !f.is_function("photosynthesis"));
        assert_eq!(is_function_word("no-such-language-zz", "the"), None, "no shard = None, never English rules on another language");
    }

    #[test]
    fn import_lookup_class_and_the_learned_overlay_outranks_the_shard() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let d = tmp("a");
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &d);
        let src = d.join("mini.dict");
        std::fs::write(&src, "hello HH AH0 L OW1\nhello(2) HH EH0 L OW1\nthe DH AH0\nrecord R AH0 K AO1 R D # comment\n").unwrap();
        let fw = d.join("fw.txt");
        std::fs::write(&fw, "# function words\nthe\n").unwrap();
        assert_eq!(import_cmudict("xx", &src, "test").unwrap(), 3, "the alternate pronunciation is skipped");
        import_classes("xx", &fw, "function").unwrap();
        assert_eq!(lookup("xx", "HELLO").unwrap().phones, "HH AH0 L OW1");
        assert_eq!(class_of("xx", "the"), Some("function"));
        assert_eq!(class_of("xx", "record"), Some("content"));
        assert!(lookup("xx", "zzzz").is_none());
        record_learned("xx", "hello", "HH EH1 L OW0", "arpabet", "heard").unwrap();
        let p = lookup("xx", "hello").unwrap();
        assert_eq!(p.phones, "HH EH1 L OW0");
        assert_eq!(p.source, "heard", "learned outranks the shard");
        assert!(record_learned("xx", "", "A", "arpabet", "x").is_err());
        assert!(languages().contains(&"xx".to_string()));
    }

    #[test]
    fn a_language_with_no_shard_is_an_honest_miss() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let d = tmp("b");
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &d);
        std::env::set_var("OZONE_ASSETS_PATH", d.join("no-assets"));
        assert!(lookup("zz", "word").is_none());
        assert!(class_of("zz", "word").is_none());
    }
}
