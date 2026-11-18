"""Kinematics study — what robot-kinematics courses teach a person to check, measured from a DH chain (JSON) or a URDF file (read-only; numpy).
Sources (web, 2026-11-18; course notes of uneven depth — Ohio State notes and the Seeed course were the stronger ones): arXiv 2211.15093 "Robot Kinematics", Carleton MECH4503, UQ METR4202 L3,
haijunsu-osu lecture, Seeed "rebot physical AI" ch. 24, slama.dev robotics notes, Ohio notes book. They agree on: forward kinematics = joint values -> end-effector pose (unique); inverse
kinematics may have several solutions or none; Denavit-Hartenberg gives 4 numbers per joint; v = J(q) q-dot; a SINGULARITY is where the Jacobian loses rank (a degree of freedom is lost; boundary
singularities sit at the workspace edge); workspace (pose) is distinct from joint space; joint limits matter; manipulability comes late in the syllabus (Spong recommended). The searches gave almost
nothing on URDF specifics and only passing mentions of degrees of freedom.
Measured: DOF (movable joints) | joint-limit ranges | forward kinematics at the zero pose | numerical position Jacobian at a pose: rank, singular values, condition number, Yoshikawa manipulability
sqrt(det(J J^T)) | Monte-Carlo over the joint limits: reach (max distance from base), workspace bounding box, SINGULAR SHARE (samples where sigma_min/sigma_max < 0.01).
URDF: joint types, limits, axes, origins parsed; chain FK uses origin xyz/rpy and axis (revolute/prismatic/fixed).
NOT computed: inverse kinematics solutions, orientation Jacobian, dynamics, collision / self-collision, trajectory feasibility."""
import json, math
import numpy as np
import xml.etree.ElementTree as ET


def dh(a, alpha, d, theta):
    ct, st, ca, sa = math.cos(theta), math.sin(theta), math.cos(alpha), math.sin(alpha)
    return np.array([[ct, -st * ca, st * sa, a * ct], [st, ct * ca, -ct * sa, a * st], [0, sa, ca, d], [0, 0, 0, 1.0]])


def rpy(r, p, y):
    cr, sr, cp, sp, cy, sy = math.cos(r), math.sin(r), math.cos(p), math.sin(p), math.cos(y), math.sin(y)
    return np.array([[cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr], [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr], [-sp, cp * sr, cp * cr]])   # REAL-DATA FIX: the third row was [-sp, cp, cr*cp] (rpy(0,0,0) was not the identity); found by an independent forward-kinematics check on the real R2D2 URDF


def axis_rot(ax, th):
    ax = np.array(ax, float); ax /= (np.linalg.norm(ax) or 1.0)
    K = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
    return np.eye(3) + math.sin(th) * K + (1 - math.cos(th)) * K @ K


class Chain:
    """joints: list of dicts {type: revolute|prismatic|fixed, limits:[lo,hi], dh:[a,alpha,d,theta] | (origin_xyz, origin_rpy, axis)}"""
    def __init__(self, joints):
        self.j = joints
        self.movable = [i for i, j in enumerate(joints) if j["type"] in ("revolute", "prismatic", "continuous")]

    def fk(self, q):
        T = np.eye(4); k = 0
        for j in self.j:
            mov = j["type"] in ("revolute", "prismatic", "continuous")
            v = q[k] if mov else 0.0
            if mov: k += 1
            if "dh" in j:
                a, al, d, th = j["dh"]
                T = T @ dh(a, al, d + (v if j["type"] == "prismatic" else 0.0), th + (v if j["type"] != "prismatic" else 0.0))
            else:
                M = np.eye(4); M[:3, :3] = rpy(*j.get("origin_rpy", [0, 0, 0])); M[:3, 3] = j.get("origin_xyz", [0, 0, 0]); T = T @ M
                if mov:
                    A = np.eye(4)
                    if j["type"] == "prismatic": A[:3, 3] = np.array(j.get("axis", [1, 0, 0]), float) * v
                    else: A[:3, :3] = axis_rot(j.get("axis", [0, 0, 1]), v)
                    T = T @ A
        return T

    def jac(self, q, eps=1e-6):
        p0 = self.fk(q)[:3, 3]; J = np.zeros((3, len(q)))
        for i in range(len(q)):
            q2 = np.array(q, float); q2[i] += eps
            J[:, i] = (self.fk(q2)[:3, 3] - p0) / eps
        return J


def metrics(chain, q, samples=3000, seed=1):
    J = chain.jac(q)
    sv = np.linalg.svd(J, compute_uv=False)
    man = float(math.sqrt(max(np.linalg.det(J @ J.T), 0.0))) if J.shape[1] >= J.shape[0] else float(np.prod(sv))
    rank = int((sv > 1e-5 * (sv.max() or 1)).sum())
    return {"rank": rank, "singular_values": [round(float(x), 6) for x in sv], "condition": (round(float(sv.max() / sv.min()), 3) if sv.min() > 1e-9 else None), "manipulability": round(man, 6)}


