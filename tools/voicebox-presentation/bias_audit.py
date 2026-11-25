#!/usr/bin/env python3
"""BIAS + PROVENANCE AUDIT (written 2026-11-25; operator: "everything around the graph data, lexicon, phones, transitions — review all; retrain on real data; ensure no bias"). READ-ONLY. Reports, with counts (no scores):
 1. DATA COMPOSITION per corpus and overall: recordings, speakers, hours-proxy (recordings), sex balance, recordings per speaker (min/median/max, Gini), speakers with < N recordings; train vs held-out split sizes.
 2. LEXICON: per-language entry counts and SOURCE of every entry (dictionary vs learned vs captured-gap), coverage of each corpus' words, gap rate per corpus, share of gap TOKENS by word type (capitalised proper nouns can't be told from the lower-cased transcript: reported as rare/unseen words), dialect note (CMUdict = General American).
 3. PHONES: token counts per phone in the aligned graphs (all/stressed/unstressed), phones under the fit threshold (MIN_N), sex balance PER PHONE (a phone fitted from one sex only is a biased cell).
 4. TRANSITIONS: context-cell counts (vowel × neighbour place) per sex, cells under threshold, cells present for only one sex.
 5. EVALUATION: held-out speakers: count, sex balance, recordings; whether any held-out speaker leaked into a training container list.
Usage: bias_audit.py <out.json> <sexmap.json> <aligned_graph_ids,comma> [heldout_speakers.json]"""
import collections, glob, json, os, statistics as st, sys
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.join(HERE, "..", ".."); GR = os.path.join(ROOT, "zsei_data", "graphs"); MIN_N = 30
VOW = set("IY IH EH AE AA AO UH UW AH ER EY AY AW OW OY".split())
PLACE = {**{p: "labial" for p in "P B M F V W".split()}, **{p: "alveolar" for p in "T D N S Z L R TH DH".split()}, **{p: "palatal" for p in "SH ZH CH JH Y".split()}, **{p: "velar" for p in "K G NG".split()}, "HH": "glottal"}
def gini(v):
    v = sorted(v); n = len(v); s = sum(v)
    return round((2 * sum((i + 1) * x for i, x in enumerate(v)) / (n * s) - (n + 1) / n), 3) if n and s else None
