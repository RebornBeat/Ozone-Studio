#!/usr/bin/env python3
"""W8 (written 2026-11-24, EDITED — not run): which gap words now have REAL Lexicon entries, and which excluded utterances can join training. Reads <align_dir>/lexicon_gap_words.json (words with no real entry + the
utterances excluded for them), asks the host Lexicon (tool lexicon_phones → /lexicon/resolve; unknown words are captured natively again, nothing is guessed) and writes <align_dir>/lexicon_gap_status.json:
{resolved_words, still_missing, eligible_utterances (all words now resolved), still_excluded}. Never letter-to-sound. Usage: lexicon_gap_status.py <align_dir> [language=en]"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
d = sys.argv[1]; lang = sys.argv[2] if len(sys.argv) > 2 else "en"
gap = json.load(open(f"{d}/lexicon_gap_words.json")); words = sorted(gap["words"])
resolved, missing = {}, []
for k in range(0, len(words), 1500):
    o = call("lexicon_phones", {"language": lang, "words": words[k:k + 1500]}); resolved.update(o["phones"]); missing += o["missing"]
man = {json.loads(l)["id"]: json.loads(l) for l in open(os.path.join(d, "..", "human_manifest.jsonl"))}
eligible, excluded = [], []
for uid in gap["utterances_excluded"]:
    ws = re.findall(r"[a-z']+", man[uid]["text"].lower()) if uid in man else []
    (eligible if ws and all(w in resolved or w not in gap["words"] for w in ws) else excluded).append(uid)
json.dump({"resolved_words": resolved, "still_missing": missing, "eligible_utterances": eligible, "still_excluded": excluded}, open(f"{d}/lexicon_gap_status.json", "w"))
print(len(resolved), "gap words now resolved;", len(missing), "still missing;", len(eligible), "utterances eligible to join training;", len(excluded), "still excluded")
