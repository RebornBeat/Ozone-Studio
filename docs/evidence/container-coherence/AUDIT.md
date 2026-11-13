# Container coherence audit (2026-11-12)

Method: READ-ONLY. Fresh export of the EU store (`export_readonly.py`: GetContainer reads + body files; no writes, no config or key read): 3470 containers scanned to id 41000, 95 Methodology, 26 Blueprint, 10 AMT containers; tool registry read (24 tool rows); citation scan of the removal candidates (3471 containers). Offline analysis by `build_audit.py`. **Nothing was written to the EU or the local store.**

## Result

| action | methodologies |
|---|---|
| keep | 66 |
| remove (absorbed by canonical) | 7 |
| remove (merge-into) | 6 |
| update (receives merged rules) | 5 |
| update (rule fixes) | 11 |

Coherent = stays. The state matches the 2026-11-10 review (98 then; 95 now: 40348, 40394, 40252 were merged and deleted on 2026-11-11). Non-coherent content is handled by the P3 rule-fix plan (82 findings: retire/rewrite in place), by 6 merges and by removing 7 incident-bound drafts whose content now lives in canonical A (40396) and B (40125).

Drift check of the P3 plan against the live bodies: 0 finding(s) whose text is not in the live body. The plan still applies as written.

## Decisions

**Keep (coherent):** all built-ins (30001-30044), the five steps-shaped deployment methodologies (1000-1004), and every 40xxx methodology without a finding. A name that is broad but sound stays (Resilience Engineering 40321, System Architecture 40325 and the regenerated principles-only set).

**Update in place (19 in the plan: 11 stay, 8 are removed afterwards — 40382 and the seven drafts — so their fixes only matter for the order; `apply_rule_fixes.mjs`, already staged, drift check above):** retire 34, rewrite 36, keep 11, deferred 1 (the deferred one belongs to the repoint script and is now moot: 40394 is deleted). Four renames (40352, 40320, 40262, 40264) resolve the name collisions; 7 invented providers are dropped or rewritten to registered farm tools.

