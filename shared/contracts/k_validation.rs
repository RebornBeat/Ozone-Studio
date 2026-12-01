//! K-ALGORITHM: consecutive YES/NO validation — the assurance primitive.
//!
//! Single source of truth, included by the host crate AND pipeline crates via
//! `#[path]` (the ozone_serve pattern). Pure logic + policy live here; the
//! executor call stays contextual (each side meters through its own path).
//!
//! Policy note: strength (5 consecutive) is a parameter, not a law of nature —
//! this is the seed of the K-algorithm registry where validation strategies
//! are registered and selectable.

use serde_json::Value;

/// Default assurance strength: N consecutive affirmations required.
pub const DEFAULT_STRENGTH: u32 = 5;

/// THE vote strength every yes/no validation uses: the host exports the live registry preset as
/// `OZONE_VALIDATION_STRENGTH` (config `[k_algorithms] validation_preset` — the preset LADDER:
/// "paranoid-7" / "strict-5" (default) / "lenient-3" / "light-2" / "flash-1"); pipelines inherit it.
/// Falls back to `DEFAULT_STRENGTH` when unset (standalone runs, tests). Never 0.
pub fn configured_strength() -> u32 {
    std::env::var("OZONE_VALIDATION_STRENGTH")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(DEFAULT_STRENGTH)
}

/// Preset name → vote count. The registry and the config both speak these names.
/// Returns None for an unknown name (callers keep their own default).
pub fn preset_strength(name: &str) -> Option<u32> {
    let n = name.trim().to_ascii_lowercase();
    match n.as_str() {
        "paranoid-7" | "paranoid" => Some(7),
        "strict-5" | "strict" => Some(5),
        "lenient-3" | "lenient" => Some(3),
        "light-2" | "light" => Some(2),
        "flash-1" | "flash" => Some(1),
        _ => None,
    }
}

/// Selector for validation strategy strength (registry seed).
#[derive(Debug, Clone, Copy)]
pub struct ValidationPolicy {
    pub strength: u32,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self { strength: DEFAULT_STRENGTH }
    }
}

/// Sampling temperature for validation votes: 0.0 — a yes/no vote on a correct event should come back the same every time; noise would
/// only cause spurious NOs (rejections and re-proposals). (A 0.5 setting was tried and reverted on operator ruling, 2026-11-06.)
pub const VOTE_TEMPERATURE: f64 = 0.0;

/// The strict one-word YES/NO instruction. Delivered as `system_prompt` — the key the prompt pipeline's `PromptInput` actually reads
/// (it was `system_context`, which `PromptInput` never had: serde dropped it, so every vote went out WITHOUT the "answer with one
/// JSON object" instruction and small/reasoning models wrote prose, which parses as non-affirming).
pub const YES_NO_INSTRUCTION: &str = "Answer strictly with one JSON object: {\"answer\": \"YES\"} or {\"answer\": \"NO\"}. No explanation. No markdown.";

/// Build the strict one-word YES/NO request (the standardized question form). The question itself is sent WHOLE; the instruction is
/// ALSO appended to the prompt so a backend that ignores system prompts still receives it.
pub fn yes_no_input(question: &str) -> Value {
    let mut input = serde_json::json!({
        "prompt": format!("{question}\n\n{YES_NO_INSTRUCTION}"),
        "max_tokens": 20,
        "temperature": VOTE_TEMPERATURE,
        "system_prompt": YES_NO_INSTRUCTION
    });
    // `[optimization] vote_reasoning = "off"` (env OZONE_OPT_VOTE_REASONING=off): ask the provider not to spend hidden reasoning on a
    // one-word vote (measured median ~1,000 tokens per vote). Default = provider default (no `reasoning` key sent).
    if std::env::var("OZONE_OPT_VOTE_REASONING").map(|v| v.eq_ignore_ascii_case("off")).unwrap_or(false) {
        input["reasoning"] = serde_json::json!({"enabled": false});
    }
    input
}

