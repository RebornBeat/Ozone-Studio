"""Video timeline graph from the video study's real cut detection: Video > Shot nodes (Precedes chain; length, exposure, camera-motion kind), Cut nodes between shots (luma / warmth jump), and
per-shot KEYFRAME features from the image modality's ArtStudy (value key, light side, colour temperature) when the image pipeline binary is available (OZONE_IMAGE_PIPELINE or
<root>/target/pipelines/release/image). Edges: Contains, Precedes (shot -> cut -> shot), SimilarTo{kind: same value key} between non-adjacent shots with the same key + temperature relationship."""
import json, os, subprocess, sys, tempfile
from collections import Counter
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "craft-mcp"))
from studies import video as V
from graph_extract import G
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
def art(img_path):
    exe = os.environ.get("OZONE_IMAGE_PIPELINE") or os.path.join(ROOT, "target", "pipelines", "release", "image")
    if not os.path.exists(exe): return None
    r = subprocess.run([exe], input=json.dumps({"action": {"type": "ArtStudy", "image_data": {"FilePath": img_path}}}), capture_output=True, text=True, timeout=60)
    try: return json.loads(r.stdout)["result"]
    except Exception: return None
def extract(path):
    r = V.study(path); fps = r["stream"]["fps"]; g = G(); dur = r["stream"]["duration"]
    # GROUPED transitions (hard cuts, dissolves, fades) when the study provides them — on the real Sintel trailer the raw detector reported 166 "cuts" (flashes / fast motion) and the grouped
    # transitions are 14 (found against PySceneDetect); the raw list is the fallback for older study output.
    trans = r.get("transitions") or [{"kind": "hard cut", "start_s": c, "end_s": c, "frames": 1} for c in r["cut_times_s"]]
    root = g.node("Video", os.path.basename(path), f"{r['stream']['width']}x{r['stream']['height']} at {fps:g} fps, {dur:.1f} s, {len(trans) + 1} shots, {len(trans)} transitions", **{k: r["stream"][k] for k in ("width", "height", "fps", "duration")}, transitions=len(trans))
    bounds = [0.0] + [t["start_s"] for t in trans]; ends = [t["end_s"] for t in trans] + [dur]
    sn = []; keyed = 0
    with tempfile.TemporaryDirectory() as td:
        for i, (a, b) in enumerate(zip([0.0] + [t["end_s"] for t in trans], [t["start_s"] for t in trans] + [dur])):
            mid = (a + b) / 2; props = {"start_s": round(a, 3), "end_s": round(b, 3), "seconds": round(max(0.0, b - a), 3)}
            if i < 60:
                png = os.path.join(td, f"k{i}.png")
                subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-ss", f"{mid:.3f}", "-i", path, "-frames:v", "1", "-y", png], capture_output=True, timeout=60)
                art_r = art(png) if os.path.exists(png) else None
                if art_r:
                    k = art_r.get("art_study", art_r); props.update(value_key=k["value"]["key"], light_side=k["light"]["side"], temperature=k["colour_temperature"]["relationship"], notan_dark_share=round(k["value"]["notan_dark_share"], 3)); keyed += 1
            n = g.node("Shot", f"shot {i + 1}", f"{b - a:.2f} s from {a:.2f} s", **props); g.edge(root, n, "Contains"); sn.append(n)
    for i, t in enumerate(trans):
        c = g.node("Transition", f"{t['kind']} {i + 1}", f"{t['kind']} at {t['start_s']:.2f} s", **{k: v for k, v in t.items() if isinstance(v, (int, float, str))}); g.edge(root, c, "Contains"); g.edge(sn[i], c, "Precedes"); g.edge(c, sn[i + 1], "Precedes")
    for i in range(len(sn)):
        for j in range(i + 2, len(sn)):
            a_, b_ = g.nodes[sn[i] - 1]["properties"], g.nodes[sn[j] - 1]["properties"]
            if a_.get("value_key") and a_.get("value_key") == b_.get("value_key") and a_.get("temperature") == b_.get("temperature"): g.edge(sn[i], sn[j], "SimilarTo", kind="same value key and colour temperature")
    kinds = Counter(t["kind"] for t in trans)
    return g.out([f"Video {os.path.basename(path)}: {len(sn)} shots, {len(trans)} transitions ({dict(kinds)}), {keyed} keyframes analysed with ArtStudy."], average_shot_length_s=round(dur / (len(trans) + 1), 3), raw_cuts=len(r["cuts"]), entry_points=[root])
