//! The yes/no strength-N JUDGEMENT SITE for pipeline crates (included with `#[path]`; the crate must also include
//! `shared/contracts/k_validation.rs` as `mod k_validation`). E10, 2026-12-01 — register §Q / CALL_SITE_EXPANSION_REVIEW §A "NEEDS SITE".
//!
//! Doctrine: a static rule only NOMINATES; the judgement is a yes/no question carrying the real evidence, confirmed strength-N times
//! (`k_validation::configured_strength`), through the ONE vote primitive (`confirm_consecutive_with_backoff`: a failed / unreadable vote is
//! re-asked with backoff and never counted as a no — T4). No self-reported confidence; the answer is yes or no.
//!
//! `ask` is the crate's own model call (its `llm_zero_shot` / pipeline-9 call), taking the full prompt and returning the raw reply.

#![allow(dead_code)]

use crate::k_validation;

/// Is the answer to `question` YES, strength-N times in a row? (`want_yes` = false asks for N consecutive NOs instead.)
pub async fn confirm<F, Fut>(ask: F, question: &str, want_yes: bool) -> bool
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<String, String>>,
{
    let policy = k_validation::ValidationPolicy { strength: k_validation::configured_strength() };
    let full = format!("{question}\n\n{}", k_validation::YES_NO_INSTRUCTION);
    let ask_ref = &ask;
    let full_ref = &full;
    k_validation::confirm_consecutive_with_backoff(
        move || async move { ask_ref(full_ref.clone()).await.ok().and_then(|r| k_validation::parse_yes_no(&r)) },
        &policy,
        want_yes,
        5000,
    )
    .await
}

/// The record every judgement site writes beside its result: what the static rule nominated, the question, the verdict. Sites store it on
/// the edge / node they create (as metadata) so a nomination is never presented as a judgement.
pub fn verdict_record(site: &str, nominated_by: &str, question: &str, confirmed: bool) -> serde_json::Value {
    // every verdict is a labelled HIT for training (judgment_samples.jsonl), kept or rejected
    k_validation::record_judgment_sample(site, nominated_by, "", question, confirmed, k_validation::configured_strength());
    serde_json::json!({
        "judgement_site": site,
        "nominated_by": nominated_by,
        "question": question,
        "verdict": if confirmed { "yes" } else { "no" },
        "strength": k_validation::configured_strength(),
    })
}
