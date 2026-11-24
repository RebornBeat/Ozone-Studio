#!/usr/bin/env python3
"""V9 (written 2026-11-24; EDITED, not run): capture Piper's MEASURED targets only — the checklist of docs/VOICE_BASELINE_DEFAULT_ACCEPTANCE_AND_PIPER_CAPTURE_2026-11-23.md §3, items 3–5 — so Piper can be removed LATER
(it is NOT removed here; operator approval + gate required). For a sentence list, Piper renders (the configured local model) are measured by the NATIVE engine (`audio Describe`, speech descriptors) and the
distributions are written to ~/ozone-data/voicebox/piper_targets.json: syllable rate, pause share and count, F0 median, pitch range, tilt, F1–F3 per utterance, plus utterance durations by word count.
The numbers are TARGETS for tuning our rule stages (V1–V4); no Piper audio, weight or code is stored in or used by the engine. Usage: piper_targets.py <wav_dir_with_piper_*.wav> [binary]"""
import glob, json, os, statistics as st, subprocess, sys
def main(d, binp):
    rows = []
    for f in sorted(glob.glob(d + "/piper_*.wav")):
        inp = {"action": {"type": "Describe", "audio_data": {"FilePath": f}, "window_s": 60, "max_windows": 1}}
        m = json.loads(subprocess.run([binp, "--input", json.dumps(inp)], capture_output=True, text=True, timeout=300).stdout)["result"]["metadata"]
        sp = m["windows"][0]["speech"]; sp["file"] = os.path.basename(f); sp["duration_s"] = m["duration_s"]; rows.append(sp)
    keys = ["syll_per_s", "pause_share", "pause_count", "f0_median_hz", "f0_range_st", "tilt_db_oct", "f1_hz", "f2_hz", "f3_hz", "duration_s"]
    out = {"n": len(rows), "spec": "acoustics-3", "source": d, "distributions": {k: {"median": st.median(v), "min": min(v), "max": max(v), "n": len(v)} for k in keys for v in [[r[k] for r in rows if r.get(k) is not None]] if v}, "rows": rows}
    p = os.path.expanduser("~/ozone-data/voicebox/piper_targets.json"); json.dump(out, open(p, "w"), indent=1); print(json.dumps(out["distributions"], indent=1))
if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio")) if len(sys.argv) >= 2 else print(__doc__)
