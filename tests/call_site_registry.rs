//! Drift check: the text-modality pipeline's model call sites ⟷ docs/ZERO_SHOT_CALL_REGISTRY.md.
//! A call site that is not named in the registry, a bare `llm_execute` label, or a direct executor call that bypasses capture
//! makes this test fail, so a new site cannot be added without its registry row (operator, 2026-11-15: nothing captured by design only).
use std::path::PathBuf;

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

#[test]
fn every_text_pipeline_call_site_is_named_and_in_the_registry() {
    let src = read("assets/pipelines/modalities/text/main.rs");
    let registry = read("docs/ZERO_SHOT_CALL_REGISTRY.md");
    let mut sites: Vec<String> = Vec::new();
    let mut rest = src.as_str();
    while let Some(i) = rest.find("llm_execute_at(\"") {
        let after = &rest[i + "llm_execute_at(\"".len()..];
        if let Some(j) = after.find('"') {
            sites.push(after[..j].to_string());
        }
        rest = &rest[i + 1..];
    }
    // Same for the task-safe variant.
    let mut rest = src.as_str();
    while let Some(i) = rest.find("llm_execute_task(\"") {
        let after = &rest[i + "llm_execute_task(\"".len()..];
        if let Some(j) = after.find('"') {
            sites.push(after[..j].to_string());
        }
        rest = &rest[i + 1..];
    }
    sites.sort();
    sites.dedup();
    assert!(sites.len() >= 14, "expected the named text sites, found {sites:?}");
    for s in &sites {
        assert!(registry.contains(&format!("`{s}`")), "call site `{s}` has no row in docs/ZERO_SHOT_CALL_REGISTRY.md (§26)");
    }
    // No bare label comes back, and nothing calls the executor around the capture path.
    assert!(!src.contains("\"text\", \"llm_execute\""), "a capture row is labelled with the bare `llm_execute` again");
    let direct = src.lines().filter(|l| !l.trim_start().starts_with("//") && l.contains("self.executor.execute(")).count();
    assert_eq!(direct, 2, "self.executor.execute( appears outside llm_execute_at ({direct} occurrences, expected the 2 inside it)");
}

#[test]
fn host_graph_native_site_is_documented() {
    let registry = read("docs/ZERO_SHOT_CALL_REGISTRY.md");
    assert!(registry.contains("`amt_branch_graph_native`"), "amt_branch_graph_native has no registry row");
}

/// Every call site in the generated call-graph asset (walk, loops, pipelines) has a row in the registry: a site the extractor can see but the
/// registry does not know is exactly the gap the 2026-11-16 audit found (three AMT sites, one math site).
#[test]
fn every_call_site_in_the_call_graph_asset_is_registered() {
    let registry = read("docs/ZERO_SHOT_CALL_REGISTRY.md");
    let asset: serde_json::Value = serde_json::from_str(&read("assets/call_graphs/system_call_graph.json")).expect("call graph asset parses");
    let mut missing = Vec::new();
    let mut sites = 0;
    for g in asset["graphs"].as_array().expect("graphs") {
        for n in g["nodes"].as_array().into_iter().flatten() {
            if n["kind"] == "call_site" {
                sites += 1;
                let label = n["label"].as_str().unwrap_or("");
                if !registry.contains(label) {
                    missing.push(format!("{}:{}", g["key"].as_str().unwrap_or("?"), label));
                }
            }
        }
    }
    assert!(sites >= 60, "the asset should list the walk, loop and pipeline call sites (found {sites})");
    assert!(missing.is_empty(), "call sites with no row in docs/ZERO_SHOT_CALL_REGISTRY.md: {missing:?}");
}
