//! SHARED SET-SIMILARITY NEIGHBOURS (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14). One implementation for every modality's SimilarTo NOMINATOR
//! (chemistry fingerprints, DNA k-mers, code identifier shingles …): exact Jaccard (= Tanimoto on sets) over ALL pairs, no sampling, no cap; for each item its `k`
//! nearest others with ties at the k-th value all kept. Output rows are CANDIDATES for the relationship-judgement call site (tools/voicebox-presentation/
//! judge_relationships.py), never edges — there is no similarity threshold anywhere. Items with an empty set are rejected with a reason.
use std::collections::BTreeSet;

/// FNV-1a over bytes — the stable hash every caller uses for its set elements (k-mers, shingles), so sets compare across runs and machines.
pub fn fnv(bytes: &[u8]) -> u64 { let mut h: u64 = 0xcbf29ce484222325; for b in bytes { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); } h }

pub fn jaccard(a: &BTreeSet<u64>, b: &BTreeSet<u64>) -> f64 { let i = a.intersection(b).count() as f64; let u = a.len() as f64 + b.len() as f64 - i; if u == 0.0 { 0.0 } else { i / u } }

/// `measure` names the set and the similarity in every result (e.g. "jaccard of canonical 11-mers").
pub fn neighbours(items: Vec<(String, BTreeSet<u64>)>, k: usize, measure: &str) -> serde_json::Value {
    let (ok, empty): (Vec<_>, Vec<_>) = items.into_iter().partition(|(_, s)| !s.is_empty());
    let rows: Vec<serde_json::Value> = ok.iter().enumerate().map(|(i, (id, sa))| {
        let mut sims: Vec<(f64, &String)> = ok.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, (jd, sb))| (jaccard(sa, sb), jd)).collect();
        sims.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let cut = sims.get(k.max(1) - 1).map(|x| x.0);
        let keep: Vec<serde_json::Value> = sims.iter().filter(|x| cut.map_or(false, |c| x.0 >= c)).map(|(t, jd)| serde_json::json!({"id": jd, "similarity": t})).collect();
        serde_json::json!({"id": id, "set_size": sa.len(), "neighbours": keep})
    }).collect();
    serde_json::json!({"items": rows, "rejected": empty.iter().map(|(id, _)| serde_json::json!({"id": id, "error": "empty set (nothing to compare)"})).collect::<Vec<_>>(),
        "measure": measure, "basis": format!("{measure}; all pairs, k = {k} nearest per item with ties kept — CANDIDATES for relationship judgement, never edges")})
}