/// Parse a YES/NO response body. None = unparseable (treated as non-affirming).
pub fn parse_yes_no(raw: &str) -> Option<bool> {
    let trimmed = raw.trim();
    // A reply that is exactly YES or NO (an agent's `{"answer":"YES"}` reaches the host unwrapped to its `answer` text by the prompt pipeline's
    // reply reader — found live 2026-11-16: every such vote was read as "no answer"). Exactly the word, nothing around it: prose is still not a vote.
    let bare = trimmed.trim_matches(|c: char| c == '"' || c == '\'' || c == '.' || c.is_whitespace());
    if bare.eq_ignore_ascii_case("YES") {
        return Some(true);
    }
    if bare.eq_ignore_ascii_case("NO") {
        return Some(false);
    }
    // S11 (2026-12-01): read EVERY JSON object in the reply that carries an `answer`, not one slice from the first `{` to the last `}`. A small
    // model that kept talking after `{"answer": "YES"}` made that slice span prose and a second fragment, so a real YES parsed as "no answer".
    // All answers found must agree; a reply holding both YES and NO is not a vote (never pick-first: confetti doctrine).
    let mut found: Option<bool> = None;
    for (i, _) in trimmed.match_indices('{') {
        let mut it = serde_json::Deserializer::from_str(&trimmed[i..]).into_iter::<Value>();
        let Some(Ok(v)) = it.next() else { continue };
        let this = match v.get("answer").and_then(|a| a.as_str()) {
            Some(a) if a.eq_ignore_ascii_case("YES") => true,
            Some(a) if a.eq_ignore_ascii_case("NO") => false,
            _ => continue,
        };
        match found {
            None => found = Some(this),
            Some(prev) if prev != this => return None,
            _ => {}
        }
    }
    found
}

/// OPTIMIZED ROUTE switch (config `[optimization] concurrent_votes` / `profile = "high_end"`, exported by the host as
/// `OZONE_OPT_CONCURRENT_VOTES=1`). Standard route (default, local models, constrained setups) = fully sequential.
pub fn optimized_votes_enabled() -> bool {
    std::env::var("OZONE_OPT_CONCURRENT_VOTES").map(|v| v == "1").unwrap_or(false)
}

/// K-ALG: THE consecutive-vote primitive — ONE implementation for the host (AMT validation) and every pipeline (the text modality's
/// 5x order/boundary checks). Requires `policy.strength` answers that ALL equal `want`; the FIRST vote always gates (a first
/// non-match stops after ONE call, on both routes). STANDARD route: the remaining votes run one after another with early abort.
/// OPTIMIZED route (`optimized_votes_enabled()`): when exactly 4 votes remain (strength 5, the strict default) they run
/// CONCURRENTLY — identical, independent asks, same all-must-agree decision. `ask` is the contextual, metered oracle (one call per
/// invocation, question already closed over).
pub async fn confirm_consecutive_with<F, Fut>(ask: F, policy: &ValidationPolicy, want: bool) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<bool>>,
{
    confirm_consecutive_with_backoff(ask, policy, want, 5_000).await
}

