"""Baseline graph (written 2026-11-24, NOT yet run): a corpus_baseline.py aggregate JSON becomes a graph. Nodes: Baseline (root: method, speakers, windows, octave-correction shares) >
Profile (one per language, per language|sex, per corpus: speaker count) > Descriptor (name, n, median, p10, p25, p75, p90, min, max — the measured distribution, absent when not measured) and Corpus (provenance:
name, speakers). Edges: Contains (Baseline > Profile > Descriptor), DerivedFrom (Profile -> Corpus when the profile's speakers come from one corpus), RelatedTo (a language profile -> its sex partitions).
No confidence scores; counts and measured values only. Modality `baseline` (ext .json — pass `modality`)."""
import json, os
from graph_extract import G
def extract(path):
    b = json.load(open(path)); g = G()
    root = g.node("Baseline", os.path.basename(path), f"baseline from {b.get('speakers')} speakers / {b.get('windows')} windows", method=b.get("method"), speakers=b.get("speakers"), windows=b.get("windows"),
                  octave_fixed_share_mean=b.get("octave_fixed_share_mean"), octave_dropped_share_mean=b.get("octave_dropped_share_mean"), not_computed=b.get("not_computed"))
    corp = {c: g.node("Corpus", c, f"corpus {c}", speakers=v.get("speakers")) for c, v in (b.get("by_corpus") or {}).items()}
    for c, n in corp.items(): g.edge(root, n, "Contains")
    def profile(kind, key, v, parent_lang=None):
        p = g.node("Profile", f"{kind}:{key}", f"{kind} profile {key}", kind=kind, key=key, speakers=v.get("speakers"))
        g.edge(root, p, "Contains")
        for d, dv in v.items():
            if d == "speakers" or not isinstance(dv, dict): continue
            n = g.node("Descriptor", d, f"{d} distribution", **dv); g.edge(p, n, "Contains")
        return p
    langs = {k: profile("language", k, v) for k, v in (b.get("by_language") or {}).items()}
    for k, v in (b.get("by_language_sex") or {}).items():
        lang = k.split("|")[0]; p = profile("language_sex", k, v)
        if lang in langs: g.edge(langs[lang], p, "RelatedTo", relation="sex partition")
    for k, v in (b.get("by_corpus") or {}).items():
        p = profile("corpus", k, v); g.edge(p, corp[k], "DerivedFrom")
    # V11 (EDITED 2026-11-24, not run): live-training CATEGORIES (domain/class/profile from the taxonomy) — one Profile per category with its measured distributions and count
    for k, v in (b.get("by_category") or {}).items():
        if k is not None and k != "None": profile("category", k, v)
    return g.out([f"Baseline: {b.get('speakers')} speakers, {len(langs)} language profiles, {len(corp)} corpora."], domain="sound baseline")
