#!/usr/bin/env python3
"""Same-word cross-speaker table + HEARD-VARIANT candidates — FROM THE GRAPH (rewritten 2026-11-26; EDITED, not run).
WHY REWRITTEN: the previous version read the rows of `align_phones.py` (Whisper word timestamps + a proportional split of each word among its
phones + Python LPC) — an aligner superseded by the native graph-based aligner (shared/align.rs via mas_align_run.py) and a measurement
superseded by the engine's native `Measure`. Its candidate rule also used FIXED constants (duration < 55 % of median, F1/F2 within 150/350 Hz
of 500/1500 Hz, share >= 60 %). The previous body is in git (`git show 8d80b76:tools/voicebox-presentation/word_table.py`).
NOW: input = aligned speech_corpus graph containers (the same files fit_phone_acoustics.py reads; Word —Contains→ Phone, Lexicon stress per
phone), measured by the native engine through fit_phone_acoustics.measure (spec-versioned cache). Every token of every recording; held-out /
reference recordings excluded (same rules as the fitters).
  * table: per word heard in >= MIN_SPK speakers — speakers, occurrences, per phone position: label, stress, duration p10/p50/p90, and for
    vowels F1/F2/F3 medians;
  * HEARD-VARIANT candidate (DATA-DERIVED, no fixed constants): the schwa centre = median (F1, F2) of the measured unstressed AH tokens of the
    corpus; a token of a canonical NON-AH vowel is "schwa-like" when its (F1, F2) is nearer that centre than its own vowel's corpus median
    (same phone, same stress) AND it is shorter than that vowel's median duration. A word position is NOMINATED when more than half of its
    tokens are schwa-like and they come from >= MIN_SPK speakers (majority = a nomination rule only).
Candidates are PROPOSALS: they go through the strength-N confirmation (call site lexeme_pronunciation) before the lexicon_candidates tool
applies them — unchanged. Output: <out>_words.json, <out>_candidates.jsonl ({language, word, phones, notation:"arpabet", evidence}).
Usage: word_table.py <phones_cache.json> <out_prefix> <graph_container_id> [...] [--min-spk 5] [--lang en]"""
import collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA

V = {"IY", "IH", "EH", "AE", "AA", "AO", "UH", "UW", "AH", "ER", "EY", "AY", "AW", "OW", "OY"}

