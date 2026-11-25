#!/usr/bin/env python3
"""Stage comparison (V1-V4): render the paired text set through Ozone voice_render with OZONE_AVB_OFF=<flags> and score Whisper WER (same ruler as intelligibility_wer.py).
Usage: stage_wer.py <label> <avb_off flags, comma list or ''> [n]   -> ~/ozone-data/voicebox/stages/<label>.json. Renders fail loudly on fallback; nothing guessed."""
import json, os, re, sys, subprocess, wave
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
from pywhispercpp.model import Model
D = os.path.expanduser("~/ozone-data/voicebox/stages")
def norm(s): return re.sub(r"[^a-z0-9' ]", " ", s.lower()).split()
def ed(r, h):
    d = list(range(len(h) + 1))
    for i in range(1, len(r) + 1):
        p = d[:]; d[0] = i
        for j in range(1, len(h) + 1): d[j] = min(p[j] + 1, d[j-1] + 1, p[j-1] + (r[i-1] != h[j-1]))
    return d[len(h)]
label, off = sys.argv[1], sys.argv[2]; n = int(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3].isdigit() else 61
if "--heldout" in sys.argv:   # W9: ALL recordings of the declared held-out speakers (heldout_split.py), read from the graph containers given after --graph; no sampling
    ids = sys.argv[sys.argv.index("--graph") + 1].split(","); held = set(json.load(open(os.path.expanduser(sys.argv[sys.argv.index("--heldout") + 1]))))
    from mas_align_run import rows_from_graph
    rows = [r for r in rows_from_graph(ids) if r["speaker"] in held]
else:
    rows = [json.loads(l) for l in open(os.path.expanduser("~/ozone-data/voicebox/paired/paired_manifest.jsonl"))][:n]
os.makedirs(f"{D}/{label}", exist_ok=True)
P = {"breathiness": 0.08, "brightness": 0.5, "f0_hz": 130.0, "intensity": 0.8, "intonation": 1.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
if not all(os.path.exists(f"{D}/{label}/{r['id']}.wav") for r in rows): call("voice_render", {**({"table": os.path.expanduser(sys.argv[sys.argv.index("--table") + 1])} if "--table" in sys.argv else {}), "items": [{"text": r["text"], "out": f"{D}/{label}/{r['id']}.wav"} for r in rows], "profile_params": P, "avb_off": off})
# K8 (EDITED 2026-11-25, uncompiled/untested): `--model <ggml file>` selects a SECOND RULER (a different recogniser than base.en, e.g. a larger Whisper the operator downloaded through quarantine); `--ruler <name>` labels it in the result. Renders are reused (only scoring reruns) so the same audio is judged by both rulers.
MODEL = os.path.expanduser(sys.argv[sys.argv.index("--model") + 1]) if "--model" in sys.argv else os.path.expanduser("~/ozone-models/whisper/ggml-base.en.bin")
RULER = sys.argv[sys.argv.index("--ruler") + 1] if "--ruler" in sys.argv else os.path.basename(MODEL)
if not os.path.exists(MODEL): sys.exit(f"ruler model not found: {MODEL} (download it through the quarantine/download_check path; nothing is substituted)")
m = Model(MODEL, print_progress=False, n_threads=3)
E=N=0; sents=[]; dur=0
SEX = json.load(open(os.path.expanduser(sys.argv[sys.argv.index("--sexmap") + 1]))) if "--sexmap" in sys.argv else {}
for r in rows:
    p = f"{D}/{label}/{r['id']}.wav"
    with wave.open(p) as w: dur += w.getnframes() / w.getframerate()
    w16 = f"{D}/{label}/_w16.wav"; subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", p, "-ar", "16000", "-ac", "1", w16], check=True)
    hyp = " ".join(s.text for s in m.transcribe(w16)).strip()
    e = ed(norm(r["text"]), norm(hyp)); E += e; N += len(norm(r["text"])); sents.append({"ref": r["text"], "hyp": hyp, "id": r.get("id"), "speaker": r.get("speaker"), "sex": SEX.get(r.get("speaker")), "errors": e, "words": len(norm(r["text"]))})
import random
def boot(v, B=1000):   # utterance-level bootstrap 95 % interval of a pooled WER (a statistical interval of the measurement, not a model score)
    rnd = random.Random(5); n = len(v); xs = []
    for _ in range(B): sm = [v[rnd.randrange(n)] for _ in range(n)]; xs.append(sum(a for a, b in sm) / max(1, sum(b for a, b in sm)))
    xs.sort(); return [round(xs[int(0.025 * B)], 4), round(xs[int(0.975 * B)], 4)]
by_sex = {}
for sx in sorted({x["sex"] for x in sents if x["sex"]}):
    v = [(x["errors"], x["words"]) for x in sents if x["sex"] == sx]; by_sex[sx] = {"wer": round(sum(a for a, b in v) / max(1, sum(b for a, b in v)), 4), "utterances": len(v), "ci95": boot(v)}
by_spk = {}
for x in sents:
    if x["speaker"]: a, b = by_spk.get(x["speaker"], (0, 0)); by_spk[x["speaker"]] = (a + x["errors"], b + x["words"])
spk_wers = sorted(round(a / max(1, b), 4) for a, b in by_spk.values())
def _cov():   # K4: sum the engine-reported trajectory-cell coverage over every render of this run (absent meta = not reported, never zero-filled)
    tot = {"full_cell": 0, "place_cell": 0, "no_fitted_cell": 0}; seen = 0; srcs = set()
    for r in rows:
        mp = f"{D}/{label}/{r['id']}.meta.json"
        if os.path.exists(mp):
            mt = json.load(open(mp)); seen += 1; srcs.add(str(mt.get("profile_source")))
            for k in tot: tot[k] += int((mt.get("cell_coverage") or {}).get(k, 0))
    n = sum(tot.values()); return {"renders_with_meta": seen, "of": len(rows), **tot, "fitted_share": round((tot["full_cell"] + tot["place_cell"]) / n, 3) if n else None, "profile_sources": sorted(srcs)} if seen else None
res = {"label": label, "ruler": RULER, "cell_coverage": _cov(), "avb_off": off, "sentences": sents, "wer": E / N, "words": N, "audio_s": dur, "wer_ci95": boot([(x["errors"], x["words"]) for x in sents]), "by_sex": by_sex,
       "speakers": len(by_spk), "per_speaker_wer": {"min": spk_wers[0] if spk_wers else None, "median": spk_wers[len(spk_wers) // 2] if spk_wers else None, "max": spk_wers[-1] if spk_wers else None}}
json.dump(res, open(f"{D}/{label}" + ("" if RULER == "ggml-base.en.bin" else "." + re.sub(r"[^A-Za-z0-9._-]", "_", RULER)) + ".json", "w")); print(label, off or "(all stages on)", f"WER={E/N:.3f} words={N} audio={dur:.0f}s", "ci95", res["wer_ci95"], "by_sex", {k: v["wer"] for k, v in by_sex.items()}, "speakers", res["speakers"])
