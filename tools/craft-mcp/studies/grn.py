"""Gene-regulatory-network study — what network-biology guides teach (Alon's network-motif method): numpy/stdlib; read-only.
Sources (web, 2026-11-19; docs/RESEARCH_AND_SEARCH_CAPTURE_2026-11-19.md §4 and §7.3): Alon lab "Collection of complex networks" page, Milo et al. Science 2002 "Network motifs" (the file networkmotifs.pdf is the real paper — its Table 1 is
the published truth used in the tests), Mangan & Alon 2003 (coherent vs incoherent feed-forward loops), Shen-Orr et al. 2002, PMC3198326, Frontiers in Physiology 10.3389/fphys.2012.00357. Agreed: the unit is a DIRECTED regulatory edge (TF -> target);
network MOTIFS are small subgraphs much more common than in RANDOM networks with the SAME numbers of nodes and edges AND the same in/out-degree of every node (the null is a degree-preserving randomisation); the feed-forward loop (X->Y, Y->Z, X->Z) is
coherent when the direct and indirect paths have the same sign, incoherent otherwise; in-/out-degree distributions describe the network; hubs are high-out-degree transcription factors.
Input: an edge list, whitespace/tab/comma separated: `source target [sign]` (sign +1 activation / -1 repression; default +1), integer or text node names; lines starting with # ignored.
Measured: nodes, edges, self-loops, mutual pairs, sources/targets, in-/out-degree summaries, top hubs, FEED-FORWARD LOOPS (induced 3-node subgraphs with exactly the three FFL edges; coherent/incoherent when signs are given) and BI-FANS (induced 4-node subgraphs X->Z, X->W, Y->Z, Y->W with no other edges), each with
the real count and the mean +/- SD over degree-preserving randomisations (edge-switching Markov chain, no self-loops, no multi-edges) and the Z score (Nreal - Nrand)/SD (NS when SD = 0); out-/in-degree tail by maximum-likelihood power-law fit (xmin by minimum KS distance) COMPARED with an exponential
fit by log-likelihood ratio — the result is reported, not asserted as 'scale-free'.
NOT computed: other 3-/4-node motifs, motif clusters, network growth models, dynamical simulation."""
import json, math, os, random, re, sys
from collections import defaultdict
import numpy as np


def read_edges(path):
    edges = []
    with open(path, encoding="utf8", errors="replace") as fh:
        for line in fh:
            if not line.strip() or line.lstrip().startswith("#"): continue
            p = re.split(r"[\s,;]+", line.strip())
            if len(p) < 2: continue
            sign = 1
            if len(p) >= 3:
                # 2026-11-27: a non-numeric third column became +1 (INVENTED). Sign words are read; anything else is UNKNOWN (None), never guessed
                try: sign = 1 if float(p[2]) >= 0 else -1
                except ValueError:
                    w = p[2].lower()
                    sign = 1 if w in ("+", "activation", "activates", "activator", "activating", "positive") else -1 if w in ("-", "repression", "represses", "repressor", "repressing", "inhibition", "inhibits", "inhibitor", "negative") else None
            edges.append((p[0], p[1], sign))
    if not edges: raise ValueError("no edges found")
    return edges


def build(edges):
    out = defaultdict(set); inn = defaultdict(set); sign = {}
    for a, b, s in edges:
        if a == b: continue
        out[a].add(b); inn[b].add(a); sign[(a, b)] = s
    return out, inn, sign


def count_ffl(out, sign=None):
    """induced FFLs: X->Y, Y->Z, X->Z with no reverse edges among the three"""
    n = 0; coh = 0; inc = 0
    for x, ys in out.items():
        for y in ys:
            if x in out.get(y, ()): continue
            for z in out.get(y, ()):
                if z == x or z not in ys or z == y: continue
                if x in out.get(z, ()) or y in out.get(z, ()): continue
                n += 1
                if sign is not None:
                    if None in (sign[(x, z)], sign[(x, y)], sign[(y, z)]): continue   # 2026-11-27: coherence needs all three signs known
                    direct = sign[(x, z)]; indirect = sign[(x, y)] * sign[(y, z)]
                    if direct == indirect: coh += 1
                    else: inc += 1
    return n, coh, inc


def count_bifan(out, inn):
    """induced bi-fans: sources X,Y with targets Z,W: X->Z, X->W, Y->Z, Y->W and no other edges among the four nodes"""
    n = 0
    srcs = list(out)
    seen = set()
    for x in srcs:
        for y in srcs:
            if y <= x: continue
            common = out[x] & out[y]
            if len(common) < 2: continue
            if y in out.get(x, ()) or x in out.get(y, ()): continue
            cl = sorted(common)
            for i in range(len(cl)):
                for j in range(i + 1, len(cl)):
                    z, w = cl[i], cl[j]
                    if w in out.get(z, ()) or z in out.get(w, ()): continue
                    # no other edges: X,Y have no edges from Z/W back, already excluded by 'common' only counting forward edges; check reverse
                    if x in out.get(z, ()) or x in out.get(w, ()) or y in out.get(z, ()) or y in out.get(w, ()): continue
                    n += 1
    return n


