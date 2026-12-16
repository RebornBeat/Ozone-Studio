//! 2026-12-16 implied structure: RECURSION is a cycle of the call graph. A function is recursive exactly when it lies in a strongly connected component of two or more functions (mutual) or calls itself (self).
//! Input is the caller -> callee pairs the graph already holds. Resolution is the caller's: this file claims nothing about whether a name was resolved to the right function.

use std::collections::HashMap;

/// One entry per recursive component: its members, ascending. A single member means a self-call.
pub fn components(calls: &[(u64, u64)]) -> Vec<Vec<u64>> {
    let mut ids: Vec<u64> = calls.iter().flat_map(|&(a, b)| [a, b]).collect();
    ids.sort_unstable();
    ids.dedup();
    let index: HashMap<u64, usize> = ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let n = ids.len();
    let mut fwd = vec![Vec::new(); n];
    let mut rev = vec![Vec::new(); n];
    let mut self_call = vec![false; n];
    for &(a, b) in calls {
        let (x, y) = (index[&a], index[&b]);
        if x == y { self_call[x] = true; }
        fwd[x].push(y);
        rev[y].push(x);
    }
    // Kosaraju, iterative: a long call chain must not overflow the stack.
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for s in 0..n {
        if seen[s] { continue; }
        seen[s] = true;
        let mut stack = vec![(s, 0usize)];
        while let Some(&(v, k)) = stack.last() {
            if let Some(&w) = fwd[v].get(k) {
                if let Some(top) = stack.last_mut() { top.1 += 1; }
                if !seen[w] { seen[w] = true; stack.push((w, 0)); }
            } else {
                order.push(v);
                stack.pop();
            }
        }
    }
    let mut assigned = vec![false; n];
    let mut out = Vec::new();
    for &s in order.iter().rev() {
        if assigned[s] { continue; }
        assigned[s] = true;
        let mut comp = vec![s];
        let mut k = 0;
        while k < comp.len() {
            let v = comp[k];
            k += 1;
            for &w in &rev[v] {
                if !assigned[w] { assigned[w] = true; comp.push(w); }
            }
        }
        if comp.len() > 1 || self_call[s] {
            let mut members: Vec<u64> = comp.into_iter().map(|i| ids[i]).collect();
            members.sort_unstable();
            out.push(members);
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::components;

    #[test]
    fn a_chain_is_not_recursive() { assert!(components(&[(1, 2), (2, 3)]).is_empty()); }
    #[test]
    fn a_self_call_is_recursive() { assert_eq!(components(&[(1, 1), (1, 2)]), vec![vec![1]]); }
    #[test]
    fn mutual_recursion_is_one_component() { assert_eq!(components(&[(1, 2), (2, 3), (3, 1), (3, 4)]), vec![vec![1, 2, 3]]); }
    #[test]
    fn two_separate_cycles_stay_separate() { assert_eq!(components(&[(1, 2), (2, 1), (2, 3), (3, 4), (4, 3)]), vec![vec![1, 2], vec![3, 4]]); }
    #[test]
    fn a_diamond_is_not_a_cycle() { assert!(components(&[(1, 2), (1, 3), (2, 4), (3, 4)]).is_empty()); }
}
