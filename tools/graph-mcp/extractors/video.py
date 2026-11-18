"""Video timeline graph from the video study's real cut detection: Video > Shot nodes (Precedes chain; length, exposure, camera-motion kind), Cut nodes between shots (luma / warmth jump), and
per-shot KEYFRAME features from the image modality's ArtStudy (value key, light side, colour temperature) when the image pipeline binary is available (OZONE_IMAGE_PIPELINE or
<root>/target/pipelines/release/image). Edges: Contains, Precedes (shot -> cut -> shot), SimilarTo{kind: same value key} between non-adjacent shots with the same key + temperature relationship."""
import json, os, subprocess, sys, tempfile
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
    r = V.study(path); fps = r["stream"]["fps"]; g = G()
    root = g.node("Video", os.path.basename(path), f"{r['stream']['width']}x{r['stream']['height']} at {fps:g} fps, {r['stream']['duration']:.1f} s, {r['shot_count']} shots", **{k: r["stream"][k] for k in ("width", "height", "fps", "duration")})
    sn = []; keyed = 0
    with tempfile.TemporaryDirectory() as td:
        for i, s in enumerate(r["shots"]):
            t0 = s["start_frame"] / fps; mid = t0 + s["seconds"] / 2
            props = {k: v for k, v in s.items() if isinstance(v, (int, float, str))}; props["camera_motion"] = s.get("motion", {}).get("kind")
            if i < 60:
                png = os.path.join(td, f"k{i}.png")
                subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-ss", f"{mid:.3f}", "-i", path, "-frames:v", "1", "-y", png], capture_output=True, timeout=60)
                a = art(png) if os.path.exists(png) else None
                if a:
                    k = a.get("art_study", a); props.update(value_key=k["value"]["key"], light_side=k["light"]["side"], temperature=k["colour_temperature"]["relationship"], notan_dark_share=round(k["value"]["notan_dark_share"], 3)); keyed += 1
            n = g.node("Shot", f"shot {i + 1}", f"{s['seconds']:.2f} s from {t0:.2f} s", start_s=round(t0, 3), **props)
            g.edge(root, n, "Contains"); sn.append(n)
    for i in range(len(sn) - 1):
        j = r["cut_consistency"][i] if i < len(r["cut_consistency"]) else {}
        c = g.node("Cut", f"cut {i + 1}", f"cut at frame {j.get('at_frame')}", **{k: v for k, v in j.items() if isinstance(v, (int, float))}); g.edge(sn[i], c, "Precedes"); g.edge(c, sn[i + 1], "Precedes")
    for i in range(len(sn)):
        for j in range(i + 2, len(sn)):
            a, b = g.nodes[sn[i] - 1]["properties"], g.nodes[sn[j] - 1]["properties"]
            if a.get("value_key") and a.get("value_key") == b.get("value_key") and a.get("temperature") == b.get("temperature"): g.edge(sn[i], sn[j], "SimilarTo", kind="same value key and colour temperature")
    return g.out([f"Video {os.path.basename(path)}: {r['shot_count']} shots, {len(r['cuts'])} cuts, {keyed} keyframes analysed with ArtStudy."], average_shot_length_s=r["pacing"]["average_shot_length_s"], entry_points=[root])
