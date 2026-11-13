# Methodologies final + container coherence audit — report (2026-11-12)

Commit b1eb31a (docs + tools only; nothing applied; nothing built/tested). The EU was read through the loopback API and file reads only: no writes, no secrets read or printed. Written by the parent from the fork's output. Checklist lines: CHECKLIST_LINES.md (L270–L272).

## Final methodology set (docs/evidence/methodology-final/)
44 creates + 13 updates = 57 drafts; built by `tools/methodology-final/build_final.py` (re-runnable); FINAL_INDEX.md maps each draft to final name, kind, version, merge target and apply order; lint clean.
- Folds: draft 41 → update to built-in "Verify the Artifact, Not the Status" (container 30033); draft 40 → update to draft 07. 31, 35, 39 stay standalone (reason stated each); draft 15's "Keep data changes reversible" rule points at 39.
- Rulings applied: no quota gating (draft 48 gains "No quota gating, sharing or rotation"; no draft recommended it); agent providers carry their own terms, only global rules apply (draft 45); MCP used as a model is a model-chain provider (draft 46); a new key is approved, not auto-enrolled (draft 43); bridges fold-in recorded as a heuristic (draft 51); drafts 38/44/49 name the history tools in text.
- CORRECTION: `requires` dropped on drafts 38, 44, 49 — the EU tool registry has 24 rows and `file_history`, `file_diff`, `code_callgraph` are not among them; the earlier "registered on the EU" claim was wrong.
- Apply tooling: `apply.mjs` now runs creates first then updates (an update whose target is created in the same run resolves after that create); `--ledger`; apply is ONE run (no longer two). `KEYWORD_VALIDATION_LIST.json`: 248 keywords across the 44 new containers (89 multi-word, 45 shared across drafts); updates add none.

## Coherence audit (docs/evidence/container-coherence/: AUDIT.md, MANIFEST.json, pairs.json, six merge drafts)
Fresh read-only EU export: 95 methodologies, 26 blueprints, 10 AMT containers (matches the 2026-11-10 review: 98 then). P3 rule-fix plan: 0 drift vs live bodies.
- Keep 66. Update in place 11 (via apply_rule_fixes.mjs; 8 more in that plan are removed afterward).
- Merge six duplicates into canonicals (rules added chosen by hand; 40381's "bounded retries" reworded so it does not contradict no-caps): 40382→40317, 40381→40314, 40384→40313, 40385→40315, 40388→40322, 40391→40351.
- Remove the seven drafts 40222, 40226, 40262, 40264, 40268, 40395, 40126 (not 40084) only after canonicals 40396 and 40125 are live and citers are repointed; citers include Derived AMT task records (40133, 40187, 40211, 40253, 40328, 40392) and blueprints 40212, 40255, 40397; leaf-most first, 40126 last. Blueprints and AMTs all stay.
- Gap closed: blueprints 40212, 40255, 40397 cite rules by position (`m40126:r0..r5`, `m40268:r0`); the old script rewrote only `methodologies` arrays and would have refused to delete 40126. `repoint_and_delete.mjs` now takes `--pairs`, `--before-del`, and a per-pair `cite_map` naming the absorbing canonical rule by its condition text, resolved against the canonical's current rules (missing/ambiguous = that pair stops).
- Tools (`tools/container-coherence/`): `export_readonly.py`, `build_audit.py`, `save_before.mjs` (dry-run default, `--write` saves before-copies), `verify_manifest.mjs` (read-only; no apply mode). Runbook order in AUDIT.md: methodologies → rule fixes → merge drafts → before-copies → verify → repoint and delete.

## Needs attention
- The fork flagged `check_outbound_to_agent` holding unlisted agents and `auth::authenticate` auto-enrolling: both were ALREADY CHANGED by the security-final fork (b0b6589; agent_own_terms, key approval) — the fork read the earlier state.
- Stale citation: `m17:r1` in blueprint 40048 cites id 17, not a Methodology container on the EU (reported, untouched).
- Apply gate: nothing applies until the build gate opens, crate ≥ 88d700a is deployed, and local is applied first.
