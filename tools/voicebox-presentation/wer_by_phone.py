#!/usr/bin/env python3
"""V6 (written 2026-11-24; EDITED, not run): WHERE does the engine's intelligibility break? Input: a results file {"sentences":[{"ref":"…","hyp":"…"}]} (Whisper transcripts of engine renders vs the reference
text; produced by intelligibility_wer.py). Word-level alignment (edit distance) labels each reference word correct / substituted / deleted; each word's phones come from the host Lexicon through the tool route
(`lexicon_phones`; words without an entry are counted as OOV, never guessed). Output ranks, by error rate with counts: phone (symbol), phone class (vowel/stop/fricative/nasal/liquid/glide), word class (function/content/OOV/number),
word length in phones, stress, and position (initial/medial/final). Nothing is smoothed; classes with n < 5 are shown but marked."""
import json, os, re, sys, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
CLS = {"vowel": "IY IH EH AE AA AO UH UW AH ER EY AY AW OW OY".split(), "stop": "P B T D K G".split(), "fricative": "F V TH DH S Z SH ZH HH".split(), "affricate": "CH JH".split(), "nasal": "M N NG".split(), "liquid": "L R".split(), "glide": "W Y".split()}
PC = {p: c for c, ps in CLS.items() for p in ps}
FUNC = set("a an the of to in on at by for with from and or but if is are was were be been am it its he she we they you i me my your his her our their this that these those as not no do does did have has had will would can could should may might".split())
def align_words(ref, hyp):
    n, m = len(ref), len(hyp); d = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1): d[i][0] = i
    for j in range(m + 1): d[0][j] = j
    for i in range(1, n + 1):
        for j in range(1, m + 1): d[i][j] = min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (ref[i - 1] != hyp[j - 1]))
    i, j, lab = n, m, [None] * n
    while i > 0:
        if j > 0 and d[i][j] == d[i - 1][j - 1] + (ref[i - 1] != hyp[j - 1]): lab[i - 1] = "ok" if ref[i - 1] == hyp[j - 1] else "sub"; i -= 1; j -= 1
        elif d[i][j] == d[i - 1][j] + 1: lab[i - 1] = "del"; i -= 1
        else: j -= 1
    return lab
def main(path, out):
    S = json.load(open(path))["sentences"]; tok = lambda t: re.findall(r"[a-z0-9']+", t.lower())
    words = sorted({w for s in S for w in tok(s["ref"])}); ph = {}
    for k in range(0, len(words), 1500): ph.update(call("lexicon_phones", {"language": "en", "words": words[k:k + 1500]})["phones"])
    by = collections.defaultdict(lambda: [0, 0])
    def add(key, bad): by[key][0] += 1; by[key][1] += bad
    for s in S:
        ref, hyp = tok(s["ref"]), tok(s["hyp"]); lab = align_words(ref, hyp)
        for w, l in zip(ref, lab):
            bad = int(l != "ok"); cls = "number" if w.isdigit() else "OOV" if w not in ph else "function" if w in FUNC else "content"; add(("word_class", cls), bad)
            if w not in ph: continue
            ps = [re.sub(r"\d", "", p) for p in ph[w].split()]; st = [int(re.sub(r"\D", "", p) or 0) for p in ph[w].split()]
            add(("length_phones", min(len(ps), 8)), bad)
            for i, (p, z) in enumerate(zip(ps, st)):
                add(("phone", p), bad); add(("phone_class", PC.get(p, "other")), bad); add(("position", "initial" if i == 0 else "final" if i == len(ps) - 1 else "medial"), bad)
                if p in CLS["vowel"]: add(("vowel_stress", z), bad)
    rows = sorted(([k[0], k[1], v[0], v[1], round(v[1] / v[0], 3), v[0] < 5] for k, v in by.items()), key=lambda r: (r[0], -r[4]))
    json.dump({"source": path, "columns": ["dimension", "value", "n_words_containing", "n_wrong", "error_rate", "n_lt_5"], "rows": rows}, open(out, "w"), indent=1)
    for r in rows:
        if r[0] in ("word_class", "phone_class", "position", "length_phones", "vowel_stress"): print(r)
if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2]) if len(sys.argv) >= 3 else print(__doc__)
