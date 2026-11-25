#!/usr/bin/env python3
"""H5 (written 2026-11-25, EDITED — not run): MERGEABLE SUMMARIES for map–reduce fits. `Sk` = exact count / mean / variance (Welford-mergeable sums) + a fixed-bin histogram over a declared [lo, hi) so quantiles and medians MERGE EXACTLY (to bin width) across shards, workers and runs;
values outside [lo, hi) are counted in under/over and a quantile that lands there reports the bound (nothing is silently dropped). Replaces raw value lists (3 M tokens × features does not fit in memory). Recipe for porting a fitter: `lst.append(x)` → `sk.add(x)`; `st.median(lst)` → `sk.median()`; `len(lst)` → `sk.n`;
shard workers return `{key: Sk}` dicts, the reducer calls `merge_dicts`. Serialisable (`to_json` / `from_json`) so a shard's partial result is a checkpoint."""
import math
class Sk:
    __slots__ = ("lo", "hi", "nb", "n", "s", "q", "c", "under", "over", "mn", "mx")
    def __init__(self, lo, hi, nb=2000): self.lo, self.hi, self.nb = lo, hi, nb; self.n = 0; self.s = 0.0; self.q = 0.0; self.c = [0] * nb; self.under = 0; self.over = 0; self.mn = math.inf; self.mx = -math.inf
    def add(self, x):
        if x is None or (isinstance(x, float) and math.isnan(x)): return
        self.n += 1; self.s += x; self.q += x * x; self.mn = min(self.mn, x); self.mx = max(self.mx, x)
        if x < self.lo: self.under += 1
        elif x >= self.hi: self.over += 1
        else: self.c[min(self.nb - 1, int((x - self.lo) / (self.hi - self.lo) * self.nb))] += 1
    def merge(self, o):
        assert (self.lo, self.hi, self.nb) == (o.lo, o.hi, o.nb), "sketches must share their range to merge"
        self.n += o.n; self.s += o.s; self.q += o.q; self.under += o.under; self.over += o.over; self.mn = min(self.mn, o.mn); self.mx = max(self.mx, o.mx)
        self.c = [a + b for a, b in zip(self.c, o.c)]; return self
    def mean(self): return self.s / self.n if self.n else None
    def var(self): return max(0.0, self.q / self.n - (self.s / self.n) ** 2) if self.n else None
    def quantile(self, p):
        if not self.n: return None
        k = p * (self.n - 1); acc = self.under
        if k < acc: return self.lo
        w = (self.hi - self.lo) / self.nb
        for i, c in enumerate(self.c):
            if k < acc + c: return self.lo + (i + (k - acc + 0.5) / max(1, c)) * w
            acc += c
        return self.hi
    def median(self): return self.quantile(0.5)
    def to_json(self): return {"lo": self.lo, "hi": self.hi, "nb": self.nb, "n": self.n, "s": self.s, "q": self.q, "c": self.c, "under": self.under, "over": self.over, "mn": None if self.mn == math.inf else self.mn, "mx": None if self.mx == -math.inf else self.mx}
    @staticmethod
    def from_json(d):
        k = Sk(d["lo"], d["hi"], d["nb"]); k.n, k.s, k.q, k.c, k.under, k.over = d["n"], d["s"], d["q"], d["c"], d["under"], d["over"]; k.mn = math.inf if d["mn"] is None else d["mn"]; k.mx = -math.inf if d["mx"] is None else d["mx"]; return k
def merge_dicts(a, b):
    """merge two {key: Sk | dict-of-Sk | int} partial results (keys missing on one side are taken as they are)"""
    for k, v in b.items():
        if k not in a: a[k] = v
        elif isinstance(v, Sk): a[k].merge(v)
        elif isinstance(v, dict): merge_dicts(a[k], v)
        else: a[k] += v
    return a
def selftest():
    import random
    r = random.Random(1); xs = [r.gauss(100, 30) for _ in range(20000)]; A, B = Sk(0, 400), Sk(0, 400)
    for i, x in enumerate(xs): (A if i % 2 else B).add(x)
    A.merge(B); xs.sort(); exact = xs[len(xs) // 2]
    assert abs(A.median() - exact) < 0.5, (A.median(), exact); assert A.n == 20000 and abs(A.mean() - sum(xs) / len(xs)) < 1e-6
    assert Sk.from_json(A.to_json()).median() == A.median(); return "ok"
if __name__ == "__main__": print(selftest())
