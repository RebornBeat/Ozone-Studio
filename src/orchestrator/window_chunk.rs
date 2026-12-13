//! WINDOW-FIT CHUNKING for a model call whose prompt does not fit the candidate model's context window (operator 2026-11-16: "it shouldn't send
//! 16.7k-token prompts to a 4k-context model … any model size can handle any prompt request"; doctrine "never refuse for size — chunk").
//!
//! Found live: a step call (`walk:pipeline-9`) reached the last fallback candidate, the 4K-context local BitNet model, with a 16,723-token prompt
//! and failed ("prompt is too long (16723 tokens, max 4092)"). Branch-discovery lanes already split by window (`lane_split`); every other call
//! site sent the whole prompt to whichever model was next. The chain walker still tries models that CAN hold the prompt first (the context-fit
//! pre-order); this runs only when the model about to be called cannot.
//!
//! How: the prompt keeps its opening instruction (HEAD) and its closing question / output format (TAIL) intact in every call. The middle
//! (CONTEXT) is cut into parts that each fit the window together with HEAD, TAIL and the output reserve; every part is read in its own call that
//! returns notes (verbatim facts, names, ids, numbers, rules), and the final call gets HEAD + all notes + TAIL. If the notes are still too long
//! the same step repeats on them, and a pass that does not make the text shorter fails LOUDLY (the candidate fails and the walk goes on): nothing
//! is silently truncated, and every part is read. The cuts are exact (the parts concatenate back to the CONTEXT).

use crate::orchestrator::PipelineExecutor;
use serde_json::{json, Value};
use std::sync::Arc;

const OUTPUT_RESERVE_MIN: u64 = 256;
const OVERHEAD_TOKENS: u64 = 256;

fn est(text: &str) -> u64 {
    crate::context_budget::estimate_tokens(text) as u64
}

