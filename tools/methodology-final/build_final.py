#!/usr/bin/env python3
"""Build the FINAL consolidated methodology draft set (docs/evidence/methodology-final/drafts) from the two draft sets and the
operator's 2026-11-12 rulings. Pure local transformation: reads drafts, writes drafts + FINAL_INDEX.md + KEYWORD_VALIDATION_LIST.json.
Re-runnable; never touches any store. Run from the repo root:  python3 tools/methodology-final/build_final.py"""
import glob, json, os, re, shutil, collections

ROOT = os.getcwd()
SRC = [os.path.join(ROOT, "docs/evidence/methodology-from-prompts/drafts"), os.path.join(ROOT, "docs/evidence/methodology-learned/drafts")]
OUT = os.path.join(ROOT, "docs/evidence/methodology-final/drafts")
os.makedirs(OUT, exist_ok=True)
for f in glob.glob(OUT + "/*.json"):
    os.remove(f)

drafts = {}
for d in SRC:
    for f in sorted(glob.glob(d + "/[0-9]*.json")):
        j = json.load(open(f))
        drafts[os.path.basename(f)[:2]] = (os.path.basename(f), j)

def nm(n):
    return drafts[n][1]["payload"]["name"]

decisions = {}   # num -> dict(decision=..., reason=..., merged_into=...)

# ---- operator-ruling / overlap edits ------------------------------------------------------------------------------------------------
def edit(num, fn):
    fn(drafts[num][1])

# 41 -> fold into built-in "Verify the Artifact, Not the Status" (real overlap, decided)
f41, d41 = drafts["41"]
p = d41["payload"]
d41["kind"] = "update"
d41["target_name"] = "Verify the Artifact, Not the Status"
d41["target_hint"] = "built-in method 33 (container 30033 on the EU)"
d41["payload"] = {"action": "Update", "add_principles": p["principles"], "add_heuristics": p["heuristics"], "add_decision_rules": p["decision_rules"]}
d41["overlap_check"] = "FOLDED (final decision 2026-11-12): the overlap with built-in method_33 was real, so these rules extend it instead of a second methodology. Original name was: " + p["name"]
decisions["41"] = dict(decision="fold", merged_into="Verify the Artifact, Not the Status (built-in 33 / container 30033)", reason="real overlap: same trigger (claims of done need checking); adds the level-of-work vocabulary, count provenance and additive records")

# 40 -> fold into draft 07 (keyword capture validated and hit driven)
f40, d40 = drafts["40"]
p = d40["payload"]
d40["kind"] = "update"
d40["target_name"] = nm("07")
d40["target_hint"] = "draft 07 (create it first; the final apply handles the order in one run)"
d40["payload"] = {"action": "Update", "add_principles": p.get("principles", []), "add_heuristics": p.get("heuristics", []), "add_decision_rules": p["decision_rules"]}
d40["overlap_check"] = "FOLDED (final decision 2026-11-12): hand validation of PENDING keywords is the procedure half of 'Keyword Capture Validated and Hit Driven'; a separate methodology would be gathered for the same prompts. Original name was: " + p["name"]
decisions["40"] = dict(decision="fold", merged_into=nm("07"), reason="same subject as 07's 'Store only validated terms'; the procedure belongs beside the gate")

# 15 rule 'Keep data changes reversible' points at 39
def e15(d):
    for r in d["payload"]["decision_rules"]:
        if r["name"] == "Keep data changes reversible":
            r["outcome"] = r["outcome"].rstrip(".") + "; for a change to live data follow '" + nm("39") + "'"
edit("15", e15)
decisions["39"] = dict(decision="keep", reason="15's rule 5 is the one-line form; 39 is the full procedure (look, copy, check, apply one, verify, restore). 15 now points at it.")
decisions["35"] = dict(decision="keep", reason="built-ins 22/23 cover cache-vs-durable parity and idempotency reads; 35 is the WRITE path (ordered retry, no give-up, sink never disabled). Different trigger.")
decisions["31"] = dict(decision="keep", reason="12 is gate behaviour and 11 is the work-order pause; 31 triggers on any path that records a failure and continues. Rules are distinct by trigger.")

