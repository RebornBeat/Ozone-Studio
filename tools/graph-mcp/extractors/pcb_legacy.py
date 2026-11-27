# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). Known faults fixed natively:
# KiCad 5 `(module …)` boards gave ZERO components; KiCad 7+ arc tracks were ignored; unparseable numbers became 0.0 (invented coordinates).
# pcb.py now maps the native CAD ReadKicadPcb (kicad.rs). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""PCB graph from a .kicad_pcb (read-only): Board > Component > Pad, Net, per-net Track and Via groups, Zone, and the decoupling relationship.
Edges: Contains (board->component->pad, net->track group), ConnectedTo (pad -> net), Supports{kind:decoupling, distance_mm} (a 100 nF-class capacitor -> the nearest IC pad on the same power net;
the 1-3 mm guide distance is a measurement property, not a score), ConnectedTo (track group / via group -> net). Uses the same s-expression parser as tools/ee-mcp/pcb_study.py."""
import math, os, re, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "ee-mcp"))
import pcb_study as P
from graph_extract import G

def extract(path):
    with open(path, encoding="utf8") as fh: tree = P.parse(fh.read())
    g = G()
    board = g.node("Board", os.path.basename(path), "KiCad PCB")
    layers = [l[1] for ls in P.find(tree, "layers") for l in ls[1:] if isinstance(l, list) and len(l) > 1]
    nets = {}
    for n in P.find(tree, "net"):
        if len(n) >= 3 and n[1].lstrip("-").isdigit() and n[2]:
            nets[int(n[1])] = g.node("Net", n[2], f"net {n[2]}", code=int(n[1]))
    by_name = {g.nodes[i - 1]["name"]: i for i in nets.values()}
    def net_node(pad_net):
        if pad_net is None: return None
        if isinstance(pad_net, str) and pad_net.lstrip("-").isdigit(): return nets.get(int(pad_net))
        return by_name.get(pad_net)
    comps, pads_all = [], []
    for f in P.find(tree, "footprint"):
        at = P.find(f, "at")[0]; fx, fy, rot = P.num(at[1]), P.num(at[2]), (P.num(at[3]) if len(at) > 3 else 0.0)
        ref = val = ""
        for p_ in P.find(f, "property"):
            if p_[1] == "Reference": ref = p_[2]
            if p_[1] == "Value": val = p_[2]
        if not ref:
            for t in P.find(f, "fp_text"):
                if t[1] == "reference": ref = t[2]
                if t[1] == "value": val = t[2]
        c = g.node("Component", ref or "?", f"{ref} {val}".strip(), reference=ref, value=val, x=fx, y=fy, rotation=rot)
        g.edge(board, c, "Contains"); comps.append((c, ref, val))
        cs, sn = math.cos(math.radians(-rot)), math.sin(math.radians(-rot))
        for pd in P.find(f, "pad"):
            pat = P.find(pd, "at")
            if not pat: continue
            px, py = P.num(pat[0][1]), P.num(pat[0][2]); net = P.find(pd, "net")
            nm = net[0][2] if net and len(net[0]) > 2 else (net[0][1] if net else None)
            pn = g.node("Pad", f"{ref}.{pd[1]}", f"pad {pd[1]} of {ref}", x=fx + px * cs - py * sn, y=fy + px * sn + py * cs, net=nm)
            g.edge(c, pn, "Contains")
            nn = net_node(nm)
            if nn: g.edge(pn, nn, "ConnectedTo")
            pads_all.append((pn, c, ref, val, nm, fx + px * cs - py * sn, fy + px * sn + py * cs))
    # tracks and vias grouped per net
    per = {}
    for s in P.find(tree, "segment"):
        st, en = P.find(s, "start")[0], P.find(s, "end")[0]; nt = P.find(s, "net"); k = nt[0][1] if nt else None
        d = per.setdefault(k, {"n": 0, "len": 0.0, "w": set(), "layers": set()})
        d["n"] += 1; d["len"] += math.hypot(P.num(en[1]) - P.num(st[1]), P.num(en[2]) - P.num(st[2])); d["w"].add(round(P.num(P.find(s, "width")[0][1]), 3))
        ly = P.find(s, "layer"); d["layers"].add(ly[0][1] if ly else "?")
    vias = {}
    for v in P.find(tree, "via"):
        nt = P.find(v, "net"); k = nt[0][1] if nt else None; vias[k] = vias.get(k, 0) + 1
    for k, d in per.items():
        t = g.node("TrackGroup", f"tracks net {k}", f"{d['n']} segments, {d['len']:.2f} mm", segments=d["n"], length_mm=round(d["len"], 3), widths_mm=sorted(d["w"]), layers=sorted(d["layers"]))
        g.edge(board, t, "Contains")
        nn = net_node(k)
        if nn: g.edge(t, nn, "ConnectedTo")
    for k, n in vias.items():
        vn = g.node("ViaGroup", f"vias net {k}", f"{n} vias", count=n); g.edge(board, vn, "Contains")
        nn = net_node(k)
        if nn: g.edge(vn, nn, "ConnectedTo")
    for z in P.find(tree, "zone"):
        nm = P.find(z, "net_name"); ly = P.find(z, "layer")
        zn = g.node("Zone", f"zone {nm[0][1] if nm else '?'}", "copper zone", layer=ly[0][1] if ly else None); g.edge(board, zn, "Contains")
        if nm and nm[0][1] in by_name: g.edge(zn, by_name[nm[0][1]], "ConnectedTo")
    # decoupling: 100 nF-class caps -> nearest IC pad on the same non-ground net
    is100 = lambda v: bool(re.search(r"(^|\b)(100\s*n|0[.,]1\s*u|100000\s*p|104)", v or "", re.I))
    isgnd = lambda n: bool(n and re.search(r"gnd|ground|vss", str(n), re.I))
    dec = 0
    for c, ref, val in comps:
        if not ref.upper().startswith("C") or not is100(val): continue
        mine = [p for p in pads_all if p[1] == c and p[4] and not isgnd(p[4])]
        best = None
        for p in mine:
            for q in pads_all:
                if q[2].upper().startswith("U") and q[4] == p[4]:
                    d = math.hypot(p[5] - q[5], p[6] - q[6])
                    if best is None or d < best[0]: best = (d, q[1], p[4])
        if best: g.edge(c, best[1], "Supports", kind="decoupling", distance_mm=round(best[0], 2), net=best[2]); dec += 1
    return g.out([f"PCB {os.path.basename(path)}: {len(comps)} components, {len(pads_all)} pads, {len(nets)} nets, {sum(d['n'] for d in per.values())} track segments in {len(per)} net groups, {sum(vias.values())} vias, {dec} decoupling relationships."],
                 copper_layers=[l for l in layers if l.endswith('.Cu')], entry_points=[board])