def word_recordings(ids, cache):
    """-> recordings {id, audio_path, speaker, tokens:[{ph, start_ms, end_ms, ms, stress, word_occ}]}, word occurrences {occ: (word, speaker)}"""
    EXCL = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()
    occs = {}
    for gid in ids:
        g = json.load(open(f"{FA.GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
        rec_ph = collections.defaultdict(list); word_ph = collections.defaultdict(list); spk = {}
        for e in g["edges"]:
            if e["edge_type"] != "Contains": continue
            a, b = N[e["from_node"]], N[e["to_node"]]
            if a["node_type"] == "Recording" and b["node_type"] == "Phone": rec_ph[e["from_node"]].append(b)
            elif a["node_type"] == "Word" and b["node_type"] == "Phone": word_ph[e["from_node"]].append(b)
            elif a["node_type"] == "Speaker" and b["node_type"] == "Recording": spk[e["to_node"]] = a["name"]
        occ_of, stress_of = {}, {}
        for w, pl in word_ph.items():
            pl.sort(key=lambda n: n["properties"]["index"]); name = (N[w]["name"] or "").lower()
            lex = cache.get(name, "").split()
            for k, p in enumerate(pl):
                occ_of[p["node_id"]] = (f"{gid}:{w}", k)
                s_ = p["properties"].get("stress")
                if s_ is None and len(lex) == len(pl): s_ = int(lex[k][-1]) if lex[k][-1].isdigit() else None
                stress_of[p["node_id"]] = s_
            occs[f"{gid}:{w}"] = {"word": name, "rec": None}
        for rid, pl in rec_ph.items():
            if spk.get(rid) in EXCL or N[rid]["properties"].get("split") in ("heldout", "reference"): continue
            pl.sort(key=lambda n: n["properties"]["index"]); r = N[rid]["properties"]
            toks = []
            for p in pl:
                if p["name"] == "SIL": continue
                o = occ_of.get(p["node_id"])
                toks.append({"ph": p["name"], "start_ms": p["properties"]["start_ms"], "end_ms": p["properties"]["end_ms"], "ms": p["properties"]["duration_ms"], "stress": stress_of.get(p["node_id"]), "occ": o})
                if o: occs[o[0]]["speaker"] = spk.get(rid, "unknown")
            yield {"id": N[rid]["name"], "audio_path": r["audio_path"], "speaker": spk.get(rid, "unknown"), "tokens": toks}
    word_recordings.occs = occs

def main(a):
    cache_p, out, ids = a[1], a[2], [x for x in a[3:] if x.isdigit()]
    min_spk = int(a[a.index("--min-spk") + 1]) if "--min-spk" in a else 5; lang = a[a.index("--lang") + 1] if "--lang" in a else "en"
    cache = json.load(open(cache_p))
    recs = list(word_recordings(ids, cache)); occs = word_recordings.occs
    meas = FA.measure(recs)
    by_occ = collections.defaultdict(list)                     # occ -> [(pos, token+measure)]
    by_phone = collections.defaultdict(list)                   # (ph, stress) -> tokens (corpus-wide)
    for r in recs:
        spans = meas.get(r["id"]) or []
        for t, m in zip(r["tokens"], spans):
            row = {**t, "f1": m.get("f1_hz"), "f2": m.get("f2_hz"), "f3": m.get("f3_hz"), "speaker": r["speaker"]}
            by_phone[(t["ph"], t["stress"])].append(row)
            if t["occ"]: by_occ[t["occ"][0]].append((t["occ"][1], row))
    schwa = [x for x in by_phone.get(("AH", 0), []) if x["f1"] and x["f2"]]
    centre = (st.median(x["f1"] for x in schwa), st.median(x["f2"] for x in schwa)) if schwa else None
    vmed = {k: (st.median(x["f1"] for x in v if x["f1"]), st.median(x["f2"] for x in v if x["f2"]), st.median(x["ms"] for x in v))
            for k, v in by_phone.items() if k[0] in V and any(x["f1"] for x in v) and any(x["f2"] for x in v)}
    words = collections.defaultdict(lambda: collections.defaultdict(list))   # word -> pos -> rows
    spk_of = collections.defaultdict(set)
    for o, rows in by_occ.items():
        w = occs[o]["word"]
        for pos, row in rows: words[w][pos].append(row); spk_of[w].add(row["speaker"])
    table, cands = {}, []
    for w, posd in words.items():
        if len(spk_of[w]) < min_spk: continue
        ent = {"speakers": len(spk_of[w]), "phones": []}
        canon = cache.get(w, "").split()
        for pos in sorted(posd):
            rows = posd[pos]; ms = sorted(x["ms"] for x in rows)
            q = lambda p: ms[int(p * (len(ms) - 1))]
            labels = collections.Counter((x["ph"], x["stress"]) for x in rows)
            (ph, sx), _ = labels.most_common(1)[0]
            e = {"position": pos, "phone": ph, "stress": sx, "labels": {f"{a}{'' if b is None else b}": n for (a, b), n in labels.items()}, "n": len(rows), "ms_p10": q(.1), "ms_p50": q(.5), "ms_p90": q(.9)}
            if ph in V:
                for k in ("f1", "f2", "f3"):
                    vs = [x[k] for x in rows if x[k]]
                    if vs: e[k + "_median"] = round(st.median(vs), 0)
                ref = vmed.get((ph, sx))
                if centre and ref and ph != "AH":
                    def schwa_like(x):
                        if not (x["f1"] and x["f2"]): return False
                        dc = ((x["f1"] - centre[0]) ** 2 + (x["f2"] - centre[1]) ** 2) ** .5; dv = ((x["f1"] - ref[0]) ** 2 + (x["f2"] - ref[1]) ** 2) ** .5
                        return dc < dv and x["ms"] < ref[2]
                    red = [x for x in rows if schwa_like(x)]; share = len(red) / len(rows); e["schwa_like_share"] = round(share, 3)
                    if share > 0.5 and len({x["speaker"] for x in red}) >= min_spk and len(canon) > pos:
                        ph2 = list(canon); ph2[pos] = "AH0"
                        cands.append({"language": lang, "word": w, "phones": " ".join(ph2), "notation": "arpabet",
                                      "evidence": {"speakers": len({x["speaker"] for x in red}), "occurrences": len(red), "share": round(share, 3), "position": pos,
                                                   "schwa_centre_hz": [round(centre[0]), round(centre[1])], "vowel_median_hz": [round(ref[0]), round(ref[1])], "vowel_median_ms": round(ref[2], 1),
                                                   "rule": "majority of tokens nearer the measured schwa centre than the vowel's own median AND shorter than its median duration"}})
            ent["phones"].append(e)
        table[w] = ent
    json.dump({"min_speakers": min_spk, "words": len(table), "schwa_centre_hz": centre, "source": "graph:" + ",".join(ids), "measure": f"native Measure ({FA.SPEC})", "table": table}, open(out + "_words.json", "w"), indent=1)
    with open(out + "_candidates.jsonl", "w") as f:
        for c in cands: f.write(json.dumps(c) + "\n")
    print({"words_with_enough_speakers": len(table), "variant_candidates": len(cands), "schwa_centre_hz": centre})

if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 4 else print(__doc__)
