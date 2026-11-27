# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). Known faults fixed natively:
# autoregulation silently dropped; a non-numeric sign became +1 (invented); repeated edges overwritten; an all-one-sign network kept no sign.
# grn_graph.py now maps the native biology ReadRegulatoryNetwork (grn.rs). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Regulatory-network graph (directed edge list): Gene nodes (in/out degree, `source_only`/`target_only`), Regulates edges source -> target (sign in properties when given), and a Motif node per feed-forward loop
instance (every instance; the 500 cap removed 2026-11-26) with PartOf edges from its three genes (roles x, y, z in the edge properties) and a coherence property when signs exist. Built on tools/craft-mcp/studies/grn.py. Capped at 20 000 edges."""
import os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "craft-mcp"))
from graph_extract import G
from studies import grn as R


def extract(path):
    edges = R.read_edges(path)
    # 2026-11-27: the fixed 20 000-edge refusal is REMOVED (arbitrary; sharded recording past the recorder limit, CAPLESS OPEN)
    out, inn, sign = R.build(edges); names = sorted(set(out) | set(inn), key=str)
    od = {n: len(out.get(n, ())) for n in names}; idg = {n: len(inn.get(n, ())) for n in names}
    hubs = set(); g = G(); gid = {}   # 2026-11-26: the fixed top-5 `hub` label is removed (a fixed count standing in for a judgement); out-degree is the measured fact
    for n in names: gid[n] = g.node("Gene", str(n), f"gene {n}: out {od[n]}, in {idg[n]}", out_degree=od[n], in_degree=idg[n], hub=n in hubs, source_only=od[n] > 0 and idg[n] == 0, target_only=od[n] == 0 and idg[n] > 0)
    signed = len(set(sign.values())) > 1
    for (a, b), s in sign.items(): g.edge(gid[a], gid[b], "Regulates", **({"sign": s} if signed else {}))
    total = 0; shown = 0
    for x, ys in out.items():
        for y in ys:
            if x in out.get(y, ()): continue
            for z in out.get(y, ()):
                if z == x or z not in ys or z == y or x in out.get(z, ()) or y in out.get(z, ()): continue
                total += 1
                # 2026-11-26: every feed-forward loop gets a motif node (the 500 cap removed)
                shown += 1
                props = {"x": str(x), "y": str(y), "z": str(z)}
                if signed: props["coherent"] = sign[(x, z)] == sign[(x, y)] * sign[(y, z)]
                m = g.node("Motif", f"feed-forward loop {x}->{y}->{z}", f"feed-forward loop: {x} regulates {y} and {z}; {y} regulates {z}", motif="feed_forward_loop", **props)
                for role, gene in (("x", x), ("y", y), ("z", z)): g.edge(gid[gene], m, "PartOf", role=role)
    return g.out([f"Regulatory network {os.path.basename(path)}: {len(names)} genes, {len(sign)} regulations, {total} feed-forward loops ({shown} shown as motif nodes), hubs {sorted(map(str, hubs))[:5]}."], genes=len(names), regulations=len(sign), feed_forward_loops=total, motif_nodes_shown=shown)
