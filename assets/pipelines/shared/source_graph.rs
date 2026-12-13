//! A file held as a graph (2026-12-13, the graph-first editing design of text_modality_guide.md: the graph is the source of truth, files
//! are rendered from it, syncing to disk is optional). The text is cut into ordered segments — each definition / section named by the
//! caller, and everything between them — that concatenate back to the file byte for byte. Editing replaces one segment; nothing else
//! can change, so nothing is lost.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub node_id: u64,
    /// the definition or section this segment is; None = the text between named ones
    pub name: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceDocument {
    pub segments: Vec<Segment>,
    /// hash of the file as last read or written: a sync refuses to overwrite a file that changed since
    pub file_path: Option<String>,
    pub file_hash: Option<u64>,
}

pub fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// `starts` = (1-based first line, name) of each definition / section. A segment runs to the next start.
pub fn build(text: &str, starts: &[(usize, String)], file_path: Option<String>) -> SourceDocument {
    let mut line_at = vec![0usize];
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' { line_at.push(i + 1); }
    }
    let mut cuts: Vec<(usize, Option<String>)> = starts
        .iter()
        .filter_map(|(line, name)| line_at.get(line.checked_sub(1)?).filter(|&&at| at < text.len()).map(|&at| (at, Some(name.clone()))))
        .collect();
    cuts.sort_by_key(|c| c.0);
    cuts.dedup_by_key(|c| c.0);
    if cuts.first().map_or(true, |c| c.0 > 0) {
        cuts.insert(0, (0, None));
    }
    let segments = (0..cuts.len())
        .map(|i| {
            let end = cuts.get(i + 1).map_or(text.len(), |c| c.0);
            Segment { node_id: i as u64 + 1, name: cuts[i].1.clone(), text: text[cuts[i].0..end].to_string() }
        })
        .filter(|s| !s.text.is_empty())
        .collect();
    SourceDocument { segments, file_hash: file_path.as_ref().map(|_| hash(text)), file_path }
}

impl SourceDocument {
    pub fn render(&self) -> String {
        self.segments.iter().map(|s| s.text.as_str()).collect()
    }

    fn position(&self, node_id: u64) -> Result<usize, String> {
        self.segments.iter().position(|s| s.node_id == node_id).ok_or_else(|| format!("no segment node {node_id}"))
    }

    pub fn replace(&mut self, node_id: u64, text: &str) -> Result<(), String> {
        let at = self.position(node_id)?;
        self.segments[at].text = text.to_string();
        Ok(())
    }

    /// Insert after a node (0 = at the start). Returns the new node's id.
    pub fn insert_after(&mut self, node_id: u64, name: Option<String>, text: &str) -> Result<u64, String> {
        let at = if node_id == 0 { 0 } else { self.position(node_id)? + 1 };
        let id = self.segments.iter().map(|s| s.node_id).max().unwrap_or(0) + 1;
        self.segments.insert(at, Segment { node_id: id, name, text: text.to_string() });
        Ok(id)
    }

    pub fn remove(&mut self, node_id: u64) -> Result<Segment, String> {
        let at = self.position(node_id)?;
        Ok(self.segments.remove(at))
    }

    /// Write the rendering to its file, only if the file still is what the graph was built from (or last wrote).
    pub fn sync_to_file(&mut self) -> Result<String, String> {
        let path = self.file_path.clone().ok_or("this document has no file")?;
        let now = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        if Some(hash(&now)) != self.file_hash {
            return Err(format!("{path} changed on disk since the graph read it: import it again, nothing was written"));
        }
        let out = self.render();
        let tmp = format!("{path}.ozone-sync");
        std::fs::write(&tmp, &out).map_err(|e| format!("{tmp}: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{path}: {e}"))?;
        self.file_hash = Some(hash(&out));
        Ok(path)
    }
}

// ── the editing capability any modality plugs in (graph-first editing is meant for every modality, operator 2026-12-13) ─────────

