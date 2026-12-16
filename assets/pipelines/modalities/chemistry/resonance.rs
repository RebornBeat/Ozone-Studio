//! 2026-12-16: RESONANCE FORMS, enumerated under one stated convention: a form is reachable from the input by repeating the move  X-M=Y  ->  X(+1)=M-Y(-1),  where X is negatively charged or a neutral N / O / S
//! with no double bond in that form, and both bonds are non-aromatic. The input is form 0. Other conventions count other forms (open sextets, aromatic Kekule structures); those are not listed and the result says so.

use crate::molparse::ParsedMol;
use serde_json::{json, Value};
use std::collections::BTreeSet;

type State = (Vec<u8>, Vec<i32>); // bond orders (0 = a bond this convention does not touch), atom charges

fn step(m: &ParsedMol, s: &State) -> Vec<State> {
    let (orders, charges) = s;
    let at = |i: usize| m.bonds.iter().enumerate().filter_map(move |(k, b)| if b.a == i { Some((k, b.b)) } else if b.b == i { Some((k, b.a)) } else { None });
    let mut out = Vec::new();
    for x in 0..m.atoms.len() {
        if m.atoms[x].aromatic { continue; }
        let has_double = at(x).any(|(k, _)| orders[k] == 2);
        let donor = charges[x] < 0 || (charges[x] == 0 && !has_double && matches!(m.atoms[x].element.as_str(), "N" | "O" | "S"));
        if !donor { continue; }
        for (xm, mid) in at(x) {
            if orders[xm] != 1 && orders[xm] != 2 { continue; }
            if m.atoms[mid].aromatic || m.atoms[mid].element == "H" { continue; }
            for (my, y) in at(mid) {
                if y == x || orders[my] != 2 || m.atoms[y].aromatic { continue; }
                let mut next = s.clone();
                next.0[xm] += 1;
                next.0[my] -= 1;
                next.1[x] += 1;
                next.1[y] -= 1;
                out.push(next);
            }
        }
    }
    out
}

/// None when the input admits no move (there is only the drawn form). `budget` bounds the number of forms held; reaching it is reported.
pub fn forms(m: &ParsedMol, budget: usize) -> Option<Value> {
    let start: State = (m.bonds.iter().map(|b| if b.aromatic || b.order.fract() != 0.0 { 0 } else { b.order as u8 }).collect(), m.atoms.iter().map(|a| a.charge as i32).collect());
    let mut seen: BTreeSet<State> = BTreeSet::from([start.clone()]);
    let mut order = vec![start.clone()];
    let mut complete = true;
    let mut k = 0;
    while k < order.len() {
        for next in step(m, &order[k]) {
            if seen.contains(&next) { continue; }
            if order.len() >= budget { complete = false; continue; }
            seen.insert(next.clone());
            order.push(next);
        }
        k += 1;
    }
    if order.len() < 2 { return None; }
    let listed: Vec<Value> = order.iter().skip(1).map(|(orders, charges)| {
        let bonds: Vec<Value> = m.bonds.iter().enumerate().filter(|(i, _)| orders[*i] != start.0[*i]).map(|(i, b)| json!({ "a": b.a, "b": b.b, "order": orders[i] })).collect();
        let atoms: Vec<Value> = charges.iter().enumerate().filter(|(i, c)| **c != start.1[*i]).map(|(i, c)| json!({ "atom": i, "charge": c })).collect();
        json!({ "bonds_differing": bonds, "charges_differing": atoms })
    }).collect();
    Some(json!({ "count_including_the_drawn_form": order.len(), "complete": complete, "other_forms": listed,
                 "convention": "lone-pair / anion shift X-M=Y -> X(+)=M-Y(-), non-aromatic bonds only; open-sextet forms and aromatic Kekule structures are not enumerated" }))
}

#[cfg(test)]
mod tests {
    use super::forms;
    fn count(smiles: &str) -> u64 {
        forms(&crate::molparse::parse_smiles(smiles).unwrap(), 256).map_or(1, |v| v["count_including_the_drawn_form"].as_u64().unwrap())
    }
    #[test]
    fn acetate_has_two_forms() { assert_eq!(count("CC(=O)[O-]"), 2); }
    #[test]
    fn an_amide_has_the_neutral_and_the_zwitterionic_form() { assert_eq!(count("CC(N)=O"), 2); }
    #[test]
    fn ethane_and_acetone_have_only_the_drawn_form() { assert_eq!((count("CC"), count("CC(C)=O")), (1, 1)); }
    #[test]
    fn a_vinylogous_amide_reaches_further() { assert!(count("NC=CC=O") >= 3); }
    #[test]
    fn a_budget_that_is_reached_is_reported() {
        let v = forms(&crate::molparse::parse_smiles("NC=CC=CC=O").unwrap(), 2).unwrap();
        assert_eq!(v["complete"], false);
    }
}