def study_chain(chain, samples=3000, seed=1):
    rng = np.random.default_rng(seed)
    lim = []
    for i in chain.movable:
        l = chain.j[i].get("limits") or ([-math.pi, math.pi] if chain.j[i]["type"] != "prismatic" else [0.0, 1.0])
        lim.append(l)
    n = len(lim)
    q0 = np.zeros(n)
    pts, sing = [], 0
    for _ in range(samples):
        q = np.array([rng.uniform(a, b) for a, b in lim])
        pts.append(chain.fk(q)[:3, 3])
        sv = np.linalg.svd(chain.jac(q), compute_uv=False)
        if sv.max() > 0 and sv.min() / sv.max() < 0.01: sing += 1
    P = np.array(pts)
    base = chain.fk(q0)[:3, 3]
    return {"dof": n, "joint_limits": lim, "fk_zero_pose": [round(float(x), 4) for x in chain.fk(q0)[:3, 3]], "jacobian_at_zero_pose": metrics(chain, q0),
            "reach_max_from_origin": round(float(np.linalg.norm(P, axis=1).max()), 4), "workspace_bbox_min": [round(float(x), 3) for x in P.min(0)], "workspace_bbox_max": [round(float(x), 3) for x in P.max(0)],
            "singular_share": round(sing / samples, 4), "samples": samples}


def parse_urdf(path):
    root = ET.parse(path).getroot()
    out = []
    for j in root.findall("joint"):
        t = j.get("type", "fixed")
        o = j.find("origin"); ax = j.find("axis"); lm = j.find("limit")
        pa = j.find("parent"); ch = j.find("child")
        out.append({"name": j.get("name"), "type": t, "parent": pa.get("link") if pa is not None else None, "child": ch.get("link") if ch is not None else None, "origin_xyz": [float(x) for x in (o.get("xyz", "0 0 0").split() if o is not None else [0, 0, 0])],
                    "origin_rpy": [float(x) for x in (o.get("rpy", "0 0 0").split() if o is not None else [0, 0, 0])],
                    "axis": [float(x) for x in (ax.get("xyz", "1 0 0").split() if ax is not None else [1, 0, 0])],   # URDF spec: the default axis is (1, 0, 0) (was (0, 0, 1): REAL-DATA FIX)
                    "limits": [float(lm.get("lower", -math.pi)), float(lm.get("upper", math.pi))] if lm is not None and t != "continuous" else None})
    return out


def urdf_chains(joints):
    """REAL-DATA ADDITION: a URDF is a TREE (links joined by parent/child joints), not a serial chain. The first version composed every joint in FILE ORDER, so R2D2's wheels, gripper and head were
    stacked end to end ("reach 3.3 m" for a 1 m robot, found by running the real urdf_tutorial R2D2 file). Returns (root links, [(leaf link, [joints root->leaf])])."""
    by_parent, kids = {}, set()
    for j in joints:
        if j.get("parent") is None or j.get("child") is None:
            return [], []
        by_parent.setdefault(j["parent"], []).append(j); kids.add(j["child"])
    roots = [l for l in by_parent if l not in kids]
    chains = []
    def walk(link, path):
        nxt = by_parent.get(link, [])
        if not nxt:
            chains.append((link, path)); return
        for j in nxt:
            walk(j["child"], path + [j])
    for r in roots:
        walk(r, [])
    return roots, chains


def study(path):
    if path.lower().endswith(".urdf"):
        joints = parse_urdf(path); src = "URDF"
    else:
        with open(path, encoding="utf8") as fh: joints = json.load(fh)["joints"]; src = "DH JSON"
    roots, chains = urdf_chains(joints) if src == "URDF" else ([], [])
    tree = None
    if chains:
        per = []
        for leaf, js in chains:
            c = Chain(js)
            if not c.movable:
                per.append({"leaf_link": leaf, "joints": [j["name"] for j in js], "dof": 0}); continue
            st = study_chain(c, samples=600)
            per.append({"leaf_link": leaf, "joints": [j["name"] for j in js], "dof": st["dof"], "fk_zero_pose": st["fk_zero_pose"], "reach_max_from_origin": st["reach_max_from_origin"]})
        main_leaf = max((p_ for p_ in per if p_["dof"] > 0), key=lambda p_: (p_["dof"], len(p_["joints"])), default=None)
        tree = {"root_links": roots, "leaf_links": [l for l, _ in chains], "chains": per, "main_chain_leaf": main_leaf["leaf_link"] if main_leaf else None,
                "note": "joints are composed along parent/child links; the top-level fields describe the main (highest-DOF) chain"}
        js_main = dict(chains)[main_leaf["leaf_link"]] if main_leaf else chains[0][1]
        ch = Chain(js_main)
    else:
        ch = Chain(joints)
    r = study_chain(ch)
    if tree: r["tree"] = tree
    r["source"] = src; r["joint_types"] = {t: sum(1 for j in joints if j["type"] == t) for t in {j["type"] for j in joints}}
    r["not_computed"] = ["inverse kinematics solutions", "orientation Jacobian", "dynamics", "collision / self-collision", "trajectory feasibility"]
    return r
