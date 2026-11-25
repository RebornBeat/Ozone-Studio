#!/usr/bin/env python3
"""J6 (written 2026-11-25, EDITED — not run): make sure the WORDS an EEG graph refers to are materialised Lexemes before the extractor reads the ledger. Resolves the words through the host Lexicon (tool `lexicon_phones`; a real entry materialises the Lexeme container and records a hit; an unknown word is captured natively as a gap — never guessed) and prints which words now have containers.
Default words: the KaraOne word prompts and the Sentdex INTENT labels. `none` is resolved only as a NAME (state label, not a content word). Usage: link_prompt_words.py [word …]"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
words = sys.argv[1:] or ["pat", "pot", "knew", "gnaw", "left", "right", "none"]
o = call("lexicon_phones", {"language": "en", "words": words}); led = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "lexicon", "en", "materialized.json")))
print(json.dumps({"resolved": {w: led.get(w) for w in words if w in o["phones"]}, "missing": o["missing"], "note": "container ids come from the Lexicon's materialised ledger"}, indent=1))
