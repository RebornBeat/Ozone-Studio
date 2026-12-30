#!/usr/bin/env python3
"""Coherence audit of the EU methodology / blueprint / AMT containers, built OFFLINE from the read-only export
(docs/evidence/container-coherence/eu_export.json, citations eu_citations_final.json, registry eu_mcp_tool_registry.json) and the P3 fix plan
(docs/evidence/methodology-rules-fixes/fixes_final.json). Writes AUDIT.md, MANIFEST.json, pairs.json, merge-drafts/*.json. Touches no store.
   python3 tools/container-coherence/build_audit.py"""
import json, os, re, collections, glob

R = os.getcwd()
CC = os.path.join(R, "docs/evidence/container-coherence")
ex = json.load(open(f"{CC}/eu_export.json"))
cit = json.load(open(f"{CC}/eu_citations_final.json"))
reg = json.load(open(f"{CC}/eu_mcp_tool_registry.json"))
fx = json.load(open(os.path.join(R, "docs/evidence/methodology-rules-fixes/fixes_final.json")))
os.makedirs(f"{CC}/merge-drafts", exist_ok=True)
for f in glob.glob(f"{CC}/merge-drafts/*.json"):
    os.remove(f)

M = {m["id"]: m for m in ex["methodologies"]}
norm = lambda s: re.sub(r"\s+", " ", s).strip().lower()
tools = {r["name"] for r in reg}
providers_known = {"security-mcp", "browser-farm-mcp", "farm-mcp", "farm-cc", "document-mcp", "p2p-bridge-mcp", "p2p-bridge"}   # farm-mcp = browser-farm-mcp renamed 2026-12-30; both names are accepted in a methodology rule

# citers per target, from the live scan
citers = collections.defaultdict(list)
for c in cit["citations"]:
    citers[c["target"]].append({"id": c["container"], "type": c["type"], "name": c["name"]})

# ------------------------------------------------------------------ rule-level lint over ALL current methodologies
def rule_pairs(m):
    out = []
    for r in m["rules"]:
        parts = r.split(" | ")
        out.append((parts[0] if parts else "", " | ".join(parts[1:]) if len(parts) > 1 else ""))
    return out

lint = {}
for i, m in M.items():
    flags = []
    if not m["rules"] and not m["heuristics"]:
        flags.append("no rules or heuristics (steps-shaped)")
    seen = collections.Counter(norm(r) for r in m["rules"])
    if any(v > 1 for v in seen.values()):
        flags.append("duplicate rule text")
    txt = " ".join(m["rules"] + m["heuristics"])
    if re.search(r"\b\d{5}\b", txt):
        flags.append("literal container id in rule text")
    for q in m["requires"]:
        try:
            qj = json.loads(q) if isinstance(q, str) and q.startswith("{") else {"name": q}
        except Exception:
            qj = {"name": str(q)}
        nm_ = qj.get("name")
        if nm_ not in tools and nm_ not in providers_known:
            flags.append("requires unregistered: " + str(nm_))
    lint[i] = flags

# ------------------------------------------------------------------ fix-plan drift check (retire/rewrite text still present in the live bodies?)
drift = []
for f in fx["findings"]:
    if f["decision"] not in ("retire", "rewrite"):
        continue
    m = M.get(f["methodology_id"])
    if not m:
        drift.append((f["methodology_id"], "methodology gone", f["condition"][:60]))
        continue
    texts = [norm(r.split(" | ")[0]) for r in m["rules"]] + [norm(h.split(" | ")[0]) for h in m["heuristics"]]
    if norm(f["condition"]) not in texts:
        drift.append((f["methodology_id"], "text not in the live body (already applied or changed)", f["condition"][:60]))

