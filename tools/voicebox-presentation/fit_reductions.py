#!/usr/bin/env python3
"""X12 (written 2026-11-25, EDITED — not run): measured REDUCTION of function words from the aligned graph. The word class comes from the Lexicon itself (tool `lexicon_phones` now returns `classes`; no static word list). For every aligned vowel token
the duration ratio to the median of the SAME phone in CONTENT words is computed; fitted: `function_word_vowel_ratio` (median over function-word vowels) and, for the vowel nuclei, the formant CENTRALISATION (mean of |F1 − centre F1|, |F2 − centre F2| for function-word tokens vs content-word tokens of the same
vowel; centre = the median of the schwa token formants) — reported as `function_word_formant_shift` (ratio < 1 = pulled toward the centre). Output `{"reductions": {"function_word_vowel_ratio", "function_word_formant_shift", "n_tokens"}}`; the engine's R_FUNCTION_WORD constant is replaced by this
through the duration rules file (`rules.function_word` median_ratio). Usage: fit_reductions.py <phones_cache.json> <out.json> <graph_container_id> [...]"""
import collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
from host_call import call
MIN_N = 30
def main(a):
    install = "--install" in a; a = [x for x in a if x != "--install"]   # K6: --install copies the result to <zsei_data>/voice/reductions.json, which the engine reads (OZONE_AVB_OFF=reduce switches it off)
    cache = json.load(open(a[0])); out = a[1]; ids = a[2:]
    allw = sorted(cache.keys())
    cls = {}
    for k in range(0, len(allw), 1500):
        o = call("lexicon_phones", {"language": "en", "words": allw[k:k + 1500]}); cls.update(o.get("classes", {}))
    # word of each token: the recording graph does not carry it on the token; recompute from the aligned manifest words via the graph word nodes
    import fit_duration_rules_words as W   # helper returning {recording_id: [(word, [token indices])]}
    wordmap = W.word_tokens(ids)
    fn, ct = collections.defaultdict(list), collections.defaultdict(list)
    for r, mm in FA.stream(ids, cache):                    # STREAMING
        ww = wordmap.get(r["id"], {})
        for k, (t, m) in enumerate(zip(r["tokens"], mm)):
            if t["ph"] not in FA.VOW or "f1_hz" not in m: continue
            w = ww.get(k); c = cls.get(w) if w else None
            if c is None: continue
            (fn if c == "function" else ct)[t["ph"]].append((t["end_ms"] - t["start_ms"], m.get("f1_hz"), m.get("f2_hz")))
    ratios = []; shifts = []
    for ph in fn:
        if ph in ct and len(ct[ph]) >= MIN_N and len(fn[ph]) >= 10:
            base = st.median([x[0] for x in ct[ph]]); ratios += [x[0] / base for x in fn[ph]]
            cf = [(x[1], x[2]) for x in ct[ph] if x[1] and x[2]]; ff = [(x[1], x[2]) for x in fn[ph] if x[1] and x[2]]
            if cf and ff:
                c1, c2 = st.median([x[0] for x in cf]), st.median([x[1] for x in cf])
                dc = st.median([abs(x[0] - c1) + abs(x[1] - c2) for x in cf]); df = st.median([abs(x[0] - c1) + abs(x[1] - c2) for x in ff])
                if dc > 0: shifts.append(df / dc)
    res = {"reductions": {"function_word_vowel_ratio": round(st.median(ratios), 3) if len(ratios) >= MIN_N else None, "function_word_formant_shift": round(st.median(shifts), 3) if len(shifts) >= 5 else None, "n_tokens": len(ratios)}}
    json.dump(res, open(out, "w"), indent=1); print(json.dumps(res))
    if install:
        dst = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "voice", "reductions.json"); os.makedirs(os.path.dirname(dst), exist_ok=True); json.dump(res, open(dst, "w"), indent=1); print("installed", os.path.abspath(dst))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
