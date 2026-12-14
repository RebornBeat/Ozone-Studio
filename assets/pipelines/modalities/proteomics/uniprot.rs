//! NATIVE UniProtKB FLAT-FILE READER (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): the `.txt` / `.dat` entry format (`ID`, `AC`, `DE`, `GN`, `OS`, `OX`, `CC`, `DR`, `FT`,
//! `SQ`, `//`). Only stated annotations are returned. Feature positions that are uncertain (`?`, `<`, `>`) are listed, not rounded.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feature { pub key: String, pub start: u32, pub end: u32, pub note: Option<String>, pub ligand: Option<String>, pub evidence: Option<String> }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Go { pub id: String, pub aspect: char, pub name: String, pub evidence: String }
#[derive(Debug, Clone, Default)]
pub struct Entry { pub entry_name: String, pub accession: String, pub full_name: String, pub gene: Option<String>, pub organism: String, pub taxon: Option<u32>, pub reviewed: bool, pub features: Vec<Feature>, pub go: Vec<Go>, pub locations: Vec<String>, pub sequence: String }

fn first_token(s: &str) -> String { s.split(|c: char| c == ' ' || c == ';' || c == ',').next().unwrap_or("").to_string() }

pub fn parse(text: &str) -> Result<(Vec<Entry>, Vec<(usize, String)>), String> {
    let mut entries = Vec::new();
    let mut unread = Vec::new();
    let mut cur: Option<Entry> = None;
    let (mut in_seq, mut location, mut feature): (bool, Option<String>, Option<Feature>) = (false, None, None);
    for (i, line) in text.lines().enumerate() {
        if line == "//" {
            if let Some(mut e) = cur.take() {
                if let Some(f) = feature.take() { e.features.push(f); }
                if let Some(l) = location.take() { e.locations.extend(split_locations(&l)); }
                entries.push(e);
            }
            in_seq = false;
            continue;
        }
        let code = line.get(..2).unwrap_or("");
        let body = line.get(5..).unwrap_or("").trim_end();
        if code == "ID" {
            let mut e = Entry { entry_name: first_token(body), ..Default::default() };
            e.reviewed = body.contains("Reviewed;") && !body.contains("Unreviewed;");
            cur = Some(e);
            continue;
        }
        let Some(e) = cur.as_mut() else { continue };
        if in_seq && line.starts_with("     ") {
            e.sequence.extend(line.chars().filter(|c| c.is_ascii_alphabetic()));
            continue;
        }
        // a subcellular-location comment continues on indented CC lines until the next `-!-` or the end of the comments
        if location.is_some() && !(code == "CC" && body.starts_with("    ")) {
            if let Some(l) = location.take() { e.locations.extend(split_locations(&l)); }
        }
        match code {
            "AC" if e.accession.is_empty() => e.accession = first_token(body),
            "DE" => if e.full_name.is_empty() { if let Some(n) = body.trim().strip_prefix("RecName: Full=") { e.full_name = n.split(['{', ';']).next().unwrap_or("").trim().to_string(); } },
            "GN" => if e.gene.is_none() { if let Some(n) = body.strip_prefix("Name=") { e.gene = Some(n.split(['{', ';']).next().unwrap_or("").trim().to_string()); } },
            "OS" => { if !e.organism.is_empty() { e.organism.push(' '); } e.organism.push_str(body.trim_end_matches('.')); }
            "OX" => if let Some(n) = body.strip_prefix("NCBI_TaxID=") { e.taxon = n.split(|c: char| !c.is_ascii_digit()).next().and_then(|v| v.parse().ok()); },
            "CC" => {
                if let Some(rest) = body.strip_prefix("-!- SUBCELLULAR LOCATION:") { location = Some(rest.trim().to_string()); }
                else if let Some(l) = location.as_mut() { l.push(' '); l.push_str(body.trim()); }
            }
            "DR" => if let Some(rest) = body.strip_prefix("GO; ") {
                let parts: Vec<&str> = rest.trim_end_matches('.').split("; ").collect();
                match (parts.first(), parts.get(1).and_then(|p| p.split_once(':')), parts.get(2)) {
                    (Some(id), Some((aspect, name)), Some(evidence)) => e.go.push(Go { id: id.to_string(), aspect: aspect.chars().next().unwrap_or('?'), name: name.to_string(), evidence: evidence.to_string() }),
                    _ => unread.push((i + 1, "GO cross-reference of another layout".to_string())),
                }
            },
            "FT" => {
                if line.get(5..6).map_or(false, |c| c != " ") {
                    if let Some(f) = feature.take() { e.features.push(f); }
                    let mut parts = body.split_whitespace();
                    let key = parts.next().unwrap_or("").to_string();
                    let span = parts.next().unwrap_or("");
                    let (a, b) = span.split_once("..").unwrap_or((span, span));
                    match (a.parse::<u32>(), b.parse::<u32>()) {
                        (Ok(start), Ok(end)) => feature = Some(Feature { key, start, end, ..Default::default() }),
                        _ => unread.push((i + 1, format!("feature {key} with an uncertain or isoform position `{span}`"))),
                    }
                } else if let Some(f) = feature.as_mut() {
                    let q = body.trim();
                    if let Some(v) = q.strip_prefix("/note=") { f.note = Some(v.trim_matches('"').to_string()); }
                    else if let Some(v) = q.strip_prefix("/ligand=") { f.ligand = Some(v.trim_matches('"').to_string()); }
                    else if let Some(v) = q.strip_prefix("/evidence=") { f.evidence = Some(v.trim_matches('"').to_string()); }
                    else if !q.starts_with('/') { if let Some(n) = f.note.as_mut() { n.push(' '); n.push_str(q.trim_matches('"')); } }
                }
            }
            "SQ" => { if let Some(f) = feature.take() { e.features.push(f); } in_seq = true; }
            _ => {}
        }
    }
    if cur.is_some() { unread.push((0, "last entry is not closed by `//` (truncated file): not taken".to_string())); }
    if entries.is_empty() { return Err("no UniProtKB entry was read".to_string()); }
    Ok((entries, unread))
}

