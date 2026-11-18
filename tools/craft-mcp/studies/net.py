import re
"""Network-topology study — what network-science primers teach a person to compute, measured from an edge list (CSV 'a,b' per line or JSON {"edges":[[a,b],...]}; undirected; stdlib only).
Sources (web, 2026-11-18; R package docs, course notes, arXiv 1402.0238, TU Delft, ORNL, CAIDA topostats): DEGREE DISTRIBUTION P(k) = share of nodes with degree k; DIAMETER = largest hop count between any pair
(the effective diameter is more robust than the plain diameter, which long chains distort); CLUSTERING COEFFICIENT = how likely a node's neighbours are linked (usually reported as the network average);
CENTRALITY: degree, closeness, betweenness (degree centrality can mislead because it is local); CONNECTIVITY reported with diameter, density and clustering. The searches returned NOTHING on single
points of failure, redundancy or design best practice: the articulation points / bridges below are standard graph theory (Tarjan) offered as this project's measure, NOT guide-derived.
Measured: nodes, edges, density, components, degree min/max/mean + histogram, diameter and average path length (BFS over the largest component, <= 3000 nodes), average clustering, articulation points
(cut vertices), bridges, top-5 betweenness (Brandes).
NOT computed: directed measures, weighted paths, effective diameter, closeness, redundancy / k-connectivity, design-practice checks."""
import json
from collections import deque, defaultdict


def load(path):
    """edge list from JSON {"edges": [...]}, GML (node/edge blocks), CSV (a,b) or whitespace "a b" lines. REAL-DATA FIXES (Zachary's karate club, 2026-11-18): GML was not readable, and a README
    full of commas was silently parsed as 4 bogus "edges" — text that does not look like an edge list is now an error, never a result."""
    with open(path, encoding="utf8") as fh: txt = fh.read()
    if txt.lstrip().startswith("{"): return [tuple(e[:2]) for e in json.loads(txt)["edges"]]
    if path.lower().endswith(".gml") or re.search(r"^\s*graph\s*\[", txt, re.M):
        edges = []
        for blk in re.findall(r"edge\s*\[(.*?)\]", txt, re.S):
            a = re.search(r"source\s+(\S+)", blk); b = re.search(r"target\s+(\S+)", blk)
            if a and b: edges.append((a.group(1).strip('"'), b.group(1).strip('"')))
        if not edges: raise ValueError("GML file has no edge blocks")
        return edges
    edges = []
    for line in txt.splitlines():
        if not line.strip() or line.startswith("#"): continue
        parts = [x.strip() for x in line.split(",")] if "," in line else line.split()
        if len(parts) >= 2: edges.append((parts[0], parts[1]))
    bad = sum(1 for e in edges if len(e[0].split()) > 2 or len(e[1].split()) > 2 or len(e[0]) > 60 or len(e[1]) > 60)
    if not edges or bad > 0.3 * len(edges): raise ValueError("this file does not look like an edge list (CSV 'a,b', whitespace 'a b', JSON {edges}, or GML)")
    return edges


def build(edges):
    adj = defaultdict(set)
    for a, b in edges:
        if a == b: continue
        adj[a].add(b); adj[b].add(a)
    return adj


def components(adj):
    seen, comps = set(), []
    for s in adj:
        if s in seen: continue
        comp, q = [], deque([s]); seen.add(s)
        while q:
            u = q.popleft(); comp.append(u)
            for v in adj[u]:
                if v not in seen: seen.add(v); q.append(v)
        comps.append(comp)
    return comps


def bfs(adj, s):
    dist = {s: 0}; q = deque([s])
    while q:
        u = q.popleft()
        for v in adj[u]:
            if v not in dist: dist[v] = dist[u] + 1; q.append(v)
    return dist


def articulation_and_bridges(adj):
    disc, low, art, bridges, t = {}, {}, set(), [], [0]
    for root in adj:
        if root in disc: continue
        disc[root] = low[root] = t[0]; t[0] += 1
        stack = [(root, None, iter(adj[root]))]; rootkids = 0
        while stack:
            u, p, it = stack[-1]
            try:
                v = next(it)
                if v == p: continue
                if v in disc: low[u] = min(low[u], disc[v])
                else:
                    disc[v] = low[v] = t[0]; t[0] += 1; stack.append((v, u, iter(adj[v])))
                    if u == root: rootkids += 1
            except StopIteration:
                stack.pop()
                if stack:
                    pu = stack[-1][0]; low[pu] = min(low[pu], low[u])
                    if low[u] > disc[pu]: bridges.append(tuple(sorted((pu, u), key=str)))
                    if pu != root and low[u] >= disc[pu]: art.add(pu)
        if rootkids > 1: art.add(root)
    return art, bridges


def betweenness(adj):
    bc = {v: 0.0 for v in adj}
    for s in adj:
        S, P, sigma, d = [], defaultdict(list), defaultdict(float), {s: 0}; sigma[s] = 1.0; q = deque([s])
        while q:
            v = q.popleft(); S.append(v)
            for w in adj[v]:
                if w not in d: d[w] = d[v] + 1; q.append(w)
                if d[w] == d[v] + 1: sigma[w] += sigma[v]; P[w].append(v)
        delta = defaultdict(float)
        while S:
            w = S.pop()
            for v in P[w]: delta[v] += sigma[v] / sigma[w] * (1 + delta[w])
            if w != s: bc[w] += delta[w]
    return {v: x / 2 for v, x in bc.items()}


def study_edges(edges):
    adj = build(edges)
    n = len(adj); m = sum(len(v) for v in adj.values()) // 2
    comps = components(adj); big = max(comps, key=len) if comps else []
    deg = [len(adj[v]) for v in adj]
    hist = {}
    for d in deg: hist[d] = hist.get(d, 0) + 1
    diam = 0; tot = 0; cnt = 0
    if 0 < len(big) <= 3000:
        for s in big:
            ds = bfs(adj, s); diam = max(diam, max(ds.values())); tot += sum(ds.values()); cnt += len(ds) - 1
    cc = []
    for v in adj:
        nb = list(adj[v]); k = len(nb)
        if k < 2: cc.append(0.0); continue
        links = sum(1 for i in range(k) for j in range(i + 1, k) if nb[j] in adj[nb[i]])
        cc.append(2 * links / (k * (k - 1)))
    art, br = articulation_and_bridges(adj)
    bc = betweenness(adj) if n <= 1500 else {}
    return {"nodes": n, "edges": m, "density": round(2 * m / (n * (n - 1)), 4) if n > 1 else 0.0, "components": len(comps), "largest_component": len(big),
            "degree": {"min": min(deg, default=0), "max": max(deg, default=0), "mean": round(sum(deg) / n, 3) if n else 0.0, "histogram": dict(sorted(hist.items()))},
            "diameter": diam, "average_path_length": round(tot / cnt, 4) if cnt else 0.0, "average_clustering": round(sum(cc) / n, 4) if n else 0.0,
            "articulation_points": sorted(map(str, art)), "bridges": [list(map(str, b)) for b in br],
            "top_betweenness": sorted(([str(k), round(v, 3)] for k, v in bc.items()), key=lambda x: -x[1])[:5]}


def study(path):
    r = study_edges(load(path))
    r["not_computed"] = ["directed measures", "weighted paths", "effective diameter", "closeness centrality", "redundancy / k-connectivity", "design-practice checks"]
    return r
