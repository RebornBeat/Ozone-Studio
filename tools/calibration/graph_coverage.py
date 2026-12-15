#!/usr/bin/env python3
"""Which parts of each modality's analysis are absent from the graph built from it. A field counts as carried when at least half of up to 40
of its values (strings, or numbers at 0-4 decimals) appear in the graph's text. usage (repo root): python3 -I tools/calibration/graph_coverage.py"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "pass_graph.py")).read().split('ANALYSIS = ("analysis", "result")')[0])
def leaves(v, out):
    if isinstance(v, dict): [leaves(x, out) for x in v.values()]
    elif isinstance(v, list): [leaves(x, out) for x in v]
    elif isinstance(v, str) and len(v) > 2: out.append([v, json.dumps(v)[1:-1]])
    elif isinstance(v, (int, float)) and not isinstance(v, bool) and abs(v) > 1: out.append([str(v)] + [f"{v:.{d}f}" for d in range(5)])
for m in sys.argv[1:] or sorted(S):
    try:
        crate, act = S[m](); r = run(crate, act); a = r.get("analysis") or r.get("result")
    except Exception as e:
        print(f"== {m}: {e}"); continue
    if not isinstance(a, dict): print(f"== {m}: no analysis"); continue
    key = "analysis_result" if m in ("code", "text") else "analysis"
    g = run(crate, {"type": "CreateGraph", key: a, "project_id": 0, "graph_name": "pass", "judge": False, "spatial": None, "link_to_existing": False if m == "code" else None})
    graph = next((g[k] for k in ("graph", "result") if isinstance(g.get(k), dict) and "nodes" in g[k]), None)
    if not graph: print(f"== {m}: no graph: {str(g.get('error'))[:160]}"); continue
    raw = []; leaves([graph.get("nodes"), graph.get("edges")], raw)
    # the graph's own strings unescaped too: a record holds its item as JSON text, which would otherwise be escaped twice
    blob = json.dumps(graph.get("nodes")) + json.dumps(graph.get("edges")) + " ".join(f[0] for f in raw); missing = []
    for k, v in a.items():
        if k in ("analysis_id", "processing_notes", "source_description", "source_path"): continue
        out = []; leaves(v, out); out = out[::max(1, len(out) // 40)]
        if out and sum(any(f in blob for f in forms) for forms in out) * 2 < len(out):
            missing.append(f"{k}({len(v) if isinstance(v, (list, dict)) else 1})")
    note = f" SAVE: {g['save_error'][:100]}" if g.get("save_error") and "ZSEI" not in str(g.get("save_error")) else ""
    print(f"== {m}: not in graph: {', '.join(missing) or 'nothing'}{note}")