/// T4 (operator 2026-12-01: "failure pauses and resumes"; register S2): a vote that FAILED (the call errored, or its reply was not a vote)
/// is NOT a "no". It is asked again after a pause that grows (base ms, doubling, held at 60 s), until it is a real YES or NO; each retry is
/// logged with its count. Fail-closed is unchanged: nothing is confirmed without real matching answers; a gate that cannot get an answer
/// WAITS ("Gates That Cannot Judge Await"). Before T4 a failure counted as a contrary vote, so a rate-limited provider rejected text it
/// never read (live 2026-12-01: two transcript lines rejected on failed votes). `base_ms` is a parameter so tests do not sleep for seconds.
/// E14 (2026-12-01): every T4 re-ask is also a capture row (`<data>/model_calls/vote_retries.jsonl`: ts, attempt, wait, the caller's
/// origin) — it was an eprintln only. Plain append (this contract is shared by the host and pipeline crates; no host modules here). A
/// failed append is reported on stderr, never fatal to the vote.
/// HIT capture for every judgement made OUTSIDE the host (2026-12-01, "all hits for training"): the pipeline crates (text votes, the E10
/// judgement sites) append the same row the host's `keyword_program::record_judgment` writes to `<data>/judgment_samples.jsonl` — `ts_ms`,
/// `kind`, `subject`, `request`, `question`, `yes`, `strength` — so every yes/no verdict, kept or rejected, is a labelled training sample.
/// Plain append (shared by the host and the pipeline crates); never rotated or limited; a failed append is reported, never fatal.
pub fn record_judgment_sample(kind: &str, subject: &str, request: &str, question: &str, yes: bool, strength: u32) {
    use std::io::Write;
    if std::env::var("OZONE_KEYWORD_HITS").map(|v| v == "0").unwrap_or(false) {
        return;
    }
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let ts_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let row = serde_json::json!({ "ts_ms": ts_ms, "trace": "", "kind": kind, "subject_id": serde_json::Value::Null, "subject": subject, "request": request, "question": question, "yes": yes, "strength": strength });
    let res = std::fs::create_dir_all(&data_dir).and_then(|_| {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(format!("{data_dir}/judgment_samples.jsonl"))?;
        writeln!(f, "{row}")
    });
    if let Err(e) = res {
        eprintln!("k_validation: could not record the judgment sample: {e}");
    }
}

fn record_vote_retry(attempt: u32, wait_ms: u64) {
    use std::io::Write;
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let dir = format!("{data_dir}/model_calls");
    let origin = std::env::var("OZONE_ORIGIN").ok().and_then(|o| serde_json::from_str::<serde_json::Value>(&o).ok());
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let row = serde_json::json!({ "ts_unix": secs, "attempt": attempt, "wait_ms": wait_ms, "origin": origin, "pid": std::process::id() });
    let res = std::fs::create_dir_all(&dir).and_then(|_| {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/vote_retries.jsonl"))?;
        writeln!(f, "{row}")
    });
    if let Err(e) = res {
        eprintln!("k_validation: could not record the vote retry row: {e}");
    }
}

pub async fn confirm_consecutive_with_backoff<F, Fut>(mut ask: F, policy: &ValidationPolicy, want: bool, base_ms: u64) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<bool>>,
{
    if policy.strength == 0 {
        return true;
    }
    async fn answered<F, Fut>(ask: &mut F, first: Option<bool>, base_ms: u64) -> bool
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Option<bool>>,
    {
        let mut got = first;
        let mut attempt: u32 = 0;
        loop {
            if let Some(v) = got {
                return v;
            }
            attempt += 1;
            let wait = base_ms.saturating_mul(1u64 << attempt.min(10).saturating_sub(1)).min(60_000);
            eprintln!("k_validation: vote FAILED (no YES/NO answer): retry {attempt} after {wait} ms (a failed vote is never counted as a no)");
            record_vote_retry(attempt, wait);
            tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
            got = ask().await;
        }
    }
    let first = ask().await;
    if answered(&mut ask, first, base_ms).await != want {
        return false;
    }
    let rest = policy.strength - 1;
    if optimized_votes_enabled() && rest == 4 {
        let (a, b, c, d) = tokio::join!(ask(), ask(), ask(), ask());
        for v in [a, b, c, d] {
            if answered(&mut ask, v, base_ms).await != want {
                return false;
            }
        }
        return true;
    }
    for _ in 0..rest {
        let v = ask().await;
        if answered(&mut ask, v, base_ms).await != want {
            return false;
        }
    }
    true
}

