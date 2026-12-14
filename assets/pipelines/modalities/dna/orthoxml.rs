//! NATIVE OrthoXML READER (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14), on the shared XML reader. OrthoXML STATES homology: `<genes>` (per species / database) and
//! nested `<orthologGroup>` / `<paralogGroup>` of `<geneRef id>`. Two genes of one top-level group are homologs; the relation is the type of the LOWEST group holding both
//! (orthologs or paralogs). Nothing is inferred from sequences. A `geneRef` to an id no `<gene>` declares is listed.
use crate::xml::{parse_xml, El};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct OGene { pub id: String, pub label: String, pub species: String }
#[derive(Debug, Clone, PartialEq)]
pub struct Homology { pub a: String, pub b: String, pub relation: &'static str, pub group: String }
#[derive(Debug, Default)]
pub struct Ortho { pub genes: Vec<OGene>, pub pairs: Vec<Homology>, pub unknown_refs: Vec<String> }

fn tag(e: &El) -> &str { e.name.rsplit(':').next().unwrap_or(&e.name) }

/// The genes under `group`; pairs are emitted at the group that is the lowest one holding both.
fn walk(group: &El, label: &str, known: &BTreeSet<String>, out: &mut Ortho) -> Vec<String> {
    let relation: &'static str = if tag(group) == "paralogGroup" { "paralogs" } else { "orthologs" };
    let mut branches: Vec<Vec<String>> = Vec::new();
    for child in &group.children {
        match tag(child) {
            "geneRef" => match child.attr("id") {
                Some(id) if known.contains(id) => branches.push(vec![id.to_string()]),
                Some(id) => out.unknown_refs.push(id.to_string()),
                None => {}
            },
            "orthologGroup" | "paralogGroup" => branches.push(walk(child, child.attr("id").unwrap_or(label), known, out)),
            _ => {}
        }
    }
    for i in 0..branches.len() {
        for j in (i + 1)..branches.len() {
            for a in &branches[i] {
                for b in &branches[j] { out.pairs.push(Homology { a: a.clone(), b: b.clone(), relation, group: label.to_string() }); }
            }
        }
    }
    branches.into_iter().flatten().collect()
}

pub fn parse(text: &str) -> Result<Ortho, String> {
    let root: El = parse_xml(text)?;
    if tag(&root) != "orthoXML" { return Err(format!("root element is <{}>, not <orthoXML>", root.name)); }
    let mut out = Ortho::default();
    let mut genes: BTreeMap<String, OGene> = BTreeMap::new();
    for species in root.all("species") {
        let name = species.attr("name").unwrap_or("").to_string();
        let mut found = Vec::new();
        species.descendants("gene", &mut found);
        for g in found {
            let Some(id) = g.attr("id") else { continue };
            let label = g.attr("geneId").or_else(|| g.attr("protId")).or_else(|| g.attr("transcriptId")).unwrap_or(id);
            genes.insert(id.to_string(), OGene { id: id.to_string(), label: label.to_string(), species: name.clone() });
        }
    }
    let known: BTreeSet<String> = genes.keys().cloned().collect();
    if let Some(groups) = root.child("groups") {
        for (n, top) in groups.children.iter().filter(|c| matches!(tag(c), "orthologGroup" | "paralogGroup")).enumerate() {
            let label = top.attr("id").map(String::from).unwrap_or_else(|| format!("group {}", n + 1));
            walk(top, &label, &known, &mut out);
        }
    }
    out.genes = genes.into_values().collect();
    if out.pairs.is_empty() { return Err("no group relates two declared genes".to_string()); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn orthologs_across_species_and_paralogs_inside_one() {
        let x = r#"<orthoXML version="0.3"><species name="human"><database name="d"><genes><gene id="1" geneId="HBA"/></genes></database></species>
<species name="mouse"><database name="d"><genes><gene id="2" protId="Hba-a1"/><gene id="3" protId="Hba-a2"/></genes></database></species>
<groups><orthologGroup id="G1"><geneRef id="1"/><paralogGroup><geneRef id="2"/><geneRef id="3"/><geneRef id="9"/></paralogGroup></orthologGroup></groups></orthoXML>"#;
        let o = super::parse(x).unwrap();
        let got: Vec<(&str, &str, &str)> = o.pairs.iter().map(|p| (p.a.as_str(), p.b.as_str(), p.relation)).collect();
        assert_eq!(got, vec![("2", "3", "paralogs"), ("1", "2", "orthologs"), ("1", "3", "orthologs")]);
        assert_eq!(o.unknown_refs, vec!["9".to_string()]);
        assert!(super::parse("<x/>").is_err());
    }
}
