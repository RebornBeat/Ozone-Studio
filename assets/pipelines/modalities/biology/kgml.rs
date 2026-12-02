//! NATIVE KGML (KEGG pathway) READER (written 2026-12-02; EDITED, not compiled, not tested). No XML crate: KGML is a small, regular dialect, read with a tag scanner (comments,
//! processing instructions, DOCTYPE, self-closing tags, quoted attributes, the standard entities). Every row the file states is returned; nothing is inferred here — the graph
//! builder maps a row to an edge only where KEGG's own definition says what it means, and lists the rest.
//!   <pathway name org number title>  <entry id name type reaction><graphics name/><component id/></entry>
//!   <relation entry1 entry2 type><subtype name value/></relation>     <reaction id name type><substrate id name/><product id name/></reaction>

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry { pub id: String, pub name: String, pub etype: String, pub reaction: Option<String>, pub label: Option<String>, pub components: Vec<String> }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Relation { pub entry1: String, pub entry2: String, pub rtype: String, pub subtypes: Vec<(String, String)> }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reaction { pub id: String, pub name: String, pub rtype: String, pub substrates: Vec<(String, String)>, pub products: Vec<(String, String)> }
#[derive(Debug, Clone, Default)]
pub struct Kgml { pub name: String, pub org: String, pub title: String, pub entries: Vec<Entry>, pub relations: Vec<Relation>, pub reactions: Vec<Reaction> }

struct Tag { name: String, attrs: Vec<(String, String)>, closing: bool, self_closing: bool }
impl Tag { fn attr(&self, k: &str) -> String { self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.clone()).unwrap_or_default() } }

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let ent = &rest[1..end];
        match ent {
            "amp" => out.push('&'), "lt" => out.push('<'), "gt" => out.push('>'), "quot" => out.push('"'), "apos" => out.push('\''),
            e if e.starts_with('#') => {
                let n = if let Some(h) = e.strip_prefix("#x") { u32::from_str_radix(h, 16).ok() } else { e[1..].parse::<u32>().ok() };
                match n.and_then(char::from_u32) { Some(c) => out.push(c), None => out.push_str(&rest[..=end]) }
            }
            _ => out.push_str(&rest[..=end]), // unknown entity: kept as written
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn tags(text: &str) -> Result<Vec<Tag>, String> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(off) = text[i..].find('<') {
        let start = i + off;
        let rest = &text[start..];
        if rest.starts_with("<!--") { i = start + rest.find("-->").ok_or("unterminated comment")? + 3; continue; }
        if rest.starts_with("<?") { i = start + rest.find("?>").ok_or("unterminated processing instruction")? + 2; continue; }
        if rest.starts_with("<!") { i = start + rest.find('>').ok_or("unterminated declaration")? + 1; continue; }
        // find the tag's '>' outside quotes
        let mut quote: Option<char> = None;
        let mut end = None;
        for (k, c) in rest.char_indices().skip(1) {
            match quote { Some(q) if c == q => quote = None, Some(_) => {} None if c == '"' || c == '\'' => quote = Some(c), None if c == '>' => { end = Some(k); break; } None => {} }
        }
        let end = end.ok_or_else(|| format!("unterminated tag at byte {start}"))?;
        let mut body = &rest[1..end];
        i = start + end + 1;
        let closing = body.starts_with('/');
        if closing { body = &body[1..]; }
        let self_closing = body.ends_with('/');
        if self_closing { body = &body[..body.len() - 1]; }
        let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
        let name = body[..name_end].to_string();
        let mut attrs = Vec::new();
        let mut a = body[name_end..].trim_start();
        while let Some(eq) = a.find('=') {
            let key = a[..eq].trim().to_string();
            let v = a[eq + 1..].trim_start();
            let Some(q) = v.chars().next().filter(|c| *c == '"' || *c == '\'') else { return Err(format!("attribute `{key}` of <{name}> is not quoted")) };
            let close = v[1..].find(q).ok_or_else(|| format!("unterminated attribute `{key}` of <{name}>"))?;
            attrs.push((key, unescape(&v[1..1 + close])));
            a = v[close + 2..].trim_start();
        }
        out.push(Tag { name, attrs, closing, self_closing });
    }
    Ok(out)
}