# ------------------------------------------------------------------ merge pairs (decided here) + generated merge drafts
MERGES = [  # dup -> canonical (cluster decisions, 2026-11-12)
    (40382, 40317, "input validation"),
    (40381, 40314, "error handling"),
    (40384, 40313, "deduplication"),
    (40385, 40315, "hierarchy construction"),
    (40388, 40322, "testing and verification"),
    (40391, 40351, "registry"),
]
# HAND DECISIONS (read both bodies): which of the duplicate's rules (R) / heuristics (H) are NOT already in the canonical and are therefore ADDED to it.
# Everything else restates a canonical rule (covered) and goes away with the duplicate. `reword` replaces a rule's outcome where the original text would
# contradict an operator doctrine (a fixed retry cap without measurement).
SPEC = {
    40382: {"R": [3, 4], "H": [1], "covered": "R0,R1,R2 restate 40317 R0,R2,R1; H0 (second layer) is carried by the added R3"},
    40381: {"R": [1, 2], "H": [0, 1], "reword": {2: "apply timeouts and retries with growing spacing so one failure does not spread to the caller"}, "covered": "R0 restates 40314 R0/R2"},
    40384: {"R": [0, 2], "H": [1], "covered": "R1 restates 40313 R0/R1, R3 restates R3, H0 restates H0"},
    40385: {"R": [2, 3], "H": [0, 1], "covered": "R0 and R1 restate 40315 R0; the expansion rules (R2, R3, H0, H1) are the additions"},
    40388: {"R": [0, 2], "H": [0, 1], "covered": "R1 restates 40322 R2/R4"},
    40391: {"R": [1, 3], "H": [0, 1], "covered": "R0 and R2 restate 40351 R1; the credential and trust-anchor rules are the additions"},
}
merge_rows = []
for n, (dup, canon, cluster) in enumerate(MERGES, 1):
    d, c = M[dup], M[canon]
    sp = SPEC[dup]
    add_r, add_h = [], []
    for k in sp["R"]:
        parts = d["rules"][k].split(" | ")
        cond, act = parts[0], parts[-1]
        act = sp.get("reword", {}).get(k, act)
        add_r.append({"name": f"from {dup}: " + cond[:48], "condition": cond, "outcome": act, "requires": []})
    for k in sp["H"]:
        parts = d["heuristics"][k].split(" | ")
        add_h.append({"condition": parts[0], "action": parts[-1]})
    row = {"dup": dup, "dup_name": d["name"], "canon": canon, "canon_name": c["name"], "cluster": cluster, "covered": sp["covered"], "added_rules": len(add_r), "added_heuristics": len(add_h)}
    merge_rows.append(row)
    draft = {"slug": f"merge-{dup}-into-{canon}", "kind": "update", "status": "ready", "target_name": c["name"], "target_hint": f"container {canon}",
             "source_quotes": [f"cluster '{cluster}': {d['name']} merges into {c['name']}"], "overlap_check": "decided by reading both bodies: " + sp["covered"],
             "memory_links": "", "evidence": ["docs/evidence/methodology-rules-review/consolidations.json", "docs/evidence/container-coherence/eu_export.json"],
             "payload": {"action": "Update", "add_decision_rules": add_r, "add_heuristics": add_h}}
    json.dump(draft, open(f"{CC}/merge-drafts/{n:02d}_merge-{dup}-into-{canon}.json", "w"), indent=1)

# unique target names (apply.mjs needs exactly one methodology per target name)
names = collections.Counter(norm(m["name"]) for m in M.values())
merge_name_ok = all(names[norm(M[c]["name"])] == 1 for _, c, _ in MERGES)

# ------------------------------------------------------------------ the seven drafts -> canonical A/B, with rule-citation remap
A, B = 40396, 40125
SEVEN = {40222: A, 40226: A, 40262: A, 40264: B, 40268: B, 40395: A, 40126: B}
# 40264 (AMT hierarchy initial build) and 40262 (registry identity) keep one rule each after the fixes; their content is carried by 40315/40351; canon B/A takes the
# repoint (citers must cite a live methodology); the rule-level mapping below is only needed for 40126 and 40268 (the only ones cited by rule position)
CITE_MAP = {
    40126: {"0": {"condition": "Input specifies a container ID AND the work concerns an AMT"},
            "1": {"condition": "An initial build is followed by a re-expansion of the same container"},
            "2": {"condition": "The work concerns the main AMT of a container"},
            "3": {"condition": "An initial build is followed by a re-expansion of the same container"},
            "4": {"condition": "A re-expansion has completed AND no error flags are set on the container"},
            "5": {"canon": A, "condition": "farm_profile_start fails because the profile_id is missing, empty or malformed"}},
    40268: {"0": {"condition": "An initial build or re-expansion is about to run on a container"}},
}
pairs = []
ordered = [40395, 40222, 40226, 40262, 40264, 40268, 40126]   # leaf-most first; 40126 last (it carries the rule citations)
for dup in ordered:
    cn = SEVEN[dup]
    p = {"dup": dup, "canon": cn, "citers": sorted(c["id"] for c in citers.get(dup, []))}
    if dup in CITE_MAP:
        p["cite_map"] = CITE_MAP[dup]
    pairs.append(p)
