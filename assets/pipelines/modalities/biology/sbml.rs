//! NATIVE SBML READER (written 2026-12-02; compiled and tested; checked on public sample files 2026-12-14), on the shared native XML reader. Species and reactions as the model states them:
//!   <species id name compartment/>  <reaction id name reversible> <listOfReactants>/<listOfProducts> <speciesReference species/>  <listOfModifiers> <modifierSpeciesReference species sboTerm/>
//! A MODIFIER is a catalyst only when its `sboTerm` says so (SBO:0000013 catalyst, SBO:0000460 enzymatic catalyst) and an inhibitor only for SBO:0000020 and its inhibitor
//! children listed below; any other modifier is returned as `Other` (SBML modifiers include activators, effectors and unspecified roles — none is guessed).
use crate::xml::{parse_xml, El};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role { Catalyst, Inhibitor, Other }

#[derive(Debug, Clone, Default)]
pub struct Species { pub id: String, pub name: String, pub compartment: String }
#[derive(Debug, Clone, Default)]
pub struct Reaction { pub id: String, pub name: String, pub reactants: Vec<String>, pub products: Vec<String>, pub modifiers: Vec<(String, String)> }
#[derive(Debug, Clone, Default)]
pub struct Model { pub id: String, pub name: String, pub species: Vec<Species>, pub reactions: Vec<Reaction> }

pub fn role(sbo: &str) -> Role {
    match sbo {
        "SBO:0000013" | "SBO:0000460" => Role::Catalyst,
        "SBO:0000020" | "SBO:0000206" | "SBO:0000207" => Role::Inhibitor,
        _ => Role::Other,
    }
}

pub fn parse(text: &str) -> Result<Model, String> {
    let root = parse_xml(text)?;
    if root.name.rsplit(':').next() != Some("sbml") { return Err(format!("root element is <{}>, not <sbml>", root.name)); }
    let m = root.child("model").ok_or("no <model> element")?;
    let a = |e: &El, k: &str| e.attr(k).unwrap_or("").to_string();
    let species = m.child("listOfSpecies").map(|l| l.all("species").map(|s| Species { id: a(s, "id"), name: a(s, "name"), compartment: a(s, "compartment") }).collect()).unwrap_or_default();
    let refs = |r: &El, list: &str| -> Vec<String> { r.child(list).map(|l| l.all("speciesReference").map(|x| a(x, "species")).collect()).unwrap_or_default() };
    let reactions = m.child("listOfReactions").map(|l| l.all("reaction").map(|r| Reaction {
        id: a(r, "id"), name: a(r, "name"), reactants: refs(r, "listOfReactants"), products: refs(r, "listOfProducts"),
        modifiers: r.child("listOfModifiers").map(|l| l.all("modifierSpeciesReference").map(|x| (a(x, "species"), a(x, "sboTerm"))).collect()).unwrap_or_default(),
    }).collect()).unwrap_or_default();
    Ok(Model { id: a(m, "id"), name: a(m, "name"), species, reactions })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn species_reactions_and_stated_modifier_roles() {
        let x = r#"<sbml xmlns="http://www.sbml.org/sbml/level3/version1/core" level="3"><model id="m" name="demo">
<listOfSpecies><species id="s1" name="glucose" compartment="c"/><species id="s2" name="g6p" compartment="c"/><species id="e" name="HK" compartment="c"/></listOfSpecies>
<listOfReactions><reaction id="r1" name="hk"><listOfReactants><speciesReference species="s1"/></listOfReactants><listOfProducts><speciesReference species="s2"/></listOfProducts>
<listOfModifiers><modifierSpeciesReference species="e" sboTerm="SBO:0000013"/><modifierSpeciesReference species="s2"/></listOfModifiers></reaction></listOfReactions></model></sbml>"#;
        let m = parse(x).unwrap();
        assert_eq!((m.species.len(), m.reactions.len()), (3, 1));
        let r = &m.reactions[0];
        assert_eq!(r.reactants, vec!["s1".to_string()]);
        assert_eq!(r.products, vec!["s2".to_string()]);
        assert_eq!(role(&r.modifiers[0].1), Role::Catalyst);
        assert_eq!(role(&r.modifiers[1].1), Role::Other, "a modifier without an sboTerm is not guessed to be a catalyst");
        assert!(parse("<pathway/>").is_err());
    }
}
