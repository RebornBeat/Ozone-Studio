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
