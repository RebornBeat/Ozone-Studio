# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). Known faults fixed natively:
# [..] comments (NHX / BEAST annotations) were deleted; multi-tree files were refused; unparseable lengths became None silently; single-tip
# genera were skipped. phylo_graph.py now maps the native dna ReadNewick (newick.rs). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Phylogeny graph (Newick): Tree root -> Clade (internal) and Tip nodes with Contains edges parent -> child (Structure), Genus nodes (genus = first token of the tip label, a stated convention) grouping their tips with Contains edges and
`monophyletic` true/false from the one-cut rule, plus a RelatesTo edge from each genus to the clade that is the MRCA of its tips. Branch lengths and node names go in properties when present (nothing invented). Capped at 20 000 nodes."""
import os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "craft-mcp"))
from graph_extract import G
from studies import phylo as P


def extract(path):
    with open(path, encoding="utf8", errors="replace") as fh: root = P.parse_newick(fh.read())
    nodes = list(P.walk(root))
    # 2026-11-27: the fixed 20 000-node refusal is REMOVED (arbitrary; a large tree is recorded whole — sharded recording when it passes the recorder limit, CAPLESS OPEN)
    g = G(); gid = {}
    cnt = {}
    for n in reversed(nodes): cnt[id(n)] = 1 if not n.children else sum(cnt[id(c)] for c in n.children)
    for n in nodes:
        props = {"tips_below": cnt[id(n)]}
        if n.length is not None: props["branch_length"] = n.length
        if not n.children: gid[id(n)] = g.node("Tip", n.name or "(unnamed tip)", f"tip {n.name or ''}".strip(), **props)
        elif n.parent is None: gid[id(n)] = g.node("Tree", n.name or "tree root", f"root with {len(n.children)} children, {cnt[id(n)]} tips", **props)
        else: gid[id(n)] = g.node("Clade", n.name or f"clade of {cnt[id(n)]} tips", f"clade with {len(n.children)} children, {cnt[id(n)]} tips", **{**props, "children": len(n.children)})
    for n in nodes:
        for c in n.children: g.edge(gid[id(n)], gid[id(c)], "Contains")
    mono, non = P.monophyly_by_genus(root)
    tips = [t for t in P.tips_of(root) if t.name]
    groups = {}
    for t in tips:
        gn = P.genus(t.name)
        if gn: groups.setdefault(gn, []).append(t)
    def mrca(ns):
        paths = []
        for n in ns:
            p = []; x = n
            while x is not None: p.append(x); x = x.parent
            paths.append(p[::-1])
        k = 0
        while all(len(p) > k for p in paths) and len({id(p[k]) for p in paths}) == 1: k += 1
        return paths[0][k - 1]
    monoset = {a for a, _, _ in mono}
    for gn, ts in sorted(groups.items()):
        if len(ts) < 2: continue
        node = g.node("Genus", gn, f"genus {gn}: {len(ts)} tips, {'monophyletic' if gn in monoset else 'NOT monophyletic'}", tips=len(ts), monophyletic=gn in monoset)
        for t in ts: g.edge(node, gid[id(t)], "Contains")
        g.edge(node, gid[id(mrca(ts))], "RelatesTo", kind="mrca")
    return g.out([f"Phylogeny {os.path.basename(path)}: {len(tips)} tips, {sum(1 for n in nodes if n.children)} internal nodes, {len(mono)} monophyletic and {len(non)} non-monophyletic genera."],
                 tips=len(tips), genera_monophyletic=len(mono), genera_not_monophyletic=len(non))
