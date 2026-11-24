#!/usr/bin/env python3
"""Parity check: the NATIVE engine (audio pipeline 103 `Describe`, shared/acoustics.rs) must reproduce the Python reference (speech_study.py + corpus_baseline.py) on the same recording
(written 2026-11-24). Usage: test_engine_parity.py <wav16k> [audio_binary]. Exit 1 on any difference above tolerance. The reference is kept so a future change to either side is caught."""
import json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import corpus_baseline as C, speech_study as S
wav = sys.argv[1]; binp = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio")
ref = C.window_row(S.load(wav), 16000, {})
out = subprocess.run([binp, "--input", json.dumps({"action": {"type": "Describe", "audio_data": {"FilePath": wav}, "window_s": 60, "max_windows": 1}})], capture_output=True, text=True, timeout=300).stdout
sp = json.loads(out)["result"]["metadata"]["windows"][0]["speech"]
pairs = {"f0_median_hz": "f0_median_hz", "f0_range_st": "f0_range_st", "f1_hz": "f1_hz", "f2_hz": "f2_hz", "f3_hz": "f3_hz", "tilt_db_oct": "tilt_db_oct", "syll_per_s": "syll_per_s", "pause_share": "pause_share"}
tol = {"f0_median_hz": 0.1, "f0_range_st": 0.01, "f1_hz": 1, "f2_hz": 1, "f3_hz": 1, "tilt_db_oct": 0.01, "syll_per_s": 0.01, "pause_share": 0.001}
bad = 0
for k, rk in pairs.items():
    a, b = sp.get(k), ref.get(rk)
    ok = a is not None and b is not None and abs(a - b) <= tol[k]
    bad += not ok; print(f"{'ok ' if ok else 'BAD'} {k}: engine={a} python={b}")
sys.exit(1 if bad else 0)
