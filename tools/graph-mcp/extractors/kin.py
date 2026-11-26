"""Kinematic graph from URDF: Robot > Link and Joint nodes; Joint JointConstrains its child Link; the parent Link ParentJoint → joint; FollowedByJoint between
consecutive joints of a chain.
2026-11-26 CONVERGED (operator: the linker links, the extractor extracts, measurement is native): the URDF is READ by the native kinematics engine (urdf.rs via
`AnalyzeChain`). This extractor only builds the graph from that output. Every measure the old Python reader had was ported into the engine first: links, joints,
types, axes, limits, and the visual / collision / inertial presence flags and the robot name. The engine also adds origins, inertia, mass, mimic and dynamics."""
import json, math, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_KINEMATICS_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "kinematics"))
def _num(x): return None if x is None or (isinstance(x, float) and math.isnan(x)) else x
def _jt(t): return t.lower() if isinstance(t, str) else (t.get("Custom") if isinstance(t, dict) else str(t))
def extract(path):
    p = subprocess.run([BIN], input=json.dumps({"action": {"type": "AnalyzeChain", "data": {"URDF": {"file_path": os.path.abspath(path)}}, "compute_workspace": False, "detect_singularities": False}}), capture_output=True, text=True, timeout=3600)
    j = json.loads(p.stdout or "{}")
    if not j.get("success"): raise RuntimeError(f"native URDF read failed: {j.get('error') or p.stderr[-300:]}")
    a = j["analysis"]; links, joints = a.get("links", []), a.get("joints", [])
    robot = next((l.get("urdf_elements", {}).get("robot") for l in links if l.get("urdf_elements")), None) or os.path.basename(path)
    g = G(); rb = g.node("Robot", robot, "URDF robot", engine="native kinematics (urdf.rs)")
    lid = {}
    for l in links:
        el = l.get("urdf_elements") or {}
        lid[l["link_id"]] = g.node("Link", l["name"], "link", has_visual=el.get("visual"), has_collision=el.get("collision"), has_inertial=el.get("inertial"), mass_kg=_num(l.get("mass_kg")), cog_mm=l.get("cog_mm"), is_base=l.get("is_base"))
    jn = []
    for jt in joints:
        lim = jt.get("limits") or {}; t = _jt(jt.get("joint_type"))
        par = next((l["name"] for l in links if l["link_id"] == jt.get("parent_link_id")), None); ch = next((l["name"] for l in links if l["link_id"] == jt.get("child_link_id")), None)
        n = g.node("Joint", jt["name"], f"{t} joint {par} -> {ch}", joint_type=t, axis=jt.get("axis"), lower=_num(lim.get("lower")), upper=_num(lim.get("upper")), origin_mm=jt.get("origin_mm"), rpy_rad=jt.get("orientation_rpy_rad"))
        g.edge(rb, n, "ChainContainsJoint")
        if jt.get("parent_link_id") in lid: g.edge(lid[jt["parent_link_id"]], n, "ParentJoint")
        if jt.get("child_link_id") in lid: g.edge(n, lid[jt["child_link_id"]], "JointConstrains")
        jn.append((n, jt.get("parent_link_id"), jt.get("child_link_id")))
    for x, _, xc in jn:
        for y, yp, _ in jn:
            if yp == xc: g.edge(x, y, "FollowedByJoint")
    return g.out([f"URDF {os.path.basename(path)}: {len(links)} links, {len(joints)} joints (native read)."], entry_points=[rb])
