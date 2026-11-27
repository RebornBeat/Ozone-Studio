"""Regulatory-network graph (directed edge list) — CONVERGED onto the native biology engine (2026-11-27; EDITED, not run). Reading is
native: `ReadRegulatoryNetwork` (grn.rs: autoregulation KEPT, sign from a value or a sign word — anything else kept as a label with sign
unknown, never guessed; every record kept, sign conflicts reported; feed-forward loops by the induced rule). Graph: Gene nodes (in / out
degree, source_only / target_only, autoregulation), Regulates edges (sign when known, weight / label records, conflict flag), a Motif node
per feed-forward loop with PartOf edges from its three genes (roles x / y / z) and `coherent` when all three signs are known."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_BIOLOGY_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "biology"))

def extract(path):
    p = subprocess.run([BIN], input=json.dumps({"type": "ReadRegulatoryNetwork", "path": os.path.abspath(path)}), capture_output=True, text=True, timeout=86400)
    if not p.stdout.strip(): raise RuntimeError(f"native biology engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native biology engine: {o.get('error')}")
    r = o["query_result"]; g = G(); gid = {}
    for n in r["genes"]:
        gid[n["name"]] = g.node("Gene", n["name"], f"gene {n['name']}: out {n['out_degree']}, in {n['in_degree']}", out_degree=n["out_degree"], in_degree=n["in_degree"],
                                source_only=n["source_only"], target_only=n["target_only"], autoregulation=n["autoregulation"])
    for e in r["edges"]:
        props = {"records": e["records"], "autoregulation": e["autoregulation"]}
        if e["sign"] is not None: props["sign"] = e["sign"]
        if e["sign_conflict"]: props["sign_conflict"] = True
        g.edge(gid[e["source"]], gid[e["target"]], "Regulates", **props)
    for f in r["feed_forward_loops"]:
        props = {"x": f["x"], "y": f["y"], "z": f["z"]}
        if f["coherent"] is not None: props["coherent"] = f["coherent"]
        m = g.node("Motif", f"feed-forward loop {f['x']}->{f['y']}->{f['z']}", f"feed-forward loop: {f['x']} regulates {f['y']} and {f['z']}; {f['y']} regulates {f['z']}", motif="feed_forward_loop", **props)
        for role in ("x", "y", "z"): g.edge(gid[f[role]], m, "PartOf", role=role)
    auto = sum(1 for n in r["genes"] if n["autoregulation"])
    return g.out([f"Regulatory network {os.path.basename(path)}: {len(gid)} genes, {len(r['edges'])} regulations ({auto} autoregulated genes), {len(r['feed_forward_loops'])} feed-forward loops (native engine)."],
                 genes=len(gid), regulations=len(r["edges"]), skipped_lines=r.get("skipped_lines"), rules=r.get("rules"), engine="native biology ReadRegulatoryNetwork")
