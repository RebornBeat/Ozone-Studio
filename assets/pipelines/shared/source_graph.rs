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
