#!/usr/bin/env python3
"""Y12 (written 2026-11-25, EDITED — not run): SPEAKER CLASSES beyond sex, from measurement. Per speaker (all of the speaker's aligned vowel tokens, held-out speakers excluded) the log-mean of F1/F2 of the corner vowels (IY, AA, UW) and the median F0 form a 5-vector;
k-means (k = 2..K by silhouette, seeded) on the standardised vectors gives data-driven classes; written as `{speaker: class}` + class centroids + counts for the fit scripts' `--class`. The profile picks the class (zero-shot selection stays in the profile graph). Sex labels are kept as evidence, not as the class.
Usage: speaker_classes.py <phones_cache.json> <out.json> <graph_container_id> [...] [--max-k 6]"""
import collections, json, math, os, random, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
def kmeans(X, k, seed=3, it=50):
    rnd = random.Random(seed); C = rnd.sample(X, k)
    for _ in range(it):
        L = [min(range(k), key=lambda j: sum((x - c) ** 2 for x, c in zip(v, C[j]))) for v in X]
        N = [[sum(X[i][d] for i in range(len(X)) if L[i] == j) / max(1, L.count(j)) for d in range(len(X[0]))] for j in range(k)]
        if N == C: break
        C = N
    return L, C
def silhouette(X, L, k):
    s = []
    for i, v in enumerate(X):
        d = lambda j: [math.dist(v, X[m]) for m in range(len(X)) if L[m] == j and m != i]
        a = d(L[i]); b = min((sum(d(j)) / len(d(j)) for j in range(k) if j != L[i] and d(j)), default=0)
        if a and b: s.append((b - sum(a) / len(a)) / max(b, sum(a) / len(a)))
    return sum(s) / len(s) if s else -1
def main(a):
    maxk = int(a[a.index("--max-k") + 1]) if "--max-k" in a else 6; a = [x for i, x in enumerate(a) if x != "--max-k" and not (i and a[i - 1] == "--max-k")]
    cache = json.load(open(a[0])); out = a[1]; ids = a[2:]
    recs = FA.load(ids, cache); meas = FA.measure(recs)
    per = collections.defaultdict(lambda: collections.defaultdict(list)); f0 = collections.defaultdict(list)
    for r in recs:
        for t, m in zip(r["tokens"], meas.get(r["id"], [])):
            if t["ph"] in ("IY", "AA", "UW") and m.get("f1_hz") and m.get("f2_hz"): per[r["speaker"]][t["ph"]].append((m["f1_hz"], m["f2_hz"]))
            if t["ph"] in FA.VOW and m.get("f0_hz"): f0[r["speaker"]].append(m["f0_hz"])
    spk = [s for s in per if all(len(per[s][p]) >= 10 for p in ("IY", "AA", "UW")) and len(f0[s]) >= 30]
    X = [[math.log(st.median(x[0] for x in per[s]["IY"])), math.log(st.median(x[1] for x in per[s]["IY"])), math.log(st.median(x[0] for x in per[s]["AA"])), math.log(st.median(x[1] for x in per[s]["UW"])), math.log(st.median(f0[s]))] for s in spk]
    mu = [sum(c) / len(X) for c in zip(*X)]; sd = [max(1e-6, (sum((v - m) ** 2 for v in c) / len(X)) ** 0.5) for c, m in zip(zip(*X), mu)]; Z = [[(v - m) / s for v, m, s in zip(x, mu, sd)] for x in X]
    best = None
    for k in range(2, min(maxk, len(Z) - 1) + 1):
        L, C = kmeans(Z, k); sil = silhouette(Z, L, k)
        if best is None or sil > best[0]: best = (sil, k, L, C)
    sil, k, L, C = best
    json.dump({"classes": {s: f"c{l}" for s, l in zip(spk, L)}, "k": k, "silhouette": round(sil, 3), "centroids_log_f1iy_f2iy_f1aa_f2uw_f0": {f"c{j}": [round(math.exp(c[d] * sd[d] + mu[d]), 1) for d in range(5)] for j, c in enumerate(C)}, "counts": {f"c{j}": L.count(j) for j in range(k)}, "speakers_used": len(spk)}, open(out, "w"), indent=1)
    print(f"{len(spk)} speakers → k={k} classes (silhouette {sil:.2f}); counts", {f"c{j}": L.count(j) for j in range(k)})
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
