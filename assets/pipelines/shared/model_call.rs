//! One model call from a pipeline crate through the prompt pipeline (pipeline 9), with capture (included with `#[path]`; the crate must
//! also include `shared/capture.rs` as `mod capture`). E10, 2026-12-01: the crates without their own `llm_zero_shot` (e.g. eeg, audio)
//! use this for their judgement sites (shared/judge.rs). Same spawn + capture shape as the modality crates' own `llm_zero_shot`.

#![allow(dead_code)]

/// The prompt pipeline binary (the host exports OZONE_PROMPT_PIPELINE_PATH to pipeline children).
fn prompt_pipeline_path() -> String {
    std::env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| std::env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into())
}

/// Ask the model; `pipeline` / `site` label the capture row and the host's call-site record. An empty reply is an error (never `{}`).
pub async fn ask(pipeline: &str, site: &str, prompt: String, max_tokens: usize) -> Result<String, String> {
    let input = serde_json::json!({
        "action": "Prompt", "call_site": format!("{pipeline}:{site}"), "prompt": prompt, "max_tokens": max_tokens, "temperature": 0.0,
    });
    let path = prompt_pipeline_path();
    let arg = input.to_string();
    let result: Result<serde_json::Value, String> = tokio::task::spawn_blocking(move || {
        std::process::Command::new(&path)
            .arg("--input").arg(arg)
            .output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).map_err(|e| e.to_string()))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    crate::capture::capture_zero_shot_call(pipeline, site, &prompt, &result);
    let r = result?;
    r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response".to_string())
}
