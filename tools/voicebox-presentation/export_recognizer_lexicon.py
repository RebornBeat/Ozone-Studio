#!/usr/bin/env python3
"""A1/A2 (written 2026-11-25, EDITED — not run): export the LEXICON as the recogniser's pronunciation dictionary {word: [[phones], …]} — EVERY alternate pronunciation
kept (the Lexicon preserves alternates since 2026-11-25), through the host's Lexicon tool (`lexicon_phones`, token held by the tool server — no side door). The word list
= every word type of the LM (build_graph_lm.py output) so the recogniser's vocabulary is exactly the graph's vocabulary; words the Lexicon does not know are written to
`<out>.gaps.json` (the recogniser's vocabulary gap — reported, never letter-to-sound). Stress digits are stripped to match the aligner's phone set (stated).
Usage: export_recognizer_lexicon.py <lm.json> <out_lexicon.json> [--language en]"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
def main(a):
    lm = json.load(open(a[0])); out = a[1]; lang = a[a.index("--language") + 1] if "--language" in a else "en"
    words = sorted(w for w in lm["unigram"] if w not in ("<s>", "</s>")); lex, gaps = {}, []
    for k in range(0, len(words), 1500):
        o = call("lexicon_phones", {"language": lang, "words": words[k:k + 1500]})
        for w in words[k:k + 1500]:
            prons = ([o["phones"][w]] if w in o.get("phones", {}) else []) + list((o.get("variants") or {}).get(w, []))   # primary first, then every alternate
            if not prons: gaps.append(w); continue
            lex[w] = [[re.sub(r"\d", "", p) for p in (pr.split() if isinstance(pr, str) else pr)] for pr in prons]
    json.dump(lex, open(out, "w")); json.dump({"missing_from_lexicon": gaps, "n": len(gaps)}, open(out + ".gaps.json", "w"))
    print(len(lex), "words exported,", sum(len(v) for v in lex.values()), "pronunciations;", len(gaps), "gap words")
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
