#!/usr/bin/env python3
"""MJCF against the MuJoCo compiler; BVH against bvhio. usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_motion.py"""
import glob, os, sys, warnings, math
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, mujoco, bvhio
K = f"{R}/formats/kin/"

def chain(src):
    r = run("kinematics", {"type": "AnalyzeChain", "data": src, "compute_workspace": False, "detect_singularities": False})
    return r.get("analysis"), r.get("error")

for p in sorted(glob.glob(K + "*.xml")):
    name = os.path.basename(p)
    a, e = chain({"MJCF": {"file_path": p}})
    try: m = mujoco.MjModel.from_xml_path(p)
    except Exception as x: print(name, "reference:", str(x)[:80]); continue
    if not a: print(name, "ours:", e); continue
    J = {j["name"]: j for j in a["joints"]}
    kinds = {0: "Floating", 1: "Spherical", 2: "Prismatic", 3: "Revolute"}
    bad = {"type": [], "axis": [], "range": [], "missing": []}
    named = 0
    for i in range(m.njnt):
        n = mujoco.mj_id2name(m, mujoco.mjtObj.mjOBJ_JOINT, i)
        if not n: continue
        named += 1
        j = J.get(n)
        if j is None: bad["missing"].append(n); continue
        jt = m.jnt_type[i]; want = kinds[int(jt)]
        if jt == 3 and not m.jnt_limited[i]: want = "Continuous"
        if j["joint_type"] != want: bad["type"].append((n, j["joint_type"], want))
        if jt in (2, 3) and (j["axis"] is None or any(v is None for v in j["axis"]) or np.abs(np.array(j["axis"]) - m.jnt_axis[i]).max() > 1e-6): bad["axis"].append((n, j["axis"], m.jnt_axis[i].tolist()))
        if m.jnt_limited[i] and jt in (2, 3):
            lo, hi = j["limits"].get("lower"), j["limits"].get("upper")
            if lo is None or max(abs(lo - m.jnt_range[i][0]), abs(hi - m.jnt_range[i][1])) > 1e-6: bad["range"].append((n, (lo, hi), m.jnt_range[i].tolist()))
    motors = a.get("transmissions") or a.get("urdf_transmissions") or []
    print(f"{name}: joints ours {len(a['joints'])} / {m.njnt} ({named} named) | links {len(a['links'])} / {m.nbody} | " + ", ".join(f"{k} wrong {len(v)} {v[:2]}" for k, v in bad.items() if v) + ("all named joints agree" if not any(bad.values()) else ""))

for p in sorted(glob.glob(K + "*.bvh")):
    name = os.path.basename(p)
    a, e = chain({"BVH": {"file_path": p}})
    if not a: print(name, "ours:", e); continue
    root = bvhio.readAsBvh(p)
    joints = [j for j, *_ in root.Root.layout()]
    frames = root.FrameCount
    mine = {l["name"]: l["urdf_elements"]["bvh"] for l in a["links"]}
    off = max(np.abs(np.array(mine[j.Name]["offset_file_units"]) - np.array(list(j.Offset))).max() for j in joints)
    worst = 0.0
    for j in joints:
        series = mine[j.Name]["series"]
        for k, ch in enumerate(mine[j.Name]["channels"]):
            if ch["channel"].endswith("position"):
                ref = np.array([getattr(f.Position, ch["channel"][0].lower()) for f in j.Keyframes])
                worst = max(worst, np.abs(np.array(series[k]) - ref).max() if len(ref) == len(series[k]) else float("inf"))
    n_frames = mine[joints[0].Name]["frames"]
    print(f"{name}: joints {len(mine)} / {len(joints)} | frames {n_frames} / {frames} | worst offset diff {off:.2e} | worst position channel diff {worst:.2e}")
