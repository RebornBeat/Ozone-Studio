"""Expression-matrix study — what bioinformatics course guides teach a person to check before and during differential expression (numpy; read-only).
Sources (web, 2026-11-18/19; docs/RESEARCH_AND_SEARCH_CAPTURE_2026-11-19.md §2 and §7.1): Frontiers "From bench to bytes" practical guide (PMC / frontiersin 10.3389/fgene.2025.1697922), NCI CCR "Bioinformatics for Beginners",
Bioconductor preprocessing courses (RLE/NUSE, quantile normalisation, RMA), EBI normalisation notes, arXiv 0710.0178. They agree on: QC FIRST (are the samples suitable at all; known genes behave as expected); normalisation is not
"divide by total": composition-aware scaling for counts, quantile/RMA for arrays; the starting point is a matrix + SAMPLE METADATA; replicates matter more than depth; sample-level checks by hierarchical clustering and PCA, batch effects
checked against the condition of interest; heatmaps come after DE. NOT covered by the guides found: a beginner limma tutorial; microarray RLE/NUSE need the RAW CEL files (not in a GEO series matrix).
Input: a GEO `*_series_matrix.txt` (header lines `!Sample_*` + the table between `!series_matrix_table_begin/end`) or a plain tab/comma matrix (rows = genes, columns = samples; first column ids).
Measured: shape, missing fraction, value scale (LINEAR or LOG — detected, then analysed on log2(x+1) when linear), per-sample distribution (median/IQR/min/max), distribution comparability (spread of sample medians vs the pooled IQR; whether the sorted
values are identical = already quantile-normalised), sample-to-sample correlation and OUTLIER arrays (robust z of mean correlation), PCA of the most variable genes (variance explained, association of each PC with every metadata variable: categorical eta-squared,
numeric r-squared — this is what exposes batch/confounder effects), hierarchical clustering (UPGMA on 1-r) purity vs each categorical variable, confounding between metadata variables (Cramer's V among categorical ones), and
DIFFERENTIAL EXPRESSION for the chosen group variable (control level vs rest; or the two largest levels): per-gene mean difference (log2 fold change), Welch t, and a LABEL-PERMUTATION null — the observed number of genes beyond |t| thresholds versus the mean/SD over
permutations (an empirical false-discovery estimate; NO analytic p-values are invented).
NOT computed: raw-array RLE/NUSE (needs CEL files), RNA-seq size-factor normalisation on counts (supply a counts matrix: the library-size / zero-fraction QC is reported but DESeq-style testing is not), batch correction, pathway/GO enrichment, multiple-testing procedures beyond the permutation estimate."""
import json, math, os, random, re, sys
import numpy as np


def parse_geo_matrix(path):
    meta_rows, header, rows = [], None, []
    inside = False
    with open(path, encoding="utf8", errors="replace") as fh:
        for line in fh:
            line = line.rstrip("\n")
            if line.startswith("!series_matrix_table_begin"): inside = True; continue
            if line.startswith("!series_matrix_table_end"): inside = False; continue
            if inside:
                parts = line.split("\t")
                if header is None: header = [p.strip('"') for p in parts]; continue
                rows.append(parts)
            elif line.startswith("!Sample_"):
                parts = line.split("\t"); meta_rows.append((parts[0], [p.strip('"') for p in parts[1:]]))
    if header is None: raise ValueError("no GEO series matrix table found")
    ids = [r[0].strip('"') for r in rows]
    X = np.array([[float(v) if v not in ("", "null", "NA", "NaN") else np.nan for v in r[1:]] for r in rows], dtype=float)
    samples = header[1:]
    meta = {"title": None}; cat = {}
    for key, vals in meta_rows:
        if key == "!Sample_title": meta["title"] = vals
        if key == "!Sample_characteristics_ch1":
            m = [re.match(r"\s*([^:]+):\s*(.*)$", v) for v in vals]
            if all(m): cat.setdefault(m[0].group(1).strip(), [x.group(2).strip() for x in m])
    return ids, samples, X, meta, cat


def parse_plain_matrix(path):
    sep = "," if path.lower().endswith(".csv") else "\t"
    with open(path, encoding="utf8", errors="replace") as fh: lines = [l.rstrip("\n").split(sep) for l in fh if l.strip()]
    samples = lines[0][1:]; ids = [l[0] for l in lines[1:]]
    X = np.array([[float(v) if v not in ("", "NA", "NaN") else np.nan for v in l[1:len(samples) + 1]] for l in lines[1:]], dtype=float)
    return ids, samples, X, {"title": None}, {}


def as_variable(vals):
    """numeric if every value parses, else categorical"""
    try: return "numeric", np.array([float(v) for v in vals])
    except ValueError: return "categorical", np.array(vals)


def eta_squared(scores, labels):
    tot = ((scores - scores.mean()) ** 2).sum()
    if tot == 0: return 0.0
    return float(sum(((scores[labels == g] - scores.mean()) ** 2).sum() * 0 + len(scores[labels == g]) * (scores[labels == g].mean() - scores.mean()) ** 2 for g in set(labels)) / tot)


