# Independent replica of the hyperspectral solver formulas as written 2026-12-12 (float64, as the Rust).
import math, itertools

def gauss_jordan_inverse(a):
    n = len(a)
    scale = max(abs(v) for r in a for v in r)
    if scale == 0: return None
    tol = 1e-12 * scale
    m = [list(r) + [1.0 if i == j else 0.0 for j in range(n)] for i, r in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda x: abs(m[x][c]))
        if abs(m[p][c]) < tol: return None
        m[c], m[p] = m[p], m[c]
        d = m[c][c]
        m[c] = [v / d for v in m[c]]
        for i in range(n):
            if i != c:
                f = m[i][c]
                if f != 0.0: m[i] = [v - f * w for v, w in zip(m[i], m[c])]
    return [r[n:] for r in m]

def solve(a, b):
    n = len(a); inv = gauss_jordan_inverse(a)
    return None if inv is None else [sum(inv[i][k] * b[k] for k in range(n)) for i in range(n)]

def det(a):
    m = [list(r) for r in a]; n = len(m); d = 1.0
    for c in range(n):
        p = max(range(c, n), key=lambda x: abs(m[x][c]))
        if m[p][c] == 0.0: return 0.0
        if p != c: m[c], m[p] = m[p], m[c]; d = -d
        d *= m[c][c]
        for i in range(c + 1, n):
            f = m[i][c] / m[c][c]
            if f != 0.0:
                for j in range(c + 1, n): m[i][j] -= f * m[c][j]
    return d

def independent_columns(m, n_cols):
    basis = []; kept = []
    for c in range(n_cols):
        v = [r[c] for r in m]
        on = math.sqrt(sum(x * x for x in v))
        if not (on > 0): continue
        for b in basis:
            pr = sum(x * y for x, y in zip(v, b))
            v = [x - pr * y for x, y in zip(v, b)]
        rn = math.sqrt(sum(x * x for x in v))
        if rn > 1e-9 * on:
            basis.append([x / rn for x in v]); kept.append(c)
    return kept

def fit_mahalanobis(pixels):
    n = len(pixels); b = len(pixels[0])
    mean = [sum(p[k] for p in pixels) / n for k in range(b)]
    const = []; kept = []
    for k in range(b):
        var = sum((p[k] - mean[k]) ** 2 for p in pixels) / n
        s2 = max(p[k] * p[k] for p in pixels)
        (const if var <= 1e-30 * s2 else kept).append(k)
    centred = [[p[k] - mean[k] for k in kept] for p in pixels]
    indep = independent_columns(centred, len(kept))
    used = [kept[i] for i in indep]
    cov = [[sum((p[i] - mean[i]) * (p[j] - mean[j]) for p in pixels) / n for j in used] for i in used]
    inv = gauss_jordan_inverse(cov)
    return used, inv, mean

def mh_scores(fit, pixels):
    used, inv, mean = fit; bu = len(used)
    out = []
    for p in pixels:
        out.append(sum((p[used[i]] - mean[used[i]]) * inv[i][j] * (p[used[j]] - mean[used[j]]) for i in range(bu) for j in range(bu)))
    return out

def sigma_threshold(scores, sigma):
    n = len(scores); mean = sum(scores) / n
    std = math.sqrt(sum((x - mean) ** 2 for x in scores) / n)
    return mean, std, mean + sigma * std

print("== RX test cube")
cube = [[0.0, 1.0, 1.0, 3.0], [1.0, 0.0, 1.0, 2.0]]   # [band][pixel] pixel order (0,0),(0,1),(1,0),(1,1)
pixels = [[cube[b][i] for b in range(2)] for i in range(4)]
fit = fit_mahalanobis(pixels); sc = mh_scores(fit, pixels)
m, s, thr = sigma_threshold(sc, 0.5)
print("scores", [round(x, 6) for x in sc], "25/11,31/11,1/11,31/11 =", [round(v, 6) for v in (25/11, 31/11, 1/11, 31/11)])
print("mean", m, "std", s, "sqrt(153/121)", math.sqrt(153/121), "thr", thr, "count", sum(1 for v in sc if v >= thr))
f2 = 1e-18; sc2 = mh_scores(fit_mahalanobis([[x * f2 for x in p] for p in pixels]), [[x * f2 for x in p] for p in pixels])
print("scaled by 1e-18 max |diff|", max(abs(a - b) for a, b in zip(sc, sc2)))

