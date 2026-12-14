//! NATIVE KGML (KEGG pathway) READER (written 2026-12-02; compiled and tested; checked on public sample files 2026-12-14), on the shared native XML reader. Every row the file states is returned; nothing is
//! inferred here — the graph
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

use crate::xml::{parse_xml, El};   // the SHARED native XML reader (shared/xml.rs: URDF, GPX, KML) — no second XML scanner

pub fn parse(text: &str) -> Result<Kgml, String> {
    let root: El = parse_xml(text)?;
    if root.name != "pathway" { return Err(format!("root element is <{}>, not <pathway>: not a KGML file", root.name)); }
    let a = |e: &El, k: &str| e.attr(k).unwrap_or("").to_string();
    let entries = root.all("entry").map(|e| Entry {
        id: a(e, "id"), name: a(e, "name"), etype: a(e, "type"),
        reaction: e.attr("reaction").filter(|r| !r.is_empty()).map(String::from),
        label: e.child("graphics").and_then(|g| g.attr("name")).filter(|n| !n.is_empty()).map(String::from),
        components: e.all("component").map(|c| a(c, "id")).collect(),
    }).collect();
    let relations = root.all("relation").map(|r| Relation {
        entry1: a(r, "entry1"), entry2: a(r, "entry2"), rtype: a(r, "type"),
        subtypes: r.all("subtype").map(|s| (a(s, "name"), a(s, "value"))).collect(),
    }).collect();
    let reactions = root.all("reaction").map(|r| Reaction {
        id: a(r, "id"), name: a(r, "name"), rtype: a(r, "type"),
        substrates: r.all("substrate").map(|s| (a(s, "id"), a(s, "name"))).collect(),
        products: r.all("product").map(|s| (a(s, "id"), a(s, "name"))).collect(),
    }).collect();
    Ok(Kgml { name: a(&root, "name"), org: a(&root, "org"), title: a(&root, "title"), entries, relations, reactions })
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
