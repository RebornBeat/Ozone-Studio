#!/usr/bin/env python3
"""EARS — sound event detection ("YOLO for sound") — bootstrap detector (docs/LEXICON_AND_EARS_ARCHITECTURE_2026-11-17.md §3).

Runs the YAMNet classifier (Google, Apache-2.0; 521 AudioSet classes: speech, music, animals, vehicles, tools, environment …) over an audio file in 0.975 s windows with a
hop, and prints JSON events: merged time spans per class. It is a TOOL (user-space venv: ~/ozone-models/ears/ears-venv, model ~/ozone-models/ears/yamnet.tflite) that the
audio modality calls; the system's own trained detector (from stored interactions) is meant to replace/extend it.

Usage:  yamnet_detect.py <audio file> [--hop 0.48] [--top 3] [--min-score 0.35]
Input is converted to 16 kHz mono with ffmpeg. Scores are used ONLY to decide presence of a class in a window (per-class presence), never stored as confidence.
"""
import csv, json, os, subprocess, sys, tempfile
import numpy as np

HOME = os.path.expanduser("~/ozone-models/ears")
MODEL = os.environ.get("OZONE_EARS_MODEL", os.path.join(HOME, "yamnet.tflite"))
CLASSES = os.environ.get("OZONE_EARS_CLASSES", os.path.join(HOME, "yamnet_class_map.csv"))
SR, WIN = 16000, 15600


def load(path):
    tmp = tempfile.mktemp(suffix=".wav")
    subprocess.run([os.environ.get("OZONE_VOICE_FFMPEG", "ffmpeg"), "-y", "-loglevel", "error", "-i", path, "-ac", "1", "-ar", str(SR), "-f", "wav", tmp], check=True)
    import wave
    with wave.open(tmp, "rb") as w:
        raw = w.readframes(w.getnframes())
    os.unlink(tmp)
    return np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0


def main():
    args = sys.argv[1:]
    if not args:
        print(json.dumps({"success": False, "error": "usage: yamnet_detect.py <audio file>"})); return 1
    path = args[0]
    opt = lambda k, d: float(args[args.index(k) + 1]) if k in args else d
    hop, top, minscore = opt("--hop", 0.48), int(opt("--top", 3)), opt("--min-score", 0.35)
    names = [r["display_name"] for r in csv.DictReader(open(CLASSES))]
    from ai_edge_litert.interpreter import Interpreter
    it = Interpreter(model_path=MODEL)
    it.allocate_tensors()
    inp, out = it.get_input_details()[0], it.get_output_details()[0]
    x = load(path)
    if len(x) < WIN:
        x = np.pad(x, (0, WIN - len(x)))
    step = max(1, int(hop * SR))
    windows = []
    for s in range(0, len(x) - WIN + 1, step):
        it.set_tensor(inp["index"], x[s:s + WIN].astype(np.float32))
        it.invoke()
        sc = it.get_tensor(out["index"])[0]
        idx = np.argsort(sc)[::-1][:top]
        windows.append((s / SR, [(names[i], float(sc[i])) for i in idx if sc[i] >= minscore]))
    # merge consecutive windows that share a class into spans (presence only)
    spans = {}
    for t, labs in windows:
        for name, _ in labs:
            spans.setdefault(name, []).append(t)
    events = []
    for name, ts in spans.items():
        ts.sort(); start = prev = ts[0]
        for t in ts[1:] + [None]:
            if t is None or t - prev > hop * 1.5:
                events.append({"label": name, "start_s": round(start, 2), "end_s": round(prev + WIN / SR, 2)})
                start = t
            prev = t if t is not None else prev
    events.sort(key=lambda e: e["start_s"])
    print(json.dumps({"success": True, "detector": "yamnet", "windows": len(windows), "events": events}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