fn input_parts(input: &Value) -> (String, String, u64) {
    let p = input.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let s = input.get("system_prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let out = input.get("max_tokens").and_then(|t| t.as_u64()).unwrap_or(512).max(OUTPUT_RESERVE_MIN);
    (p, s, out)
}

/// Does the call (prompt + system + output) fit a window of `window` tokens? A window of 0 means "unknown": treated as fitting.
pub(crate) fn fits(input: &Value, window: u64) -> bool {
    if window == 0 {
        return true;
    }
    let (p, s, out) = input_parts(input);
    est(&p) + est(&s) + out + OVERHEAD_TOKENS <= window
}

fn floor_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Cut at the nearest paragraph (blank line), else line, else char boundary at or before `target`.
fn cut_at(s: &str, target: usize) -> usize {
    let t = floor_boundary(s, target);
    if t == 0 {
        return 0;
    }
    let window = &s[..t];
    if let Some(p) = window.rfind("\n\n") {
        if p > t / 2 {
            return p + 2;
        }
    }
    if let Some(p) = window.rfind('\n') {
        if p > t / 2 {
            return p + 1;
        }
    }
    t
}

/// (head, context parts, tail): `head + parts.concat() + tail == prompt` exactly. `part_tokens` bounds each part.
pub(crate) fn split_prompt(prompt: &str, part_tokens: u64) -> (String, Vec<String>, String) {
    let head_end = cut_at(prompt, (prompt.len() / 12).min(2500));
    let tail_target = prompt.len().saturating_sub((prompt.len() / 8).min(4000));
    let tail_start = {
        let t = floor_boundary(prompt, tail_target).max(head_end);
        // the tail starts at a paragraph/line boundary at or after the target
        match prompt[t..].find("\n\n").or_else(|| prompt[t..].find('\n')) {
            Some(p) if t + p + 1 < prompt.len() => (t + p + 1).max(head_end),
            _ => t,
        }
    };
    let head = prompt[..head_end].to_string();
    let tail = prompt[tail_start..].to_string();
    let mut middle = &prompt[head_end..tail_start];
    let max_chars = (part_tokens.max(64) as usize) * 4;
    let mut parts = Vec::new();
    while !middle.is_empty() {
        let n = if middle.len() <= max_chars { middle.len() } else { cut_at(middle, max_chars).max(1) };
        let n = floor_boundary(middle, n).max(1.min(middle.len()));
        let (a, b) = middle.split_at(n);
        parts.push(a.to_string());
        middle = b;
    }
    (head, parts, tail)
}

fn response_text(v: &Value) -> String {
    v.get("response").and_then(|r| r.as_str()).unwrap_or("").to_string()
}

/// Run `input` (a pipeline-9 style call with `prompt`) against a model whose window is `window` tokens, chunking as described above.
pub(crate) async fn run_chunked(executor: &Arc<dyn PipelineExecutor>, pipeline_id: u64, input: &Value, window: u64) -> Result<Value, String> {
    let (mut prompt, system, out) = input_parts(input);
    let mut tokens_total: u64 = 0;
    let mut parts_total = 0usize;
    // as many passes as it takes: each must come out shorter than the last or the call fails, so this ends
    for level in 1u32.. {
        let mut probe = input.clone();
        probe["prompt"] = json!(prompt);
        if fits(&probe, window) {
            let mut res = executor.execute(pipeline_id, probe).await?;
            tokens_total += res.get("tokens_used").and_then(|t| t.as_u64()).unwrap_or(0);
            res["tokens_used"] = json!(tokens_total);
            res["chunked"] = json!({ "parts_read": parts_total, "levels": level - 1, "window": window });
            return Ok(res);
        }
        let fixed = est(&system) + out + OVERHEAD_TOKENS + 400; // 400: the part-reading instruction added to every call
        // HEAD and TAIL ride in every call, so size them first, then give the rest to the part
        let (h0, _, t0) = split_prompt(&prompt, u64::MAX / 8);
        let budget = window.saturating_sub(fixed + est(&h0) + est(&t0));
        if budget < 200 {
            return Err(format!("window of {window} tokens is too small to read this prompt in parts (its opening and closing alone need {} tokens)", est(&h0) + est(&t0)));
        }
        let (head, parts, tail) = split_prompt(&prompt, budget);
        let n = parts.len();
        let mut notes: Vec<String> = Vec::with_capacity(n);
        for (i, part) in parts.iter().enumerate() {
            let p = format!(
                "{head}\n\n[BACKGROUND PART {} of {n} — read it; do NOT answer the request yet]\n{part}\n[END OF PART {}]\n\nWrite concise notes from this part only: every fact, name, id, number and rule the request above and the task below will need, verbatim where it matters. Reply with the notes only.\n\n{tail}",
                i + 1,
                i + 1
            );
            let mut call = input.clone();
            call["prompt"] = json!(p);
            call["max_tokens"] = json!(out.min(window / 3).max(OUTPUT_RESERVE_MIN));
            let r = executor.execute(pipeline_id, call).await?;
            tokens_total += r.get("tokens_used").and_then(|t| t.as_u64()).unwrap_or(0);
            let note = response_text(&r);
            if note.trim().is_empty() {
                return Err(format!("reading part {} of {n} returned nothing — the call fails and the walk goes on (nothing was skipped)", i + 1));
            }
            notes.push(format!("[notes from part {} of {n}]\n{}", i + 1, note.trim()));
        }
        parts_total += n;
        let next = format!("{head}\n\n[BACKGROUND NOTES, from reading the whole context in {n} parts]\n{}\n\n{tail}", notes.join("\n\n"));
        if next.len() >= prompt.len() {
            return Err("reading the context in parts did not make it shorter — the call fails and the walk goes on (nothing was cut)".to_string());
        }
        prompt = next;
    }
    Err("reading the context in parts did not finish".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_concatenate_back_to_the_prompt_and_each_fits() {
        let mut p = String::from("INSTRUCTION: answer the question about the context.\n\n");
        for i in 0..400 {
            p.push_str(&format!("Paragraph {i}: the quick brown fox — ünïcödé text, ids {i}{i}, rule {i}.\n\n"));
        }
        p.push_str("QUESTION: which paragraph names id 1717?\nReturn ONLY JSON {\"answer\": \"...\"}");
        let (h, parts, t) = split_prompt(&p, 300);
        assert_eq!(format!("{h}{}{t}", parts.concat()), p, "no character is dropped or duplicated");
        assert!(parts.len() > 3);
        assert!(parts.iter().all(|x| est(x) <= 320), "every part fits its budget (largest {})", parts.iter().map(|x| est(x)).max().unwrap());
        assert!(h.starts_with("INSTRUCTION") && t.contains("Return ONLY JSON"), "the instruction and the output format stay whole");
    }

    #[test]
    fn a_small_prompt_is_one_part_and_fit_follows_the_window() {
        let (h, parts, t) = split_prompt("short prompt", 1000);
        assert_eq!(format!("{h}{}{t}", parts.concat()), "short prompt");
        let big = json!({ "prompt": "x".repeat(16723 * 4), "max_tokens": 512 });
        assert!(!fits(&big, 4096), "16.7k tokens do not fit a 4k window");
        assert!(fits(&big, 32000));
        assert!(fits(&big, 0), "an unknown window is not guessed");
    }
}
