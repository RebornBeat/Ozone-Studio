#!/usr/bin/env python3
"""F2 GATE (written 2026-11-25, EDITED — not run): does feeding the collinear relationship back into the line finder HELP? On a dataset of images with hand-labelled
line segments (e.g. the York Urban line-segment database — downloaded only through quarantine / download_check; ground truth read with the NATIVE .mat reader), run
the native VisionStudy with and without `refine_lines` and score both against the labels: a detected segment MATCHES a label when their directions differ ≤ 2° and the
mean distance of the detected endpoints to the labelled line is ≤ 2 px, with ≥ 50 % overlap along it. Reports precision, recall, F1 and false lines per image and pooled,
paired bootstrap interval of the F1 difference. The loop is ADOPTED (default on) only if the F1 interval excludes 0 on the positive side; otherwise it stays off and is
recorded (doctrine: gated feedback). Usage: eval_lines_feedback.py <out.json> <images_dir> <labels_dir> [--label-var lines]"""
import json, math, os, random, subprocess, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared"))
from native_mat import loadmat
BIN = os.environ.get("OZONE_IMAGE_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "image"))
def study(p, refine):
    j = json.loads(subprocess.run([BIN], input=json.dumps({"action": {"type": "VisionStudy", "path": p, "lines": True, "refine_lines": refine}}), capture_output=True, text=True, timeout=3600).stdout)
    if not j.get("success"): raise RuntimeError(j.get("error"))
    L = j["result"]["lines"]; segs = L["segments"]
    if refine and L.get("refined"):
        used = {m for r in L["refined"]["lines"] for m in r["members"]}; segs = [s for i, s in enumerate(segs) if i not in used] + [r["segment"] for r in L["refined"]["lines"]]
    return segs
def match(d, g):
    ang = lambda s: math.degrees(math.atan2(s[3] - s[1], s[2] - s[0])) % 180
    da = abs(ang(d) - ang(g)); da = min(da, 180 - da)
    if da > 2: return False
    gx, gy = g[2] - g[0], g[3] - g[1]; gl = math.hypot(gx, gy) or 1e-9; ux, uy = gx / gl, gy / gl
    dist = lambda x, y: abs((x - g[0]) * -uy + (y - g[1]) * ux)
    if (dist(d[0], d[1]) + dist(d[2], d[3])) / 2 > 2: return False
    t = sorted([((d[0] - g[0]) * ux + (d[1] - g[1]) * uy), ((d[2] - g[0]) * ux + (d[3] - g[1]) * uy)]); ov = max(0.0, min(t[1], gl) - max(t[0], 0.0))
    return ov >= 0.5 * min(gl, t[1] - t[0] or 1e-9)
def score(det, gt):
    tp_d = sum(1 for d in det if any(match(d, g) for g in gt)); tp_g = sum(1 for g in gt if any(match(d, g) for d in det))
    p = tp_d / len(det) if det else 0.0; r = tp_g / len(gt) if gt else 0.0; return p, r, (2 * p * r / (p + r) if p + r else 0.0), len(det) - tp_d
def main(a):
    out, imgs, labs = a[0], a[1], a[2]; var = a[a.index("--label-var") + 1] if "--label-var" in a else "lines"; rows = []
    for f in sorted(os.listdir(imgs)):
        if not f.lower().endswith((".jpg", ".png")): continue
        lp = os.path.join(labs, os.path.splitext(f)[0] + ".mat")
        if not os.path.exists(lp): continue
        gt = [list(map(float, r)) for r in __import__("numpy").asarray(loadmat(lp)[var]).reshape(-1, 4)]
        o, n = score(study(os.path.join(imgs, f), False), gt), score(study(os.path.join(imgs, f), True), gt); rows.append({"image": f, "open_loop": o, "feedback": n})
    diffs = [r["feedback"][2] - r["open_loop"][2] for r in rows]; rnd = random.Random(5); bs = sorted(sum(diffs[rnd.randrange(len(diffs))] for _ in diffs) / len(diffs) for _ in range(1000)) if diffs else []
    rep = {"images": len(rows), "mean_f1_open": sum(r["open_loop"][2] for r in rows) / max(1, len(rows)), "mean_f1_feedback": sum(r["feedback"][2] for r in rows) / max(1, len(rows)), "f1_diff_ci95": [bs[25], bs[975]] if bs else None, "rows": rows}
    rep["adopt_feedback"] = bool(bs and bs[25] > 0); json.dump(rep, open(out, "w"), indent=1); print({k: rep[k] for k in ("images", "mean_f1_open", "mean_f1_feedback", "f1_diff_ci95", "adopt_feedback")})
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
