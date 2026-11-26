#!/usr/bin/env python3
"""F3 GATE (written 2026-11-25, EDITED — not run). How a default-OFF loop gets judged: THIS script turns the loop on ONLY in its own child processes
(`OZONE_FEEDBACK_VIDEO=on` in the subprocess environment — production stays off) and scores OPEN-LOOP vs WITH-FEEDBACK on the same videos against hand-labelled cuts
(e.g. RAI / BBC Planet Earth shot-boundary sets — downloaded only through quarantine / download_check). Open loop = the clip-threshold boundaries; with feedback = those
plus the candidate cuts near audio onsets. A detected cut matches a labelled one within ±2 frames. Reports precision / recall / F1 per video and pooled, and the paired
bootstrap 95 % interval of the F1 gain; `adopt_feedback` only when that interval excludes 0 on the positive side (then the operator flips the production default).
Audio onsets come from the audio pipeline (`Analyze` events) of the same file. Usage: eval_video_feedback.py <out.json> <videos_dir> <labels.json {video: [cut_s,…]}>"""
import json, os, random, subprocess, sys
VB = os.environ.get("OZONE_VIDEO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "video"))
AB = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
def onsets(path):
    j = json.loads(subprocess.run([AB, "--input", json.dumps({"action": {"type": "Analyze", "audio_data": {"FilePath": path}, "detect_events": True}})], capture_output=True, text=True, timeout=7200).stdout)
    res = j.get("result") or {}; return [float(e.get("start_time", e.get("start", 0))) for e in (res.get("audio_events") or [])]
def cuts(path, ons):
    env = {**os.environ, "OZONE_FEEDBACK_VIDEO": "on"}   # the loop is ON only here, inside the gate
    j = json.loads(subprocess.run([VB], input=json.dumps({"action": {"type": "MeasureFile", "path": path, "audio_onsets_s": ons}}), capture_output=True, text=True, env=env, timeout=86400).stdout)
    if not j.get("success"): raise RuntimeError(j.get("error"))
    r = j["result"]; base = r["shot_boundaries_s"]; return base, sorted(set(base) | set(r.get("candidate_cuts_near_audio_onsets_s", []))), r["fps"]
def f1(det, gt, tol):
    tp_d = sum(1 for d in det if any(abs(d - g) <= tol for g in gt)); tp_g = sum(1 for g in gt if any(abs(d - g) <= tol for d in det))
    p = tp_d / len(det) if det else 0.0; r = tp_g / len(gt) if gt else 0.0; return p, r, (2 * p * r / (p + r) if p + r else 0.0)
def main(a):
    out, vd, labels = a[0], a[1], json.load(open(a[2])); rows = []
    for v, gt in labels.items():
        p = os.path.join(vd, v)
        if not os.path.exists(p): continue
        base, fb, fps = cuts(p, onsets(p)); tol = 2.0 / fps; rows.append({"video": v, "open_loop": f1(base, gt, tol), "feedback": f1(fb, gt, tol)})
    diffs = [r["feedback"][2] - r["open_loop"][2] for r in rows]; rnd = random.Random(5)
    bs = sorted(sum(diffs[rnd.randrange(len(diffs))] for _ in diffs) / len(diffs) for _ in range(1000)) if diffs else []
    rep = {"videos": len(rows), "f1_gain_ci95": [bs[25], bs[975]] if bs else None, "adopt_feedback": bool(bs and bs[25] > 0), "rows": rows}
    json.dump(rep, open(out, "w"), indent=1); print({k: rep[k] for k in ("videos", "f1_gain_ci95", "adopt_feedback")})
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
