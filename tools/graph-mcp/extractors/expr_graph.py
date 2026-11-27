"""Expression-matrix graph (GEO series matrix or plain matrix): Sample nodes (metadata as properties, `outlier` when the study flags the array), Group nodes per level of the group variable with PartOf edges sample -> group, MetadataVariable nodes,
PrincipalComponent nodes (variance explained) with a CorrelatesWith edge to each metadata variable it tracks (association >= 0.2, the threshold stated in the edge's property — the measured r2/eta2 is the value), SimilarTo edges between each sample and its 3
most correlated samples, and Gene nodes for the 20 strongest differentially-expressed probes (log2 difference + Welch t as properties) with RelatesTo edges to the compared group. Built on tools/craft-mcp/studies/expr.py."""
import os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "craft-mcp"))
from graph_extract import G
from studies import expr as E


def extract(path):
    r = E.study(path, n_perm=20)
    ids, samples, X, meta, cat = E.parse_geo_matrix(path) if path.endswith("series_matrix.txt") else E.parse_plain_matrix(path)
    g = G(); N = len(samples)
    # 2026-11-27: no median fill (invented values) — the sample correlation uses the probes measured in every sample (the study reports the excluded ones)
    X = X[~np.isnan(X).any(axis=1)]
    L = np.log2(X + 1) if r["scale"]["detected"].startswith("linear") else X
    R = np.corrcoef(L.T)   # 2026-11-26: sample–sample correlation over EVERY gene (the top-2000-variance selection was a fixed cut)
    outl = {o["sample"] for o in r["outlier_arrays"]}
    sid = {}
    for i, s in enumerate(samples):
        props = {k: v[i] for k, v in cat.items()}; props["outlier"] = s in outl
        sid[s] = g.node("Sample", s, f"sample {s}" + (" (flagged outlier array)" if s in outl else ""), **props)
    gvar = (r.get("differential_expression") or {}).get("variable")
    gnode = {}
    if gvar:
        for lv in sorted(set(cat[gvar])): gnode[lv] = g.node("Group", f"{gvar}: {lv}", f"{lv} ({cat[gvar].count(lv)} samples)", variable=gvar, level=lv, samples=cat[gvar].count(lv))
        for i, s in enumerate(samples): g.edge(sid[s], gnode[cat[gvar][i]], "PartOf")
    vnode = {k: g.node("MetadataVariable", k, f"metadata variable {k}") for k in cat}
    for i, s in enumerate(samples):
        order = [j for j in np.argsort(-R[i]) if j != i][:3]
        for j in order:
            if i < j or i not in [x for x in np.argsort(-R[j]) if x != j][:3]: g.edge(sid[s], sid[samples[j]], "SimilarTo", kind="top3-correlated")
    for pc, ve in enumerate(r["pca"]["variance_explained_first5"]):
        p = g.node("PrincipalComponent", f"PC{pc + 1}", f"PC{pc + 1}: {ve:.1%} of variance", variance_explained=ve)
        for a in r["pca"]["association_with_metadata"]:
            v = (a.get("r2_per_pc") or a.get("eta2_per_pc"))[pc]
            if v >= 0.2: g.edge(p, vnode[a["variable"]], "CorrelatesWith", association=v, measure="r2" if a["kind"] == "numeric" else "eta2", threshold=0.2)
    de = r.get("differential_expression")
    if de and gvar:
        first = de["comparison"].split(" ")[0]
        for t in de["top_genes"]:   # 2026-11-26: every reported gene (the [:20] cap removed)
            gn = g.node("Gene", t["id"], f"probe {t['id']}: log2 difference {t['log2_difference']}, Welch t {t['welch_t']}", log2_difference=t["log2_difference"], welch_t=t["welch_t"])
            if first in gnode: g.edge(gn, gnode[first], "RelatesTo", kind="differential")
    return g.out([f"Expression {os.path.basename(path)}: {N} samples, {len(ids)} probes ({r.get('probes_with_missing_values_excluded', 0)} with missing values excluded from the multivariate analyses, never filled), {len(outl)} flagged outlier arrays, group variable {gvar}."], samples=N, probes=len(ids), probes_with_missing_values=r.get("probes_with_missing_values"), outliers=sorted(outl))
