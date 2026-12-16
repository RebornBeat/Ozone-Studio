//! 2026-12-16 implied structure: CLOSED KINEMATIC LOOPS. Links are vertices and joints are edges; the number of independent loops is E - V + C (the cycle rank), and each joint outside a spanning forest
//! closes exactly one fundamental loop. A joint with an unresolved end (link id 0) is listed, not used. No mobility number is computed: that needs the task space (planar / spatial), which no source here states.

use serde_json::{json, Value};
use std::collections::HashMap;

pub struct J { pub id: u64, pub parent: u64, pub child: u64 }

/// None when the joints close no loop and every joint is resolved (there is nothing to record).
pub fn closed_loops(joints: &[J]) -> Option<Value> {
    let mut adj: HashMap<u64, Vec<(u64, u64)>> = HashMap::new(); // link -> [(neighbour link, joint id)] over tree joints only
    let mut unresolved = Vec::new();
    let mut loops: Vec<Value> = Vec::new();
    for j in joints {
        if j.parent == 0 || j.child == 0 { unresolved.push(j.id); continue; }
        // if the two links are already connected by tree joints, this joint closes a loop with the tree path between them
        match path(&adj, j.parent, j.child) {
            Some(mut ids) => { ids.push(j.id); loops.push(json!({ "closing_joint_id": j.id, "joint_ids": ids })); }
            None => {
                adj.entry(j.parent).or_default().push((j.child, j.id));
                adj.entry(j.child).or_default().push((j.parent, j.id));
            }
        }
    }
    if loops.is_empty() && unresolved.is_empty() { return None; }
    Some(json!({ "independent_loops": loops.len(), "fundamental_loops": loops, "joints_with_an_unresolved_link": unresolved,
                 "basis": "cycle rank E - V + C of the stated link / joint graph; a loop basis depends on joint order, its size does not" }))
}

/// Joint ids along the tree path from `from` to `to`; Some(empty) when they are the same link; None when not connected.
fn path(adj: &HashMap<u64, Vec<(u64, u64)>>, from: u64, to: u64) -> Option<Vec<u64>> {
    if from == to { return Some(Vec::new()); }
    let mut came: HashMap<u64, (u64, u64)> = HashMap::new(); // link -> (previous link, joint used)
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(v) = queue.pop_front() {
        for &(w, joint) in adj.get(&v).map(|x| x.as_slice()).unwrap_or(&[]) {
            if w == from || came.contains_key(&w) { continue; }
            came.insert(w, (v, joint));
            if w == to {
                let mut ids = Vec::new();
                let mut at = to;
                while at != from { let (prev, jt) = came[&at]; ids.push(jt); at = prev; }
                ids.reverse();
                return Some(ids);
            }
            queue.push_back(w);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{closed_loops, J};
    fn j(id: u64, p: u64, c: u64) -> J { J { id, parent: p, child: c } }

    #[test]
    fn a_serial_arm_has_no_loop() { assert!(closed_loops(&[j(1, 10, 11), j(2, 11, 12), j(3, 12, 13)]).is_none()); }
    #[test]
    fn a_tree_has_no_loop() { assert!(closed_loops(&[j(1, 10, 11), j(2, 10, 12), j(3, 12, 13)]).is_none()); }
    #[test]
    fn a_four_bar_has_one_loop_of_four_joints() {
        let v = closed_loops(&[j(1, 10, 11), j(2, 11, 12), j(3, 12, 13), j(4, 13, 10)]).unwrap();
        assert_eq!(v["independent_loops"], 1);
        assert_eq!(v["fundamental_loops"][0]["joint_ids"], serde_json::json!([1, 2, 3, 4]));
    }
    #[test]
    fn three_parallel_legs_give_two_loops() {
        let v = closed_loops(&[j(1, 10, 11), j(2, 11, 20), j(3, 10, 12), j(4, 12, 20), j(5, 10, 13), j(6, 13, 20)]).unwrap();
        assert_eq!(v["independent_loops"], 2);
    }
    #[test]
    fn an_unresolved_joint_is_listed_and_closes_nothing() {
        let v = closed_loops(&[j(1, 10, 11), j(2, 11, 0)]).unwrap();
        assert_eq!(v["independent_loops"], 0);
        assert_eq!(v["joints_with_an_unresolved_link"], serde_json::json!([2]));
    }
}
