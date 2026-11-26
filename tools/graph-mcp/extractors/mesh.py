"""Mesh graph: OBJ / STL -> Shell and planar-patch REGION nodes, adjacency, pole vertices, mirror-symmetric region pairs.
Traversal in chunks: faces are grouped into planar patches by region growing (a face joins a patch when its normal is within 20 degrees of the patch's mean normal — the 20 degrees is a project
choice, recorded in `analysis`), then patches are related. Nodes: Mesh > Shell > Region (face count, area, mean normal, bbox, centroid); Pole (vertex with valence != the mesh's regular valence;
interior vertices only). Edges: Contains, AdjacentTo (shared edges, mean dihedral angle), SimilarTo{kind:mirror, axis} between regions that mirror each other across a bounding-box centre plane
(same area within 5 %, centroid within 2 % of the diagonal), Contains Region->Pole."""
import math, struct, os
import numpy as np
from graph_extract import G
ANGLE_DEG = 20.0

def read_obj(path):
    """-> vertices, fan-triangulated faces, ORIGINAL polygon edges (diagonals excluded) and the polygon sizes (valence / regularity are judged on the original topology)."""
    v, f, pedges, sizes = [], [], {}, []
    for line in open(path, encoding="utf8", errors="ignore"):
        p = line.split()
        if not p: continue
        if p[0] == "v": v.append([float(x) for x in p[1:4]])
        elif p[0] == "f":
            idx = [int(x.split("/")[0]) for x in p[1:]]
            idx = [i - 1 if i > 0 else len(v) + i for i in idx]
            sizes.append(len(idx))
            for k in range(len(idx)):
                a, b = idx[k], idx[(k + 1) % len(idx)]
                pedges[(min(a, b), max(a, b))] = pedges.get((min(a, b), max(a, b)), 0) + 1
            for k in range(1, len(idx) - 1): f.append([idx[0], idx[k], idx[k + 1]])   # fan triangulation
    return np.array(v, float), np.array(f, int), pedges, sizes

def read_stl(path):
    raw = open(path, "rb").read()
    if raw[:5] == b"solid" and b"facet" in raw[:400]:
        pts = []
        for line in raw.decode("utf8", "ignore").splitlines():
            t = line.split()
            if len(t) == 4 and t[0] == "vertex": pts.append([float(x) for x in t[1:]])
        pts = np.array(pts, float).reshape(-1, 3)
    else:
        n = struct.unpack_from("<I", raw, 80)[0]
        a = np.frombuffer(raw, dtype=np.dtype([("n", "<f4", 3), ("v", "<f4", (3, 3)), ("a", "<u2")]), count=n, offset=84)
        pts = a["v"].reshape(-1, 3).astype(float)
    uniq, inv = np.unique(np.round(pts, 6), axis=0, return_inverse=True)
    f = inv.reshape(-1, 3)
    pedges = {}
    for a, b, c in f:
        for u, w in ((a, b), (b, c), (c, a)): pedges[(min(u, w), max(u, w))] = pedges.get((min(u, w), max(u, w)), 0) + 1
    return uniq, f, pedges, [3] * len(f)

