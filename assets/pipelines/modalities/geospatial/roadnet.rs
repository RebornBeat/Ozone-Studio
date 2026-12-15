//! ROAD NETWORK from stated routes (2026-12-15; EDITED, to test). DEFINITION: a JUNCTION is a vertex that two or more route-vertex occurrences share EXACTLY (the same stored longitude and latitude: OSM
//! ways that meet share a node, so their vertex is identical), or the first or last vertex of a route. A STRETCH is the part of one route between two consecutive junctions along it. A vertex that two
//! routes merely CROSS over without sharing is NOT a junction (an over- or underpass: the operator's call, stated in the existing connectivity block); nothing is snapped or guessed. A vertex a single route
//! visits twice (a loop) counts twice, so it is a junction. The stretch's length is the geodesic length of its own points (geodesy::path_length_m). Nothing is capped.
use crate::geodesy;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Junction { pub point: [f64; 2], pub routes: Vec<u64>, pub stretch_ends: usize }
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch { pub route_id: u64, pub from: usize, pub to: usize, pub length_m: f64, pub vertices: usize }

fn key(p: &[f64; 2]) -> (u64, u64) { (p[0].to_bits(), p[1].to_bits()) }

/// routes: (route id, vertices as [lon, lat]). Returns the junctions and the stretches (indices into the junction list).
pub fn build(routes: &[(u64, Vec<[f64; 2]>)]) -> (Vec<Junction>, Vec<Stretch>) {
    let mut seen: HashMap<(u64, u64), usize> = HashMap::new();
    for (_, pts) in routes { for p in pts { *seen.entry(key(p)).or_insert(0) += 1; } }
    let mut index: HashMap<(u64, u64), usize> = HashMap::new(); let mut junctions: Vec<Junction> = Vec::new();
    let mut stretches: Vec<Stretch> = Vec::new(); let mut fallbacks = 0usize;
    let is_junction = |k: &(u64, u64), i: usize, n: usize| seen.get(k).copied().unwrap_or(0) >= 2 || i == 0 || i + 1 == n;
    for (rid, pts) in routes {
        if pts.len() < 2 { continue; }
        let mut last: Option<(usize, usize)> = None;   // (junction index, vertex index along this route)
        for (i, p) in pts.iter().enumerate() {
            let k = key(p);
            if !is_junction(&k, i, pts.len()) { continue; }
            let j = *index.entry(k).or_insert_with(|| { junctions.push(Junction { point: *p, routes: Vec::new(), stretch_ends: 0 }); junctions.len() - 1 });
            if !junctions[j].routes.contains(rid) { junctions[j].routes.push(*rid); }
            if let Some((from, vi)) = last {
                let part = &pts[vi..=i];
                stretches.push(Stretch { route_id: *rid, from, to: j, length_m: geodesy::path_length_m(part, &mut fallbacks), vertices: part.len() });
                junctions[from].stretch_ends += 1; junctions[j].stretch_ends += 1;
            }
            last = Some((j, i));
        }
    }
    (junctions, stretches)
}

#[cfg(test)]
mod tests {
    use super::*;
    // a T: route 1 runs A - B - C along the equator, route 2 starts at B (a vertex route 1 passes through) and goes north to D
    fn t() -> Vec<(u64, Vec<[f64; 2]>)> { vec![(1, vec![[0.0, 0.0], [0.001, 0.0], [0.002, 0.0]]), (2, vec![[0.001, 0.0], [0.001, 0.001]])] }
    #[test] fn a_vertex_one_route_ends_at_and_another_passes_through_is_a_junction_and_splits_the_road() {
        let (j, s) = build(&t());
        assert_eq!(j.len(), 4);                                   // A, B, C, D
        let b = j.iter().position(|x| x.point == [0.001, 0.0]).unwrap();
        assert_eq!(j[b].stretch_ends, 3); assert_eq!(j[b].routes, vec![1, 2]);
        assert_eq!(s.len(), 3);                                   // A-B, B-C (route 1), B-D (route 2)
        assert!(s.iter().any(|x| x.route_id == 1 && x.vertices == 2));
    }
    #[test] fn two_routes_that_cross_without_sharing_a_vertex_are_not_joined() {
        let r = vec![(1, vec![[0.0, 0.0], [0.002, 0.002]]), (2, vec![[0.0, 0.002], [0.002, 0.0]])];
        let (j, s) = build(&r); assert_eq!(j.len(), 4); assert_eq!(s.len(), 2); assert!(j.iter().all(|x| x.routes.len() == 1));
    }
    #[test] fn a_closed_loop_with_nothing_else_is_one_junction_and_one_stretch_back_to_itself() {
        let r = vec![(7, vec![[0.0, 0.0], [0.001, 0.0], [0.001, 0.001], [0.0, 0.0]])];
        let (j, s) = build(&r); assert_eq!(j.len(), 1); assert_eq!(s.len(), 1); assert_eq!((s[0].from, s[0].to), (0, 0)); assert_eq!(j[0].stretch_ends, 2);
    }
    #[test] fn the_stretches_of_a_route_add_up_to_the_length_of_the_whole_route() {
        let (_, s) = build(&t()); let mut fb = 0;
        let whole = geodesy::path_length_m(&t()[0].1, &mut fb);
        let sum: f64 = s.iter().filter(|x| x.route_id == 1).map(|x| x.length_m).sum();
        assert!((whole - sum).abs() < 1e-6, "{whole} vs {sum}");
    }
    #[test] fn a_route_that_shares_a_vertex_with_nothing_has_two_junctions_its_ends() {
        let (j, s) = build(&[(3, vec![[1.0, 1.0], [1.001, 1.0], [1.002, 1.0]])]); assert_eq!(j.len(), 2); assert_eq!(s.len(), 1); assert_eq!(s[0].vertices, 3);
    }
}
