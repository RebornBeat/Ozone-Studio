# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-26). The pre-convergence Python
# extractor, kept because kin.py (native kinematics URDF reader) depends on a native binary not yet built. Nothing new is built here; retired after the converged extractor has
# run on the same files and its graphs were compared (recorded). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Kinematic graph from URDF: Robot > Link and Joint nodes; Joint JointConstrains its child Link, parent Link Contains joint chain via FollowedByJoint order between consecutive joints of a chain."""
import os, xml.etree.ElementTree as ET
from graph_extract import G

def extract(path):
    root = ET.parse(path).getroot(); g = G()
    rb = g.node("Robot", root.get("name", os.path.basename(path)), "URDF robot")
    links = {}
    for l in root.findall("link"):
        links[l.get("name")] = g.node("Link", l.get("name"), "link", has_visual=l.find("visual") is not None, has_collision=l.find("collision") is not None, has_inertial=l.find("inertial") is not None); g.edge(rb, links[l.get("name")], "ChainContainsLink")
    joints = []
    for j in root.findall("joint"):
        ax = j.find("axis"); lim = j.find("limit"); par = j.find("parent").get("link"); ch = j.find("child").get("link")
        jn = g.node("Joint", j.get("name"), f"{j.get('type')} joint {par} -> {ch}", joint_type=j.get("type"), axis=ax.get("xyz") if ax is not None else None,
                    lower=float(lim.get("lower")) if lim is not None and lim.get("lower") else None, upper=float(lim.get("upper")) if lim is not None and lim.get("upper") else None)
        g.edge(rb, jn, "ChainContainsJoint")
        if par in links: g.edge(links[par], jn, "ParentJoint")
        if ch in links: g.edge(jn, links[ch], "JointConstrains")
        joints.append((jn, par, ch))
    for a, _, ach in joints:
        for b, bpar, _ in joints:
            if bpar == ach: g.edge(a, b, "FollowedByJoint")
    return g.out([f"URDF {os.path.basename(path)}: {len(links)} links, {len(joints)} joints."], entry_points=[rb])
