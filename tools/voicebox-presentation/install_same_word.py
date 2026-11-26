#!/usr/bin/env python3
"""L5 SAME-WORD RETRIEVAL → the renderer (written 2026-11-26; EDITED, not run). K5 built the graph-mcp `graph_tokens` tool (every aligned
token of a word across speakers: per (phone, position) count and duration p10/p50/p90 from `/graph/query`); nothing consumed it. This
installs those MEASURED durations for the voice engine: `zsei_data/voice/same_word.json` = {"words": {word: {"<position>": {"<PHONE as labelled, stress digit kept>":
{"p50_ms", "count"}}}}, "source": [...]}. The engine (avb.rs `same_word_ms`) uses a word's measured p50 for a phone ONLY when that exact
phone was measured at that position of that word (any other phone keeps its rule duration); `OZONE_AVB_OFF=sameword` ablates it for the
ladder. Inputs = JSON files saved from `graph_tokens` calls made THROUGH the MCP tool (never scripted with the internal token).
Usage: install_same_word.py OUT_DIR_OR_FILE graph_tokens_output.json [more.json ...]
   (OUT default: $OZONE_ZSEI_DATA_DIR/voice/same_word.json; existing words are merged — a re-install of a word replaces that word)."""
import json, os, sys

if len(sys.argv) < 3: sys.exit(__doc__)
out = sys.argv[1]
if os.path.isdir(out) or out.endswith("/"): out = os.path.join(out, "same_word.json")
data = json.load(open(out)) if os.path.exists(out) else {"words": {}, "source": []}
added = []
for p in sys.argv[2:]:
    j = json.load(open(p)); o = j.get("output", j)
    word = str(o.get("word", "")).strip().lower(); groups = (o.get("result") or {}).get("groups") or []
    if not word or not groups: print(f"skip {p}: no word or no groups (reported, not guessed)"); continue
    entry = {}
    for g in groups:
        key, ag = g.get("key") or [], g.get("aggregates") or []
        if len(key) < 2 or len(ag) < 3: continue
        # the graph label is kept EXACTLY (an ARPAbet stress digit, e.g. AH1 / AH0, stays): stressed and unstressed realisations are different
        # measurements and are never merged (operator 2026-11-26). The engine translates its (symbol, stress) to the same form.
        phone, pos = str(key[0]).strip().upper(), str(int(key[1])) if key[1] is not None else None
        # key = [phone, pos_in_word, stress(, speaker)]: the stress becomes part of the label (AH + 1 -> AH1) so the engine's (symbol, stress)
        # lookup matches it exactly; a phone with no stress recorded keeps its bare label
        if len(key) > 2 and key[2] is not None and not phone[-1:].isdigit(): phone = f"{phone}{int(key[2])}"
        p50 = ag[2].get("value") if isinstance(ag[2], dict) else None; count = ag[0].get("value") if isinstance(ag[0], dict) else None
        if pos is None or not isinstance(p50, (int, float)): continue
        entry.setdefault(pos, {})[phone] = {"p50_ms": round(float(p50), 1), "count": count}
    if entry:
        data["words"][word] = entry; data["source"].append({"file": os.path.abspath(p), "word": word, "graph_ids": o.get("graph_ids")}); added.append(word)
os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True); json.dump(data, open(out, "w"), indent=1)
print(json.dumps({"out": out, "words_installed": added, "total_words": len(data["words"])}))