def randomise(edges_u, rng, swaps_per_edge=10):
    """degree-preserving edge switching on directed edges (a->b, c->d  =>  a->d, c->b) without self-loops or multi-edges"""
    E = [list(e) for e in edges_u]; S = set(map(tuple, E)); m = len(E); tries = swaps_per_edge * m
    for _ in range(tries):
        i, j = rng.randrange(m), rng.randrange(m)
        a, b = E[i]; c, d = E[j]
        if a == d or c == b or (a, d) in S or (c, b) in S: continue
        S.discard((a, b)); S.discard((c, d)); S.add((a, d)); S.add((c, b)); E[i] = [a, d]; E[j] = [c, b]
    return [tuple(e) for e in E]


def powerlaw_vs_exponential(degs):
    x = np.array([d for d in degs if d >= 1], float)
    if len(x) < 20: return {"note": "too few nodes with degree >= 1 for a tail fit"}
    best = None
    for xmin in sorted(set(x))[:-5]:
        t = x[x >= xmin]
        if len(t) < 10: continue
        alpha = 1 + len(t) / np.sum(np.log(t / (xmin - 0.5)))
        vals = np.arange(xmin, t.max() + 1); pm = vals ** (-alpha); pm = pm / pm.sum()      # truncated discrete power law on the observed support
        cdf_m = np.cumsum(pm); emp = np.array([(t <= v).mean() for v in vals]); ks = float(np.abs(cdf_m - emp).max())
        if best is None or ks < best[0]: best = (ks, xmin, alpha, t, vals, pm)
    if best is None: return {"note": "no admissible xmin"}
    ks, xmin, alpha, t, vals, pm = best
    ll_pl = float(sum(math.log(pm[int(v - xmin)]) for v in t))
    lam = math.log(1 + len(t) / max(np.sum(t - xmin), 1e-9)); pe = np.exp(-lam * (vals - xmin)); pe = pe / pe.sum()
    ll_exp = float(sum(math.log(pe[int(v - xmin)]) for v in t))
    return {"xmin": int(xmin), "tail_nodes": int(len(t)), "alpha": round(float(alpha), 3), "ks_distance": round(ks, 4), "loglik_powerlaw": round(ll_pl, 2), "loglik_exponential": round(ll_exp, 2),
            "better_fit": "power law" if ll_pl > ll_exp else "exponential", "note": "tail fit by maximum likelihood on the discrete support; the log-likelihood comparison is reported, 'scale-free' is NOT asserted"}


def study(path, n_random=100, seed=1):
    edges = read_edges(path)
    out, inn, sign = build(edges)
    nodes = set(out) | set(inn)
    od = {n: len(out.get(n, ())) for n in nodes}; idg = {n: len(inn.get(n, ())) for n in nodes}
    uniq = [(a, b) for a, b in sign]
    r = {"file": os.path.basename(path), "nodes": len(nodes), "edges": len(uniq), "self_loops_ignored": sum(1 for a, b, _ in edges if a == b),
         "duplicate_edges_ignored": len(edges) - sum(1 for a, b, _ in edges if a == b) - len(uniq),
         "mutual_pairs": sum(1 for a, b in uniq if a < b and a in out.get(b, ())), "signed": len({s for s in sign.values()}) > 1,
         "sources_only": sum(1 for n in nodes if od[n] > 0 and idg[n] == 0), "targets_only": sum(1 for n in nodes if od[n] == 0 and idg[n] > 0),
         "out_degree": {"max": max(od.values()), "mean": round(sum(od.values()) / len(nodes), 3), "nodes_with_out_edges": sum(1 for v in od.values() if v)},
         "in_degree": {"max": max(idg.values()), "mean": round(sum(idg.values()) / len(nodes), 3)},
         "top_hubs_by_out_degree": [{"node": n, "out": od[n], "in": idg[n]} for n in sorted(nodes, key=lambda n: -od[n])[:5]]}
    signed = r["signed"]
    f, coh, inc = count_ffl(out, sign if signed else None); bf = count_bifan(out, inn)
    rng = random.Random(seed); ffls, bfs = [], []
    for _ in range(n_random):
        e2 = randomise(uniq, rng); o2, i2, _s = build([(a, b, 1) for a, b in e2]); ffls.append(count_ffl(o2)[0]); bfs.append(count_bifan(o2, i2))
    def z(real, arr):
        m, sd = float(np.mean(arr)), float(np.std(arr))
        return {"real": real, "random_mean": round(m, 2), "random_sd": round(sd, 2), "z": round((real - m) / sd, 2) if sd > 0 else "NS (SD = 0)", "randomisations": len(arr)}
    r["motifs"] = {"feed_forward_loop": z(f, ffls), "bi_fan": z(bf, bfs)}
    if signed: r["motifs"]["feed_forward_loop"].update({"coherent": coh, "incoherent": inc})
    r["out_degree_tail_fit"] = powerlaw_vs_exponential([od[n] for n in nodes])
    r["in_degree_tail_fit"] = powerlaw_vs_exponential([idg[n] for n in nodes])
    r["not_computed"] = ["other 3-/4-node motifs", "motif clusters", "network growth models", "dynamical simulation"]
    return r


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