# requires: only tools registered on the EU (eu_mcp_tool_registry.json, 24 rows, read 2026-11-12); git-mcp and code-mcp tools are NOT in it
for num in ("38", "44", "49"):
    def strip(d):
        for r in d["payload"].get("decision_rules", []):
            if r.get("requires"):
                r["requires"] = []
        d["overlap_check"] += " [final] `requires` dropped: the EU tool registry (read 2026-11-12) holds 24 tool rows and none of file_history, file_diff, code_callgraph; the rules name the tools in text instead (history/diff/read_version via git-mcp, ozone_history* via ozone-mcp, code_callgraph via code-mcp when registered)."
    edit(num, strip)

def e38(d):
    for r in d["payload"]["decision_rules"]:
        if r["name"].lower().startswith("read before restoring") or "restor" in r["name"].lower():
            pass
    d.setdefault("evidence", []).append("docs/evidence/creds-history-ui/REPORT.md (history routes /history/status|diff|read|list|restore, ozone_history* tools, restore through UpdateContainer)")
edit("38", e38)

# 48: operator ruling against quota gating -> explicit rule
def e48(d):
    d["payload"]["decision_rules"].append({
        "name": "No quota gating, sharing or rotation",
        "condition": "a background actor could wait on, share or rotate a quota that is known to be exhausted",
        "outcome": "do not add quota gates, quota sharing or quota rotation; spend the shortage on fewer judgments (measure, batch, one call per question) and let the quota run out as the operator's chain defines",
        "requires": []})
    d["overlap_check"] = "RESOLVED (operator ruling 2026-11-12: against quota gating). The fourth rule of the 2026-11-08 finding is permanently excluded; its opposite is now rule 4. Draft 23 'Let quotas run out' agrees."
    d.setdefault("evidence", []).append("operator ruling 2026-11-12 (against quota gating)")
edit("48", e48)

# 45: agents carry their own terms
def e45(d):
    d["payload"]["decision_rules"].append({
        "name": "Agent providers carry their own terms",
        "condition": "a step's provider is an MCP agent (agent:<name>, for example claude-code or zcode)",
        "outcome": "the agent operates under its own terms, so no per-vendor agreement or region row is required for it; only the global rules (the UN-level set in global.json) and the instance's global requirements apply, and the decision is still recorded in the decision log",
        "requires": []})
    d.setdefault("evidence", []).append("operator ruling 2026-11-12 (agents have their own terms; only global rules required)")
    d["overlap_check"] += " [final] CODE FOLLOW-UP (not a methodology edit): src/orchestrator/jurisdiction/policy.rs check_outbound_to_agent still treats an unlisted agent as third_country_unverified and holds the step; the ruling means agent providers should map to 'own terms' with global rules only."
edit("45", e45)

# 46: MCP as a model
def e46(d):
    d["payload"]["decision_rules"].append({
        "name": "An MCP used as a model is a model-chain provider",
        "condition": "an MCP tool is configured to answer as a model (context and instruction in, response parsed like any model response)",
        "outcome": "register it as a provider of the model chain, not as a special case in a walk: it enters through the same adapter seam, so the jurisdiction check, decision log, ledger and fallback ordering apply unchanged",
        "requires": []})
    d["overlap_check"] = re.sub(r"MCP-as-a-model is NOT covered[^.]*\.?", "", d["overlap_check"]) + " [final] MCP-as-a-model is covered by rule 7 as a design rule; the transport itself is being built by another fork."
    d.setdefault("evidence", []).append("operator clarification 2026-11-12 (MCP as a model is a model-chain provider)")
edit("46", e46)

# 43: key approval
def e43(d):
    d["payload"]["decision_rules"].append({
        "name": "A new key is approved, not auto-enrolled",
        "condition": "an unknown device key authenticates for the first time",
        "outcome": "a signature proves a key signed, not that the operator approved it: keep the new key's session unapproved until the operator approves it, and keep operator-owned agents on the shared key until the host supports approval",
        "requires": []})
    d.setdefault("evidence", []).append("docs/evidence/agent-integration/REPORT.md (auth/mod.rs authenticate auto-enrols any unknown ed25519 key)")
    d["overlap_check"] += " [final] CODE GAP: src/auth/mod.rs authenticate still auto-enrols; this rule states the target behaviour."
