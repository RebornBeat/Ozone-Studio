#!/usr/bin/env python3
"""GENERIC RELATIONSHIP-JUDGEMENT CALL SITE (written 2026-11-26, EDITED, not run): capture §3 kind 1, the relationship types no rule can derive (SimilarTo, AlternativeTo,
Represents, Describes, Implies, Contradicts, Supports, Elaborates, Summarizes, CorrelatesWith …).

Input: candidate rows (JSONL) written by NOMINATORS, one per type and evidence source (nominate_similar.py: chemistry, dna, code, features):
  {"type", "modality", "a": {graph, graph_file, node_id, record}, "b": {...}, "nominated_by": {...}}
Steps:
  - Each row goes to the host's strength-N yes/no vote (`judge_yes_no`, site `relationship_judgement`, through graph-mcp; no token in this script).
  - The question names the TYPE and its DEFINITION, read from the doc comment of that variant in the modality's edge-type enum (assets/pipelines/modalities/<m>/main.rs).
    With no doc comment, the type name alone is given, and that is said.
  - Answers go to <out>.reviews.json plus a Run record. A vote that reached no model is an ERROR row, never a silent NO.
  - YES answers only become typed EDGES (A —type→ B), in a review graph (modality `evidence_review`; ReviewedFinding + both SourceRefs + the typed edge). The source graphs are
    linked to it (Mentions / ReferencedBy). The originals are never rewritten.
Usage: judge_relationships.py <candidates.jsonl> <out.json> [--n 3] [--dry]"""
import glob, json, os, re, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
MODS = os.path.join(HERE, "..", "..", "assets", "pipelines", "modalities")
_defs = {}
def definition(modality, typ):
    key = (modality, typ)
    if key not in _defs:
        d = None
        for f in glob.glob(os.path.join(MODS, "*", "main.rs")):
            if os.path.basename(os.path.dirname(f)).lower() != str(modality).lower(): continue
            for line in open(f, errors="replace"):
                m = re.match(r"\s*" + re.escape(typ) + r"\s*,\s*//+\s*(.+)", line)
                if m: d = m.group(1).strip(); break
            if d: break
        _defs[key] = d
    return _defs[key]
def main(a):
    cand, out = a[0], a[1]; n = int(a[a.index("--n") + 1]) if "--n" in a else 3
    rows = [json.loads(l) for l in open(cand) if l.strip()]; rep = {"candidates": len(rows), "reviews": []}
    if "--dry" in a:
        rep["reviews"] = [{**r, "definition": definition(r["modality"], r["type"]), "answer": None, "status": "not reviewed (--dry)"} for r in rows]; json.dump(rep, open(out, "w"), indent=1); print(len(rows), "candidates (dry) →", out); return
    from host_call import call
    for r in rows:
        d = definition(r["modality"], r["type"])
        q = f"Does the relationship {r['type']} hold from record A to record B? Definition: {d}" if d else f"Does the relationship {r['type']} hold from record A to record B? (No written definition exists for this type; judge by its name.)"
        ctx = json.dumps({"A": r["a"].get("record"), "B": r["b"].get("record"), "nominated_by": r.get("nominated_by")})
        try: v = call("judge_yes_no", {"site": "relationship_judgement", "question": q, "context": ctx, "n": n}); rep["reviews"].append({**r, "definition": d, "answer": v.get("answer"), "tokens": v.get("tokens")})
        except Exception as e: rep["reviews"].append({**r, "definition": d, "answer": None, "error": repr(e)[:300]})
    yes = [x for x in rep["reviews"] if x["answer"] == "YES"]
    rep["summary"] = {"reviewed": len(rep["reviews"]), "yes": len(yes), "no": sum(1 for x in rep["reviews"] if x["answer"] == "NO"), "errors": sum(1 for x in rep["reviews"] if x["answer"] is None)}
    p = out + ".reviews.json"; json.dump(rep, open(p, "w"), indent=1); print(json.dumps(rep["summary"]), "→", p)
    subprocess.run([sys.executable, os.path.join(HERE, "record_run.py"), "validation", p, "--run-name", "relationship-judgement"])
    if yes:
        acc = [{"site": "relationship_judgement", "label": f"{x['a']['graph']}:{x['a']['node_id']} —{x['type']}→ {x['b']['graph']}:{x['b']['node_id']}", "question": x["type"], "graph": x["a"]["graph"], "graph_file": x["a"]["graph_file"],
                "modality": x["modality"], "node_id": x["a"]["node_id"], "evidence": {"nominated_by": x.get("nominated_by"), "definition": x.get("definition")}, "answer": "YES", "tokens": x.get("tokens"),
                "apply": {"relationship": x["type"], "to": {"graph": x["b"]["graph"], "graph_file": x["b"]["graph_file"], "node_id": x["b"]["node_id"], "modality": x["modality"]}}} for x in yes]
        rg = out + ".accepted.json"; json.dump({"reviews_file": os.path.abspath(p), "accepted": acc}, open(rg, "w"), indent=1)
        hub = call("graph_build", {"modality": "evidence_review", "path": os.path.abspath(rg)})["recorded_container_id"]
        srcs = sorted({g for x in yes for g in (x["a"]["graph"], x["b"]["graph"]) if isinstance(g, int)})
        links = [{"from": s, "to": hub, "type": "Mentions", "inverse": "ReferencedBy"} for s in srcs]
        for k in range(0, len(links), 200): call("graph_link", {"links": links[k:k + 200]})
        print(len(yes), "relationships accepted → review graph", hub)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
