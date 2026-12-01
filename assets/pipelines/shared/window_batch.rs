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

/// How many items fit one call when only each item's prompt SIZE in chars is known (the prompt list is built later). Same budget as
/// [`first_batch_len`]; ≥ 1 when non-empty.
pub fn fit_count_by_chars(item_chars: &[usize], scaffold: &str, output_reserve_tokens: usize) -> usize {
    batches(item_chars, scaffold, output_reserve_tokens, |c| " ".repeat(*c)).first().map(|r| r.len()).unwrap_or(0)
}

/// ALL-PAIRS relationship coverage (shape B′, the geospatial / CAD design of 2026-11-27) with a WINDOW-DERIVED batch size and NO recursion:
/// items are cut into consecutive batches of `k` = half of what one call holds, and every (i ≤ j) pair of batches is one prompt (batch i
/// alone when i == j), so every item pair appears in some prompt and each prompt holds ≤ 2k ≤ one call's fit. Returns index ranges to
/// concatenate per prompt. One batch (everything fits) → one prompt.
pub fn all_pairs_plan(item_chars: &[usize], scaffold: &str, output_reserve_tokens: usize) -> Vec<Vec<std::ops::Range<usize>>> {
    let n = item_chars.len();
    if n == 0 {
        return vec![];
    }
    let fit = fit_count_by_chars(item_chars, scaffold, output_reserve_tokens).max(1);
    if fit >= n {
        return vec![vec![0..n]];
    }
    let k = (fit / 2).max(1);
    let chunks: Vec<std::ops::Range<usize>> = (0..n).step_by(k).map(|a| a..(a + k).min(n)).collect();
    let mut plan = Vec::new();
    for i in 0..chunks.len() {
        for j in i..chunks.len() {
            if i == j {
                plan.push(vec![chunks[i].clone()]);
            } else {
                plan.push(vec![chunks[i].clone(), chunks[j].clone()]);
            }
        }
    }
    plan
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

    #[test]
    fn all_pairs_plan_covers_every_pair() {
        std::env::set_var("OZONE_READING_WINDOW", "1200");
        let sizes = vec![300usize; 23];
        let plan = all_pairs_plan(&sizes, "", 100);
        assert!(plan.len() > 1);
        for a in 0..23 {
            for b in (a + 1)..23 {
                assert!(plan.iter().any(|p| p.iter().any(|r| r.contains(&a)) && p.iter().any(|r| r.contains(&b))), "pair {a},{b} never together");
            }
        }
    }
}
