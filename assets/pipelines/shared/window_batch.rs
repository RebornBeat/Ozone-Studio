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
//!
//! THE REPLY IS PART OF THE CHUNK (2026-12-05, register step 0). `batches` sizes a batch for what the model READS and leaves the reply
//! to a reservation the call site states; nothing checked that the batch's answers fitted that reservation. Since the batch grew with
//! the window, a larger model was shown more and answered in the same few hundred tokens — a cut reply did not parse and became an
//! empty result with success. `batches_with_reply` charges every item its prompt size AND the reply it asks for, so the batch is what
//! fits the window including its answers, and the call sends `reply_budget_tokens` for its own batch (derived, never a literal).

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

/// Tokens of the JSON array around a batch's rows (brackets, commas, whitespace): the fixed part of a reply.
const REPLY_ARRAY_OVERHEAD_TOKENS: usize = 24;
/// The host's own per-call overhead: prompt + system + reply + this must fit the window (`src/orchestrator/window_chunk.rs`).
const HOST_CALL_OVERHEAD_TOKENS: usize = 256;

/// The `max_tokens` of one call over a batch: the reply each item asks for, plus the array. DERIVED from the batch, never a literal.
pub fn reply_budget_tokens(items_in_batch: usize, reply_item_tokens: usize) -> usize {
    items_in_batch * reply_item_tokens + REPLY_ARRAY_OVERHEAD_TOKENS
}

/// Token budget for the PROMPT AND THE REPLY of one call together: window − scaffold − the 512 safety reserve − the host's overhead −
/// the reply array. Every item is charged `est(item) + 2 + reply_item_tokens` against it.
fn prompt_and_reply_budget(window: usize, scaffold: &str) -> usize {
    window.saturating_sub(est(scaffold) + 512 + HOST_CALL_OVERHEAD_TOKENS + REPLY_ARRAY_OVERHEAD_TOKENS).max(256)
}

/// Like [`batches`], but the batch must fit the reading window INCLUDING ITS REPLY: every item is charged its prompt size and the
/// reply it asks for (`reply_item_tokens`: what one item's answer costs in the shape the prompt requests). The call then sends
/// [`reply_budget_tokens`] for its own batch. `scaffold` is the prompt with no items in it — pass it whole, it is what is charged.
pub fn batches_with_reply<T, F: Fn(&T) -> String>(items: &[T], scaffold: &str, reply_item_tokens: usize, size_of: F) -> Vec<std::ops::Range<usize>> {
    batches_with_reply_in(reading_window_tokens().0, items, scaffold, reply_item_tokens, size_of)
}

/// [`batches_with_reply`] for a stated window: the testable form.
pub fn batches_with_reply_in<T, F: Fn(&T) -> String>(window: usize, items: &[T], scaffold: &str, reply_item_tokens: usize, size_of: F) -> Vec<std::ops::Range<usize>> {
    let budget = prompt_and_reply_budget(window, scaffold);
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut used = 0usize;
    for (i, it) in items.iter().enumerate() {
        let t = est(&size_of(it)) + 2 + reply_item_tokens; // + list separator; + the item's answer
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

/// How many leading items of `items` fit one call, reply included (≥ 1 when non-empty) — for the recursive call sites, as
/// [`first_batch_len`]. Split there and recurse: every item is still sent.
pub fn first_batch_len_with_reply<T, F: Fn(&T) -> String>(items: &[T], scaffold: &str, reply_item_tokens: usize, size_of: F) -> usize {
    batches_with_reply(items, scaffold, reply_item_tokens, size_of).first().map(|r| r.len()).unwrap_or(0)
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
    fn a_batch_fits_the_window_including_its_reply() {
        // 10,000 items of about 50 prompt tokens, each asking a 40-token answer, in a 2,000-token window behind a 200-token scaffold
        let items: Vec<String> = (0..10_000).map(|i| format!("item {i} {}", "x".repeat(190))).collect();
        let (window, scaffold, reply_item) = (2_000usize, "s".repeat(800), 40usize);
        let bs = batches_with_reply_in(window, &items, &scaffold, reply_item, |s| s.clone());
        let mut next = 0usize;
        for r in &bs {
            assert_eq!(r.start, next);
            let prompt = est(&scaffold) + r.clone().map(|i| est(&items[i]) + 2).sum::<usize>();
            let reply = reply_budget_tokens(r.len(), reply_item);
            // the whole call fits the window: prompt + reply + the host's overhead
            assert!(prompt + reply + 256 <= window, "a call of {} items does not fit", r.len());
            // and the batch is full: one more item, with its answer, would exceed the budget
            if r.end < items.len() {
                let with_one_more: usize = r.clone().chain(std::iter::once(r.end)).map(|i| est(&items[i]) + 2 + reply_item).sum();
                assert!(with_one_more > prompt_and_reply_budget(window, &scaffold), "a batch of {} left room for another item", r.len());
            }
            next = r.end;
        }
        assert_eq!(next, items.len());
        assert!(bs.len() > 1);
        // the reply budget is the batch's own, and grows with it
        assert!(reply_budget_tokens(10, reply_item) > reply_budget_tokens(5, reply_item));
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
