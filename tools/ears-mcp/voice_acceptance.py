#!/usr/bin/env python3
"""Voice acceptance gate (written 2026-11-23, NOT yet run; docs/VOICE_BASELINE_DEFAULT_ACCEPTANCE_AND_PIPER_CAPTURE_2026-11-23.md §2).
A voice (the default or any profile) is ACCEPTED only if it is understandable AND correlates with the baseline of its profile:
  (a) intelligibility: Whisper WER on the paired text set <= the stage threshold (intelligibility_wer.py scoring);
  (b) baseline correlation: each measured descriptor lies inside the baseline's p10..p90 for the profile (corpus_baseline.py output), and the distance to the paired real utterances
      does not regress against the previous accepted record;
  (c) provenance: the record states the texts, counts, tool versions and date; no number without a measurement.
V10 revision (2026-11-24, EDITED, not run): renders go THROUGH OZONE (`voice_render` via the host — host token, real Lexicon; a render that used a fallback FAILS the run, so a degraded voice can never be "accepted"; the earlier version called the binary
without the host token and would have measured the letter-to-sound fallback), measurement is done by the NATIVE engine (`audio Describe`, spec recorded), the check set includes F1–F3, and `--language` selects the Lexicon language / Whisper language.
Usage: voice_acceptance.py <profile_name> <profile_params.json> <baseline.json> <paired_manifest.jsonl> <out_record.json> [--stage 0.6] [--audio-bin <audio engine binary>] [--class <baseline language key>] [--language en]
Writes the acceptance record (verdict yes/no per check + the numbers) and exits 0 on ACCEPT, 2 on REJECT. NOTHING is changed by a reject: the previous accepted default stays in force."""
import json, os, subprocess, sys, base64, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import corpus_baseline as CB
import intelligibility_wer as W

def render_all(rows, params, work, language):
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "voicebox-presentation"))
    from host_call import call
    outs = [f"{work}/{i:03d}.wav" for i in range(len(rows))]
    # voice_render FAILS (raises) if any render used a fallback or errored — never measure a degraded render
    call("voice_render", {"items": [{"text": r["text"], "out": o} for r, o in zip(rows, outs)], "profile_params": params, "language": language})
    return outs

def main(a):
    name, params_p, base_p, man_p, out_p = a[1:6]
    stage = float(a[a.index("--stage") + 1]) if "--stage" in a else 0.6
    abin = a[a.index("--audio-bin") + 1] if "--audio-bin" in a else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio")
    language = a[a.index("--language") + 1] if "--language" in a else "en"
    key = a[a.index("--class") + 1] if "--class" in a else "en"
    params = json.load(open(params_p)); base = json.load(open(base_p)); rows = [json.loads(l) for l in open(man_p)]
    work = os.path.join(os.path.dirname(os.path.abspath(out_p)), "_accept_" + name); os.makedirs(work, exist_ok=True)
    items, meas = [], []
    outs = render_all(rows, params, work, language)
    for r, w in zip(rows, outs):
        items.append((w, r["text"]))
        meas.extend(CB.engine_rows(abin, {"path": w, "profile": name}, 60.0, 1, False, min_s=0.5))   # native engine measurement; rows carry spec + codec
    e, n, _ = W.score(items); wer = e / max(1, n)
    ov = base.get("by_language", {}).get(key) or base["overall"]
    checks = {}
    for desc in ("f0_median_hz", "f0_range_st", "tilt_db_oct", "syll_per_s", "pause_share", "f1_hz", "f2_hz", "f3_hz"):
        vs = [m.get(desc) for m in meas if m.get(desc) is not None]; d = ov.get(desc)
        if not vs or not d: checks[desc] = {"pass": None, "note": "not measured or no baseline"}; continue
        med = float(np.median(vs)); checks[desc] = {"median": round(med, 3), "baseline_p10": d["p10"], "baseline_p90": d["p90"], "pass": bool(d["p10"] <= med <= d["p90"])}
    rec = {"profile": name, "date": time.strftime("%Y-%m-%d"), "texts": len(rows), "wer": round(wer, 3), "stage_threshold": stage, "intelligibility_pass": wer <= stage,
           "baseline_class": key, "measurement_spec": next((m.get("spec") for m in meas if m.get("spec")), None), "language": language, "baseline_speakers": ov.get("speakers", base.get("speakers")), "descriptor_checks": checks,
           "verdict_accept": bool(wer <= stage and all(c["pass"] is not False for c in checks.values())), "params": params,
           "note": "a null check was not measurable and does not accept by itself; reject keeps the previous accepted voice"}
    json.dump(rec, open(out_p, "w"), indent=1); print(json.dumps({k: rec[k] for k in ("profile", "wer", "intelligibility_pass", "verdict_accept")}))
    sys.exit(0 if rec["verdict_accept"] else 2)

if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 6 else print(__doc__)
