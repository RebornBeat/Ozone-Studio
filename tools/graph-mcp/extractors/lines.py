"""Image LINES graph (opencv): straight line segments traversed as chunks -> Segment nodes (endpoints, length, angle), COLLINEAR CHAINS, PARALLEL relationships and VANISHING POINTS.
Method: Canny edges, probabilistic Hough segments (project choices: min length 5 % of the shorter side, gap 1.5 %, up to 400 longest kept), then
 * Chain: segments whose angles differ by < 4 degrees and whose endpoints are within 2 % of the image diagonal (and lie on the same line) are grouped (Contains; segment Follows segment along the chain);
 * parallel in the IMAGE: angle difference < 2 degrees -> SimilarTo{kind: parallel, angle_diff} (strongest 600 pairs kept; the rest counted in `analysis`);
 * VANISHING POINTS: RANSAC over homogeneous line intersections — a candidate is the intersection of two segment lines; a segment supports it when the angle between the segment and the direction to the
   candidate is < 2.5 degrees; the best supported candidate is accepted when >= 6 segments agree and removed with its supporters, repeated up to 4 times. Vanishing points may lie OUTSIDE the image
   (and at infinity for lines parallel in the image — those are Similar edges, not points). Edges: ConnectedTo{vanishing point} from each supporting segment.
Sources: perspective in the drawing guides (1-/2-point perspective, vanishing points on the horizon line). Truth test: Blender render of a yawed cube above a floor grid, vanishing points computed from the camera geometry."""
import math, os
import numpy as np
from graph_extract import G