def cramers_v(a, b):
    la, lb = sorted(set(a)), sorted(set(b))
    if len(la) < 2 or len(lb) < 2: return 0.0
    t = np.array([[sum(1 for x, y in zip(a, b) if x == i and y == j) for j in lb] for i in la], float)
    n = t.sum(); exp = np.outer(t.sum(1), t.sum(0)) / n
    chi = float(((t - exp) ** 2 / np.where(exp == 0, 1, exp)).sum())
    return math.sqrt(chi / (n * (min(len(la), len(lb)) - 1)))


def upgma(D):
    n = len(D); clusters = {i: [i] for i in range(n)}; d = {(i, j): D[i][j] for i in range(n) for j in range(i + 1, n)}; nxt = n; order_tree = {i: i for i in range(n)}
    while len(clusters) > 1:
        (a, b), _ = min(d.items(), key=lambda kv: kv[1])
        na, nb = len(clusters[a]), len(clusters[b])
        clusters[nxt] = clusters[a] + clusters[b]; order_tree[nxt] = (order_tree[a], order_tree[b])
        for c in list(clusters):
            if c in (a, b, nxt): continue
            x = d[(min(a, c), max(a, c))]; y = d[(min(b, c), max(b, c))]
            d[(min(c, nxt), max(c, nxt))] = (na * x + nb * y) / (na + nb)
        for k in [k for k in d if a in k or b in k]: del d[k]
        del clusters[a], clusters[b]; nxt += 1
    return clusters, order_tree


def leaves(t): return [t] if isinstance(t, int) else leaves(t[0]) + leaves(t[1])


def cut_into(order_tree, n_clusters):
    parts = [order_tree[max(order_tree)]]
    while len(parts) < n_clusters:
        big = max((p for p in parts if not isinstance(p, int)), key=lambda p: len(leaves(p)), default=None)
        if big is None: break
        parts.remove(big); parts += [big[0], big[1]]
    return [leaves(p) for p in parts]


def welch_t(X, g1, g2):
    a, b = X[:, g1], X[:, g2]
    ma, mb = a.mean(1), b.mean(1); va, vb = a.var(1, ddof=1), b.var(1, ddof=1)
    se = np.sqrt(va / len(g1) + vb / len(g2)) + 1e-12
    return (ma - mb), (ma - mb) / se


