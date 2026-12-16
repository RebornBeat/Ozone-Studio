//! 2026-12-16 implied structure: PATHWAY MEMBERSHIP CLOSURE. Membership is transitive over the stated hierarchy: a gene of a sub-pathway is a gene of every pathway above it.
//! The hierarchy is read from both statements a record can make (parent_pathway_id on the child, sub_pathway_ids on the parent) and does not depend on list order. A cyclic statement terminates.

use std::collections::{BTreeMap, BTreeSet};

pub struct P<'a> { pub id: &'a str, pub parent: Option<&'a str>, pub subs: &'a [String], pub genes: &'a [String] }

pub struct Closure { pub descendants: BTreeSet<String>, pub genes: BTreeSet<String> }

/// Stated (parent, child) pairs whose two ends are both present in the list.
pub fn edges(ps: &[P]) -> BTreeSet<(String, String)> {
    let known: BTreeSet<&str> = ps.iter().map(|p| p.id).collect();
    let mut out = BTreeSet::new();
    for p in ps {
        if let Some(parent) = p.parent.filter(|x| known.contains(x) && *x != p.id) { out.insert((parent.to_string(), p.id.to_string())); }
        for s in p.subs { if known.contains(s.as_str()) && s != p.id { out.insert((p.id.to_string(), s.clone())); } }
    }
    out
}

pub fn closure(ps: &[P]) -> BTreeMap<String, Closure> {
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (a, b) in edges(ps) { children.entry(a).or_default().push(b); }
    let own: BTreeMap<&str, &[String]> = ps.iter().map(|p| (p.id, p.genes)).collect();
    let mut out = BTreeMap::new();
    for p in ps {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut stack = vec![p.id.to_string()];
        while let Some(x) = stack.pop() {
            if !seen.insert(x.clone()) { continue; }
            if let Some(c) = children.get(&x) { stack.extend(c.iter().cloned()); }
        }
        let genes = seen.iter().filter_map(|id| own.get(id.as_str())).flat_map(|g| g.iter().cloned()).collect();
        seen.remove(p.id);
        out.insert(p.id.to_string(), Closure { descendants: seen, genes });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }

    #[test]
    fn a_gene_two_levels_down_is_a_member() {
        let (ga, gb, gc) = (s(&["A"]), s(&["B"]), s(&["C"]));
        let ps = [P { id: "leaf", parent: Some("mid"), subs: &[], genes: &gc }, P { id: "top", parent: None, subs: &[], genes: &ga }, P { id: "mid", parent: Some("top"), subs: &[], genes: &gb }];
        let c = closure(&ps);
        assert_eq!(c["top"].genes.len(), 3);
        assert_eq!(c["mid"].genes.len(), 2);
        assert!(c["leaf"].descendants.is_empty());
    }
    #[test]
    fn a_child_listed_before_its_parent_keeps_its_edge() {
        let ps = [P { id: "c", parent: Some("p"), subs: &[], genes: &[] }, P { id: "p", parent: None, subs: &[], genes: &[] }];
        assert!(edges(&ps).contains(&("p".to_string(), "c".to_string())));
    }
    #[test]
    fn both_ways_of_stating_one_edge_give_one_edge() {
        let subs = s(&["c"]);
        let ps = [P { id: "p", parent: None, subs: &subs, genes: &[] }, P { id: "c", parent: Some("p"), subs: &[], genes: &[] }];
        assert_eq!(edges(&ps).len(), 1);
    }
    #[test]
    fn a_stated_cycle_terminates() {
        let ps = [P { id: "a", parent: Some("b"), subs: &[], genes: &[] }, P { id: "b", parent: Some("a"), subs: &[], genes: &[] }];
        assert_eq!(closure(&ps)["a"].descendants.len(), 1);
    }
}
