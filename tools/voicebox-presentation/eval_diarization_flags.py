#!/usr/bin/env python3
"""F5 GATE (written 2026-11-26, EDITED, not run). Is the audio pipeline's `diarization_review` flag worth reviewing? The flag changes no measurement; it only nominates
segments. So the gate asks whether a flagged segment is MORE LIKELY to be really wrong than an average segment, judged against human diarization truth (RTTM). Data
(AMI / VoxConverse / DIHARD dev sets) comes only through quarantine / download_check.

Per file:
  - Audio `Analyze`, then `CreateGraph` (the flags are written when the graph is built). The gate's graphs are recorded like any graph: provenance, not pollution.
  - Each Segment node (time_range, speaker_id) gets its TRUE speaker: the RTTM speaker with the largest time overlap, or none when nothing overlaps (non-speech).
  - System speakers are mapped to true speakers by majority overlap duration (the standard greedy optimal-overlap mapping, done per system label).
  - A segment is WRONG when it has no true speaker, or its true speaker differs from its system label's mapped speaker.

Report:
  - Per file and pooled: flagged, wrong, base error rate P(wrong), flag precision P(wrong | flagged), flag recall P(flagged | wrong).
  - The lift = precision − base rate, with a 95 % file-level bootstrap interval.
  - `flags_informative` is true only when that interval lies above 0. The operator decides from it whether F5 flags are shown or reviewed (capture §8). Nothing here
    flips a default.

FOUND WHILE WRITING THIS GATE: native diarization is ABSENT. `diarize_audio` returns ABSENT_DIARIZATION, so no native Segment carries a `speaker_id` and the F5 flag
cannot fire on native analyses. Until a diarizer feeds speaker labels (a capability gap: native diarization, recorded in capture §11), every file reports
"not applicable" with that reason. The gate never reports a pass or fail over zero labelled segments.

Usage: eval_diarization_flags.py <out.json> <audio_dir> <rttm_dir>   (each <name>.<ext> is paired with <rttm_dir>/<name>.rttm; every file is used, no cap)"""
import glob, json, os, random, subprocess, sys
AB = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
EXT = (".wav", ".flac", ".mp3", ".ogg", ".m4a")

def run(action):
    p = subprocess.run([AB, "--input", json.dumps({"action": action})], capture_output=True, text=True, timeout=86400)
    j = json.loads(p.stdout or "{}")
    if not j.get("success"): raise RuntimeError(j.get("error") or p.stderr[-300:])
    return j["result"]

def rttm(path):
    out = []
    for line in open(path):
        w = line.split()
        if len(w) >= 8 and w[0] == "SPEAKER": out.append((float(w[3]), float(w[3]) + float(w[4]), w[7]))
    return out

def overlap(a0, a1, b0, b1): return max(0.0, min(a1, b1) - max(a0, b0))

def score_file(audio, truth):
    analysis = run({"type": "Analyze", "audio_data": {"FilePath": audio}, "diarize": True, "detect_events": True})   # diarize: the speaker labels the flag is about
    graph = run({"type": "CreateGraph", "analysis": analysis, "project_id": 0, "graph_name": f"F5 gate {os.path.basename(audio)}"})
    segs = []
    for n in graph.get("nodes", []):
        tr, pr = n.get("time_range") or {}, n.get("properties") or {}
        if n.get("node_type") != "Segment" or "start" not in tr or not pr.get("speaker_id"): continue
        ov = {}
        for t0, t1, spk in truth: o = overlap(tr["start"], tr["end"], t0, t1); ov[spk] = ov.get(spk, 0.0) + o
        best = max(ov.items(), key=lambda kv: kv[1]) if ov else (None, 0.0)
        segs.append({"start": tr["start"], "end": tr["end"], "sys": pr["speaker_id"], "true": best[0] if best[1] > 0 else None, "ov": ov, "flag": bool(pr.get("diarization_review"))})
    if not segs: raise RuntimeError("not applicable: no Segment carries a speaker_id (native diarization is absent — ABSENT_DIARIZATION); the F5 flag cannot fire, so there is nothing to score")
    # system label → true speaker by total overlap
    tot = {}
    for s in segs:
        for spk, o in s["ov"].items(): tot.setdefault(s["sys"], {}).setdefault(spk, 0.0); tot[s["sys"]][spk] += o
    mapping = {k: max(v.items(), key=lambda kv: kv[1])[0] for k, v in tot.items() if v and max(v.values()) > 0}
    for s in segs: s["wrong"] = s["true"] is None or mapping.get(s["sys"]) != s["true"]; del s["ov"]
    n, f, w = len(segs), sum(s["flag"] for s in segs), sum(s["wrong"] for s in segs); fw = sum(s["flag"] and s["wrong"] for s in segs)
    return {"segments": n, "flagged": f, "wrong": w, "flagged_and_wrong": fw, "mapping": mapping}

def rates(r):
    base = r["wrong"] / r["segments"] if r["segments"] else None; prec = r["flagged_and_wrong"] / r["flagged"] if r["flagged"] else None; rec = r["flagged_and_wrong"] / r["wrong"] if r["wrong"] else None
    return base, prec, rec

def main(a):
    out, ad, rd = a[0], a[1], a[2]; rows = []
    for audio in sorted(p for p in glob.glob(os.path.join(ad, "*")) if p.lower().endswith(EXT)):
        t = os.path.join(rd, os.path.splitext(os.path.basename(audio))[0] + ".rttm")
        if not os.path.exists(t): rows.append({"file": os.path.basename(audio), "error": "no RTTM truth"}); continue
        try: rows.append({"file": os.path.basename(audio), **score_file(audio, rttm(t))})
        except Exception as e: rows.append({"file": os.path.basename(audio), "error": repr(e)[:300]})
    ok = [r for r in rows if "error" not in r]
    pool = lambda rs: {k: sum(r[k] for r in rs) for k in ("segments", "flagged", "wrong", "flagged_and_wrong")}
    def lift(rs):
        b, p, _ = rates(pool(rs)); return None if b is None or p is None else p - b
    rnd = random.Random(5); bs = sorted(x for x in (lift([ok[rnd.randrange(len(ok))] for _ in ok]) for _ in range(1000)) if x is not None) if ok else []
    P = pool(ok) if ok else None; base, prec, rec = rates(P) if P else (None, None, None)
    ci = [bs[int(0.025 * len(bs))], bs[min(len(bs) - 1, int(0.975 * len(bs)))]] if len(bs) >= 40 else None
    rep = {"files": len(ok), "errors": len(rows) - len(ok), "pooled": P, "base_error_rate": base, "flag_precision": prec, "flag_recall": rec,
           "lift": None if base is None or prec is None else prec - base, "lift_ci95": ci, "flags_informative": bool(ci and ci[0] > 0), "accept": bool(ci and ci[0] > 0),
           "rule": "a flag is informative when flagged segments are wrong more often than segments in general (file-level bootstrap interval of the lift above 0)", "rows": rows}
    json.dump(rep, open(out, "w"), indent=1); print({k: rep[k] for k in ("files", "errors", "base_error_rate", "flag_precision", "lift_ci95", "flags_informative")})
    os.system(f'{sys.executable} {os.path.join(os.path.dirname(os.path.abspath(__file__)), "record_run.py")} gate {out} --run-name f5-diarization-flags-gate')

if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
