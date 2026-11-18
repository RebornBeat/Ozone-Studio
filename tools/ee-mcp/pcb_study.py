#!/usr/bin/env python3
"""PCB study — what PCB-design guides teach a person to check, measured from a KiCad .kicad_pcb (read-only; never modifies the file).

Sources (web, 2026-11-18; vendor blogs + one book's table of contents, so "practical guidance", not standards): JLCPCB design-rules guide, NextPCB design strategies,
Wevolver PCB design 2025, Hackaday.io beginner rules, Bogatin's practical guide (contents list). They agree on: run ERC on the schematic and DRC on the board; a 100 nF
bypass capacitor within ~1-3 mm of each IC power pin (one source: a cap 2 cm away is ineffective) and a ~10 uF bulk cap within ~20 mm; a continuous ground plane; trace width
set by current (IPC-2221; ~10 mil for 0.5 A on 1 oz outer copper at 10 C rise); 45-degree bends rather than right angles; few vias on fast nets; 2-layer start, 4-layer
for controlled impedance/EMI. NOT computed here (listed in not_computed): impedance, current-vs-width, return-path splits, 3W spacing, stack-up.

measurement -> guide concept:  layers / board size, track-width histogram (width choice), via count, right-angle vs 45-degree corner share (bend practice), ground-plane zones
(continuous ground), and for every 100 nF-class capacitor the distance from its power pad to the nearest pad of an IC on the same net (decoupling placement).
"""
import json, math, re, sys


def parse(text):
    """Tiny s-expression parser -> nested lists of strings (quotes removed)."""
    tok = re.compile(r'\(|\)|"(?:\\.|[^"\\])*"|[^\s()]+')
    stack, cur = [], []
    for m in tok.finditer(text):
        t = m.group(0)
        if t == "(":
            stack.append(cur); cur = []
        elif t == ")":
            done = cur; cur = stack.pop(); cur.append(done)
        else:
            cur.append(t[1:-1] if t.startswith('"') else t)
    return cur[0] if cur else []


def find(node, name):
    return [c for c in node if isinstance(c, list) and c and c[0] == name]


def num(x, d=0.0):
    try:
        return float(x)
    except Exception:
        return d


