"""Phylogeny study — what phylogenetic-tree reading guides teach, measured from a Newick file (stdlib only; read-only).
Sources (web, 2026-11-18/19): arXiv 2012.12697 (Newick EBNF), casrai "how to read a phylogenetic tree", hyperskill phylogenetics, Clockor2 (PMC11377183), TempEst/treedater/BETS pages.
They agree on: Newick = nested parentheses, branch lengths after a colon, internal labels may be names or support values; a CLADE = a common ancestor + ALL its descendants (one cut separates it;
needing more than one cut = not monophyletic); a scale bar / branch lengths = PHYLOGRAM, none = CLADOGRAM (topology only); rotating nodes changes tip order, not relationships; ROOT-TO-TIP
regression of tip distance against sampling date is the simple clock check (slope = rate, x-intercept = root time, R2 1 = clock-like, 0 = none; no significance from the regression itself because
tip distances are non-independent — a date-randomisation test is used alongside); ultrametric = all tip-to-root distances equal.
Measured: topology (tips, internal nodes, unary nodes, polytomies, max degree, depth, rooted-looking or trifurcating root, cherries), branch-length presence and statistics, phylogram vs cladogram,
tip-to-root distance spread (ultrametricity), per-genus monophyly (genus = first underscore/space token of a tip label — a naming CONVENTION, stated), and — only when a sidecar `<tree>.dates.json`
{tip: decimal year} exists — root-to-tip regression with a date-randomisation permutation test.
NOT computed: tree-BALANCE indices (no teaching source found), bootstrap/posterior interpretation, rooting by outgroup, relaxed-clock model comparison, tree comparison (RF distance)."""
import json, math, os, random, re, sys

sys.setrecursionlimit(20000)


class Node:
    __slots__ = ("name", "length", "children", "parent")
    def __init__(self, name=None, length=None):
        self.name, self.length, self.children, self.parent = name, length, [], None


def parse_newick(text):
    # 2026-11-27: [..] comments carry NHX / BEAST annotations; they are still removed for THIS parser (the native ReadNewick keeps them on
    # their node), but now COUNTED in parse_newick.stripped_annotations so the study reports what it did not read
    parse_newick.stripped_annotations = len(re.findall(r"\[[^\]]*\]", text))
    s = re.sub(r"\[[^\]]*\]", "", text).strip()
    i = 0
    def label():
        nonlocal i
        if i < len(s) and s[i] == "'":
            j = i + 1; out = []
            while j < len(s):
                if s[j] == "'" and j + 1 < len(s) and s[j + 1] == "'": out.append("'"); j += 2; continue
                if s[j] == "'": break
                out.append(s[j]); j += 1
            i = j + 1; return "".join(out)
        j = i
        while j < len(s) and s[j] not in "(),:;": j += 1
        out = s[i:j].strip(); i = j; return out or None
    def length():
        nonlocal i
        if i < len(s) and s[i] == ":":
            i += 1; j = i
            while j < len(s) and s[j] not in "(),;": j += 1
            v = s[i:j].strip(); i = j
            try: return float(v)
            except ValueError: return None
        return None
    def subtree():
        nonlocal i
        n = Node()
        if i < len(s) and s[i] == "(":
            i += 1
            while True:
                c = subtree(); c.parent = n; n.children.append(c)
                if i < len(s) and s[i] == ",": i += 1; continue
                if i < len(s) and s[i] == ")": i += 1; break
                raise ValueError(f"Newick syntax error near position {i}")
        n.name = label(); n.length = length()
        return n
    root = subtree()
    if i < len(s) and s[i] == ";": i += 1
    # 2026-11-27: a file with several trees was REFUSED here; the first tree is studied and the rest are COUNTED (parse_newick.more_trees);
    # the native ReadNewick reads every tree
    rest = s[i:].strip(); parse_newick.more_trees = rest.count(";") if rest else 0
    if rest and not rest.endswith(";"): raise ValueError("unexpected text after the tree (not a further ';'-terminated tree)")
    return root


def walk(root):
    st = [root]
    while st:
        n = st.pop(); yield n; st.extend(n.children)


def tip_distances(root):
    d = {}; st = [(root, 0.0)]
    while st:
        n, a = st.pop()
        if not n.children: d[id(n)] = a
        for c in n.children: st.append((c, a + (c.length or 0.0)))
    return d


def depth_max(root):
    best = 0; st = [(root, 0)]
    while st:
        n, d = st.pop(); best = max(best, d)
        for c in n.children: st.append((c, d + 1))
    return best


def tips_of(n):
    out = []; st = [n]
    while st:
        x = st.pop()
        if not x.children: out.append(x)
        st.extend(x.children)
    return out


def genus(label):
    t = re.split(r"[ _]", (label or "").strip(), maxsplit=1)[0]
    return t if t else None


