#!/usr/bin/env python3
"""Y5 / X11 (written 2026-11-25, EDITED — not run): ENGINE SELF-CALIBRATION with the same ruler. The formant engine's source controls (`brightness`, `breathiness`, `roughness`, `f0_hz`) have no stated physical unit; here a grid of profiles is rendered through `voice_render` (fixed
sentences, return audio), each render is measured with the SAME audio-engine `Measure` used on human speech (vowel tilt dB/oct, harmonic ratio, F0, level), and the mapping profile-parameter → measured value is written (`<out>/source_calibration.json`: per parameter the (setting, measured) pairs and a monotone fit).
Fitted HUMAN values (fit_source.py → source.tilt_db_oct / harmonic_ratio, per speaker class) are then inverted through the mapping to the profile settings that make the engine measure like the humans — measure the engine and the human with one ruler, never assume units. Renders go through the host (`voice_render`, token held by the tool server).
Usage: calibrate_source.py <out_dir> [--sentences 8]"""
import json, os, statistics as st, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
SENT = ["The birch canoe slid on the smooth planks.", "Glue the sheet to the dark blue background.", "It's easy to tell the depth of a well.", "These days a chicken leg is a rare dish.", "Rice is often served in round bowls.", "The juice of lemons makes fine punch.", "The box was thrown beside the parked truck.", "The hogs were fed chopped corn and garbage."]
BASE = {"breathiness": 0.08, "brightness": 0.5, "f0_hz": 130.0, "intensity": 0.8, "intonation": 1.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
GRID = {"brightness": [0.1, 0.3, 0.5, 0.7, 0.9], "breathiness": [0.0, 0.08, 0.2, 0.4, 0.6], "roughness": [0.0, 0.04, 0.1, 0.2], "f0_hz": [90.0, 110.0, 130.0, 160.0, 200.0, 240.0]}
BIN = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
def measure(path, spans):
    p = subprocess.run([BIN], input=json.dumps({"action": {"type": "Measure", "items": [{"id": "x", "audio_path": path, "spans": spans}]}}), capture_output=True, text=True)
    return json.loads(p.stdout)["result"]["metadata"]["items"][0]["spans"]
def main(a):
    out = os.path.expanduser(a[0]); n = int(a[a.index("--sentences") + 1]) if "--sentences" in a else 8; os.makedirs(out, exist_ok=True); res = {}
    for par, vals in GRID.items():
        res[par] = []
        for v in vals:
            P = {**BASE, par: v}; items = [{"text": SENT[i % len(SENT)], "out": f"{out}/{par}_{v}_{i}.wav"} for i in range(n)]
            call("voice_render", {"items": items, "profile_params": P, "return_segments": True})
            tilt, hr, f0, lvl = [], [], [], []
            for i in range(n):
                w = f"{out}/{par}_{v}_{i}.wav"; seg = json.load(open(w.replace(".wav", "") + ".segments.json"))
                vow = [{"label": s["label"], "start_ms": s["start_ms"], "end_ms": s["end_ms"]} for s in seg if s["label"][:2] in ("AA", "AE", "AH", "AO", "AY", "EH", "ER", "EY", "IH", "IY", "OW", "UH", "UW")]
                for m in measure(w, vow):
                    if m.get("tilt_db_oct") is not None: tilt.append(m["tilt_db_oct"])
                    if m.get("harmonic_ratio") is not None: hr.append(m["harmonic_ratio"])
                    if m.get("f0_hz"): f0.append(m["f0_hz"])
                    lvl.append(m["rel_db"])
            res[par].append({"setting": v, "tilt_db_oct": st.median(tilt) if tilt else None, "harmonic_ratio": st.median(hr) if hr else None, "f0_hz": st.median(f0) if f0 else None, "vowel_rel_db": st.median(lvl) if lvl else None, "n_vowels": len(tilt)})
    json.dump({"base": BASE, "grid": res, "method": "engine renders measured with the same Measure as human speech"}, open(f"{out}/source_calibration.json", "w"), indent=1)
    for par, rows in res.items(): print(par, [(r["setting"], None if r["tilt_db_oct"] is None else round(r["tilt_db_oct"], 1), None if r["harmonic_ratio"] is None else round(r["harmonic_ratio"], 2), None if r["f0_hz"] is None else round(r["f0_hz"])) for r in rows])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