**Merge (6 pairs; duplicate's uncovered rules are ADDED to the canonical by the generated drafts in `merge-drafts/`, then citers are repointed, then the duplicate is deleted):**

| duplicate | canonical | cluster | covered (stays only in the canonical) | rules added | heuristics added | citers |
|---|---|---|---|---|---|---|
| 40382 Input Validation & Data Integrity | 40317 Input Validation | input validation | R0,R1,R2 restate 40317 R0,R2,R1; H0 (second layer) is carried by the added R3 | 2 | 1 | 40392, 40397 |
| 40381 Error Handling & Resilience Engineering | 40314 Error Handling | error handling | R0 restates 40314 R0/R2 | 2 | 2 | 40392, 40397 |
| 40384 Canonical Resolution & Deduplication | 40313 Deduplication | deduplication | R1 restates 40313 R0/R1, R3 restates R3, H0 restates H0 | 2 | 1 | 40392, 40397 |
| 40385 Hierarchy Construction & Re-expansion Workflow | 40315 Hierarchy Construction | hierarchy construction | R0 and R1 restate 40315 R0; the expansion rules (R2, R3, H0, H1) are the additions | 2 | 2 | 40392, 40397 |
| 40388 Testing & Verification | 40322 Software Testing | testing and verification | R1 restates 40322 R2/R4 | 2 | 2 | 40392, 40397 |
| 40391 Registry Access & Provider Management | 40351 Registry Management | registry | R0 and R2 restate 40351 R1; the credential and trust-anchor rules are the additions | 2 | 2 | 40392, 40397 |

Kept separate on purpose: 40312 Data Validation (data at rest, not input), 40321 Resilience Engineering and 40389 (principles; sound after the error-handling merge), 40326 Verification (claim checking, not testing), 40386 Container Lifecycle (lifecycle vs 40350 management), 40383 MCP Capability Management (MCP-specific; 40352 is renamed so it is not gathered for MCP capabilities).

**The seven incident-bound drafts (decided: remove, after canonical A/B are live and citers repointed):** 40222, 40226, 40262, 40264, 40268, 40395, 40126. NOT 40084 (stays as the general HTTP-response recovery methodology). Their sound content is in 40396 (A) and 40125 (B) (40264 and 40262 keep one rule each, covered by 40315 and 40351). Rules NOT carried: literal incident container ids, invented providers (rollback-mcp, reexpansion-mcp, container-registry-mcp, build-mcp, amt-hierarchy-mcp, validation-mcp, farm-profile-mcp), the 6-level fixed cap, contradicting rules.

| removed | canonical | live citers (repoint first) |
|---|---|---|
| 40395 Registered Farm Start Fallback | 40396 farm-profile-start-failure-recovery | 40397 (Blueprint) |
| 40222 AMT Re-expansion MCP Tool Failure Handling | 40396 farm-profile-start-failure-recovery | 40328 (Derived), 40392 (Derived), 40397 (Blueprint) |
| 40226 amt-reexpansion-profile-resolution | 40396 farm-profile-start-failure-recovery | 40328 (Derived), 40392 (Derived), 40397 (Blueprint) |
| 40262 AMT Re-expansion Initial Build Container 40211 — Registry Access Methodology | 40396 farm-profile-start-failure-recovery | 40328 (Derived), 40392 (Derived), 40397 (Blueprint) |
| 40264 AMT Hierarchy Initial Build via Registered Tools | 40125 AMT Initial Build & Re-expansion Procedure | 40328 (Derived), 40392 (Derived), 40397 (Blueprint) |
| 40268 AMT Re-expansion Rollback Methodology | 40125 AMT Initial Build & Re-expansion Procedure | 40328 (Derived), 40392 (Derived), 40397 (Blueprint) |
| 40126 AMT Re-Expansion Initial Build Methodology | 40125 AMT Initial Build & Re-expansion Procedure | 40133 (Derived), 40187 (Derived), 40211 (Derived), 40212 (Blueprint), 40253 (Derived), 40255 (Blueprint), 40328 (Derived), 40392 (Derived), 40397 (Blueprint) |

**Rule citations (a gap the earlier repoint script did not handle):** blueprints 40212, 40255 and 40397 cite rules by POSITION (`m40126:r0..r5`, `m40268:r0`). Rewriting only the `methodologies` arrays would leave dangling citations and the script's post-repoint rescan would (correctly) refuse to delete. `repoint_and_delete.mjs` now takes `--pairs` with a `cite_map` per pair (rule position -> the absorbing canonical rule, named by its condition text and resolved against the canonical's CURRENT rules; no match or an ambiguous match STOPS the pair):

- m40126:r0 -> canonical 40125: "Input specifies a container ID AND the work concerns an AMT"
- m40126:r1 -> canonical 40125: "An initial build is followed by a re-expansion of the same container"
- m40126:r2 -> canonical 40125: "The work concerns the main AMT of a container"
- m40126:r3 -> canonical 40125: "An initial build is followed by a re-expansion of the same container"
- m40126:r4 -> canonical 40125: "A re-expansion has completed AND no error flags are set on the container"
- m40126:r5 -> canonical 40396: "farm_profile_start fails because the profile_id is missing, empty or malformed"
- m40268:r0 -> canonical 40125: "An initial build or re-expansion is about to run on a container"

**Citer records:** the Derived AMT re-expansion task records 40133, 40187, 40211, 40253, 40328, 40392 also cite removed methodologies; they are repointed like blueprints (the script rewrites `methodologies`/`methodology_ids` arrays only; history logs and capability_gaps keep the old id).

## Blueprints and AMT containers
All 26 blueprints and 10 AMT containers stay (coherent). Repoints: 40212, 40255, 40397. Blueprints citing rules of methodologies that receive rule fixes (positions shift on retire): none besides the repoint set. `m17:r1` in 40048 cites a built-in-range id (17) that is not a Methodology container on the EU: report for the operator (stale citation, not touched).