/// Where each named part of a document starts (1-based line, name): the modality's own knowledge of its structure.
pub type Starts = fn(&str, &str) -> Vec<(usize, String)>;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum SourceOp {
    /// `kind` is what the modality's `Starts` needs (a code language, "markdown", …)
    Import { file_path: String, #[serde(default)] kind: String },
    /// replace a node's text; `insert_after` adds one; no text removes it
    Edit { graph_id: u64, node_id: u64, #[serde(default)] text: Option<String>, #[serde(default)] insert_after: bool },
    Render { graph_id: u64 },
    Sync { graph_id: u64 },
}

fn stored(modality: &str, graph_id: u64) -> std::path::PathBuf {
    std::path::Path::new(&std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join(format!("graphs/source_{modality}_{graph_id}.json"))
}

fn load(modality: &str, graph_id: u64) -> Result<SourceDocument, String> {
    let p = stored(modality, graph_id);
    serde_json::from_str(&std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?).map_err(|e| format!("{}: {e}", p.display()))
}

fn save(modality: &str, graph_id: u64, d: &SourceDocument) -> Result<(), String> {
    let p = stored(modality, graph_id);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(d).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// Other parts that mention `name` as a whole word: after an edit these are the ones to look at (a nomination from the text itself;
/// calls across files come from the project's call graph).
pub fn mentions(d: &SourceDocument, name: &str, except: u64) -> Vec<u64> {
    let word = |s: &str| s.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == name);
    if name.is_empty() {
        return Vec::new();
    }
    d.segments.iter().filter(|s| s.node_id != except && word(&s.text)).map(|s| s.node_id).collect()
}

/// The same question across every other file of this modality held on the graph.
fn mentions_elsewhere(modality: &str, name: &str, except_graph: u64) -> Vec<serde_json::Value> {
    let Some(dir) = stored(modality, 0).parent().map(|p| p.to_path_buf()) else { return Vec::new() };
    let prefix = format!("source_{modality}_");
    let skip = format!("{prefix}{except_graph}.json");
    let mut names: Vec<String> = std::fs::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.starts_with(&prefix) && n.ends_with(".json") && *n != skip).collect()).unwrap_or_default();
    names.sort();
    names.iter().filter_map(|n| {
        let d: SourceDocument = serde_json::from_str(&std::fs::read_to_string(dir.join(n)).ok()?).ok()?;
        let nodes = mentions(&d, name, 0);
        (!nodes.is_empty()).then(|| serde_json::json!({ "graph_id": n[prefix.len()..n.len() - 5].parse::<u64>().ok(), "file_path": d.file_path, "nodes": nodes }))
    }).collect()
}

/// Run one editing operation and describe the document afterwards. `affected` lists the parts that mention an edited definition.
pub fn run(modality: &str, op: SourceOp, starts: Starts) -> Result<serde_json::Value, String> {
    let mut elsewhere = Vec::new();
    let mut edited = String::new();
    let (graph_id, d, rendered, affected) = match op {
        SourceOp::Import { file_path, kind } => {
            let text = std::fs::read_to_string(&file_path).map_err(|e| format!("{file_path}: {e}"))?;
            // prose is cut into sentences; everything else into the parts its modality names
            let d = if kind == "text" { build_at(&text, &sentence_starts(&text), Some(file_path.clone())) } else { build(&text, &starts(&text, &kind), Some(file_path.clone())) };
            let id = hash(&file_path);
            save(modality, id, &d)?;
            (id, d, None, Vec::new())
        }
        SourceOp::Edit { graph_id, node_id, text, insert_after } => {
            let mut d = load(modality, graph_id)?;
            // the definition's plain name (a "struct X" label mentions as X)
            let name = d.segments.iter().find(|s| s.node_id == node_id).and_then(|s| s.name.clone()).map(|n| n.split_whitespace().last().unwrap_or("").to_string()).unwrap_or_default();
            let affected = mentions(&d, &name, node_id);
            elsewhere = mentions_elsewhere(modality, &name, graph_id);
            edited = name;
            match text {
                Some(t) if insert_after => {
                    d.insert_after(node_id, None, &t)?;
                }
                Some(t) => d.replace(node_id, &t)?,
                None => {
                    d.remove(node_id)?;
                }
            }
            save(modality, graph_id, &d)?;
            (graph_id, d, None, affected)
        }
        SourceOp::Render { graph_id } => {
            let d = load(modality, graph_id)?;
            let text = d.render();
            (graph_id, d, Some(text), Vec::new())
        }
        SourceOp::Sync { graph_id } => {
            let mut d = load(modality, graph_id)?;
            d.sync_to_file()?;
            save(modality, graph_id, &d)?;
            (graph_id, d, None, Vec::new())
        }
    };
    Ok(serde_json::json!({ "graph_id": graph_id, "file_path": d.file_path, "nodes": d.segments, "rendered": rendered, "affected": affected, "affected_elsewhere": elsewhere, "edited": edited }))
}

/// The parts of a record-shaped file: FASTA records, SDF molecules, otherwise every line (formats whose unit is the line, or XML / JSON
/// text where a line is the finest safe unit).
pub fn record_starts(text: &str, _kind: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.iter().any(|l| l.starts_with('>')) {
        return lines.iter().enumerate().filter_map(|(i, l)| l.strip_prefix('>').map(|h| (i + 1, h.split_whitespace().next().unwrap_or("").to_string()))).collect();
    }
    if lines.iter().any(|l| l.trim() == "$$$$") {
        return std::iter::once(0).chain(lines.iter().enumerate().filter(|(_, l)| l.trim() == "$$$$").map(|(i, _)| i + 1))
            .filter_map(|i| lines.get(i).map(|l| (i + 1, l.trim().to_string()))).collect();
    }
    (0..lines.len()).map(|i| (i + 1, String::new())).collect()
}

/// A `Source` action given to any modality pipeline, handled before the crate reads its own actions: `{"action":{"Source":{"op":…}}}`
/// (or `{"type":"Source","op":…}`), bare or inside the host's `{data, context}` envelope. True = handled and printed.
pub fn intercept(modality: &str, starts: Starts) -> bool {
    let args: Vec<String> = std::env::args().collect();
    let Some(raw) = args.windows(2).find(|w| w[0] == "--input").map(|w| w[1].clone()) else { return false };
    let raw = match raw.strip_prefix('@') {
        Some(p) => match std::fs::read_to_string(p) { Ok(t) => t, Err(_) => return false },
        None => raw,
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { return false };
    let v = v.get("data").filter(|_| v.get("context").is_some()).unwrap_or(&v);
    let action = v.get("action").unwrap_or(v);
    let op = action.get("Source").and_then(|s| s.get("op")).or_else(|| action.get("op").filter(|_| action.get("type").and_then(|t| t.as_str()) == Some("Source")));
    let Some(op) = op else { return false };
    let out = match serde_json::from_value::<SourceOp>(op.clone()).map_err(|e| e.to_string()).and_then(|op| run(modality, op, starts)) {
        Ok(source) => serde_json::json!({ "success": true, "source": source }),
        Err(e) => serde_json::json!({ "success": false, "error": e }),
    };
    println!("{out}");
    true
}

/// Text: one segment per sentence or line, losslessly (a cut after `. ! ?` followed by white space, and at every line start).
pub fn sentence_starts(text: &str) -> Vec<usize> {
    let b = text.as_bytes();
    let mut out = vec![0];
    for i in 1..b.len() {
        let line = b[i - 1] == b'\n';
        let sentence = i >= 2 && matches!(b[i - 2], b'.' | b'!' | b'?') && b[i - 1] == b' ' && b[i] != b' ';
        if line || sentence {
            out.push(i);
        }
    }
    out
}

/// A document cut at arbitrary byte positions (each must be a character boundary; others are ignored).
pub fn build_at(text: &str, at: &[usize], file_path: Option<String>) -> SourceDocument {
    let mut cuts: Vec<usize> = at.iter().copied().filter(|&i| i < text.len() && text.is_char_boundary(i)).chain([0]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let segments = (0..cuts.len())
        .map(|i| Segment { node_id: i as u64 + 1, name: None, text: text[cuts[i]..cuts.get(i + 1).copied().unwrap_or(text.len())].to_string() })
        .filter(|s| !s.text.is_empty())
        .collect();
    SourceDocument { segments, file_hash: file_path.as_ref().map(|_| hash(text)), file_path }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_back_byte_for_byte_and_edits_one_part() {
        let src = "use x;\n\nfn a() {}\nfn b() {\n    a();\n}\n// end — ünicode\n";
        let mut d = build(src, &[(3, "a".into()), (4, "b".into())], None);
        assert_eq!(d.render(), src);
        let b = d.segments.iter().find(|s| s.name.as_deref() == Some("b")).unwrap().node_id;
        d.replace(b, "fn b() {}\n").unwrap();
        assert_eq!(d.render(), "use x;\n\nfn a() {}\nfn b() {}\n");
        d.insert_after(0, None, "// head\n").unwrap();
        assert!(d.render().starts_with("// head\nuse x;"));
        assert!(d.replace(99, "").is_err());
    }

    #[test]
    fn prose_cuts_at_sentences_and_lines_and_rebuilds_exactly() {
        let t = "# Title\nOne. Two! Três?  Yes\n\nLast";
        let d = build_at(t, &sentence_starts(t), None);
        assert_eq!(d.render(), t);
        let parts: Vec<&str> = d.segments.iter().map(|s| s.text.as_str()).collect();
        assert!(parts.contains(&"One. ") && parts.contains(&"Two! "), "{parts:?}");
    }

    #[test]
    fn an_edit_names_the_parts_that_mention_it() {
        let d = build("fn a() {}\nfn b() { a() }\nfn ab() {}\n", &[(1, "a".into()), (2, "b".into()), (3, "ab".into())], None);
        assert_eq!(mentions(&d, "a", 1), vec![2], "whole words only");
    }

    #[test]
    fn records_are_the_parts_of_record_files() {
        assert_eq!(record_starts(">a x\nAC\n>b\nGT\n", ""), vec![(1, "a".to_string()), (3, "b".to_string())]);
        assert_eq!(record_starts("m1\n$$$$\nm2\n$$$$\n", ""), vec![(1, "m1".to_string()), (3, "m2".to_string())]);
        assert_eq!(record_starts("x\ny\n", "").len(), 2);
    }

    #[test]
    fn a_file_changed_elsewhere_is_not_overwritten() {
        let path = std::env::temp_dir().join(format!("ozone-source-graph-{}", std::process::id()));
        let path = path.to_string_lossy().to_string();
        std::fs::write(&path, "one\n").unwrap();
        let mut d = build("one\n", &[], Some(path.clone()));
        d.replace(1, "two\n").unwrap();
        d.sync_to_file().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two\n");
        std::fs::write(&path, "someone else\n").unwrap();
        assert!(d.sync_to_file().is_err());
        let _ = std::fs::remove_file(&path);
    }
}
