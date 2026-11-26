#!/usr/bin/env python3
"""A4 + A5 + A7 (written 2026-11-25, EDITED — not run). A4: WER of the NATIVE recogniser on held-out HUMAN speech next to Whisper (base.en) on the SAME recordings
— the native recogniser becomes a trusted ruler only when this is reported and accepted (A7: Whisper stays the independent judge until then; self-grading bias stated).
A5 (`--renders <dir>`): recognise OUR rendered sentences with the native recogniser and ATTRIBUTE each word error to the phones/cells inside it — the recogniser's phone
spans for the misrecognised word vs the reference word's Lexicon phones → per-(phone, left place, right place) error counts (the same cell keys the engine's backoff uses),
written as `<out>.cells.json` for the ladder (K7) and the engine's cell coverage (K4). Yes/no per word; no confidence. Paired bootstrap interval as stage_wer.
Usage: native_asr_eval.py <out.json> --model aligner_model.json --lexicon lexicon.json --lm lm.json (--heldout speakers.json --graph ids | --renders dir --texts texts.jsonl) [--whisper]"""
import json, os, random, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
norm = lambda s: re.findall(r"[a-z0-9']+", s.lower())
def ed(r, h):
    d = list(range(len(h) + 1)); ops = []
    for i in range(1, len(r) + 1):
        p = d[:]; d[0] = i
        for j in range(1, len(h) + 1): d[j] = min(p[j] + 1, d[j - 1] + 1, p[j - 1] + (r[i - 1] != h[j - 1]))
    return d[len(h)]
def wrong_ref_words(r, h):   # reference words not matched in an LCS alignment = the words to attribute
    m = [[0] * (len(h) + 1) for _ in range(len(r) + 1)]
    for i in range(len(r) - 1, -1, -1):
        for j in range(len(h) - 1, -1, -1): m[i][j] = m[i + 1][j + 1] + 1 if r[i] == h[j] else max(m[i + 1][j], m[i][j + 1])
    i = j = 0; bad = []
    while i < len(r) and j < len(h):
        if r[i] == h[j]: i += 1; j += 1
        elif m[i + 1][j] >= m[i][j + 1]: bad.append(i); i += 1
        else: j += 1
    return bad + list(range(i, len(r)))
def recognise(items, a):
    act = {"action": {"type": "Recognize", "items": items, "model": a["--model"], "lexicon": a["--lexicon"], "lm": a["--lm"]}}
    p = subprocess.run([BIN], input=json.dumps(act), capture_output=True, text=True, timeout=86400); j = json.loads(p.stdout)
    md = j["result"]["metadata"]; return {x["id"]: x["result"] for x in md["items"]}, md["skipped"]
def boot(v, B=1000):
    rnd = random.Random(5); xs = []
    for _ in range(B): s = [v[rnd.randrange(len(v))] for _ in v]; xs.append(sum(x for x, _ in s) / max(1, sum(y for _, y in s)))
    xs.sort(); return [round(xs[int(.025 * B)], 4), round(xs[int(.975 * B)], 4)]
PLACE = {**{p: "labial" for p in "P B M F V W".split()}, **{p: "alveolar" for p in "T D N S Z L R TH DH".split()}, **{p: "palatal" for p in "SH ZH CH JH Y".split()}, **{p: "velar" for p in "K G NG".split()}, "HH": "glottal"}
def main(argv):
    out = argv[0]; a = {argv[i]: argv[i + 1] for i in range(1, len(argv) - 1) if argv[i].startswith("--")}
    lex = json.load(open(a["--lexicon"]))
    if "--renders" in a:
        rows = [json.loads(l) for l in open(a["--texts"])]; items = [{"id": r["id"], "audio_path": os.path.join(a["--renders"], r["id"] + ".wav")} for r in rows]
    else:
        from mas_align_run import rows_from_graph
        held = set(json.load(open(a["--heldout"]))); rows = [r for r in rows_from_graph(a["--graph"].split(",")) if r["speaker"] in held]; items = [{"id": r["id"], "audio_path": r["audio_path"]} for r in rows]
    hyp, skipped = recognise(items, a); per, cells, oov = [], {}, set()
    for r in rows:
        ref = norm(r["text"]); h = hyp.get(r["id"]); hw = norm(h["text"]) if h else []
        oov |= {w for w in ref if w not in lex}; e = ed(ref, hw); per.append((e, len(ref)))
        if "--renders" in a and h:
            for i in wrong_ref_words(ref, hw):
                prons = lex.get(ref[i]) or []
                for pr in prons[:1]:   # the Lexicon's primary pronunciation of the reference word (alternates are in the lexicon file)
                    for k, ph in enumerate(pr):
                        left = PLACE.get(pr[k - 1], "vowel") if k else "sil"; right = PLACE.get(pr[k + 1], "vowel") if k + 1 < len(pr) else "sil"
                        key = f"{ph}|{left}|{right}"
                        cells[key] = cells.get(key, 0) + 1
    rep = {"native_wer": round(sum(x for x, _ in per) / max(1, sum(y for _, y in per)), 4), "native_ci95": boot(per) if per else None, "utterances": len(per), "skipped": skipped,
           "reference_words_outside_the_lexicon": sorted(oov), "note": "A7: the native recogniser is a DIAGNOSTIC ruler until its human-speech WER is accepted; Whisper stays the independent judge"}
    if "--whisper" in a or "--whisper" in argv:
        from pywhispercpp.model import Model
        m = Model(os.path.expanduser("~/ozone-models/whisper/ggml-base.en.bin"), print_progress=False, n_threads=3); pw = []
        for r in rows:
            w16 = "/tmp/_w16.wav"; subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", next(x["audio_path"] for x in items if x["id"] == r["id"]), "-ar", "16000", "-ac", "1", w16], check=True)
            hw = norm(" ".join(s.text for s in m.transcribe(w16))); pw.append((ed(norm(r["text"]), hw), len(norm(r["text"]))))
        rep["whisper_wer"] = round(sum(x for x, _ in pw) / max(1, sum(y for _, y in pw)), 4); rep["whisper_ci95"] = boot(pw)
    if cells: json.dump({"error_cells": dict(sorted(cells.items(), key=lambda kv: -kv[1])), "basis": "reference-word phones of misrecognised words, keyed like the engine's context cells"}, open(out + ".cells.json", "w"), indent=1)
    json.dump(rep, open(out, "w"), indent=1); print(json.dumps({k: rep[k] for k in rep if k != "reference_words_outside_the_lexicon"}))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
