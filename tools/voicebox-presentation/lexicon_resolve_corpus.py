#!/usr/bin/env python3
"""Y8 (written 2026-11-25, EDITED — not run): Lexicon pronunciations for EVERY word of a corpus manifest through the host Lexicon (tool `lexicon_phones`), cached per corpus: `<out_dir>/phones_cache.json` (word → phones WITH stress, real entries only) and `<out_dir>/lexicon_gap_words.json`
(words with no real entry + the utterances excluded because of them; the host captures each unknown word natively in `zsei_data/lexicon/<lang>/captures.jsonl`). Never letter-to-sound. Merges into an existing cache (so corpora share one cache). Batches of 1,500 words (one review each).
Usage: lexicon_resolve_corpus.py <manifest.jsonl> <out_dir> [language=en]"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
man, out = os.path.expanduser(sys.argv[1]), os.path.expanduser(sys.argv[2]); lang = sys.argv[3] if len(sys.argv) > 3 else "en"
os.makedirs(out, exist_ok=True); cp = f"{out}/phones_cache.json"; cache = json.load(open(cp)) if os.path.exists(cp) else {}
rows = [json.loads(l) for l in open(man) if l.strip()]
words = sorted({w for r in rows for w in re.findall(r"[a-z']+", r["text"].lower())}); todo = [w for w in words if w not in cache]
miss = set()
for k in range(0, len(todo), 1500):
    o = call("lexicon_phones", {"language": lang, "words": todo[k:k + 1500]}); cache.update(o["phones"]); miss.update(o["missing"]); json.dump(cache, open(cp, "w"))
gap_utts = [r["id"] for r in rows if any(w not in cache for w in re.findall(r"[a-z']+", r["text"].lower()))]
gp = f"{out}/lexicon_gap_words.json"; g = json.load(open(gp)) if os.path.exists(gp) else {"words": {}, "utterances_excluded": []}
for r in rows:
    for w in re.findall(r"[a-z']+", r["text"].lower()):
        if w not in cache: g["words"][w] = g["words"].get(w, 0) + 1
g["utterances_excluded"] = sorted(set(g["utterances_excluded"]) | set(gap_utts))
g["note"] = "words with no real Lexicon entry; their utterances are NOT in training. Close with REAL pronunciation data, never letter-to-sound."; json.dump(g, open(gp, "w"))
print(f"{len(words)} distinct words; {len(todo)} newly resolved; {len(miss)} without a real entry; {len(gap_utts)} of {len(rows)} utterances excluded (gap)")
