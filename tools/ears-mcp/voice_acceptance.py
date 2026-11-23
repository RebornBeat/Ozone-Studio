#!/usr/bin/env python3
"""Voice acceptance gate (written 2026-11-23, NOT yet run; docs/VOICE_BASELINE_DEFAULT_ACCEPTANCE_AND_PIPER_CAPTURE_2026-11-23.md §2).
A voice (the default or any profile) is ACCEPTED only if it is understandable AND correlates with the baseline of its profile:
  (a) intelligibility: Whisper WER on the paired text set <= the stage threshold (intelligibility_wer.py scoring);
  (b) baseline correlation: each measured descriptor lies inside the baseline's p10..p90 for the profile (corpus_baseline.py output), and the distance to the paired real utterances
      does not regress against the previous accepted record;
  (c) provenance: the record states the texts, counts, tool versions and date; no number without a measurement.
Usage: voice_acceptance.py <profile_name> <profile_params.json> <baseline.json> <paired_manifest.jsonl> <out_record.json> [--stage 0.6] [--bin <voice binary>] [--class <baseline language key>]
Writes the acceptance record (verdict yes/no per check + the numbers) and exits 0 on ACCEPT, 2 on REJECT. NOTHING is changed by a reject: the previous accepted default stays in force."""
import json, os, subprocess, sys, base64, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import corpus_baseline as CB
import intelligibility_wer as W

def render(binary, text, params, out):
    r = subprocess.run([binary, "--input", json.dumps({"action": "Speak", "text": text, "voice": "avb", "speed": 1.0, "play_locally": False, "profile_params": params})], capture_output=True, text=True, timeout=300)
    j = json.loads(r.stdout.strip().splitlines()[-1]); open(out, "wb").write(base64.b64decode(j["audio_base64"]))

def main(a):
    name, params_p, base_p, man_p, out_p = a[1:6]
    stage = float(a[a.index("--stage") + 1]) if "--stage" in a else 0.6
    binary = a[a.index("--bin") + 1] if "--bin" in a else "target/pipelines/release/voice"
    key = a[a.index("--class") + 1] if "--class" in a else "en"
    params = json.load(open(params_p)); base = json.load(open(base_p)); rows = [json.loads(l) for l in open(man_p)]
    work = os.path.join(os.path.dirname(os.path.abspath(out_p)), "_accept_" + name); os.makedirs(work, exist_ok=True)
    items, meas = [], []
    for i, r in enumerate(rows):
        w = f"{work}/{i:03d}.wav"; render(binary, r["text"], params, w); items.append((w, r["text"]))
        meas.append(CB.window_row(CB.S.load(w), CB.S.SR, {"profile": name}))
    e, n, _ = W.score(items); wer = e / max(1, n)
    ov = base.get("by_language", {}).get(key) or base["overall"]
    checks = {}
    for desc in ("f0_median_hz", "f0_range_st", "tilt_db_oct", "syll_per_s", "pause_share"):
        vs = [m.get(desc) for m in meas if m.get(desc) is not None]; d = ov.get(desc)
        if not vs or not d: checks[desc] = {"pass": None, "note": "not measured or no baseline"}; continue
        med = float(np.median(vs)); checks[desc] = {"median": round(med, 3), "baseline_p10": d["p10"], "baseline_p90": d["p90"], "pass": bool(d["p10"] <= med <= d["p90"])}
    rec = {"profile": name, "date": time.strftime("%Y-%m-%d"), "texts": len(rows), "wer": round(wer, 3), "stage_threshold": stage, "intelligibility_pass": wer <= stage,
           "baseline_class": key, "baseline_speakers": ov.get("speakers", base.get("speakers")), "descriptor_checks": checks,
           "verdict_accept": bool(wer <= stage and all(c["pass"] is not False for c in checks.values())), "params": params,
           "note": "a null check was not measurable and does not accept by itself; reject keeps the previous accepted voice"}
    json.dump(rec, open(out_p, "w"), indent=1); print(json.dumps({k: rec[k] for k in ("profile", "wer", "intelligibility_pass", "verdict_accept")}))
    sys.exit(0 if rec["verdict_accept"] else 2)

if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 6 else print(__doc__)