edit("43", e43)

# 51: bridges incorporation is done -> record the pattern
def e51(d):
    d["payload"]["add_heuristics"].append({
        "condition": "a console or proxy duplicates the host's provider setup (the bridges control-plane and web proxy)",
        "action": "add its vendors as host provider presets behind the same gate, its CLI agents as the host cli transport, keep only the engine bridge, and drop its own caps; the host supervisor stops launching the console"})
    d.setdefault("evidence", []).append("docs/evidence/bridges-incorporation/REPORT.md (commit 61f0ed5)")
edit("51", e51)

# ---- write final set -------------------------------------------------------------------------------------------------------------------------
creates, updates = [], []
for num in sorted(drafts):
    fname, j = drafts[num]
    j["final"] = {"version": "v1" if j["kind"] == "create" else "new version of the target (the pipeline's versioned Update)", "decision": decisions.get(num, {}).get("decision", "keep")}
    if num in decisions:
        j["final"].update({k: v for k, v in decisions[num].items() if k != "decision"})
    json.dump(j, open(os.path.join(OUT, fname), "w"), indent=1, ensure_ascii=False)
    (creates if j["kind"] == "create" else updates).append((num, fname, j))

# lint
problems = []
names = collections.Counter()
for num, fname, j in creates + updates:
    p = j["payload"]
    if j["kind"] == "create":
        names[p["name"].strip().lower()] += 1
    text = json.dumps(p)
    if re.search(r"\b\d{4,5}\b", text) and num not in ("39",):
        problems.append((num, "4-5 digit literal"))
    if re.search(r"confidence", text, re.I) and num not in ("01", "24", "57"):
        problems.append((num, "confidence wording"))
    for k in p.get("keywords", []):
        if len(k.split()) > 3:
            problems.append((num, "keyword > 3 words: " + k))
    rn = [r["name"] for r in p.get("decision_rules", []) + p.get("add_decision_rules", [])]
    if len(rn) != len(set(rn)):
        problems.append((num, "duplicate rule names"))
    if j["kind"] == "update" and not j.get("target_name"):
        problems.append((num, "update without target_name"))
    if not (j.get("evidence") or j.get("source_quotes")):
        problems.append((num, "no evidence or source quotes"))
    for r in p.get("decision_rules", []) + p.get("add_decision_rules", []):
        if r.get("requires"):
            problems.append((num, "requires present: " + json.dumps(r["requires"])[:80]))
    if re.search(r"quota", text, re.I) and num not in ("23", "48"):
        problems.append((num, "quota mention"))
for n, c in names.items():
    if c > 1:
        problems.append(("-", "duplicate create name " + n))
# update targets must exist: set-1 create name, or a built-in/EU name
create_names = {j["payload"]["name"].strip().lower() for _, _, j in creates}
builtin = {"verify the artifact, not the status", "tune from measured metrics, never preemptive caps", "contextual awareness", "enforcement actions need real behavior, not just labels"}
for num, fname, j in updates:
    t = j["target_name"].strip().lower()
    if t not in create_names and t not in builtin:
        problems.append((num, "update target not found among creates/built-ins: " + j["target_name"]))

# ---- FINAL_INDEX.md ---------------------------------------------------------------------------------------------------------------------------
L = []
L.append("# FINAL methodology set (2026-11-12)\n")
L.append("Docs/data only. Nothing applied; the EU and local store untouched; no build, no tests. Generated by `tools/methodology-final/build_final.py` from `docs/evidence/methodology-from-prompts/drafts` (01-30) and `docs/evidence/methodology-learned/drafts` (31-57) plus the operator's rulings below. Final drafts: `docs/evidence/methodology-final/drafts/` (same file names; two drafts changed kind).\n")
L.append("## Operator rulings applied\n- Against quota gating/sharing/rotation: no draft recommends it; draft 48 gains an explicit rule saying so (draft 23 'Let quotas run out' agrees). The `rotate` words elsewhere are about logs (never rotated) and credentials (rotate one seen in output).\n- Agents (claude-code, zcode) have their own terms: only global (UN-level) rules apply to agent providers (draft 45, new rule). CODE FOLLOW-UP recorded: `check_outbound_to_agent` still holds unlisted agents.\n- MCP as a model is a model-chain provider (draft 46, new rule; transport being built elsewhere).\n- History store now has routes and tools (drafts 38/44/49 name them in text; `requires` dropped because the EU registry holds none of them).\n- Bridges console broken off into the host (draft 51 heuristic; evidence commit 61f0ed5).\n- Credentials matrix + key approval rule (draft 43, new rule; CODE GAP: authenticate auto-enrols unknown keys).\n")
L.append("## Overlap decisions\n| draft | decision | merged into / reason |\n|---|---|---|")
for k in ("31", "35", "39", "40", "41"):
    d = decisions[k]
    L.append(f"| {k} | {d['decision']} | {d.get('merged_into', '')} {d['reason']} |")