def main(a):
    out, sexp, ids = os.path.expanduser(a[0]), json.load(open(os.path.expanduser(a[1]))), a[2].split(",")
    held = set(json.load(open(os.path.expanduser(a[3])))) if len(a) > 3 else set(); rep = {}
    # 1 composition from the manifests on disk (every corpus)
    comp = {}; allrows = []
    for f in sorted(glob.glob(os.path.expanduser("~/ozone-data/voicebox/manifests/*.jsonl")) + [os.path.expanduser("~/ozone-data/voicebox/align/human_manifest.jsonl")]):
        rows = [json.loads(l) for l in open(f) if l.strip()]; name = os.path.basename(f); per = collections.Counter(r["speaker"] for r in rows); allrows += rows
        sx = collections.Counter(sexp.get(s, "unknown") for s in per)
        comp[name] = {"recordings": len(rows), "speakers": len(per), "speakers_by_sex": dict(sx), "recordings_by_sex": dict(collections.Counter(sexp.get(r["speaker"], "unknown") for r in rows)),
                      "per_speaker": {"min": min(per.values()), "median": st.median(per.values()), "max": max(per.values()), "gini": gini(list(per.values()))}, "speakers_under_20_recordings": sum(1 for v in per.values() if v < 20)}
    rep["composition"] = comp
    tr = [r for r in allrows if r["speaker"] not in held]; ho = [r for r in allrows if r["speaker"] in held]
    rep["train_vs_heldout"] = {"train_recordings": len(tr), "heldout_recordings": len(ho), "heldout_speakers": len(held), "heldout_by_sex": dict(collections.Counter(sexp.get(s, "unknown") for s in held)),
                               "train_by_sex": dict(collections.Counter(sexp.get(r["speaker"], "unknown") for r in tr)), "note": "a held-out set of only a few speakers is a speaker-specific, statistically noisy gate — use whole test corpora (test-clean + test-other)"}
    # 2 lexicon
    lex = {}
    for d in sorted(glob.glob(os.path.join(ROOT, "zsei_data", "lexicon", "*", ""))):
        lg = os.path.basename(d.rstrip("/")); srcs = collections.Counter(); n = 0
        ep = os.path.join(d, "entries.tsv")
        if os.path.exists(ep):
            for l in open(ep, encoding="utf8"):
                p = l.rstrip("\n").split("\t"); n += 1; srcs[p[3] if len(p) > 3 else "?"] += 1
        learned = sum(1 for _ in open(os.path.join(d, "learned.tsv"), encoding="utf8")) if os.path.exists(os.path.join(d, "learned.tsv")) else 0
        caps = collections.Counter(); cp = os.path.join(d, "captures.jsonl")
        if os.path.exists(cp):
            for l in open(cp):
                try: caps[json.loads(l)["word"]] += 1
                except Exception: pass
        lex[lg] = {"entries": n, "sources": dict(srcs), "learned_overlay": learned, "captured_unknown_words": len(caps)}
    rep["lexicon"] = lex
    gap = {}
    for gp in glob.glob(os.path.expanduser("~/ozone-data/voicebox/**/lexicon_gap_words.json"), recursive=True):
        g = json.load(open(gp)); gap[os.path.relpath(gp, os.path.expanduser("~/ozone-data"))] = {"gap_words": len(g.get("words", {})), "gap_tokens": sum(g.get("words", {}).values()), "utterances_excluded": len(g.get("utterances_excluded", []))}
    rep["lexicon_gap_files"] = gap; rep["lexicon_dialect_note"] = "English = CMUdict (General American). British/Australian/Indian English, non-native speakers and names are under-covered: a voice trained on this Lexicon + LibriSpeech is a General-American read-speech voice, and Whisper base.en as the ruler favours that same accent."
    # 3 + 4 phones & transitions from the aligned graphs
    ph = collections.defaultdict(lambda: collections.Counter()); cell = collections.defaultdict(lambda: collections.Counter()); recs_seen = 0; heldout_leak = 0
    for gid in ids:
        g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}; spk = {}; phones = collections.defaultdict(list)
        for e in g["edges"]:
            if e["edge_type"] != "Contains": continue
            A, B = N[e["from_node"]], N[e["to_node"]]
            if A["node_type"] == "Speaker" and B["node_type"] == "Recording": spk[e["to_node"]] = A["name"]
            elif A["node_type"] == "Recording" and B["node_type"] == "Phone": phones[e["from_node"]].append(B)
        for rid, pl in phones.items():
            s = spk.get(rid); recs_seen += 1
            if s in held: heldout_leak += 1
            sx = sexp.get(s, "unknown"); pl.sort(key=lambda n: n["properties"]["index"]); toks = [p["name"] for p in pl]
            for k, p in enumerate(toks):
                if p == "SIL": continue
                ph[p][sx] += 1
                if p in VOW:
                    for side, j in (("L", k - 1), ("R", k + 1)):
                        if 0 <= j < len(toks) and toks[j] != "SIL": cell[f"{p}|{side}:{PLACE.get(toks[j], 'vowel' if toks[j] in VOW else 'other')}"][sx] += 1
    rep["aligned_graph"] = {"recordings": recs_seen, "heldout_recordings_inside_training_containers": heldout_leak}
    rep["phones"] = {"count": len(ph), "under_min_n": sorted(p for p, c in ph.items() if sum(c.values()) < MIN_N), "single_sex_phones": sorted(p for p, c in ph.items() if sum(1 for s in ("male", "female") if c[s] >= MIN_N) < 2),
                     "per_phone": {p: {"total": sum(c.values()), **{k: v for k, v in c.items()}} for p, c in sorted(ph.items())}}
    both = [c for c, v in cell.items() if v["male"] >= MIN_N and v["female"] >= MIN_N]; one = [c for c, v in cell.items() if (v["male"] >= MIN_N) != (v["female"] >= MIN_N)]; thin = [c for c, v in cell.items() if sum(v.values()) < MIN_N]
    rep["transitions"] = {"cells": len(cell), "cells_with_both_sexes_>=MIN_N": len(both), "cells_single_sex_only": len(one), "cells_under_MIN_N_total": len(thin), "examples_single_sex": sorted(one)[:12]}
    json.dump(rep, open(out, "w"), indent=1)
    print("=== composition"); [print(f"  {k}: {v['recordings']} rec, {v['speakers']} spk, sex {v['speakers_by_sex']}, rec/spk min {v['per_speaker']['min']} med {v['per_speaker']['median']} max {v['per_speaker']['max']} gini {v['per_speaker']['gini']}") for k, v in comp.items()]
    print("=== train vs held-out:", json.dumps(rep["train_vs_heldout"])); print("=== lexicon:", json.dumps({k: (v["entries"], list(v["sources"].items())[:2], v["captured_unknown_words"]) for k, v in lex.items()}))
    print("=== gap files:", json.dumps(gap)); print("=== aligned graph:", json.dumps(rep["aligned_graph"])); print("=== phones:", len(ph), "under MIN_N:", rep["phones"]["under_min_n"], "single-sex:", rep["phones"]["single_sex_phones"])
    print("=== transitions:", json.dumps({k: v for k, v in rep["transitions"].items() if k != "examples_single_sex"}), rep["transitions"]["examples_single_sex"][:6])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