/// K-ALG: require `policy.strength` CONSECUTIVE YES answers (see `confirm_consecutive_with`).
pub async fn confirm_consecutive_yes_with<F, Fut>(ask: F, policy: &ValidationPolicy) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<bool>>,
{
    confirm_consecutive_with(ask, policy, true).await
}

/// K-ALG: require `policy.strength` CONSECUTIVE NO answers (see `confirm_consecutive_with`).
pub async fn confirm_consecutive_no_with<F, Fut>(ask: F, policy: &ValidationPolicy) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<bool>>,
{
    confirm_consecutive_with(ask, policy, false).await
}

#[cfg(test)]
mod tests {
    // 2026-11-30: these tests set / depend on PROCESS-WIDE env (OZONE_OPT_CONCURRENT_VOTES, OZONE_VALIDATION_STRENGTH). Run in parallel they
    // raced (first_rejection_aborts saw 5 calls when another test had switched the concurrent route on). One lock serialises them.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    use super::*;

    #[test]
    fn a_bare_yes_or_no_is_a_vote_but_prose_is_not() {
        assert_eq!(parse_yes_no("YES"), Some(true));
        assert_eq!(parse_yes_no(" \"no\". "), Some(false));
        assert_eq!(parse_yes_no("{\"answer\": \"YES\"}"), Some(true));
        assert_eq!(parse_yes_no("Yes, it does provide that"), None);
        assert_eq!(parse_yes_no("maybe"), None);
        // S11 (2026-12-01), real BitNet replies: a YES followed by prose holding another brace fragment is still YES …
        assert_eq!(parse_yes_no("<|im_sep|> {\"answer\": \"YES\"}<|im_sep|> \n\nThis answer indicates … the strict format {\"answer\": \"YES\" nor \"NO\".}<|im_sep|> {\"answer\": \"YES\"}<|im_sep|> more"), Some(true));
        // … the model's own template output (fenced JSON) is YES …
        assert_eq!(parse_yes_no("```json\n{\n    \"answer\": \"YES\"\n}\n```"), Some(true));
        // … and a reply carrying both answers is no vote (never pick-first)
        assert_eq!(parse_yes_no("{\"answer\": \"YES\"} or maybe {\"answer\": \"NO\"}"), None);
    }