def study(path):
    with open(path, encoding="utf8") as fh:
        tree = parse(fh.read())
    nets = {int(n[1]): n[2] for n in find(tree, "net") if len(n) >= 3 and n[1].lstrip("-").isdigit()}
    layers = [l[1] for ls in find(tree, "layers") for l in ls[1:] if isinstance(l, list) and len(l) > 1]
    copper = [l for l in layers if l.endswith(".Cu")]
    # tracks
    segs = []
    for s in find(tree, "segment"):
        st, en = find(s, "start")[0], find(s, "end")[0]
        w = num(find(s, "width")[0][1])
        net = find(s, "net")
        segs.append(((num(st[1]), num(st[2])), (num(en[1]), num(en[2])), w, (net[0][1] if net else None)))
    vias = find(tree, "via")
    wh = {}
    for _, _, w, _ in segs:
        wh[round(w, 3)] = wh.get(round(w, 3), 0) + 1
    # corners: where two segments of the same net meet end-to-start, classify the angle between them
    ends = {}
    for a, b, w, n in segs:
        for p, q in ((a, b), (b, a)):
            ends.setdefault((round(p[0], 3), round(p[1], 3), n), []).append(q)
    right = diag = other = 0
    for (x, y, n), others in ends.items():
        if len(others) == 2:
            v1 = (others[0][0] - x, others[0][1] - y); v2 = (others[1][0] - x, others[1][1] - y)
            l1, l2 = math.hypot(*v1), math.hypot(*v2)
            if l1 == 0 or l2 == 0:
                continue
            ang = math.degrees(math.acos(max(-1, min(1, (v1[0] * v2[0] + v1[1] * v2[1]) / (l1 * l2)))))
            if abs(ang - 90) < 3:
                right += 1
            elif abs(ang - 135) < 3:
                diag += 1
            elif abs(ang - 180) > 3:
                other += 1
    # zones (ground plane)
    zones = find(tree, "zone")
    gnd_zones = []
    for z in zones:
        nm = find(z, "net_name")
        if nm and re.search(r"gnd|ground|vss", nm[0][1], re.I):
            gnd_zones.append({"net": nm[0][1], "layer": (find(z, "layer") or [[None, None]])[0][1] if find(z, "layer") else None})
    # footprints: reference, value, position, pads (absolute, net)
    fps = []
    for f in find(tree, "footprint"):
        at = find(f, "at")[0]
        fx, fy, rot = num(at[1]), num(at[2]), num(at[3]) if len(at) > 3 else 0.0
        ref = val = ""
        for p in find(f, "property"):
            if p[1] == "Reference": ref = p[2]
            if p[1] == "Value": val = p[2]
        if not ref:
            for t in find(f, "fp_text"):
                if t[1] == "reference": ref = t[2]
                if t[1] == "value": val = t[2]
        pads = []
        c, s = math.cos(math.radians(-rot)), math.sin(math.radians(-rot))
        for pd in find(f, "pad"):
            pat = find(pd, "at")
            if not pat:
                continue
            px, py = num(pat[0][1]), num(pat[0][2])
            net = find(pd, "net")
            pads.append((fx + px * c - py * s, fy + px * s + py * c, net[0][2] if net and len(net[0]) > 2 else (net[0][1] if net else None)))
        fps.append({"ref": ref, "value": val, "x": fx, "y": fy, "pads": pads})
    by_prefix = {}
    for f in fps:
        k = re.match(r"[A-Za-z]+", f["ref"] or "?")
        k = k.group(0) if k else "?"
        by_prefix[k] = by_prefix.get(k, 0) + 1
    # decoupling: each 100 nF-class cap -> nearest pad of an IC (U*) on the same non-ground net
    def is_100n(v):
        return bool(re.search(r"(^|\b)(100\s*n|0[.,]1\s*u|100000\s*p|104)", v or "", re.I))
    def is_gnd(n):
        return bool(n and re.search(r"gnd|ground|vss", str(n), re.I))
    ics = [f for f in fps if (f["ref"] or "").upper().startswith("U")]
    dec = []
    for f in fps:
        if not (f["ref"] or "").upper().startswith("C") or not is_100n(f["value"]):
            continue
        pw = [p for p in f["pads"] if p[2] and not is_gnd(p[2])]
        if not pw:
            continue
        best = None
        for p in pw:
            for ic in ics:
                for q in ic["pads"]:
                    if q[2] == p[2]:
                        d = math.hypot(p[0] - q[0], p[1] - q[1])
                        if best is None or d < best[0]:
                            best = (d, ic["ref"], p[2])
        if best:
            dec.append({"cap": f["ref"], "ic": best[1], "net": best[2], "distance_mm": round(best[0], 2)})
    dist = sorted(d["distance_mm"] for d in dec)
    xs = [p[0] for f in fps for p in f["pads"]] or [0]
    ys = [p[1] for f in fps for p in f["pads"]] or [0]
    return {
        "file": path.split("/")[-1],
        "copper_layers": len(copper), "copper_layer_names": copper,
        "footprints": len(fps), "footprints_by_prefix": by_prefix, "nets": len(nets),
        "pad_extent_mm": [round(max(xs) - min(xs), 1), round(max(ys) - min(ys), 1)],
        "tracks": len(segs), "track_width_histogram_mm": dict(sorted(wh.items())), "vias": len(vias),
        "corners": {"right_angle": right, "forty_five": diag, "other": other},
        "ground_zones": gnd_zones, "has_ground_plane": bool(gnd_zones),
        "decoupling_100n": {"count": len(dec), "within_3mm": sum(1 for d in dist if d <= 3.0), "farther_than_10mm": sum(1 for d in dist if d > 10.0), "median_mm": dist[len(dist) // 2] if dist else None, "worst": dec and max(dec, key=lambda d: d["distance_mm"])},
        "not_computed": ["impedance control", "trace width vs current (IPC-2221)", "return-path continuity / plane splits", "3W spacing", "stack-up quality"],
    }


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