def extract(path):
    low = path.lower()
    if low.endswith((".glb", ".gltf", ".ply")):
        # NATIVE (2026-11-25): the 3D pipeline's own readers (`ReadMesh`; glTF meshes in world space; scene meshes concatenated here exactly as before) — trimesh removed
        import json as _j, subprocess as _sp
        binp = os.environ.get("OZONE_3D_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "3D"))
        r = _sp.run([binp], input=_j.dumps({"action": {"type": "ReadMesh", "file_path": os.path.abspath(path)}}), capture_output=True, text=True, timeout=3600); jr = _j.loads(r.stdout)
        if not jr.get("success"): raise ValueError(f"native ReadMesh failed: {jr.get('error')}")
        vs, fs_ = [], []
        for mm in jr["query_result"]["meshes"]:
            off = len(vs); vs.extend(mm["positions"])
            for fc in mm["faces"]:
                for k in range(1, len(fc) - 1): fs_.append([fc[0] + off, fc[k] + off, fc[k + 1] + off])   # fan-triangulate (trimesh also loaded triangles)
        v, f = np.asarray(vs, float).reshape(-1, 3), np.asarray(fs_, int).reshape(-1, 3)
        pedges = {}
        for a_, b_, c_ in f:
            for u_, w_ in ((a_, b_), (b_, c_), (c_, a_)): pedges[(min(u_, w_), max(u_, w_))] = pedges.get((min(u_, w_), max(u_, w_)), 0) + 1
        sizes = [3] * len(f)
    else:
        v, f, pedges, sizes = read_obj(path) if low.endswith(".obj") else read_stl(path)
    # 2026-11-25: the MAX_FACES refusal is REMOVED (doctrine: never refuse for size — every face is graphed)
    p0, p1, p2 = v[f[:, 0]], v[f[:, 1]], v[f[:, 2]]
    cr = np.cross(p1 - p0, p2 - p0); area2 = np.linalg.norm(cr, axis=1)
    ok = area2 > 1e-12
    nrm = np.zeros_like(cr); nrm[ok] = cr[ok] / area2[ok][:, None]; area = area2 / 2
    # edge -> faces
    em = {}
    for fi, (a, b, c) in enumerate(f):
        for u, w in ((a, b), (b, c), (c, a)): em.setdefault((min(u, w), max(u, w)), []).append(fi)
    nb = [[] for _ in range(len(f))]
    for (u, w), fs in em.items():
        if len(fs) == 2: nb[fs[0]].append((fs[1], (u, w))); nb[fs[1]].append((fs[0], (u, w)))
    cosT = math.cos(math.radians(ANGLE_DEG))
    region = np.full(len(f), -1); regions = []
    for s in range(len(f)):
        if region[s] != -1 or not ok[s]: continue
        rid = len(regions); region[s] = rid; stack = [s]; mem = [s]; msum = nrm[s].copy()
        while stack:
            t = stack.pop()
            for u, _ in nb[t]:
                if region[u] == -1 and ok[u] and float(np.dot(nrm[u], msum / max(np.linalg.norm(msum), 1e-12))) >= cosT:
                    region[u] = rid; stack.append(u); mem.append(u); msum += nrm[u]
        regions.append(mem)
    g = G()
    lo, hi = v.min(0), v.max(0); diag = float(np.linalg.norm(hi - lo)) or 1.0
    root = g.node("Mesh", os.path.basename(path), f"{len(v)} vertices, {len(f)} triangles, {len(regions)} planar patches", vertices=int(len(v)), triangles=int(len(f)), bbox_min=lo.tolist(), bbox_max=hi.tolist())
    # shells = connected components of the face adjacency
    comp = np.full(len(f), -1); shells = 0
    for s in range(len(f)):
        if comp[s] != -1: continue
        comp[s] = shells; st = [s]
        while st:
            t = st.pop()
            for u, _ in nb[t]:
                if comp[u] == -1: comp[u] = shells; st.append(u)
        shells += 1
    shell_node = [g.node("Shell", f"shell {i + 1}", "connected piece of surface") for i in range(shells)]
    for sn in shell_node: g.edge(root, sn, "Contains")
    rnode, cent, areas = [], [], []
    for rid, mem in enumerate(regions):
        m = np.array(mem); a = float(area[m].sum()); mn = nrm[m].mean(0); mn = mn / (np.linalg.norm(mn) or 1)
        tri_c = (p0[m] + p1[m] + p2[m]) / 3; c = (tri_c * area[m][:, None]).sum(0) / max(a, 1e-12)
        pts = np.concatenate([p0[m], p1[m], p2[m]])
        n_id = g.node("Region", f"patch {rid + 1}", f"{len(m)} faces, area {a:.4g}, normal ({mn[0]:.2f},{mn[1]:.2f},{mn[2]:.2f})", faces=int(len(m)), area=a, mean_normal=mn.tolist(), centroid=c.tolist(), bbox_min=pts.min(0).tolist(), bbox_max=pts.max(0).tolist())
        rnode.append(n_id); cent.append(c); areas.append(a)
        g.edge(shell_node[int(comp[mem[0]])], n_id, "Contains")
    # adjacency between patches (shared edges + mean dihedral angle)
    shared = {}
    for (u, w), fs in em.items():
        if len(fs) == 2 and region[fs[0]] != region[fs[1]] and region[fs[0]] >= 0 and region[fs[1]] >= 0:
            a, b = sorted((int(region[fs[0]]), int(region[fs[1]])))
            ang = math.degrees(math.acos(max(-1, min(1, float(np.dot(nrm[fs[0]], nrm[fs[1]]))))))
            s = shared.setdefault((a, b), [0, 0.0]); s[0] += 1; s[1] += ang
    for (a, b), (n, angsum) in shared.items(): g.edge(rnode[a], rnode[b], "AdjacentTo", shared_edges=n, mean_dihedral_deg=round(angsum / n, 2))
    # poles: interior vertices (every incident ORIGINAL polygon edge borders two polygons) whose valence differs from the regular one — 4 when most polygons are quads, else 6
    deg = {}
    for (u, w), cnt in pedges.items():
        for x, y in ((u, w), (w, u)):
            d = deg.setdefault(x, [set(), True]); d[0].add(y)
            if cnt != 2: d[1] = False
    quads = sum(1 for z in sizes if z == 4)
    regular = 4 if quads * 2 > len(sizes) else 6
    poles = 0
    vface = {}
    for fi, (a, b, c) in enumerate(f):
        for x in (a, b, c): vface.setdefault(int(x), fi)
    for vi, (s_, interior) in deg.items():
        if interior and len(s_) != regular and poles < 2000:
            pn = g.node("Pole", f"pole v{vi}", f"vertex of valence {len(s_)} (regular valence {regular})", valence=len(s_), position=v[vi].tolist())
            fr = int(region[vface[vi]]) if vi in vface else -1
            if fr >= 0: g.edge(rnode[fr], pn, "Contains")
            poles += 1
    # mirror symmetry between patches across each bbox-centre plane
    mirror = 0
    for ax, nm in enumerate("xyz"):
        centre = (lo[ax] + hi[ax]) / 2
        for i, c in enumerate(cent):
            m = c.copy(); m[ax] = 2 * centre - c[ax]
            if abs(m[ax] - c[ax]) < 0.02 * diag: continue
            best, bd = None, 1e18
            for j, cj in enumerate(cent):
                if j == i: continue
                d = float(np.linalg.norm(cj - m))
                if d < bd: best, bd = j, d
            if best is not None and best > i and bd < 0.02 * diag and abs(areas[i] - areas[best]) <= 0.05 * max(areas[i], areas[best]):
                g.edge(rnode[i], rnode[best], "SimilarTo", kind="mirror", axis=nm); mirror += 1
    return g.out([f"Mesh {os.path.basename(path)}: {len(f)} triangles grouped into {len(regions)} planar patches in {shells} shell(s); {poles} pole vertices; {mirror} mirror-symmetric patch pairs."],
                 patch_angle_deg=ANGLE_DEG, regular_valence=regular, entry_points=[root])