print("== singular covariance cube")
cube = [[0, 1, 2, 3], [0, 1, 2, 3], [5, 5, 5, 5]]
pixels = [[cube[b][i] for b in range(3)] for i in range(4)]
fit = fit_mahalanobis(pixels); sc = mh_scores(fit, pixels)
print("bands_used", fit[0], "scores", [round(x, 6) for x in sc])

print("== kernel RX [0],[1],[2],[50] gamma 1 and [0],[1],[2]")
for vals in ([0.0, 1.0, 2.0, 50.0], [0.0, 1.0, 2.0], [0.0, 1.0, 2.0, 3.0]):
    n = len(vals)
    K = [[math.exp(-(x - y) ** 2) for y in vals] for x in vals]
    ridge = 1e-6 * sum(K[i][i] for i in range(n)) / n
    rm = [sum(r) / n for r in K]; gm = sum(rm) / n
    Kh = [[K[i][j] + gm - rm[i] - rm[j] for j in range(n)] for i in range(n)]
    Kr = [[Kh[i][j] + (ridge if i == j else 0.0) for j in range(n)] for i in range(n)]
    inv = gauss_jordan_inverse(Kr)
    scores = [sum(Kh[i][a] * inv[a][b] * Kh[i][b] for a in range(n) for b in range(n)) for i in range(n)]
    print(vals, "scores", [f"{x:.9g}" for x in scores], "row sums of Khat", [f"{sum(r):.2e}" for r in Kh])

print("== CBAD 3x3 scene k=2")
scene = [(0, 0), (1, 0), (10, 10), (0, 1), (5, 5), (10, 11), (1, 1), (11, 10), (11, 11)]
P = [list(p) for p in scene]; n = len(P); b = 2; k = 2
mean = [sum(p[j] for p in P) / n for j in range(b)]
d2 = lambda a, c: sum((x - y) ** 2 for x, y in zip(a, c))
first = max(range(n), key=lambda i: d2(P[i], mean))
centres = [P[first][:]]
while len(centres) < k:
    best = max(((i, min(d2(P[i], c) for c in centres)) for i in range(n)), key=lambda t: (t[1], -t[0]))
    if not best[1] > 0: break
    centres.append(P[best[0]][:])
kk = len(centres); active = [True] * kk; assign = [None] * n; it = 0; conv = False
for _ in range(100):
    changed = False
    for i in range(n):
        c = min((c for c in range(kk) if active[c]), key=lambda c: (d2(P[i], centres[c]), c))
        if assign[i] != c: assign[i] = c; changed = True
    it += 1
    for c in range(kk):
        mem = [i for i in range(n) if assign[i] == c]
        if not mem: active[c] = False; continue
        centres[c] = [sum(P[i][j] for i in mem) / len(mem) for j in range(b)]
    if not changed: conv = True; break
print("first centre pixel", first, "initial centres", centres if False else "", "assign", assign, "iterations", it, "converged", conv)
print("centres", centres)
scores = [None] * n
for c in range(kk):
    mem = [i for i in range(n) if assign[i] == c]
    sc = mh_scores(fit_mahalanobis([P[i] for i in mem]), [P[i] for i in mem])
    for pos, i in enumerate(mem): scores[i] = sc[pos]
print("scores", [f"{x:.6f}" for x in scores])
sv = [x for x in scores if x is not None]
for sg in (0.5, 1.0):
    m, s, thr = sigma_threshold(sv, sg)
    print(f" sigma {sg}: mean {m:.6f} std {s:.6f} thr {thr:.6f} count {sum(1 for v in sv if v >= thr)}")
# hand: cluster of 5: mean (1.6,1.6), Sigma [[3.48,3.28],[3.28,3.48]], det 1.352
S_inv = gauss_jordan_inverse([[3.48, 3.28], [3.28, 3.48]])
for p in [(0, 0), (1, 0), (0, 1), (1, 1), (5, 5)]:
    z = [p[0] - 1.6, p[1] - 1.6]
    print("  hand", p, sum(z[i] * S_inv[i][j] * z[j] for i in range(2) for j in range(2)), " (4.624/1.352 =", 4.624 / 1.352, ")")

print("== local RX 1x5 [5,1,1,1,1] outer 2")
V = [[5.0], [1.0], [1.0], [1.0], [1.0]]
sc = [None] * 5; why = [None] * 5
for p in range(5):
    idx = [i for i in range(5) if i != p]
    if len(idx) < 2: continue
    try:
        f = fit_mahalanobis([V[i] for i in idx])
        sc[p] = mh_scores(f, [V[p]])[0]
    except Exception as e:
        why[p] = str(e)
print("scores", sc, "why", [w for w in why if w])
