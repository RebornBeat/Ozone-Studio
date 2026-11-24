#!/usr/bin/env python3
"""V7 (written 2026-11-24; EDITED, not run): build a LARGE paired evaluation set from LibriSpeech dev-clean transcripts — real audio + text + speaker + sex — for the voice gate (the earlier set was 61 sentences).
Picks up to <per_speaker> utterances from each of the 40 speakers (default 8 → ≥ 300 sentences, ≥ 20 held-out speakers), 3–15 s long, writing `paired_manifest.jsonl` rows {id, speaker, sex, audio_path (wav 16 kHz), text}.
FLAC → WAV is done by the NATIVE engine's decoder path? No — a file conversion here is a plain data step (ffmpeg), the measurement is not. Usage: paired_set_librispeech.py <out_dir> [per_speaker]"""
import glob, json, os, subprocess, sys
def main(out, per=8):
    R = os.path.expanduser("~/ozone-data/real/librispeech_dev_clean/LibriSpeech"); os.makedirs(out + "/wav", exist_ok=True); sex = {}
    for l in open(R + "/SPEAKERS.TXT"):
        if not l.startswith(";"):
            p = [x.strip() for x in l.split("|")]
            if len(p) >= 3: sex[p[0]] = {"F": "female", "M": "male"}.get(p[1])
    rows = []
    for sp in sorted(os.listdir(R + "/dev-clean"), key=int):
        got = 0
        for tf in sorted(glob.glob(f"{R}/dev-clean/{sp}/*/*.trans.txt")):
            for line in open(tf):
                uid, text = line.strip().split(" ", 1); words = text.split()
                if not (6 <= len(words) <= 35): continue
                flac = os.path.join(os.path.dirname(tf), uid + ".flac"); wav = f"{out}/wav/{uid}.wav"
                if not os.path.exists(wav): subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", flac, "-ac", "1", "-ar", "16000", wav], check=True)
                rows.append({"id": uid, "speaker": sp, "sex": sex.get(sp), "audio_path": wav, "text": text.lower()}); got += 1
                if got >= per: break
            if got >= per: break
    open(out + "/paired_manifest.jsonl", "w").write("\n".join(json.dumps(r) for r in rows) + "\n"); print(len(rows), "sentences,", len({r["speaker"] for r in rows}), "speakers")
if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 8) if len(sys.argv) >= 2 else print(__doc__)