for dup, canon, _ in MERGES:
    pairs.append({"dup": dup, "canon": canon, "citers": sorted(c["id"] for c in citers.get(dup, []))})
json.dump(pairs, open(f"{CC}/pairs.json", "w"), indent=1)

# ------------------------------------------------------------------ manifest of ALL containers
fix_ids = {m["methodology_id"] for m in fx["methodologies"]}
removing = set(SEVEN) | {d for d, _, _ in MERGES}
canon_ids = {c for _, c, _ in MERGES} | {A, B}
man = []
for i, m in sorted(M.items()):
    if i in removing:
        dest = SEVEN.get(i) or next(c for d, c, _ in MERGES if d == i)
        act = "remove (merge-into)" if i not in SEVEN else "remove (absorbed by canonical)"
        why = f"into {dest} ({M[dest]['name']}); citers {sorted(c['id'] for c in citers.get(i, []))}"
    elif i in fix_ids:
        act = "update (rule fixes)"
        why = "P3 plan (fixes_final.json): retire / rewrite / add; " + ("canonical for the AMT / farm cluster" if i in (A, B) else "")
    elif i in canon_ids:
        act = "update (receives merged rules)"
        why = "canonical of a merge pair"
    elif 1000 <= i < 1100:
        act, why = "keep", "coherent: procedural step list (steps-shaped, no decision rules by design)"
    elif i >= 30000 and i < 40000:
        act, why = "keep", "built-in methodology; coherent on read (no finding in the 2026-11-10 review of all 98; live lint below)"
    else:
        act, why = "keep", "coherent: no finding in the review; live lint clean" if not lint[i] else "coherent after review; live lint flags: " + "; ".join(lint[i])
    man.append({"id": i, "name": m["name"], "rules": len(m["rules"]), "heuristics": len(m["heuristics"]), "action": act, "why": why, "lint": lint[i]})
cnt = collections.Counter(x["action"] for x in man)
bl_man = []
rm_ids = removing
for b in ex["blueprints"]:
    cites = sorted(set(b["methodology_ids"]) & rm_ids)
    rc = [c for c in b["rule_cites"] if int(c.split(":")[0][1:]) in rm_ids or int(c.split(":")[0][1:]) in fix_ids]
    bl_man.append({"id": b["id"], "name": b["name"], "action": "keep" + (" (repoint: " + ",".join(map(str, cites)) + ")" if cites else ""), "rule_cites_to_review": rc})
amt_man = [{"id": a["id"], "name": a["name"], "action": "keep" + (" (repoint)" if set(a["methodology_ids"]) & rm_ids else "")} for a in ex["amt"]]
# Derived records that cite removed methodologies (AMT re-expansion task records)
derived = sorted({(c["container"], c["name"]) for t in removing for c in cit["citations"] if c["target"] == t and c["type"] == "Derived"})
json.dump({"generated": "2026-11-12", "source": "eu_export.json (read-only)", "counts": dict(cnt), "methodologies": man, "blueprints": bl_man, "amt": amt_man, "merges": merge_rows, "pairs": pairs,
           "order": ["S0 preflight (health, build live, crate >= 88d700a, settlement paused)", "S1 apply_rule_fixes.mjs (19 methodology updates, incl. canonicals A=40396 and B=40125 in place)",
                     "S2 apply.mjs merge-drafts (add the uncovered rules of each duplicate to its canonical)", "S3 save_before.mjs for every dup, canonical and citer",
                     "S4 repoint_and_delete.mjs --pairs pairs.json (leaf-most first, 40126 last; rule citations remapped)", "S5 hand-validate keywords, re-run export + build_audit and diff"]},
          open(f"{CC}/MANIFEST.json", "w"), indent=1)

# ------------------------------------------------------------------ AUDIT.md
L = []
L.append("# Container coherence audit (2026-11-12)\n")
L.append(f"Method: READ-ONLY. Fresh export of the EU store (`export_readonly.py`: GetContainer reads + body files; no writes, no config or key read): {sum(ex['counts'].values())} containers scanned to id {ex['maxid']}, {len(ex['methodologies'])} Methodology, {len(ex['blueprints'])} Blueprint, {len(ex['amt'])} AMT containers; tool registry read ({len(reg)} tool rows); citation scan of the removal candidates ({cit['containers_scanned']} containers). Offline analysis by `build_audit.py`. **Nothing was written to the EU or the local store.**\n")
L.append("## Result\n")
L.append("| action | methodologies |\n|---|---|")
for k, v in sorted(cnt.items()):
    L.append(f"| {k} | {v} |")