L.append("\n(Draft 15 rule 5 now points at draft 39. Overlaps 38 vs method_22 and 36 vs 02 were reviewed and kept: different trigger.)\n")
L.append("## Final set\n`final id` is assigned by the store at apply time (Create) or is the target's id (Update); `version` = v1 for a create, the pipeline's next version for an update.\n")
L.append("| # | file | kind | final name / target | version | rules (+) | evidence / quotes | merged-into |\n|---|---|---|---|---|---|---|---|")
for num, fname, j in creates + updates:
    p = j["payload"]
    rules = len(p.get("decision_rules", [])) + len(p.get("add_decision_rules", []))
    name = p["name"] if j["kind"] == "create" else j["target_name"]
    L.append(f"| {num} | {fname} | {j['kind']} | {name} | {j['final']['version'].split(' (')[0]} | {rules} | {len(j.get('evidence') or j.get('source_quotes') or [])} | {decisions.get(num, {}).get('merged_into', '')} |")
L.append(f"\nTotals: {len(creates)} creates, {len(updates)} updates ({len(creates)+len(updates)} drafts).\n")
L.append("## Apply order (single run, `apply.mjs` now resolves an update whose target is created in the same run)\n1. Preconditions: build gate open, deploy done, crate >= 88d700a live, EU healthy, settlement still paused.\n2. `node tools/methodology-from-prompts/apply.mjs --drafts docs/evidence/methodology-final/drafts --ledger docs/evidence/methodology-final/applied.json` (dry run first; read it; then `--apply` only on the operator's go). Creates run first in file order, then updates in file order: 27-29 (set-1 updates of built-ins), 40 (into 07), 41 (into built-in 33), 50-57; 53 runs after 28 (same target).\n3. Hand-validate keywords (KEYWORD_VALIDATION_LIST.json) right after the batch.\n4. Then the container coherence stage (docs/evidence/container-coherence/AUDIT.md runbook): rule fixes (apply_rule_fixes.mjs), merge drafts, repoint+delete.\n")
L.append("## Lint\n" + ("clean: no problems found.\n" if not problems else "PROBLEMS:\n" + "\n".join(f"- {a}: {b}" for a, b in problems) + "\n"))
open(os.path.join(ROOT, "docs/evidence/methodology-final/FINAL_INDEX.md"), "w").write("\n".join(L))

# ---- keyword validation list (new containers only; updates add no keywords) -----------------------------------------------------------------
kv = []
seen = collections.defaultdict(list)
for num, fname, j in creates:
    for k in j["payload"].get("keywords", []):
        seen[k.lower()].append(num)
for num, fname, j in creates:
    kv.append({"draft": num, "name": j["payload"]["name"], "keywords": [{"term": k, "words": len(k.split()), "also_in": [x for x in seen[k.lower()] if x != num]} for k in j["payload"].get("keywords", [])], "topics": j["payload"].get("topics", [])})
json.dump({"note": "New containers register their keywords PENDING (zsei/query.rs); strict search ignores PENDING; settlement is paused, so validate by hand right after the batch (the assistant does it). Updates add no keywords.", "creates": kv}, open(os.path.join(ROOT, "docs/evidence/methodology-final/KEYWORD_VALIDATION_LIST.json"), "w"), indent=1)
print("creates", len(creates), "updates", len(updates), "problems", problems)
