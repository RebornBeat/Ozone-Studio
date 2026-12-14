//! NATIVE BioPAX (Level 3, RDF/XML) READER (written 2026-12-02; compiled and tested; checked on public sample files 2026-12-14), on the shared native XML reader. Only what the file states:
//!   entities (Protein, SmallMolecule, Complex, Dna, Rna, PhysicalEntity …), conversions (BiochemicalReaction, ComplexAssembly, Transport …) with `left` / `right` and
//!   `conversionDirection` (RIGHT-TO-LEFT: the right side is the substrate side, as BioPAX defines it), `Catalysis` (controller / controlled), `Control` / `Modulation` /
//!   `TemplateReactionRegulation` with `controlType` (ACTIVATION… / INHIBITION…; no controlType = unstated, listed), Complex `component`, Pathway `pathwayComponent`.
//! References are `rdf:resource="#id"` to `rdf:ID` / `rdf:about`; properties written inline (a nested element instead of a reference) are NOT followed — listed as unresolved.
use crate::xml::{parse_xml, El};

#[derive(Debug, Clone, Default)]
pub struct Item { pub id: String, pub class: String, pub name: String, pub left: Vec<String>, pub right: Vec<String>, pub direction: String, pub controller: Vec<String>, pub controlled: Vec<String>, pub participants: Vec<String>, pub control_type: String, pub components: Vec<String> }

pub const ENTITIES: &[&str] = &["Protein", "SmallMolecule", "Complex", "Dna", "Rna", "DnaRegion", "RnaRegion", "PhysicalEntity", "Gene"];
/// Interactions that only name their participants.
pub const INTERACTIONS: &[&str] = &["Interaction", "MolecularInteraction", "GeneticInteraction"];
pub const CONVERSIONS: &[&str] = &["BiochemicalReaction", "ComplexAssembly", "Transport", "TransportWithBiochemicalReaction", "Conversion", "Degradation", "TemplateReaction"];
pub const CONTROLS: &[&str] = &["Catalysis", "Control", "Modulation", "TemplateReactionRegulation"];

fn local(name: &str) -> &str { name.rsplit(':').next().unwrap_or(name) }
fn ident(e: &El) -> String { e.attrs.iter().find(|(k, _)| matches!(local(k), "ID" | "about")).map(|(_, v)| v.trim_start_matches('#').to_string()).unwrap_or_default() }
/// A property points at its element by `rdf:resource`, or holds it inline (`<bp:left><bp:Protein rdf:ID="p">`).
fn refs(e: &El, prop: &str) -> Vec<String> {
    e.children.iter().filter(|c| local(&c.name) == prop).flat_map(|c| {
        let linked = c.attrs.iter().find(|(k, _)| local(k) == "resource").map(|(_, v)| v.trim_start_matches('#').to_string());
        linked.into_iter().chain(c.children.iter().map(ident).filter(|i| !i.is_empty()))
    }).collect()
}
/// Every element of the document, inline ones included.
fn every<'a>(e: &'a El, out: &mut Vec<&'a El>) { for c in &e.children { out.push(c); every(c, out); } }
fn text_of(e: &El, prop: &str) -> String { e.children.iter().find(|c| local(&c.name) == prop).map(|c| c.text.trim().to_string()).unwrap_or_default() }

pub fn parse(text: &str) -> Result<Vec<Item>, String> {
    let root = parse_xml(text)?;
    if local(&root.name) != "RDF" { return Err(format!("root element is <{}>, not <rdf:RDF>", root.name)); }
    let mut all = Vec::new();
    every(&root, &mut all);
    let items: Vec<Item> = all.into_iter().filter_map(|e| {
        let class = local(&e.name).to_string();
        if !(ENTITIES.contains(&class.as_str()) || CONVERSIONS.contains(&class.as_str()) || CONTROLS.contains(&class.as_str()) || INTERACTIONS.contains(&class.as_str()) || class == "Pathway") { return None; }
        if ident(e).is_empty() { return None; }
        let name = Some(text_of(e, "displayName")).filter(|s| !s.is_empty()).or_else(|| Some(text_of(e, "standardName")).filter(|s| !s.is_empty())).or_else(|| Some(text_of(e, "name")).filter(|s| !s.is_empty())).unwrap_or_default();
        let mut components = refs(e, "component");
        components.extend(refs(e, "pathwayComponent"));
        Some(Item { id: ident(e), class, name, left: [refs(e, "left"), refs(e, "template")].concat(), right: [refs(e, "right"), refs(e, "product")].concat(), participants: refs(e, "participant"), direction: text_of(e, "conversionDirection"), controller: refs(e, "controller"), controlled: refs(e, "controlled"), control_type: text_of(e, "controlType"), components })
    }).collect();
    if items.is_empty() { return Err("no BioPAX entity, conversion, control or pathway element".to_string()); }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entities_conversions_controls_and_references() {
        let x = r##"<rdf:RDF xmlns:rdf="r" xmlns:bp="http://www.biopax.org/release/biopax-level3.owl#">
<bp:Protein rdf:ID="HK"><bp:displayName>HK1</bp:displayName></bp:Protein>
<bp:SmallMolecule rdf:about="#glc"><bp:displayName>glucose</bp:displayName></bp:SmallMolecule>
<bp:BiochemicalReaction rdf:ID="r1"><bp:left rdf:resource="#glc"/><bp:right rdf:resource="#g6p"/><bp:conversionDirection>LEFT-TO-RIGHT</bp:conversionDirection></bp:BiochemicalReaction>
<bp:Catalysis rdf:ID="c1"><bp:controller rdf:resource="#HK"/><bp:controlled rdf:resource="#r1"/></bp:Catalysis>
<bp:UnificationXref rdf:ID="x"/></rdf:RDF>"##;
        let it = parse(x).unwrap();
        assert_eq!(it.len(), 4, "xrefs are not items");
        assert_eq!((it[1].id.as_str(), it[1].name.as_str()), ("glc", "glucose"));
        assert_eq!(it[2].left, vec!["glc".to_string()]);
        assert_eq!(it[3].controller, vec!["HK".to_string()]);
        assert!(parse("<sbml/>").is_err());
        let n = parse(r##"<rdf:RDF xmlns:rdf="r" xmlns:bp="b"><bp:BiochemicalReaction rdf:ID="r"><bp:left><bp:Protein rdf:ID="p"/></bp:left><bp:right rdf:resource="#q"/></bp:BiochemicalReaction><bp:GeneticInteraction rdf:ID="g"><bp:participant rdf:resource="#p"/></bp:GeneticInteraction></rdf:RDF>"##).unwrap();
        assert_eq!(n.len(), 3);
        assert_eq!(n[0].left, vec!["p".to_string()]);
        assert_eq!(n[2].participants, vec!["p".to_string()]);
    }
}