L.append(f"\nCoherent = stays. The state matches the 2026-11-10 review (98 then; 95 now: 40348, 40394, 40252 were merged and deleted on 2026-11-11). Non-coherent content is handled by the P3 rule-fix plan (82 findings: retire/rewrite in place), by 6 merges and by removing 7 incident-bound drafts whose content now lives in canonical A (40396) and B (40125).\n")
L.append(f"Drift check of the P3 plan against the live bodies: {len([d for d in drift])} finding(s) whose text is not in the live body{'' if not drift else ': ' + '; '.join(f'{a} {b} ({c})' for a, b, c in drift[:8])}. {'The plan still applies as written.' if not drift else 'Re-run apply_rule_fixes.mjs as a dry run before applying.'}\n")
L.append("## Decisions\n")
L.append("**Keep (coherent):** all built-ins (30001-30044), the five steps-shaped deployment methodologies (1000-1004), and every 40xxx methodology without a finding. A name that is broad but sound stays (Resilience Engineering 40321, System Architecture 40325 and the regenerated principles-only set).\n")
L.append("**Update in place (19 in the plan: 11 stay, 8 are removed afterwards — 40382 and the seven drafts — so their fixes only matter for the order; `apply_rule_fixes.mjs`, already staged, drift check above):** retire 34, rewrite 36, keep 11, deferred 1 (the deferred one belongs to the repoint script and is now moot: 40394 is deleted). Four renames (40352, 40320, 40262, 40264) resolve the name collisions; 7 invented providers are dropped or rewritten to registered farm tools.\n")
L.append("**Merge (6 pairs; duplicate's uncovered rules are ADDED to the canonical by the generated drafts in `merge-drafts/`, then citers are repointed, then the duplicate is deleted):**\n")
L.append("| duplicate | canonical | cluster | covered (stays only in the canonical) | rules added | heuristics added | citers |\n|---|---|---|---|---|---|---|")
for r in merge_rows:
    cs = ", ".join(str(c["id"]) for c in citers.get(r["dup"], []))
    L.append(f"| {r['dup']} {r['dup_name']} | {r['canon']} {r['canon_name']} | {r['cluster']} | {r['covered']} | {r['added_rules']} | {r['added_heuristics']} | {cs} |")
L.append("\nKept separate on purpose: 40312 Data Validation (data at rest, not input), 40321 Resilience Engineering and 40389 (principles; sound after the error-handling merge), 40326 Verification (claim checking, not testing), 40386 Container Lifecycle (lifecycle vs 40350 management), 40383 MCP Capability Management (MCP-specific; 40352 is renamed so it is not gathered for MCP capabilities).\n")
L.append("**The seven incident-bound drafts (decided: remove, after canonical A/B are live and citers repointed):** 40222, 40226, 40262, 40264, 40268, 40395, 40126. NOT 40084 (stays as the general HTTP-response recovery methodology). Their sound content is in 40396 (A) and 40125 (B) (40264 and 40262 keep one rule each, covered by 40315 and 40351). Rules NOT carried: literal incident container ids, invented providers (rollback-mcp, reexpansion-mcp, container-registry-mcp, build-mcp, amt-hierarchy-mcp, validation-mcp, farm-profile-mcp), the 6-level fixed cap, contradicting rules.\n")
L.append("| removed | canonical | live citers (repoint first) |\n|---|---|---|")
for dup in ordered:
    L.append(f"| {dup} {M[dup]['name']} | {SEVEN[dup]} {M[SEVEN[dup]]['name']} | " + ", ".join(f"{c['id']} ({c['type']})" for c in citers.get(dup, [])) + " |")
L.append("\n**Rule citations (a gap the earlier repoint script did not handle):** blueprints 40212, 40255 and 40397 cite rules by POSITION (`m40126:r0..r5`, `m40268:r0`). Rewriting only the `methodologies` arrays would leave dangling citations and the script's post-repoint rescan would (correctly) refuse to delete. `repoint_and_delete.mjs` now takes `--pairs` with a `cite_map` per pair (rule position -> the absorbing canonical rule, named by its condition text and resolved against the canonical's CURRENT rules; no match or an ambiguous match STOPS the pair):\n")
for k, v in CITE_MAP[40126].items():
    L.append(f"- m40126:r{k} -> {('canonical ' + str(v.get('canon', B)))}: \"{v['condition']}\"")
