"""Network graph from an edge list — CONVERGED onto the native network engine (2026-11-27; EDITED, not run). Reading is native:
`ReadEdgeList` (edgelist.rs: GML / JSON / text edge lists; self-loops and repeated pairs KEPT with multiplicity; GML labels and the
`directed` header kept; isolated GML nodes kept). This file maps: Node (degree, component, label), ConnectedTo {multiplicity, self_loop,
extra columns}, Component nodes (Contains). The legacy (net_legacy.py) dropped self-loops and repeats silently."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_NETWORK_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "network"))

def extract(path):
    p = subprocess.run([BIN], input=json.dumps({"type": "ReadEdgeList", "path": os.path.abspath(path)}), capture_output=True, text=True, timeout=86400)
    if not p.stdout.strip(): raise RuntimeError(f"native network engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native network engine: {o.get('error')}")
    r = o["query_result"]; g = G()
    nid = [g.node("Node", n["label"], f"node {n['id']}", id=n["id"], degree=n["degree"], component=n["component"]) for n in r["nodes"]]
    for e in r["edges"]:
        g.edge(nid[e["a"]], nid[e["b"]], "ConnectedTo", multiplicity=e["multiplicity"], self_loop=e["self_loop"], **({"extra": e["extra"]} if e["extra"] else {}))
    comps = [g.node("Component", f"component {i + 1}", f"{size} nodes", size=size) for i, size in enumerate(r["components"])]
    for i, n in enumerate(r["nodes"]): g.edge(comps[n["component"]], nid[i], "Contains")
    loops = sum(1 for e in r["edges"] if e["self_loop"]); multi = sum(1 for e in r["edges"] if e["multiplicity"] > 1)
    return g.out([f"Network {os.path.basename(path)}: {len(nid)} nodes, {len(r['edges'])} links ({r['edge_records']} edge records; {loops} self-loops, {multi} repeated pairs kept), {len(comps)} connected component(s) (native engine)."],
                 directed=r.get("directed"), notes=r.get("notes"), engine="native network ReadEdgeList")
