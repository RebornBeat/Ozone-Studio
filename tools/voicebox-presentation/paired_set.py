#!/usr/bin/env python3
"""Paired set builder (written 2026-11-23, NOT yet run; checklist item 1 of VOICE_BASELINE_DEFAULT_ACCEPTANCE_AND_PIPER_CAPTURE_2026-11-23.md): for N real LibriSpeech dev-clean utterances
(real recording + its transcript) render the SAME text with the engine and with Piper, measure all three with the validated ruler and score WER with Whisper. Output: a manifest
(JSONL: id, text, real_path, engine_path, piper_path), per-voice measure rows (corpus_baseline window_row), and a summary. Real text = the corpus's own transcript (lower-case, ASR-normalised
when scoring). Usage: paired_set.py <librispeech_root> <n> <outdir> [--engine-bin <path>] [--piper-bin <path> --piper-model <onnx>]"""
import glob, json, os, subprocess, sys, base64
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ears-mcp"))
import corpus_baseline as CB
import intelligibility_wer as W

def pick(root, n):
    out = []
    for spk in sorted(os.listdir(root), key=int):
        for ch in sorted(os.listdir(f"{root}/{spk}"))[:1]:
            tf = glob.glob(f"{root}/{spk}/{ch}/*.trans.txt")[0]
            for line in open(tf).read().splitlines()[:max(1, n // 40 + 1)]:
                fid, txt = line.split(" ", 1)
                if 6 <= len(txt.split()) <= 25: out.append({"id": fid, "text": txt.lower(), "real_path": f"{root}/{spk}/{ch}/{fid}.flac", "speaker": "ls-" + spk})
    return out[:n]

def render_engine(binary, text, out, params):
    r = subprocess.run([binary, "--input", json.dumps({"action": "Speak", "text": text, "voice": "avb", "speed": 1.0, "play_locally": False, "profile_params": params})], capture_output=True, text=True, timeout=300)
    open(out, "wb").write(base64.b64decode(json.loads(r.stdout.strip().splitlines()[-1])["audio_base64"]))

def render_piper(piper, model, text, out):
    subprocess.run([piper, "--model", model, "--output_file", out], input=text, text=True, check=True, timeout=300)

def main(a):
    root, n, outd = a[1], int(a[2]), a[3]; os.makedirs(outd, exist_ok=True)
    eng = a[a.index("--engine-bin") + 1] if "--engine-bin" in a else "target/pipelines/release/voice"
    piper = a[a.index("--piper-bin") + 1] if "--piper-bin" in a else None; model = a[a.index("--piper-model") + 1] if "--piper-model" in a else None
    params = {"breathiness": 0.08, "brightness": 0.5, "f0_hz": 130.0, "intensity": 0.8, "intonation": 1.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
    items = pick(root, n); man = open(f"{outd}/paired_manifest.jsonl", "w"); rows = open(f"{outd}/paired_measures.jsonl", "w"); summ = {"n": len(items)}
    for it in items:
        e = f"{outd}/{it['id']}_engine.wav"; render_engine(eng, it["text"], e, params); it["engine_path"] = e
        if piper and model:
            p = f"{outd}/{it['id']}_piper.wav"; render_piper(piper, model, it["text"], p); it["piper_path"] = p
        man.write(json.dumps(it) + "\n"); man.flush()
        for kind in ("real", "engine", "piper"):
            path = it.get(kind + "_path")
            if path: rows.write(json.dumps(CB.window_row(CB.S.load(path), CB.S.SR, {"id": it["id"], "voice": kind, "speaker": it["speaker"], "corpus": "paired"})) + "\n")
    man.close(); rows.close()
    for kind in ("real", "engine", "piper"):
        sel = [(it[kind + "_path"], it["text"]) for it in items if it.get(kind + "_path")]
        if sel: e, w, _ = W.score(sel); summ[kind + "_wer"] = round(e / max(1, w), 3)
    json.dump(summ, open(f"{outd}/paired_summary.json", "w"), indent=1); print(summ)

if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 4 else print(__doc__)
