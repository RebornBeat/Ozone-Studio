//! J1 (EDITED 2026-11-25, uncompiled/untested): a ratchet on relationship emission. Runs tools/relationship_audit/audit_relationship_emission.py against the committed baseline
//! (tools/relationship_audit/emission_baseline.json = declared-but-never-emitted edge types per modality). The test FAILS when a type that was emitted before is no longer emitted
//! (a regression); types newly emitted are progress and only printed. It needs python3; without it the test says so and fails rather than passing silently.
use std::process::Command;

#[test]
fn declared_relationships_do_not_regress() {
    let root = env!("CARGO_MANIFEST_DIR");
    let out = Command::new("python3")
        .args(["tools/relationship_audit/audit_relationship_emission.py", "--baseline", "tools/relationship_audit/emission_baseline.json"])
        .current_dir(root)
        .output()
        .expect("python3 is required for the relationship-emission ratchet (not found — install it; this test never passes silently)");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "relationship emission REGRESSED:\n{}\n{}", text, String::from_utf8_lossy(&out.stderr));
}

/// 2026-12-01: every declared-but-not-emitted relationship type is in exactly one bucket of `reserved_edge_types.json` (reserved WITH a reason |
/// derived by rule | to_emit_next) — none silent, none duplicated, no empty reason (`--check-buckets`).
#[test]
fn every_unemitted_relationship_type_is_in_exactly_one_bucket() {
    let root = env!("CARGO_MANIFEST_DIR");
    let out = Command::new("python3")
        .args(["tools/relationship_audit/audit_relationship_emission.py", "--check-buckets"])
        .current_dir(root)
        .output()
        .expect("python3 is required for the relationship ledger check (not found — install it; this test never passes silently)");
    assert!(out.status.success(), "relationship ledger is inconsistent:\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}
