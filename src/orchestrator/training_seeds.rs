//! H7 — SPAN-OUT SEEDS for a training / testing campaign (written 2026-11-25; EDITED, not yet compiled or tested). A training step in a blueprint needs CONTEXT (what corpus, which profile, what the last gates said, which gaps are known) the same way every other step does: seeds go to `span_out`, which
//! expands best-first along the captured relationships under a token budget — the LLM-facing digest. The NUMERIC work of the step does not use this (it uses the complete analytic reader, `graph_index`, and mergeable aggregates): two readers, one graph, neither samples silently.
//! Seed scores follow the convention of `span_out` (1.0 = literally what the step is about; lower = supporting): corpus nodes and the profile 1.0, the latest gate / validation records 0.8, known-gap and wanted records 0.5.
use super::span_out::SpanSeed;

/// Build the seed list for a training campaign step from graph container ids the step knows (supplied by the blueprint step from a `graph_query` result — e.g. all `Corpus` containers of the campaign, the `Profile` being fitted, `Gate`/`Validation` records of the last run, `Wanted` records).
pub fn training_seeds(corpus_ids: &[u64], profile_id: Option<u64>, gate_ids: &[u64], gap_ids: &[u64]) -> Vec<SpanSeed> {
    let mut seeds: Vec<SpanSeed> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |id: u64, score: f32, why: &str| { if seen.insert(id) { seeds.push(SpanSeed::new(id, score, why)); } };
    for id in corpus_ids { push(*id, 1.0, "training corpus"); }
    if let Some(p) = profile_id { push(p, 1.0, "profile being fitted"); }
    for id in gate_ids { push(*id, 0.8, "latest gate / validation record"); }
    for id in gap_ids { push(*id, 0.5, "known gap / wanted data"); }
    seeds
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeds_are_ordered_by_role_and_deduplicated() {
        let s = training_seeds(&[10, 11], Some(20), &[30, 10], &[40]);
        assert_eq!(s.iter().map(|x| x.id).collect::<Vec<_>>(), vec![10, 11, 20, 30, 40]);
        assert!((s[0].score - 1.0).abs() < 1e-6 && (s[3].score - 0.8).abs() < 1e-6 && (s[4].score - 0.5).abs() < 1e-6);
    }
}