/// `Cell membrane {ECO:…}; Single-pass type I membrane protein. Nucleus. Note=…` → the stated locations (topology after `;` and notes dropped from the name).
fn split_locations(comment: &str) -> Vec<String> {
    let mut clean = String::new();
    let mut depth = 0;
    for c in comment.chars() { match c { '{' => depth += 1, '}' => depth -= 1, _ if depth == 0 => clean.push(c), _ => {} } }
    let clean = clean.split("Note=").next().unwrap_or("");
    clean.split('.').filter_map(|s| { let name = s.split(';').next().unwrap_or("").trim(); let name = name.rsplit("]: ").next().unwrap_or(name); (!name.is_empty()).then(|| name.to_string()) }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_entry_with_features_go_and_locations() {
        let t = "ID   TEST_HUMAN              Reviewed;         12 AA.\nAC   P00001; Q1;\nDE   RecName: Full=Test protein {ECO:0000305};\nGN   Name=TST {ECO:0000312};\nOS   Homo sapiens (Human).\nOX   NCBI_TaxID=9606;\nCC   -!- SUBCELLULAR LOCATION: Cell membrane {ECO:0000269}; Single-pass membrane\nCC       protein. Nucleus. Note=Moves.\nDR   GO; GO:0005634; C:nucleus; IDA:UniProtKB.\nFT   SIGNAL          1..3\nFT   DOMAIN          4..10\nFT                   /note=\"Kinase\"\nFT   DISULFID        <1..8\nSQ   SEQUENCE   12 AA;  1 MW;  X CRC64;\n     MAAACDEFGH IK\n//\n";
        let (e, u) = super::parse(t).unwrap();
        let e = &e[0];
        assert_eq!((e.accession.as_str(), e.full_name.as_str(), e.gene.as_deref(), e.taxon, e.reviewed), ("P00001", "Test protein", Some("TST"), Some(9606), true));
        assert_eq!(e.locations, vec!["Cell membrane".to_string(), "Nucleus".to_string()]);
        assert_eq!((e.go[0].aspect, e.go[0].name.as_str()), ('C', "nucleus"));
        assert_eq!(e.features.len(), 2);
        assert_eq!(e.features[1].note.as_deref(), Some("Kinase"));
        assert_eq!(e.sequence, "MAAACDEFGHIK");
        assert_eq!(u.len(), 1);
    }
}