def monophyly_by_genus(root):
    tips = [t for t in tips_of(root) if t.name]
    groups = {}
    for t in tips:
        g = genus(t.name)
        if g: groups.setdefault(g, []).append(t)
    # number of tips below each node (post-order via explicit stack)
    cnt = {}; order = list(walk(root))
    for n in reversed(order): cnt[id(n)] = 1 if not n.children else sum(cnt[id(c)] for c in n.children)
    def mrca(ns):
        paths = []
        for n in ns:
            p = []; x = n
            while x is not None: p.append(x); x = x.parent
            paths.append(p[::-1])
        k = 0
        while all(len(p) > k for p in paths) and len({id(p[k]) for p in paths}) == 1: k += 1
        return paths[0][k - 1]
    mono, non = [], []
    for g, ns in groups.items():
        if len(ns) < 2: continue
        m = mrca(ns)
        (mono if cnt[id(m)] == len(ns) else non).append((g, len(ns), cnt[id(m)]))
    return mono, non


def rtt(root, dates, n_perm=500, seed=1):
    d = tip_distances(root); xs, ys, names = [], [], []
    for t in tips_of(root):
        if t.name in dates: xs.append(float(dates[t.name])); ys.append(d[id(t)]); names.append(t.name)
    n = len(xs)
    if n < 4: return {"tips_with_dates": n, "note": "need at least 4 dated tips"}
    def fit(x, y):
        mx, my = sum(x) / n, sum(y) / n
        sxx = sum((a - mx) ** 2 for a in x); sxy = sum((a - mx) * (b - my) for a, b in zip(x, y)); syy = sum((b - my) ** 2 for b in y)
        if sxx == 0: return 0.0, my, 0.0, 0.0
        slope = sxy / sxx; icpt = my - slope * mx
        r2 = (sxy * sxy) / (sxx * syy) if syy > 0 else 0.0
        rms = sum((b - (icpt + slope * a)) ** 2 for a, b in zip(x, y)) / n
        return slope, icpt, r2, rms
    slope, icpt, r2, rms = fit(xs, ys)
    rng = random.Random(seed); ge = 0
    for _ in range(n_perm):
        p = xs[:]; rng.shuffle(p)
        if fit(p, ys)[2] >= r2 - 1e-12: ge += 1
    return {"tips_with_dates": n, "rate_per_year": slope, "root_time_x_intercept": (-icpt / slope) if slope else None, "r_squared": r2, "residual_mean_square": rms,
            "date_randomisation_p": (ge + 1) / (n_perm + 1), "permutations": n_perm,
            "note": "the regression R2 has no significance of its own (tip distances are not independent); the permutation p is the date-randomisation test the guides pair it with"}


def study(path):
    with open(path, encoding="utf8", errors="replace") as fh: text = fh.read()
    root = parse_newick(text)
    nodes = list(walk(root)); tips = [n for n in nodes if not n.children]
    internal = [n for n in nodes if n.children]
    unary = [n for n in internal if len(n.children) == 1]
    degs = [len(n.children) for n in internal]
    out = {"file": os.path.basename(path), "annotations_not_read": getattr(parse_newick, "stripped_annotations", 0), "further_trees_not_studied": getattr(parse_newick, "more_trees", 0), "tips": len(tips), "internal_nodes": len(internal), "unary_nodes": len(unary),
           "polytomies": sum(1 for d in degs if d > 2), "max_children": max(degs) if degs else 0,
           "root_children": len(root.children), "root_looks": "rooted (bifurcating root)" if len(root.children) == 2 else "trifurcating or multifurcating root (unrooted-looking)" if len(root.children) >= 3 else "unary root",
           "depth_nodes": depth_max(root), "cherries": sum(1 for n in internal if len(n.children) == 2 and all(not c.children for c in n.children)),
           "named_internal_nodes": sum(1 for n in internal if n.name)}
    edges = [n for n in nodes if n is not root]
    withlen = [n.length for n in edges if n.length is not None]
    out["branch_lengths"] = {"present_on_edges": len(withlen), "of_edges": len(edges), "kind": "phylogram (branch lengths)" if withlen and len(withlen) >= 0.9 * len(edges) else "cladogram (topology only)" if not withlen else "partial branch lengths"}
    if withlen:
        d = tip_distances(root); dv = list(d.values()); mean = sum(dv) / len(dv)
        out["branch_lengths"].update({"total": sum(withlen), "min": min(withlen), "max": max(withlen), "mean": sum(withlen) / len(withlen)})
        spread = (max(dv) - min(dv)); out["tip_to_root"] = {"min": min(dv), "max": max(dv), "mean": mean, "relative_spread": spread / mean if mean else None, "ultrametric": bool(mean and spread / mean < 1e-6)}
    mono, non = monophyly_by_genus(root)
    out["genus_monophyly"] = {"genera_with_2plus_tips": len(mono) + len(non), "monophyletic": len(mono), "not_monophyletic": len(non),
                              "not_monophyletic_examples": [{"genus": g, "tips": a, "tips_under_their_mrca": b} for g, a, b in sorted(non, key=lambda x: -x[1])[:10]],
                              "convention": "genus = first token of the tip label (split on '_' or space)"}
    dp = path + ".dates.json"
    if os.path.exists(dp) and out["branch_lengths"]["present_on_edges"]:
        with open(dp) as fh: out["root_to_tip"] = rtt(root, json.load(fh))
    out["not_computed"] = ["tree-balance indices (no teaching source found)", "bootstrap/posterior support interpretation", "rooting by outgroup", "relaxed-clock model comparison", "tree comparison (RF distance)"]
    return out