    #[tokio::test]
    async fn one_primitive_both_routes_same_decision_and_first_vote_gates() {
        let _env = env_lock();
        // the env switch is process-global: exercise both routes sequentially inside ONE test
        for optimized in ["0", "1"] {
            std::env::set_var("OZONE_OPT_CONCURRENT_VOTES", optimized);
            let policy = ValidationPolicy::default();
            let calls = std::sync::atomic::AtomicU32::new(0);
            let all_yes = confirm_consecutive_with(
                || {
                    calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    async { Some(true) }
                },
                &policy,
                true,
            )
            .await;
            assert!(all_yes);
            assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), DEFAULT_STRENGTH, "route {optimized}: a pass costs exactly N votes");
            let calls = std::sync::atomic::AtomicU32::new(0);
            let first_no = confirm_consecutive_with(
                || {
                    calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    async { Some(false) }
                },
                &policy,
                true,
            )
            .await;
            assert!(!first_no);
            assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1, "route {optimized}: the first vote gates");
            let n = std::sync::atomic::AtomicU32::new(0);
            let late_no = confirm_consecutive_with(
                || {
                    let k = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    async move { Some(k != 3) }
                },
                &policy,
                true,
            )
            .await;
            assert!(!late_no, "route {optimized}: any dissent fails the check");
        }
        std::env::remove_var("OZONE_OPT_CONCURRENT_VOTES");
    }

    #[test]
    fn configured_strength_reads_env_and_never_returns_zero() {
        let _env = env_lock();
        // OZONE_VALIDATION_STRENGTH is read by nothing else in this crate's tests
        std::env::remove_var("OZONE_VALIDATION_STRENGTH");
        assert_eq!(configured_strength(), DEFAULT_STRENGTH);
        std::env::set_var("OZONE_VALIDATION_STRENGTH", "3");
        assert_eq!(configured_strength(), 3);
        std::env::set_var("OZONE_VALIDATION_STRENGTH", "0");
        assert_eq!(configured_strength(), DEFAULT_STRENGTH, "0 is never a valid strength");
        std::env::set_var("OZONE_VALIDATION_STRENGTH", "many");
        assert_eq!(configured_strength(), DEFAULT_STRENGTH);
        std::env::remove_var("OZONE_VALIDATION_STRENGTH");
    }

    #[test]
    fn yes_no_input_uses_keys_the_prompt_pipeline_reads() {
        let v = yes_no_input("Is the sky blue?");
        // only PromptInput keys: no dropped fields
        for k in v.as_object().unwrap().keys() {
            assert!(["prompt", "system_prompt", "temperature", "max_tokens", "reasoning"].contains(&k.as_str()), "key {k} would be silently dropped");
        }
        assert!(v["prompt"].as_str().unwrap().starts_with("Is the sky blue?"));
        assert!(v["system_prompt"].as_str().unwrap().contains("\"answer\""));
        assert_eq!(v["temperature"].as_f64().unwrap(), 0.0, "yes/no votes are deterministic: no sampling noise");
    }

    #[tokio::test]
    async fn yes_strength_requires_consecutive() {
        let _env = env_lock();
        let mut calls = 0u32;
        let policy = ValidationPolicy::default();
        assert!(confirm_consecutive_yes_with(
            || {
                calls += 1;
                async move { Some(true) }
            },
            &policy
        )
        .await);
        assert_eq!(calls, DEFAULT_STRENGTH);
    }

    #[tokio::test]
    async fn first_rejection_aborts() {
        let _env = env_lock();
        let mut calls = 0u32;
        let policy = ValidationPolicy::default();
        assert!(!confirm_consecutive_yes_with(
            || {
                calls += 1;
                async move { if calls == 1 { Some(true) } else { Some(false) } }
            },
            &policy
        )
        .await);
        assert_eq!(calls, 2); // aborted on the first non-affirming answer
    }

    #[test]
    fn parse_handles_wrapped_json() {
        assert_eq!(parse_yes_no("{\"answer\": \"YES\"}"), Some(true));
        assert_eq!(
            parse_yes_no("sure: {\"answer\": \"NO\"} done"),
            Some(false)
        );
        assert_eq!(parse_yes_no("garbage"), None);
    }

    #[tokio::test]
    async fn a_failed_vote_is_asked_again_never_counted_as_no() {
        // T4: None (failed / unparseable) is retried; only a real answer decides
        let policy = ValidationPolicy { strength: 3 };
        let seq = std::sync::Arc::new(std::sync::Mutex::new(vec![None, Some(true), None, None, Some(true), Some(true)].into_iter()));
        let s2 = seq.clone();
        let ok = confirm_consecutive_with_backoff(move || { let s = s2.clone(); async move { s.lock().unwrap().next().flatten_opt() } }, &policy, true, 1).await;
        assert!(ok, "failures were retried and three real YES confirmed");
        // a failure followed by a real NO refuses (fail-closed unchanged)
        let seq = std::sync::Arc::new(std::sync::Mutex::new(vec![None, Some(false)].into_iter()));
        let s3 = seq.clone();
        let refused = confirm_consecutive_with_backoff(move || { let s = s3.clone(); async move { s.lock().unwrap().next().flatten_opt() } }, &ValidationPolicy { strength: 5 }, true, 1).await;
        assert!(!refused);
    }

    trait FlattenOpt { fn flatten_opt(self) -> Option<bool>; }
    impl FlattenOpt for Option<Option<bool>> { fn flatten_opt(self) -> Option<bool> { self.flatten() } }

}
