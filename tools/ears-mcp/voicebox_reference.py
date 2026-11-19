#!/usr/bin/env python3
"""Voice Box reference capture (stage S5 prerequisite of docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md §6): render a FIXED sentence set with (a) the owned formant engine and (b) the Piper reference, measure both with
tools/ears-mcp/speech_study.py, store WAVs + JSON OUTSIDE the repo (~/ozone-data/voicebox/reference/) and print a comparison. Read-only on the repo; the engine is called through the voice pipeline binary exactly as the host
does (but WITHOUT the host's internal token, so the engine's lexicon lookup is unavailable and it uses its letter-to-sound path — recorded in the result; the live loop uses the native Lexicon).
Sentences: eight IEEE/Harvard sentences (a long-standing phonetically balanced set used for speech evaluation) + a question + an exclamation. Usage: voicebox_reference.py [outdir]"""
import base64, json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import speech_study as S

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
VOICE = os.path.join(ROOT, "target", "pipelines", "release", "voice")
SENTENCES = [
    "The birch canoe slid on the smooth planks.", "Glue the sheet to the dark blue background.", "It's easy to tell the depth of a well.", "These days a chicken leg is a rare dish.",
    "Rice is often served in round bowls.", "The juice of lemons makes fine punch.", "The box was thrown beside the parked truck.", "The hogs were fed chopped corn and garbage.",
    "Are you sure you want to go there?", "I can't believe it actually worked!"]


def render(text, renderer, env):
    inp = json.dumps({"action": "Speak", "text": text, "voice": "avb", "renderer": renderer})
    r = subprocess.run([VOICE, "--input", inp], capture_output=True, text=True, env=env, timeout=180)
    d = json.loads(r.stdout.strip().splitlines()[-1])
    a = d.get("audio_base64")
    if not d.get("success") or not a: raise RuntimeError(f"{renderer} render failed: {str(d.get('error'))[:200]}")
    return base64.b64decode(a), d.get("error")


def main(outdir):
    os.makedirs(outdir, exist_ok=True)
    env = dict(os.environ)
    env.setdefault("OZONE_VOICE_PIPER_PATH", os.path.expanduser("~/ozone-models/piper-venv/bin/piper"))
    env.setdefault("OZONE_VOICE_PIPER_MODEL", os.path.expanduser("~/ozone-models/piper-voices/en_US-lessac-medium.onnx"))
    res = {"sentences": SENTENCES, "renderers": {}, "caveat": "engine rendered WITHOUT the host's lexicon token (letter-to-sound path); Piper voice model en_US-lessac-medium (its licence was not re-verified here)"}
    for renderer in ("formant", "neural"):
        rows = []
        for i, t in enumerate(SENTENCES):
            wav, note = render(t, renderer, env)
            p = os.path.join(outdir, f"{'engine' if renderer == 'formant' else 'piper'}_{i + 1:02d}.wav"); open(p, "wb").write(wav)
            m = S.study(p); m["note"] = (note or "")[:120]; rows.append({"text": t, "wav": os.path.basename(p), "measures": m})
        res["renderers"]["engine" if renderer == "formant" else "piper"] = rows
    def med(rows, f): v = [f(r["measures"]) for r in rows]; v = [x for x in v if x is not None]; return round(float(np.median(v)), 3) if v else None
    summ = {}
    for k, rows in res["renderers"].items():
        summ[k] = {"f0_median_hz": med(rows, lambda m: m["f0"].get("median_hz")), "f0_range_semitones": med(rows, lambda m: m["f0"].get("range_semitones_p10_p90")), "voiced_fraction": med(rows, lambda m: m["f0"]["voiced_fraction"]),
                   "F1_hz": med(rows, lambda m: (m["formants_hz"].get("F1") or {}).get("median")), "F2_hz": med(rows, lambda m: (m["formants_hz"].get("F2") or {}).get("median")), "F3_hz": med(rows, lambda m: (m["formants_hz"].get("F3") or {}).get("median")),
                   "tilt_db_per_octave": med(rows, lambda m: m["spectral_tilt_db_per_octave_median"]), "pause_share": med(rows, lambda m: (m.get("pauses") or {}).get("share_of_time")), "syllables_per_s": med(rows, lambda m: m.get("syllable_rate_per_s_estimate")),
                   "f0_frame_change": med(rows, lambda m: m["f0"].get("frame_to_frame_relative_change_median")), "seconds_per_sentence": med(rows, lambda m: m["seconds"])}
    res["summary_medians_over_sentences"] = summ
    json.dump(res, open(os.path.join(outdir, "reference_measures.json"), "w"), indent=1)
    keys = list(summ["engine"].keys()); print("measure".ljust(24), "engine".rjust(10), "piper".rjust(10))
    for k in keys: print(k.ljust(24), str(summ["engine"][k]).rjust(10), str(summ["piper"][k]).rjust(10))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/ozone-data/voicebox/reference"))
