# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). Known faults fixed natively:
# self-loops and repeated pairs were silently dropped; GML edges with attributes before source/target were missed. net.py now maps the native
# network ReadEdgeList (edgelist.rs). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Network graph from an edge list (CSV 'a,b' / whitespace / JSON {"edges":[[a,b],...]}): Node nodes with degree, ConnectedTo edges (one per pair), Component nodes (Contains) — every edge (the 20 000 cap removed 2026-11-26) — edges."""
import json, os, re
from graph_extract import G
def extract(path):
    txt = open(path, encoding="utf8", errors="ignore").read()
    if path.lower().endswith(".gml") or re.search(r"^\s*graph\s*\[", txt, re.M):   # GML: edge [ source A target B ] (found with the real Zachary karate-club file)
        edges = [(a, b) for a, b in re.findall(r"edge\s*\[\s*source\s+(\S+)\s+target\s+(\S+)", txt)]
    elif txt.lstrip().startswith("{"): edges = [tuple(map(str, e[:2])) for e in json.loads(txt)["edges"]]
    else:
        edges = []
        for line in txt.splitlines():
            t = line.replace(",", " ").split()
            if len(t) >= 2 and not line.lstrip().startswith("#"): edges.append((t[0], t[1]))
    # 2026-11-26: the 20 000-edge cap is removed (every edge is graphed)
    names = sorted({x for e in edges for x in e}); g = G(); nid = {n: g.node("Node", n, f"node {n}") for n in names}
    seen = set(); deg = {n: 0 for n in names}; adj = {n: set() for n in names}
    for a, b in edges:
        k = tuple(sorted((a, b)))
        if a == b or k in seen: continue
        seen.add(k); g.edge(nid[a], nid[b], "ConnectedTo"); deg[a] += 1; deg[b] += 1; adj[a].add(b); adj[b].add(a)
    for n in names: g.nodes[nid[n] - 1]["properties"]["degree"] = deg[n]
    comp = {}; comps = []
    for n in names:
        if n in comp: continue
        st = [n]; comp[n] = len(comps); mem = [n]
        while st:
            u = st.pop()
            for w in adj[u]:
                if w not in comp: comp[w] = len(comps); st.append(w); mem.append(w)
        comps.append(mem)
    for i, mem in enumerate(comps):
        c = g.node("Component", f"component {i + 1}", f"{len(mem)} nodes", size=len(mem))
        for m in mem: g.edge(c, nid[m], "Contains")
    return g.out([f"Network {os.path.basename(path)}: {len(names)} nodes, {len(seen)} links, {len(comps)} connected component(s)."])
