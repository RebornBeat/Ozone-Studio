#!/usr/bin/env python3
"""STREAMING builder of the aligned speech_corpus manifest (graph input) from an alignment run: reads `alignments.json` (+ its `items_file` JSON-lines when the engine streamed items) ONE ITEM AT A TIME and writes one manifest row per utterance — never holds the corpus.
Row = the source manifest row + `alignment` [{label,start_ms,end_ms,word_index}] (SIL slots between words kept; word_index counts internal SIL slots). Usage: build_aligned_manifest.py <alignments.json> <source_manifest.jsonl> <out.jsonl>"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import align_tokens as AT  # one tokenizer (2026-11-26)
a, man, out = [os.path.expanduser(x) for x in sys.argv[1:4]]
meta = json.load(open(a)); rows = {}
for l in open(man):
    r = json.loads(l); rows[r["id"]] = r
def items():
    if "items_file" in meta:
        with open(os.path.expanduser(meta["items_file"])) as f:
            for l in f: yield json.loads(l)
    else:
        for it in meta["items"]: yield it
# STRESS (2026-11-26): the lexicon stress of every aligned phone, from the run's sidecar (`stress`, parallel to the aligned slots) or —
# for alignments made before that — rebuilt from the run's Lexicon cache (`--lexicon <phones_cache.json>`) with the SAME deterministic slot
# sequence mas_align_run builds (SIL, word phones, SIL between words, SIL). A slot-count mismatch is COUNTED and the item gets no stress
# (never guessed). Labels stay stress-free (consumers compare them to plain vowel sets); stress is its own field.
import re
lex = None
if "--lexicon" in sys.argv: lex = json.load(open(os.path.expanduser(sys.argv[sys.argv.index("--lexicon") + 1])))
def stress_seq(r):
    if r["id"] in meta.get("stress", {}): return meta["stress"][r["id"]]
    if lex is None: return None
    ws = AT.tokens(r.get("text", ""), r.get("language", "en"))
    if any(w not in lex for w in ws): return None
    st = [None]
    for wi, w in enumerate(ws):
        if wi: st.append(None)
        for p in lex[w].split(): d = re.search(r"\d", p); st.append(int(d.group()) if d else None)
    st.append(None); return st
mismatch = 0; no_stress = 0
n = 0
with open(out, "w") as fo:
    for it in items():
        r = rows.get(it["id"])
        if r is None: continue
        wi = 0; al = []; sp = it["spans"]; st = stress_seq(r)
        if st is not None and len(st) != len(sp): mismatch += 1; st = None
        if st is None: no_stress += 1
        for i, s in enumerate(sp):
            if s["phone"] == "SIL":
                if 0 < i < len(sp) - 1: wi += 1
                al.append({"label": "SIL", "start_ms": s["start_ms"], "end_ms": s["end_ms"]})
            else: al.append({"label": s["phone"], "start_ms": s["start_ms"], "end_ms": s["end_ms"], "word_index": wi, **({"stress": st[i]} if st is not None and st[i] is not None else {})})
        # the aligner's OWN word list (mas_align_run: re.findall(r"[a-z']+", text.lower())): `word_index` counts THESE tokens, so every extractor
        # must use them — a whitespace split disagrees whenever a token carries a hyphen / digit / punctuation (2026-11-26, index-semantics bug)
        aligned_words = AT.tokens(r.get("text", ""), r.get("language", "en"))
        fo.write(json.dumps(dict(r, alignment=al, aligned_words=aligned_words, word_tokenizer=AT.rule(r.get("language", "en")), aligner="own flat-start EM, tied sub-states, SIL slot between words")) + "\n"); n += 1
print(n, "aligned rows written ->", out, f"| without stress: {no_stress} (slot-count mismatch: {mismatch}; pass --lexicon <phones_cache.json> for runs made before 2026-11-26)")
