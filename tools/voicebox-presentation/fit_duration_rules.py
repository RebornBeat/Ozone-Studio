#!/usr/bin/env python3
"""Fit the V1 duration-rule ratios FROM THE GRAPH (aligned speech_corpus shards written by graph-mcp from the own aligner's output on real human speech; no sampling, every aligned recording).
Per phone token: ratio = observed ms / median ms of that phone over ALL tokens (the inherent proxy). A rule's fitted value = median ratio of the tokens in its context (n and a p25..p75 band kept).
Stress comes from the Lexicon phones (stress digits; the i-th phone of a word's graph nodes ↔ the i-th phone of its Lexicon entry — real CMUdict data only, no letter-to-sound).
Usage: fit_duration_rules.py <phones_cache.json> <out.json> <graph_container_id> [...]"""
import json, os, sys, statistics as st, collections
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
VOW = set("IY IH EH AE AA AO UH UW AH ER EY AY AW OW OY".split()); VCD = set("B D G V Z ZH JH DH".split()); VCL = set("P T K F S SH CH TH HH".split())
cache = json.load(open(sys.argv[1])); out = sys.argv[2]; ids = sys.argv[3:]
EXCL = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()   # declared held-out speakers are never fitted on (W9)
class Tok:
    __slots__ = ("ph", "ms", "stress", "word_initial", "word_final", "nxt", "prv", "pause_after", "r")
    def __init__(self, ph, ms, stress, word_initial, word_final, nxt, prv, pause_after): self.ph, self.ms, self.stress, self.word_initial, self.word_final, self.nxt, self.prv, self.pause_after, self.r = ph, ms, stress, word_initial, word_final, nxt, prv, pause_after, None
tok = []   # one slotted Tok per aligned phone token (all of them; no sampling)
for gid in ids:
    g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
    rec_phones = collections.defaultdict(list); rec_words = {}
    for e in g["edges"]:
        if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Recording":
            c = N[e["to_node"]]
            if c["node_type"] == "Phone": rec_phones[e["from_node"]].append(c)
            elif c["node_type"] == "Word": rec_words.setdefault(e["from_node"], {})[c["properties"]["index"]] = c["name"]
    for rid, ps in rec_phones.items():
        ps.sort(key=lambda n: n["properties"]["index"]); words = rec_words.get(rid, {})
        byword = collections.defaultdict(list)
        for p in ps:
            wi = p["properties"].get("word_index") if "word_index" in p["properties"] else None
        # word membership comes from the Word-Contains-Phone edges
        pw = {}
        for e in g["edges"]: pass
        break
    # (edges scanned once per graph below)
    wp = collections.defaultdict(list)
    for e in g["edges"]:
        if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Word" and N[e["to_node"]]["node_type"] == "Phone": wp[e["from_node"]].append(N[e["to_node"]])
    phone_word = {}
    for w, plist in wp.items():
        plist.sort(key=lambda n: n["properties"]["index"]); lex = cache.get(N[w]["name"].strip(".,;:!?\"'()-").lower(), "").split() if N[w]["name"] else []
        for i, p in enumerate(plist): phone_word[p["node_id"]] = (w, i, len(plist), lex[i] if len(lex) == len(plist) else None)
    rid_spk = {e["to_node"]: N[e["from_node"]]["name"] for e in g["edges"] if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Speaker"}
    for rid, ps in rec_phones.items():
        ps.sort(key=lambda n: n["properties"]["index"])
        if rid_spk.get(rid) in EXCL: continue
        for k, p in enumerate(ps):
            if p["name"] == "SIL": continue
            nxt = ps[k + 1] if k + 1 < len(ps) else None; prv = ps[k - 1] if k else None
            w = phone_word.get(p["node_id"]); lexp = w[3] if w else None
            stress = int(lexp[-1]) if lexp and lexp[-1].isdigit() else None
            pause_after = nxt is None or (nxt["name"] == "SIL" and nxt["properties"]["duration_ms"] >= 100)
            nxt_ph = None if (nxt is None or nxt["name"] == "SIL") else nxt["name"]; prv_ph = None if (prv is None or prv["name"] == "SIL") else prv["name"]
            tok.append(Tok(p["name"], p["properties"]["duration_ms"], stress, bool(w and w[1] == 0), bool(w and w[1] == w[2] - 1), nxt_ph, prv_ph, pause_after))
med = {}; by = collections.defaultdict(list)
for t in tok: by[t.ph].append(t.ms)
med = {p: st.median(v) for p, v in by.items()}
for t in tok: t.r = t.ms / med[t.ph]
def fit(sel):
    r = sorted(t.r for t in sel)
    return {"n": len(r), "median_ratio": round(st.median(r), 3), "p25": round(r[len(r) // 4], 3), "p75": round(r[3 * len(r) // 4], 3)} if len(r) >= 30 else {"n": len(r), "median_ratio": None}
V = [t for t in tok if t.ph in VOW]; C = [t for t in tok if t.ph not in VOW]
rules = {
 "stress_primary": fit([t for t in V if t.stress == 1]), "stress_secondary": fit([t for t in V if t.stress == 2]), "unstressed": fit([t for t in V if t.stress == 0]),
 "before_voiced_obstruent": fit([t for t in V if t.nxt in VCD]), "before_voiceless_obstruent": fit([t for t in V if t.nxt in VCL]),
 "phrase_final_vowel": fit([t for t in V if t.pause_after]), "vowel_word_final_not_phrase_final": fit([t for t in V if t.word_final and not t.pause_after]),
 "cluster_consonant": fit([t for t in C if (t.prv and t.prv not in VOW) or (t.nxt and t.nxt not in VOW)]), "word_initial_consonant": fit([t for t in C if t.word_initial]),
 "phrase_final_coda": fit([t for t in C if t.pause_after]),
}
json.dump({"tokens": len(tok), "containers": ids, "phone_median_ms": {p: {"median_ms": med[p], "n": len(by[p])} for p in sorted(med)}, "rules": rules, "method": "median ratio to the phone's own median over all tokens; real human speech aligned by the own aligner; Lexicon stress"}, open(out, "w"), indent=1)
print(tokens := len(tok), "tokens"); [print(f"{k:36s} {v}") for k, v in rules.items()]
