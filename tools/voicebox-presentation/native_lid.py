#!/usr/bin/env python3
"""A6 (written 2026-11-25, EDITED — not run): LANGUAGE IDENTIFICATION with the SAME native recogniser: decode each recording with every language's (aligner model,
Lexicon export, graph LM) and compare the measured best-path log-likelihood per frame (`path_loglik_per_frame`). The language whose models explain the audio best is
reported WITH every language's measured value and the margin — no confidence score; when two languages are within the measured spread of the held-out human set the
result is `undecided` (recorded for review, never pick-first). A language without models is listed as unavailable (a gap), not skipped silently.
Usage: native_lid.py <out.json> <languages.json: {lang: {model, lexicon, lm}}> <items.jsonl: {id, audio_path}> [--undecided-margin 0.0]"""
import json, subprocess, sys, os
BIN = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
def main(a):
    out, langs, items = a[0], json.load(open(a[1])), [json.loads(l) for l in open(a[2])]; margin = float(a[a.index("--undecided-margin") + 1]) if "--undecided-margin" in a else 0.0
    scores, unavailable = {it["id"]: {} for it in items}, []
    for lang, m in langs.items():
        if not all(os.path.exists(m.get(k, "")) for k in ("model", "lexicon", "lm")): unavailable.append(lang); continue
        act = {"action": {"type": "Recognize", "items": [{"id": i["id"], "audio_path": i["audio_path"]} for i in items], "model": m["model"], "lexicon": m["lexicon"], "lm": m["lm"]}}
        md = json.loads(subprocess.run([BIN], input=json.dumps(act), capture_output=True, text=True, timeout=86400).stdout)["result"]["metadata"]
        for x in md["items"]: scores[x["id"]][lang] = x["result"]["path_loglik_per_frame"]
    res = []
    for i, s in scores.items():
        if not s: res.append({"id": i, "language": None, "reason": "no language models available"}); continue
        ranked = sorted(s.items(), key=lambda kv: -kv[1]); top = ranked[0]; gap = top[1] - ranked[1][1] if len(ranked) > 1 else None
        res.append({"id": i, "language": top[0] if (gap is None or gap > margin) else "undecided", "measured": s, "margin": gap})
    json.dump({"results": res, "unavailable_languages": unavailable, "basis": "best-path log-likelihood per frame of the native recogniser, per language"}, open(out, "w"), indent=1)
    print(len(res), "recordings;", "unavailable:", unavailable)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
