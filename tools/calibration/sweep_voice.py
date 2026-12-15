#!/usr/bin/env python3
"""Voice without the host or a microphone: TranscribeFile (local Whisper model) on LibriSpeech utterances against their transcripts, and
Speak (owned renderer, never played) — which says whether the pronunciation Lexicon was available.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_voice.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import base64, glob, io, json, os, re, subprocess, sys, wave
env = {**os.environ, "OZONE_ZSEI_DATA_DIR": "/tmp/ozone-sweep/voice", "OZONE_VOICE_PATH": "/tmp/ozone-sweep/voice", "OZONE_VOICE_BACKEND": "whisper_rs",
       "OZONE_VOICE_MODEL_PATH": os.path.expanduser("~/ozone-models/whisper/ggml-base.en.bin"), "OZONE_VOICE_LANGUAGE": "en"}
for k in ("OZONE_HOST_URL", "OZONE_INTERNAL_TOKEN"): env.pop(k, None)

def call(action):
    p = subprocess.run(["target/pipelines/release/voice", "--input", json.dumps(action)], capture_output=True, text=True, timeout=600, env=env)
    i = p.stdout.find('{"success"')
    if i < 0: i = p.stdout.find("{")
    try: return json.JSONDecoder().raw_decode(p.stdout[i:])[0]
    except ValueError: return {"success": False, "error": (p.stdout + p.stderr)[-300:]}

def words(s): return re.sub(r"[^a-z' ]", " ", s.lower()).split()
def errors(a, b):
    d = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, d[0] = d[0], i
        for j, y in enumerate(b, 1):
            prev, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, prev + (x != y))
    return d[len(b)]

trans = {}
for t in glob.glob(os.path.expanduser("~/ozone-data/real/librispeech_dev_clean/**/*.trans.txt"), recursive=True):
    for line in open(t):
        k, text = line.split(" ", 1); trans[k] = (os.path.join(os.path.dirname(t), k + ".flac"), text)
keys = sorted(trans)[:: max(1, len(trans) // 40)][:40]
e = n = done = 0; failed = []
for k in keys:
    path, ref = trans[k]
    r = call({"action": "TranscribeFile", "file_path": path, "use_api": False})
    if not r.get("success"): failed.append(str(r.get("error"))[:200]); continue
    t = r.get("transcription"); text = t if isinstance(t, str) else (t or {}).get("text", "")
    a, b = words(ref), words(text); e += errors(a, b); n += len(a); done += 1
print(f"TranscribeFile: {done} of {len(keys)} utterances, word errors {e} of {n} = {100*e/max(n,1):.1f}% (Whisper base.en through the pipeline)", failed[:2])
for text in ("The quick brown fox jumps over the lazy dog.", "Twenty-three engineers measured 4.5 kilometres of cable."):
    r = call({"action": "Speak", "text": text, "voice": "avb", "speed": None, "language": "en", "play_locally": False})
    b = r.get("audio_base64")
    secs = None
    if b:
        w = wave.open(io.BytesIO(base64.b64decode(b))); secs = w.getnframes() / w.getframerate()
    print(f"Speak {text[:28]!r}: success {r.get('success')} | seconds {secs} | {str(r.get('error'))[:110]}")