def study(path, n_perm=200, top_genes=None, seed=1):   # 2026-11-27: top_genes default None = EVERY probe (the fixed 2000-most-variable cut is removed)
    with open(path, errors="replace") as fh: head = fh.read(2000)
    ids, samples, X, meta, cat = parse_geo_matrix(path) if head.count("!Series_") or path.endswith("series_matrix.txt") else parse_plain_matrix(path)
    G, N = X.shape
    out = {"file": os.path.basename(path), "genes_or_probes": G, "samples": N, "missing_fraction": round(float(np.isnan(X).mean()), 5), "metadata_variables": list(cat.keys())}
    # 2026-11-27: missing values were FILLED with the matrix-wide median (invented values entering PCA, correlations and t-tests). Now the
    # multivariate analyses use the probes measured in EVERY sample; the excluded probes are COUNTED and listed, never filled.
    complete = ~np.isnan(X).any(axis=1)
    out["probes_with_missing_values_excluded"] = int((~complete).sum())
    out["probes_with_missing_values"] = [ids[i] for i in np.where(~complete)[0]]
    X = X[complete]; ids = [ids[i] for i in np.where(complete)[0]]; G = X.shape[0]
    if G == 0: raise ValueError("no probe is measured in every sample: nothing can be analysed without inventing values (reported, not filled)")
    p99 = float(np.percentile(X, 99)); mn = float(X.min())
    linear = (p99 > 100 and mn >= 0)
    out["scale"] = {"detected": "linear intensities/counts" if linear else "already log-like", "min": round(mn, 3), "p99": round(p99, 2), "analysed_as": "log2(x+1)" if linear else "as given"}
    L = np.log2(X + 1) if linear else X
    med = np.median(L, 0); q1, q3 = np.percentile(L, 25, 0), np.percentile(L, 75, 0)
    pooled_iqr = float(np.percentile(L, 75) - np.percentile(L, 25))
    srt = np.sort(L, axis=0); ident = bool(np.allclose(srt, srt[:, [0]], atol=1e-6))
    out["per_sample"] = {"median_range": [round(float(med.min()), 3), round(float(med.max()), 3)], "median_spread_over_pooled_iqr": round(float((med.max() - med.min()) / pooled_iqr), 3) if pooled_iqr else None,
                         "iqr_range": [round(float((q3 - q1).min()), 3), round(float((q3 - q1).max()), 3)], "already_quantile_normalised": ident}
    if linear: out["per_sample"]["total_signal_cv"] = round(float(X.sum(0).std() / X.sum(0).mean()), 4)
    out["per_sample"]["zero_fraction_mean"] = round(float((X == 0).mean()), 4)
    # sample correlation + outliers
    sel = np.argsort(L.var(1))[::-1][:G if top_genes is None else min(top_genes, G)]
    Z = L[sel] - L[sel].mean(1, keepdims=True)
    R = np.corrcoef(L[sel].T); mc = (R.sum(1) - 1) / (N - 1)
    mad = np.median(np.abs(mc - np.median(mc))) * 1.4826 + 1e-12; z = (mc - np.median(mc)) / mad
    out["outlier_arrays"] = [{"sample": samples[i], "mean_correlation": round(float(mc[i]), 4), "robust_z": round(float(z[i]), 2)} for i in np.where(z < -3)[0]]
    # PCA
    U, S, Vt = np.linalg.svd(Z, full_matrices=False); var = S ** 2 / (S ** 2).sum(); pcs = Vt[:5].T * S[:5]
    out["pca"] = {"variable_genes_used": len(sel), "variance_explained_first5": [round(float(v), 4) for v in var[:5]]}
    variables = {k: as_variable(v) for k, v in cat.items()}
    assoc = []
    for k, (kind, vals) in variables.items():
        row = {"variable": k, "kind": kind}
        if kind == "numeric":
            row["r2_per_pc"] = [round(float(np.corrcoef(pcs[:, j], vals)[0, 1] ** 2), 3) if vals.std() > 0 else 0.0 for j in range(pcs.shape[1])]
        else:
            if len(set(vals)) < 2 or len(set(vals)) > N // 2: continue
            row["eta2_per_pc"] = [round(eta_squared(pcs[:, j], vals), 3) for j in range(pcs.shape[1])]
        assoc.append(row)
    out["pca"]["association_with_metadata"] = assoc
    # clustering purity
    D = (1 - R).tolist(); _, tree = upgma(D)
    pur = {}
    for k, (kind, vals) in variables.items():
        if kind != "categorical" or len(set(vals)) < 2 or len(set(vals)) > N // 2: continue
        parts = cut_into(tree, len(set(vals)))
        pur[k] = round(float(sum(max(sum(1 for i in p if vals[i] == g) for g in set(vals)) for p in parts) / N), 3)
    out["clustering_purity_by_variable"] = pur
    cats = {k: list(v[1]) for k, v in variables.items() if v[0] == "categorical" and 1 < len(set(v[1])) <= N // 2}
    out["confounding_cramers_v"] = {f"{a} x {b}": round(cramers_v(cats[a], cats[b]), 3) for a in cats for b in cats if a < b}
    # differential expression for the group variable
    gvar = "group" if "group" in cats else (list(cats)[0] if cats else None)
    if gvar:
        vals = np.array(cats[gvar]); levels = sorted(set(vals), key=lambda x: -list(vals).count(x))
        ctrl = next((l for l in levels if re.search(r"control|ctrl|normal|healthy|wt", l, re.I)), None)
        if ctrl: g1 = [i for i, v in enumerate(vals) if v == ctrl]; g2 = [i for i, v in enumerate(vals) if v != ctrl]; desc = f"{ctrl} (n={len(g1)}) vs all other levels (n={len(g2)})"
        else: g1 = [i for i, v in enumerate(vals) if v == levels[0]]; g2 = [i for i, v in enumerate(vals) if v == levels[1]]; desc = f"{levels[0]} (n={len(g1)}) vs {levels[1]} (n={len(g2)})"
        diff, t = welch_t(L, g1, g2)
        rng = random.Random(seed); idx = g1 + g2; res = {}
        for thr in (3.0, 4.0, 5.0):
            obs = int((np.abs(t) > thr).sum()); perms = []
            for _ in range(n_perm):
                sh = idx[:]; rng.shuffle(sh); _, tp = welch_t(L, sh[:len(g1)], sh[len(g1):]); perms.append(int((np.abs(tp) > thr).sum()))
            res[f"|t|>{thr:g}"] = {"observed": obs, "permuted_mean": round(float(np.mean(perms)), 2), "permuted_sd": round(float(np.std(perms)), 2), "empirical_fdr_estimate": round(float(min(1.0, np.mean(perms) / obs)), 3) if obs else None}
        top = [i for i in np.argsort(-np.abs(t)) if abs(t[i]) > 3.0]   # 2026-11-26: EVERY gene past the lowest threshold whose permutation FDR is reported (|t| > 3), ranked — the fixed top-10 cut is removed
        out["differential_expression"] = {"variable": gvar, "comparison": desc, "permutations": n_perm, "by_threshold": res, "top_genes_rule": "every gene with |Welch t| > 3 (see by_threshold for its permutation FDR estimate), ranked by |t|", "top_genes": [{"id": ids[i], "log2_difference": round(float(diff[i]), 3), "welch_t": round(float(t[i]), 2)} for i in top],
                                          "note": "log2 difference = mean(first group) - mean(second group); no analytic p-values: the label-permutation counts are the null"}
    out["not_computed"] = ["raw-array RLE/NUSE (needs CEL files)", "DESeq-style count modelling", "batch correction", "pathway/GO enrichment", "multiple-testing procedures beyond the permutation estimate"]
    return out


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