pub fn parse(text: &str) -> Result<Kgml, String> {
    let mut k = Kgml::default();
    let mut seen_pathway = false;
    let (mut entry, mut relation, mut reaction): (Option<Entry>, Option<Relation>, Option<Reaction>) = (None, None, None);
    for t in tags(text)? {
        if t.closing {
            match t.name.as_str() {
                "entry" => if let Some(e) = entry.take() { k.entries.push(e) },
                "relation" => if let Some(r) = relation.take() { k.relations.push(r) },
                "reaction" => if let Some(r) = reaction.take() { k.reactions.push(r) },
                _ => {}
            }
            continue;
        }
        match t.name.as_str() {
            "pathway" => { seen_pathway = true; k.name = t.attr("name"); k.org = t.attr("org"); k.title = t.attr("title"); }
            "entry" => {
                let r = t.attr("reaction");
                let e = Entry { id: t.attr("id"), name: t.attr("name"), etype: t.attr("type"), reaction: (!r.is_empty()).then_some(r), label: None, components: Vec::new() };
                if t.self_closing { k.entries.push(e) } else { entry = Some(e) }
            }
            "graphics" => if let Some(e) = entry.as_mut() { let n = t.attr("name"); if !n.is_empty() && e.label.is_none() { e.label = Some(n) } },
            "component" => if let Some(e) = entry.as_mut() { e.components.push(t.attr("id")) },
            "relation" => {
                let r = Relation { entry1: t.attr("entry1"), entry2: t.attr("entry2"), rtype: t.attr("type"), subtypes: Vec::new() };
                if t.self_closing { k.relations.push(r) } else { relation = Some(r) }
            }
            "subtype" => if let Some(r) = relation.as_mut() { r.subtypes.push((t.attr("name"), t.attr("value"))) },
            "reaction" => {
                let r = Reaction { id: t.attr("id"), name: t.attr("name"), rtype: t.attr("type"), substrates: Vec::new(), products: Vec::new() };
                if t.self_closing { k.reactions.push(r) } else { reaction = Some(r) }
            }
            "substrate" => if let Some(r) = reaction.as_mut() { r.substrates.push((t.attr("id"), t.attr("name"))) },
            "product" => if let Some(r) = reaction.as_mut() { r.products.push((t.attr("id"), t.attr("name"))) },
            _ => {}
        }
    }
    if !seen_pathway { return Err("no <pathway> element: not a KGML file".to_string()); }
    if entry.is_some() || relation.is_some() || reaction.is_some() { return Err("truncated KGML: an <entry> / <relation> / <reaction> is not closed".to_string()); }
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entries_relations_reactions_and_entities() {
        let x = r#"<?xml version="1.0"?>
<!DOCTYPE pathway SYSTEM "x.dtd">
<pathway name="path:hsa00010" org="hsa" number="00010" title="Glycolysis &amp; Gluconeogenesis">
  <!-- a comment with <tags> -->
  <entry id="1" name="hsa:3098 hsa:3099" type="gene" reaction="rn:R01786"><graphics name="HK1, HKI > x"/></entry>
  <entry id="2" name="cpd:C00031" type="compound"/>
  <entry id="3" name="undefined" type="group"><component id="1"/></entry>
  <relation entry1="1" entry2="2" type="PCrel"><subtype name="activation" value="--&gt;"/></relation>
  <reaction id="10" name="rn:R01786" type="irreversible"><substrate id="2" name="cpd:C00031"/><product id="4" name="cpd:C00668"/></reaction>
</pathway>"#;
        let k = parse(x).unwrap();
        assert_eq!(k.title, "Glycolysis & Gluconeogenesis");
        assert_eq!(k.entries.len(), 3);
        assert_eq!(k.entries[0].reaction.as_deref(), Some("rn:R01786"));
        assert_eq!(k.entries[0].label.as_deref(), Some("HK1, HKI > x"), "a '>' inside a quoted attribute does not end the tag");
        assert_eq!(k.entries[2].components, vec!["1".to_string()]);
        assert_eq!(k.relations[0].subtypes, vec![("activation".to_string(), "-->".to_string())]);
        assert_eq!(k.reactions[0].substrates.len(), 1);
        assert_eq!(k.reactions[0].products[0].1, "cpd:C00668");
        assert!(parse("<html></html>").is_err());
        assert!(parse("<pathway name=\"p\"><entry id=\"1\" name=\"a\" type=\"gene\">").is_err(), "a truncated file is an error, not a partial success");
    }
}
