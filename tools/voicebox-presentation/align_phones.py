#!/usr/bin/env python3
# LEGACY — FOR TRAINING / COMPARISON ONLY UNTIL THE GRAPH PATH FULLY REPLACES IT (operator 2026-11-26).
# Kept because real data came from this path (~/ozone-data/voicebox/tables_dtw, phone_tables_*.json) and the graph replacement is
# EDITED but not yet built, run or gated. Rules: (1) NOTHING new is built on this file; (2) everything it does is being TRANSFERRED to the
# graph path (native graph aligner shared/align.rs via mas_align_run.py -> build_aligned_manifest.py -> speech_corpus graph); (3) it is retired only after the replacement has run on the same data and passed its gate, with the comparison
# recorded. Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Rough forced alignment + per-phone statistics (written 2026-11-23, NOT yet run; S5 of the intelligibility plan). For each paired utterance (real or Piper) it
(1) gets WORD timestamps from Whisper (pywhispercpp, token timestamps), (2) expands each word to CMUdict phones (en), (3) splits the word's time span among its phones in proportion to
default phone durations (the engine's own table as the prior) [boundary refinement with the energy/voicing track (snap to the nearest local energy minimum within ±30 ms) is PLANNED, NOT implemented: splits are proportional only], (4) measures per phone: duration, F1–F3 medians (LPC on voiced frames), [VOT for stops: PLANNED, not implemented], intensity relative to the utterance, F0.
Output JSONL rows {voice, speaker, phone, stress, ms, f1, f2, f3, vot_ms?, rel_db, f0} and an aggregate JSON per phone (n, medians, p10/p90) per voice class (real male/female, piper).
LIMITS (stated, not hidden): word times from Whisper base.en are ±50 ms; phone splits inside a word are estimates; unreliable for fast speech and for words not in CMUdict (skipped + counted).
Usage: align_phones.py <paired_manifest.jsonl> <cmudict.dict> <out_rows.jsonl> [--voice real|engine|piper]"""
import json, os, re, subprocess, sys
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ears-mcp"))
import speech_study as S

PRIOR_MS = {"stop": 75, "fric": 90, "nasal": 70, "liquid": 65, "vowel": 110}
VOWELS = {"IY", "IH", "EH", "AE", "AA", "AO", "UH", "UW", "AH", "ER", "EY", "AY", "AW", "OW", "OY"}
STOPS = {"P", "B", "T", "D", "K", "G"}
def kind(p): return "vowel" if p in VOWELS else "stop" if p in STOPS else "nasal" if p in {"M", "N", "NG"} else "liquid" if p in {"L", "R", "W", "Y"} else "fric"

def load_dict(path):
    d = {}
    for line in open(path, encoding="latin-1"):
        if line.startswith(";;;") or " " not in line: continue
        w, ph = line.strip().split(" ", 1)
        if "(" in w: continue
        d[w.lower()] = [re.sub(r"\d", "", x) + ("" if not re.search(r"\d", x) else "|" + re.search(r"\d", x).group()) for x in ph.split()]
    return d

def word_times(path):
    from pywhispercpp.model import Model
    m = Model(os.path.expanduser("~/ozone-models/whisper/ggml-base.en.bin"), print_progress=False, n_threads=3, token_timestamps=True, max_len=1, split_on_word=True)
    wav = f"/tmp/_al_{os.getpid()}.wav"; subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", path, "-ac", "1", "-ar", "16000", wav], check=True)
    return [(re.sub(r"[^a-z']", "", s.text.lower()), s.t0 / 100.0, s.t1 / 100.0) for s in m.transcribe(wav) if re.sub(r"[^a-z']", "", s.text.lower())]

def split_word(t0, t1, phones):
    pri = np.array([PRIOR_MS[kind(p.split("|")[0])] for p in phones], float); w = pri / pri.sum() * (t1 - t0)
    edges = t0 + np.concatenate([[0], np.cumsum(w)]); return [(float(edges[i]), float(edges[i + 1])) for i in range(len(phones))]

def phone_row(x, sr, a, b, ph, meta):
    seg = x[int(a * sr):int(b * sr)]
    if len(seg) < int(0.02 * sr): return None
    row = dict(meta, phone=ph.split("|")[0], stress=int(ph.split("|")[1]) if "|" in ph else None, ms=round((b - a) * 1000, 1))
    f0 = S.f0_track(seg, sr); v = f0[f0 > 0]; row["f0"] = round(float(np.median(v)), 1) if len(v) >= 3 else None
    if row["phone"] in VOWELS and len(seg) >= int(0.04 * sr):
        mid = seg[len(seg) // 4: 3 * len(seg) // 4]; fm = S.formants(mid * np.hanning(len(mid)), sr) if len(mid) >= 16 else []
        if len(fm) >= 3: row["f1"], row["f2"], row["f3"] = [round(float(f), 0) for f in fm[:3]]
    row["rel_db"] = round(20 * np.log10(max(float(np.sqrt(np.mean(seg ** 2))), 1e-9)), 1)
    return row

def main(a):
    man, cmu, out = a[1], a[2], a[3]; voice = a[a.index("--voice") + 1] if "--voice" in a else "real"
    d = load_dict(cmu); fo = open(out, "w"); skipped = 0; n = 0
    for line in open(man):
        it = json.loads(line); path = it.get(voice + "_path")
        if not path: continue
        x = S.load(path); sr = S.SR
        for w, t0, t1 in word_times(path):
            ph = d.get(w)
            if not ph or t1 <= t0: skipped += 1; continue
            for p, (a0, b0) in zip(ph, split_word(t0, t1, ph)):
                r = phone_row(x, sr, a0, b0, p, {"voice": voice, "speaker": it.get("speaker"), "word": w})
                if r: fo.write(json.dumps(r) + "\n"); n += 1
    fo.close(); print({"phones": n, "words_skipped_not_in_dictionary_or_empty": skipped})

if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 4 else print(__doc__)