L.append(f"- m40268:r0 -> canonical {B}: \"{CITE_MAP[40268]['0']['condition']}\"\n")
L.append("**Citer records:** the Derived AMT re-expansion task records " + ", ".join(f"{i}" for i, _ in derived) + " also cite removed methodologies; they are repointed like blueprints (the script rewrites `methodologies`/`methodology_ids` arrays only; history logs and capability_gaps keep the old id).\n")
L.append("## Blueprints and AMT containers\nAll 26 blueprints and 10 AMT containers stay (coherent). Repoints: " + ", ".join(f"{b['id']}" for b in bl_man if 'repoint' in b['action']) + ". Blueprints citing rules of methodologies that receive rule fixes (positions shift on retire): " + (", ".join(f"{b['id']} ({','.join(b['rule_cites_to_review'][:3])}...)" for b in bl_man if b['rule_cites_to_review'] and 'repoint' not in b['action']) or "none besides the repoint set") + ". `m17:r1` in 40048 cites a built-in-range id (17) that is not a Methodology container on the EU: report for the operator (stale citation, not touched).\n")
L.append("## Staged runbook (nothing here has been run; every script is dry-run by default and fails closed)\n")
L.append("0. Preconditions: build gate open, new binary deployed and healthy, crate >= 88d700a live, settlement still paused, a quiet store (no active tasks), local first (apply on the local store, then the EU).\n"
         "1. Methodologies: `node tools/methodology-from-prompts/apply.mjs --drafts docs/evidence/methodology-final/drafts --ledger docs/evidence/methodology-final/applied.json` (dry run; then `--apply` on the operator's go). Hand-validate keywords (KEYWORD_VALIDATION_LIST.json).\n"
         "2. Rule fixes: `node docs/evidence/methodology-rules-fixes/apply_rule_fixes.mjs` (dry run; `--apply`).\n"
         "3. Merge rules into canonicals: `node tools/methodology-from-prompts/apply.mjs --drafts docs/evidence/container-coherence/merge-drafts --ledger docs/evidence/container-coherence/merge-applied.json` (dry run; `--apply`). Re-run `export_readonly.py` and check the canonicals now hold every `cite_map` condition.\n"
         "4. Before-copies (read-only): `node tools/container-coherence/save_before.mjs --data /opt/ozone-studio/zsei_data --pairs docs/evidence/container-coherence/pairs.json --out docs/evidence/container-coherence/before`.\n"
         "5. Verify the manifest against the live store (read-only): `node tools/container-coherence/verify_manifest.mjs --pairs docs/evidence/container-coherence/pairs.json`.\n"
         "6. Repoint + delete, pair by pair, leaf-most first: `node tools/methodology-duplicate-repoint/repoint_and_delete.mjs --data /opt/ozone-studio/zsei_data --pairs docs/evidence/container-coherence/pairs.json --before-del docs/evidence/container-coherence/before` (dry run writes plan.json; `--apply` stops at the first failing pair). Undo: `restore_repoint.mjs <run-dir>`; a deleted container is re-created under a NEW id by `docs/evidence/methodology-duplicate-delete/restore.mjs`.\n"
         "7. Re-export and rebuild this audit; diff counts (expected: 95 - 13 = 82 methodologies + the new ones from the final set).\n")
L.append("Restore plan: every step keeps before-copies (container JSON, body, version history) and a ledger; the history store (`src/history`) also holds the pre-write snapshot of every container update/delete once the new build is live.\n")
L.append("## Live lint of all current methodologies\n")
flag_rows = [(i, M[i]["name"], f) for i, f in sorted(lint.items()) if f]
L.append(f"{len(flag_rows)} of {len(M)} carry a lint flag (most are the findings already resolved by the P3 plan):\n")
for i, n, f in flag_rows:
    L.append(f"- {i} {n}: {'; '.join(f)}")
open(f"{CC}/AUDIT.md", "w").write("\n".join(L) + "\n")
print(dict(cnt), "merge_name_ok", merge_name_ok, "drift", len(drift), "pairs", len(pairs))
for r in merge_rows:
    print(r["dup"], "->", r["canon"], "adds", r["added_rules"], r["added_heuristics"])
