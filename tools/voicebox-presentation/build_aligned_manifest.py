#!/usr/bin/env python3
"""STREAMING builder of the aligned speech_corpus manifest (graph input) from an alignment run: reads `alignments.json` (+ its `items_file` JSON-lines when the engine streamed items) ONE ITEM AT A TIME and writes one manifest row per utterance — never holds the corpus.
Row = the source manifest row + `alignment` [{label,start_ms,end_ms,word_index}] (SIL slots between words kept; word_index counts internal SIL slots). Usage: build_aligned_manifest.py <alignments.json> <source_manifest.jsonl> <out.jsonl>"""
import json, os, sys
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
n = 0
with open(out, "w") as fo:
    for it in items():
        r = rows.get(it["id"])
        if r is None: continue
        wi = 0; al = []; sp = it["spans"]
        for i, s in enumerate(sp):
            if s["phone"] == "SIL":
                if 0 < i < len(sp) - 1: wi += 1
                al.append({"label": "SIL", "start_ms": s["start_ms"], "end_ms": s["end_ms"]})
            else: al.append({"label": s["phone"], "start_ms": s["start_ms"], "end_ms": s["end_ms"], "word_index": wi})
        fo.write(json.dumps(dict(r, alignment=al, aligner="own flat-start EM, tied sub-states, SIL slot between words")) + "\n"); n += 1
print(n, "aligned rows written ->", out)
