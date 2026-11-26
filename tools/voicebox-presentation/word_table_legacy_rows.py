#!/usr/bin/env python3
# LEGACY — FOR TRAINING / COMPARISON ONLY UNTIL THE GRAPH PATH FULLY REPLACES IT (operator 2026-11-26).
# Kept because real data came from this path (~/ozone-data/voicebox/tables_dtw, phone_tables_*.json) and the graph replacement is
# EDITED but not yet built, run or gated. Rules: (1) NOTHING new is built on this file; (2) everything it does is being TRANSFERRED to the
# graph path (word_table.py: graph + native Measure, data-derived schwa centre); (3) it is retired only after the replacement has run on the same data and passed its gate, with the comparison
# recorded. Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Same-word cross-speaker table + heard-variant candidates (written 2026-11-24, NOT yet run). Input: the aligned phone rows from align_phones.py (JSONL rows {voice, speaker, word, phone, stress, ms, f1,f2,f3, rel_db, f0}).
For every word occurring in at least MIN_SPK speakers: per-word distribution across speakers (word duration, F0, per-phone duration and, for vowels, F1/F2/F3), and a HEARD-VARIANT candidate when real speakers
consistently reduce a canonical vowel (stressed or unstressed): a vowel whose duration is under 55 % of its median canonical duration AND whose F1/F2 are within 150/350 Hz of schwa (500/1500) in at least
60 % of the occurrences from >= MIN_SPK speakers becomes a candidate `AH0` in that position. Output: <out>_words.json (the table) and <out>_candidates.jsonl ({language, word, phones, notation:"arpabet", evidence:{speakers, occurrences, share}}).
Candidates are PROPOSALS: they go through the strength-N confirmation (call site lexeme_pronunciation) before the lexicon_candidates tool applies them. Usage: word_table.py <phones_real.jsonl> <cmudict.dict> <out_prefix> [--min-spk 5] [--lang en]"""
import collections, json, os, re, sys
import numpy as np
V = {"IY", "IH", "EH", "AE", "AA", "AO", "UH", "UW", "AH", "ER", "EY", "AY", "AW", "OW", "OY"}
def main(a):
    inp, cmu, out = a[1], a[2], a[3]; min_spk = int(a[a.index("--min-spk") + 1]) if "--min-spk" in a else 5; lang = a[a.index("--lang") + 1] if "--lang" in a else "en"
    d = {}
    for l in open(cmu, encoding="latin-1"):
        if l.startswith(";;;") or " " not in l: continue
        w, ph = l.strip().split(" ", 1)
        if "(" not in w: d[w.lower()] = ph.split()
    occ = collections.defaultdict(lambda: collections.defaultdict(list))   # word -> speaker -> [phone rows in order]
    cur = None
    for line in open(inp):
        r = json.loads(line); occ[r["word"]][r["speaker"]].append(r)
    table, cands = {}, []
    for w, spk in occ.items():
        if len(spk) < min_spk or w not in d: continue
        n_ph = len(d[w]); rows = [r for rs in spk.values() for r in rs]
        per = [rows[i::n_ph] for i in range(n_ph)] if len(rows) % n_ph == 0 else None    # phones were emitted in order per occurrence; only trust words whose rows divide evenly
        if per is None: continue
        ent = {"speakers": len(spk), "occurrences": len(rows) // n_ph, "canonical": d[w], "phones": []}
        for i, ph in enumerate(d[w]):
            p = re.sub(r"\d", "", ph); rs = per[i]; ms = [r["ms"] for r in rs]
            e = {"phone": ph, "ms_median": round(float(np.median(ms)), 1), "ms_p10": round(float(np.percentile(ms, 10)), 1), "ms_p90": round(float(np.percentile(ms, 90)), 1)}
            if p in V:
                for k in ("f1", "f2", "f3"):
                    vs = [r[k] for r in rs if r.get(k)]
                    if vs: e[k + "_median"] = round(float(np.median(vs)), 0)
                red = [r for r in rs if r.get("f1") and r.get("f2") and r["ms"] < 0.55 * np.median(ms) * 1.0 and abs(r["f1"] - 500) < 150 and abs(r["f2"] - 1500) < 350]
                share = len(red) / len(rs); e["schwa_like_share"] = round(share, 3)
                if p != "AH" and share >= 0.6 and len({r["speaker"] for r in red}) >= min_spk:
                    ph2 = list(d[w]); ph2[i] = "AH0"; cands.append({"language": lang, "word": w, "phones": " ".join(ph2), "notation": "arpabet", "evidence": {"speakers": len({r["speaker"] for r in red}), "occurrences": len(red), "share": round(share, 3)}})
            ent["phones"].append(e)
        table[w] = ent
    json.dump({"min_speakers": min_spk, "words": len(table), "table": table}, open(out + "_words.json", "w"), indent=1)
    with open(out + "_candidates.jsonl", "w") as f:
        for c in cands: f.write(json.dumps(c) + "\n")
    print({"words_with_enough_speakers": len(table), "variant_candidates": len(cands)})
if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 4 else print(__doc__)
