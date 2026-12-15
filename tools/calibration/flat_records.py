#!/usr/bin/env python3
"""Per modality: the analysis items that reached the graph only as loose SuppliedRecord nodes (flat), by field, with how many. usage (repo root): python3 -I tools/calibration/flat_records.py [modality ...]"""
import collections, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "pass_graph.py")).read().split('ANALYSIS = ("analysis", "result")')[0])
for m in sys.argv[1:] or sorted(S):
    try:
        crate, act = S[m](); r = run(crate, act); a = r.get("analysis") or r.get("result")
        key = "analysis_result" if m in ("code", "text") else "analysis"
        g = run(crate, {"type": "CreateGraph", key: a, "project_id": 0, "graph_name": "p", "judge": False, "spatial": None, "link_to_existing": False if m == "code" else None})
        G = next((g[k] for k in ("graph", "result") if isinstance(g.get(k), dict) and "nodes" in g[k]), None)
        if not G: print(f"== {m}: no graph"); continue
        c = collections.Counter()
        for n in G["nodes"]:
            if n.get("node_type") == "SuppliedRecord":
                f = (n.get("properties") or {}).get("supplied_field") or str(n.get("content") or n.get("name") or "")[:30].split(":")[0]
                c[f] += 1
        print(f"== {m}: nodes {len(G['nodes'])} flat {sum(c.values())}: {dict(c.most_common(8))}", flush=True)
    except Exception as e:
        print(f"== {m}: {e}")
