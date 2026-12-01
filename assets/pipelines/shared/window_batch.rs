//! Window-sized batching for pipeline model calls (included with `#[path]`; the crate must also include semantic_relations.rs). E9, 2026-12-01.
//! For INDEPENDENT per-item calls (classification). Relationship calls use semantic_relations::windows_for (overlapping windows) instead.
//!
//! Doctrine (never refuse / never cut for size — CHUNK): a call site that lists N items for a model sends EVERY item, in batches sized to
//! the READING model's window, never `.take(N)` (items past N were silently never sent — a cut). The batch size is DERIVED, not fixed:
//!   reading window (semantic_relations::reading_window_tokens: OZONE_READING_WINDOW = the smallest chain window, else OZONE_CONTEXT_LENGTH)
//!   − the call's output reservation − the prompt scaffold (the prompt with no items) − a safety reserve,
//! filled item by item with each item's real serialized size. An item larger than the budget goes alone (never cut here; the prompt
//! pipeline reports `context_truncated` honestly). Unknown window → the host's labelled conservative default (8192, "unknown").
//! Same token estimator as context_assemble.rs / the host (`len / 4 + 1`).

#![allow(dead_code)]

/// The reading window in tokens and where it came from ("reading_window" | "context_length" | "unknown").
/// ONE source of the reading window: `semantic_relations::reading_window_tokens` (the established relation-window design; every crate that
/// includes this file includes semantic_relations too). Unknown → the host's labelled conservative default (8192, run_spans::default_model_window).
pub fn reading_window_tokens() -> (usize, &'static str) {
    match crate::semantic_relations::reading_window_tokens() {
        Some(w) => (w, "reading_window"),
        None => (8192, "unknown"),
    }
}

fn est(text: &str) -> usize {
    text.len() / 4 + 1
}

/// Token budget for the ITEMS of one call: window − output reservation − scaffold − 512 safety reserve (the host's input_budget_tokens
/// reserve). Floored at 256 so a tiny window still makes progress one item at a time.
pub fn items_budget_tokens(scaffold: &str, output_reserve_tokens: usize) -> usize {
    let (w, _) = reading_window_tokens();
    w.saturating_sub(output_reserve_tokens + est(scaffold) + 512).max(256)
}

/// Split `items` into consecutive batches whose serialized size fits the items budget. Every item lands in exactly one batch, in order.
/// `size_of` returns an item's serialized text (what the prompt will carry for it).
pub fn batches<T, F: Fn(&T) -> String>(items: &[T], scaffold: &str, output_reserve_tokens: usize, size_of: F) -> Vec<std::ops::Range<usize>> {
    let budget = items_budget_tokens(scaffold, output_reserve_tokens);
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut used = 0usize;
    for (i, it) in items.iter().enumerate() {
        let t = est(&size_of(it)) + 2; // + list separator
        if i > start && used + t > budget {
            out.push(start..i);
            start = i;
            used = 0;
        }
        used += t;
    }
    if start < items.len() {
        out.push(start..items.len());
    }
    out
}

/// How many leading items of `items` fit one call (≥ 1 when items is non-empty). For recursive call sites: when this is < items.len(),
/// the site splits and recurses (the depth / geospatial / haptic pattern) — every item is still sent.
pub fn first_batch_len<T, F: Fn(&T) -> String>(items: &[T], scaffold: &str, output_reserve_tokens: usize, size_of: F) -> usize {
    batches(items, scaffold, output_reserve_tokens, size_of).first().map(|r| r.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_lands_in_exactly_one_batch_in_order() {
        std::env::set_var("OZONE_READING_WINDOW", "1200");
        let items: Vec<String> = (0..200).map(|i| format!("item number {i} with some descriptive text")).collect();
        let bs = batches(&items, "scaffold", 300, |s| s.clone());
        assert!(bs.len() > 1);
        let mut next = 0;
        for r in &bs {
            assert_eq!(r.start, next);
            assert!(!r.is_empty());
            next = r.end;
        }
        assert_eq!(next, items.len());
    }

    #[test]
    fn an_oversized_item_goes_alone_never_cut() {
        std::env::set_var("OZONE_READING_WINDOW", "1200");
        let items = vec!["a".repeat(10_000), "b".to_string()];
        let bs = batches(&items, "", 100, |s| s.clone());
        assert_eq!(bs, vec![0..1, 1..2]);
    }
}