def _vision(path, **ops):
    """NATIVE (2026-11-25): the image pipeline's VisionStudy (full resolution) — OpenCV removed."""
    import json as _j, subprocess as _sp
    binp = os.environ.get("OZONE_IMAGE_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "image"))
    r = _sp.run([binp], input=_j.dumps({"action": {"type": "VisionStudy", "path": os.path.abspath(path), **ops}}), capture_output=True, text=True, timeout=86400); jr = _j.loads(r.stdout)
    if not jr.get("success"): raise ValueError(f"native VisionStudy failed: {jr.get('error')}")
    return jr["result"]
def extract(path):
    v = _vision(path, lines=True, refine_lines=os.environ.get("OZONE_FEEDBACK_LINES", "off") == "on")   # F2 is OFF until its gate (eval_lines_feedback.py) passes — doctrine: gated feedback; w0, h0 = v["size"]; w, h = w0, h0; sc = 1.0    # full resolution (the old 900-px downscale removed)
    segs = [tuple(map(float, s_)) for s_ in v["lines"]["segments"]]
    segs.sort(key=lambda s: -math.hypot(s[2] - s[0], s[3] - s[1])); total = len(segs)     # every segment (the [:400] cap removed)
    ang = lambda s: math.degrees(math.atan2(s[3] - s[1], s[2] - s[0])) % 180
    g = G(); root = g.node("Image", os.path.basename(path), f"{w0}x{h0}, {len(segs)} line segments", width=w0, height=h0, scale=sc)
    ids = []
    for i, s in enumerate(segs):
        ids.append(g.node("Segment", f"segment {i + 1}", f"length {math.hypot(s[2]-s[0], s[3]-s[1]) / sc:.0f} px at {ang(s):.0f} deg", x1=s[0] / sc, y1=s[1] / sc, x2=s[2] / sc, y2=s[3] / sc, length=math.hypot(s[2]-s[0], s[3]-s[1]) / sc, angle_deg=round(ang(s), 2)))
        g.edge(root, ids[-1], "Contains")
    # parallel in the image
    par = []
    for i in range(len(segs)):
        for j in range(i + 1, len(segs)):
            d = abs(ang(segs[i]) - ang(segs[j])); d = min(d, 180 - d)
            if d < 2.0: par.append((math.hypot(segs[i][2]-segs[i][0], segs[i][3]-segs[i][1]) + math.hypot(segs[j][2]-segs[j][0], segs[j][3]-segs[j][1]), i, j, d))
    par.sort(reverse=True)
    for _, i, j, d in par: g.edge(ids[i], ids[j], "SimilarTo", kind="parallel", angle_diff=round(d, 3))   # every parallel pair (the [:600] cap removed)
    # chains of collinear touching segments
    diag = math.hypot(w, h); parent = list(range(len(segs)))
    def find(x):
        while parent[x] != x: parent[x] = parent[parent[x]]; x = parent[x]
        return x
    for i in range(len(segs)):
        for j in range(i + 1, len(segs)):
            d = abs(ang(segs[i]) - ang(segs[j])); d = min(d, 180 - d)
            if d < 4.0:
                pts_i = [(segs[i][0], segs[i][1]), (segs[i][2], segs[i][3])]; pts_j = [(segs[j][0], segs[j][1]), (segs[j][2], segs[j][3])]
                if min(math.dist(a, b) for a in pts_i for b in pts_j) < 0.02 * diag:
                    # same LINE: distance of j's endpoints to line i
                    x1, y1, x2, y2 = segs[i]; L = math.hypot(x2 - x1, y2 - y1) or 1
                    off = max(abs((x2 - x1) * (y1 - p[1]) - (x1 - p[0]) * (y2 - y1)) / L for p in pts_j)
                    if off < 0.01 * diag: parent[find(i)] = find(j)
    groups = {}
    for i in range(len(segs)): groups.setdefault(find(i), []).append(i)
    nchain = 0
    for mem in groups.values():
        if len(mem) > 1:
            c = g.node("Chain", f"chain {nchain + 1}", f"{len(mem)} collinear segments", segments=len(mem)); nchain += 1; g.edge(root, c, "Contains")
            for k in mem: g.edge(c, ids[k], "Contains")
    # vanishing points: RANSAC over homogeneous line intersections
    lines = [np.cross([s[0], s[1], 1.0], [s[2], s[3], 1.0]) for s in segs]; lines = [l / (np.linalg.norm(l[:2]) or 1) for l in lines]
    mid = [((s[0] + s[2]) / 2, (s[1] + s[3]) / 2) for s in segs]; remaining = set(range(len(segs))); rng = np.random.default_rng(7); vps = []
    minlen = 0.06 * min(h, w)
    def supporters(p, pool, S=None, M=None):
        S = segs if S is None else S; M = mid if M is None else M
        out = []
        for k in pool:
            s = S[k]; m = np.array(M[k]); d = (p[:2] / p[2] - m) if abs(p[2]) > 1e-9 else p[:2]
            a = math.degrees(math.atan2(d[1], d[0])) % 180; da = abs(a - ang(s)); da = min(da, 180 - da)
            if da < 2.5 and math.hypot(s[2]-s[0], s[3]-s[1]) > minlen: out.append(k)
        return out
    def ransac_best(S, L, M, pool, tries, rg, reject_parallel=False):
        best = (0, None, [])
        for _t in range(tries):
            a, b = rg.choice(pool, 2, replace=False); p = np.cross(L[a], L[b])
            if abs(p[2]) < 1e-9 * max(1.0, np.linalg.norm(p[:2])): continue            # at infinity = parallel in the image: handled by the Similar edges
            ia = abs(ang(S[a]) - ang(S[b])); ia = min(ia, 180 - ia)
            if ia < 4.0: continue
            sup = supporters(p, pool, S, M)
            if len(sup) <= best[0]: continue
            # applied inside the NULLS (the real search below handles a parallel group after the fact and is unchanged): supporters sharing (almost) one angle are a parallel group, not a vanishing point (first found on the Blender floor grid;
            # without it in the nulls their maximum was inflated to 86 by parallel groups and the real points were rejected)
            ag = np.deg2rad([ang(S[k]) * 2 for k in sup]); spr = math.degrees(math.sqrt(max(0.0, -2 * math.log(max(1e-9, math.hypot(np.cos(ag).mean(), np.sin(ag).mean())))))) / 2
            if reject_parallel and spr < 2.0: continue
            best = (len(sup), p, sup)
        return best
    # NULL MODEL (found on real portraits: random edge fields still produce "vanishing points" with 6+ supporters): rotate every segment about its midpoint to a random angle (positions and
    # lengths kept), run the SAME search, and require a real vanishing point to beat the best any random orientation field achieves. The null maximum is reported.
    null_max = 0; null_shuffle_max = 0
    if len(segs) >= 12:
        rn = np.random.default_rng(11)
        for _n in range(30):
            S2 = []
            for k, sg in enumerate(segs):
                half = math.hypot(sg[2] - sg[0], sg[3] - sg[1]) / 2; th = rn.uniform(0, math.pi); m = mid[k]
                S2.append((m[0] - half * math.cos(th), m[1] - half * math.sin(th), m[0] + half * math.cos(th), m[1] + half * math.sin(th)))
            L2 = [np.cross([q[0], q[1], 1.0], [q[2], q[3], 1.0]) for q in S2]; L2 = [l / (np.linalg.norm(l[:2]) or 1) for l in L2]
            null_max = max(null_max, ransac_best(S2, L2, mid, sorted(range(len(segs))), 200, rn, True)[0])
        # SECOND null (convergence, not orientation): keep every segment's angle and length but SHUFFLE where it sits — the orientation histogram survives, any convergence geometry
        # does not. (Found on the real Vermeer: the orientation-only null left 3 "vanishing points" in a picture without linear perspective.)
        for _n in range(30):
            perm = rn.permutation(len(segs)); S3 = []
            for k, sg in enumerate(segs):
                half = math.hypot(sg[2] - sg[0], sg[3] - sg[1]) / 2; th = math.radians(ang(sg)); m = mid[int(perm[k])]
                S3.append((m[0] - half * math.cos(th), m[1] - half * math.sin(th), m[0] + half * math.cos(th), m[1] + half * math.sin(th)))
            L3 = [np.cross([q[0], q[1], 1.0], [q[2], q[3], 1.0]) for q in S3]; L3 = [l / (np.linalg.norm(l[:2]) or 1) for l in L3]
            M3 = [mid[int(perm[k])] for k in range(len(segs))]
            null_shuffle_max = max(null_shuffle_max, ransac_best(S3, L3, M3, sorted(range(len(segs))), 200, rn, True)[0])
    for _ in range(8):
        pool = sorted(remaining)
        if len(pool) < 6: break
        best = ransac_best(segs, lines, mid, pool, 400, rng)
        if best[0] < 6: break
        # lines that are parallel IN THE IMAGE meet at infinity: a candidate whose supporters share (almost) one angle is a parallel group, not a vanishing point (found on the Blender test: the
        # horizontal floor lines produced a bogus finite point 2000 px away with 88 supporters)
        angs = np.deg2rad([ang(segs[k]) * 2 for k in best[2]]); spread = math.degrees(math.sqrt(max(0.0, -2 * math.log(max(1e-9, math.hypot(np.cos(angs).mean(), np.sin(angs).mean())))))) / 2
        if spread < 2.0: remaining -= set(best[2]); continue
        # refine: least-squares intersection of the supporting lines
        A = np.array([lines[k][:2] for k in best[2]]); b_ = -np.array([lines[k][2] for k in best[2]]); sol = np.linalg.lstsq(A, b_, rcond=None)[0]
        vps.append((sol, best[2])); remaining -= set(best[2])
        if len(vps) >= 4: break
    for i, (p, sup) in enumerate(vps):
        n = g.node("VanishingPoint", f"vanishing point {i + 1}", f"at ({p[0] / sc:.0f}, {p[1] / sc:.0f}) px, supported by {len(sup)} segments", x=float(p[0] / sc), y=float(p[1] / sc), supporters=len(sup), inside_image=bool(0 <= p[0] < w and 0 <= p[1] < h), beats_orientation_null=bool(len(sup) > null_max), beats_shuffle_null=bool(len(sup) > null_shuffle_max)); g.edge(root, n, "Contains")
        for k in sup: g.edge(ids[k], n, "ConnectedTo", kind="converges")
    # F2 (2026-11-25): the FEEDBACK result — each refined line (collinear chain re-fit through all its edge pixels) is a RefinedLine node DerivedFrom its member segments; originals stay
    rf = (v["lines"].get("refined") or {})
    for k, rl in enumerate(rf.get("lines", [])):
        x1, y1, x2, y2 = rl["segment"]; rn = g.node("RefinedLine", f"refined line {k + 1}", f"length {math.hypot(x2 - x1, y2 - y1):.0f} px from {len(rl['members'])} segments", x1=x1, y1=y1, x2=x2, y2=y2, members=len(rl["members"]), feedback="collinear re-fit")
        g.edge(root, rn, "Contains")
        for mi in rl["members"]:
            if mi < len(ids): g.edge(rn, ids[mi], "DerivedFrom", relation="collinear")
    return g.out([f"Image lines {os.path.basename(path)}: {len(segs)} segments ({total} found), {nchain} collinear chains, {len(par[:600])} parallel pairs, {len(vps)} vanishing points (null maxima: {null_max} supporters for random orientations, {null_shuffle_max} for position-shuffled segments — each vanishing point is annotated with whether it beats them; none is dropped)."], parallel_pairs_total=len(par), vp_null_max_orientation=null_max, vp_null_max_shuffle=null_shuffle_max, segments_found=total, hough="project choices in the module header", entry_points=[root])