## Staged runbook (nothing here has been run; every script is dry-run by default and fails closed)

0. Preconditions: build gate open, new binary deployed and healthy, crate >= 88d700a live, settlement still paused, a quiet store (no active tasks), local first (apply on the local store, then the EU).
1. Methodologies: `node tools/methodology-from-prompts/apply.mjs --drafts docs/evidence/methodology-final/drafts --ledger docs/evidence/methodology-final/applied.json` (dry run; then `--apply` on the operator's go). Hand-validate keywords (KEYWORD_VALIDATION_LIST.json).
2. Rule fixes: `node docs/evidence/methodology-rules-fixes/apply_rule_fixes.mjs` (dry run; `--apply`).
3. Merge rules into canonicals: `node tools/methodology-from-prompts/apply.mjs --drafts docs/evidence/container-coherence/merge-drafts --ledger docs/evidence/container-coherence/merge-applied.json` (dry run; `--apply`). Re-run `export_readonly.py` and check the canonicals now hold every `cite_map` condition.
4. Before-copies (read-only): `node tools/container-coherence/save_before.mjs --data /opt/ozone-studio/zsei_data --pairs docs/evidence/container-coherence/pairs.json --out docs/evidence/container-coherence/before`.
5. Verify the manifest against the live store (read-only): `node tools/container-coherence/verify_manifest.mjs --pairs docs/evidence/container-coherence/pairs.json`.
6. Repoint + delete, pair by pair, leaf-most first: `node tools/methodology-duplicate-repoint/repoint_and_delete.mjs --data /opt/ozone-studio/zsei_data --pairs docs/evidence/container-coherence/pairs.json --before-del docs/evidence/container-coherence/before` (dry run writes plan.json; `--apply` stops at the first failing pair). Undo: `restore_repoint.mjs <run-dir>`; a deleted container is re-created under a NEW id by `docs/evidence/methodology-duplicate-delete/restore.mjs`.
7. Re-export and rebuild this audit; diff counts (expected: 95 - 13 = 82 methodologies + the new ones from the final set).

Restore plan: every step keeps before-copies (container JSON, body, version history) and a ledger; the history store (`src/history`) also holds the pre-write snapshot of every container update/delete once the new build is live.

## Live lint of all current methodologies

10 of 95 carry a lint flag (most are the findings already resolved by the P3 plan):

- 1000 VPS Secure Deployment — hardened host baseline (EU): no rules or heuristics (steps-shaped)
- 1001 Django/React Web App Deployment on Ubuntu VPS (nginx + gunicorn + Postgres + Redis): no rules or heuristics (steps-shaped)
- 1002 VPS SSH Brute-Force Defense (Belarus-bot class countermeasures): no rules or heuristics (steps-shaped)
- 1003 Ozone-Studio Self-Deployment on Ubuntu VPS (tarball + systemd + CLI): no rules or heuristics (steps-shaped)
- 1004 Security Monitoring via Scoped-Capability MCP (read-only, unprivileged): no rules or heuristics (steps-shaped)
- 40125 AMT Initial Build & Re-expansion Procedure: literal container id in rule text
- 40126 AMT Re-Expansion Initial Build Methodology: literal container id in rule text; requires unregistered: container-registry-mcp; requires unregistered: build-mcp; requires unregistered: amt-hierarchy-mcp; requires unregistered: reexpansion-mcp; requires unregistered: validation-mcp; requires unregistered: farm-profile-mcp; requires unregistered: rollback-mcp
- 40262 AMT Re-expansion Initial Build Container 40211 — Registry Access Methodology: literal container id in rule text
- 40268 AMT Re-expansion Rollback Methodology: literal container id in rule text; requires unregistered: rollback-mcp
- 40395 Registered Farm Start Fallback: requires unregistered: reexpansion-mcp
