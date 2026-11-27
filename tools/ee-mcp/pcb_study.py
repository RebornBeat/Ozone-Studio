#!/usr/bin/env python3
"""PCB study — what PCB-design guides teach a person to check, measured from a KiCad .kicad_pcb (read-only; never modifies the file).

Sources (web, 2026-11-18; vendor blogs + one book's table of contents, so "practical guidance", not standards): JLCPCB design-rules guide, NextPCB design strategies,
Wevolver PCB design 2025, Hackaday.io beginner rules, Bogatin's practical guide (contents list). They agree on: run ERC on the schematic and DRC on the board; a 100 nF
bypass capacitor within ~1-3 mm of each IC power pin (one source: a cap 2 cm away is ineffective) and a ~10 uF bulk cap within ~20 mm; a continuous ground plane; trace width
set by current (IPC-2221; ~10 mil for 0.5 A on 1 oz outer copper at 10 C rise); 45-degree bends rather than right angles; few vias on fast nets; 2-layer start, 4-layer
for controlled impedance/EMI. ADDED in the review pass (2026-11-18): IPC-2221 current capacity per track width, 3W spacing between parallel traces, microstrip impedance (IPC-2141) from the board's own stackup. Standard formulas, NOT guide-derived (the guides name the
rules; the one numeric table quoted — about 10 mil for 0.5 A on 1 oz external copper at a 10 C rise — is MORE conservative than the IPC-2221 formula, which gives about 0.89 A for 10 mil; both are reported, not reconciled).
Still NOT computed: return-path continuity / plane splits, differential impedance, via inductance, stack-up quality.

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


UNPARSED = []   # 2026-11-27: every number that failed to parse (the 0.0 default is still returned for the arithmetic below, but each one is COUNTED and reported — the native reader returns it absent)


def num(x, d=0.0):
    try:
        return float(x)
    except Exception:
        UNPARSED.append(str(x)[:40])
        return d


MIL = 0.0254  # mm


def ipc2221_max_current(width_mm, copper_um=35.0, rise_c=10.0, external=True):
    """IPC-2221: I = k * dT^0.44 * A^0.725, A in mil^2, k = 0.048 external / 0.024 internal."""
    a = (width_mm / MIL) * (copper_um / 1000.0 / MIL)
    return (0.048 if external else 0.024) * rise_c ** 0.44 * a ** 0.725


def ipc2221_width_for_current(i_a, copper_um=35.0, rise_c=10.0, external=True):
    k = 0.048 if external else 0.024
    a = (i_a / (k * rise_c ** 0.44)) ** (1 / 0.725)          # mil^2
    return a / (copper_um / 1000.0 / MIL) * MIL               # mm


def microstrip_z0(w_mm, h_mm, t_mm, er):
    """IPC-2141 surface microstrip, valid for 0.1 < w/h < 2.0: Z0 = 87/sqrt(er+1.41) * ln(5.98 h / (0.8 w + t))."""
    return 87.0 / math.sqrt(er + 1.41) * math.log(5.98 * h_mm / (0.8 * w_mm + t_mm))


def spacing_3w(segs, max_segs=2000):
    """pairs of PARALLEL segments of different nets, overlapping along their length, whose centre-to-centre distance is under 3 x the wider width."""
    S = segs[:max_segs]; bad = []
    for i in range(len(S)):
        (a1, a2, wa, na) = S[i]
        da = (a2[0] - a1[0], a2[1] - a1[1]); la = math.hypot(*da)
        if la == 0: continue
        ua = (da[0] / la, da[1] / la)
        for j in range(i + 1, len(S)):
            (b1, b2, wb, nb) = S[j]
            if na == nb: continue
            db = (b2[0] - b1[0], b2[1] - b1[1]); lb = math.hypot(*db)
            if lb == 0 or abs(ua[0] * db[1] / lb - ua[1] * db[0] / lb) > 0.05: continue       # not parallel
            nrm = (-ua[1], ua[0]); dist = abs((b1[0] - a1[0]) * nrm[0] + (b1[1] - a1[1]) * nrm[1])
            pa = sorted([0.0, la]); pb = sorted([(b1[0] - a1[0]) * ua[0] + (b1[1] - a1[1]) * ua[1], (b2[0] - a1[0]) * ua[0] + (b2[1] - a1[1]) * ua[1]])
            if min(pa[1], pb[1]) - max(pa[0], pb[0]) <= 0: continue                           # no overlap along the run
            if dist < 3 * max(wa, wb): bad.append({"nets": [na, nb], "centre_to_centre_mm": round(dist, 3), "three_w_mm": round(3 * max(wa, wb), 3)})
    return bad


def stackup(tree):
    for setup in find(tree, "setup"):
        for st in find(setup, "stackup"):
            layers = []
            for l in find(st, "layer"):
                th = find(l, "thickness"); er = find(l, "epsilon_r"); ty = find(l, "type")
                layers.append({"name": l[1], "type": ty[0][1] if ty else None, "thickness_mm": num(th[0][1]) if th else None, "epsilon_r": num(er[0][1]) if er else None})
            return layers
    return []


def all_net_names(tree, nets):
    """REAL-DATA FIX (KiCad demo boards, 2026-11-18): KiCad 10 files (version 20260206) have NO numbered top-level net list — every pad / track / zone carries (net "NAME") — so counting only
    top-level (net N "name") entries gave 0 nets. Names are collected from both generations."""
    names = set(nets.values())
    stack = [tree]
    while stack:
        n = stack.pop()
        if isinstance(n, list):
            if len(n) == 2 and n[0] == "net" and isinstance(n[1], str) and n[1] and not n[1].lstrip("-").isdigit():
                names.add(n[1])
            stack.extend(x for x in n if isinstance(x, list))
    names.discard("")
    return names


def zone_net_name(z, nets):
    nm = find(z, "net_name")
    if nm and len(nm[0]) > 1:
        return nm[0][1]
    zn = find(z, "net")
    if zn and len(zn[0]) > 1:
        v = zn[0][1]
        return nets.get(int(v)) if v.lstrip("-").isdigit() else v
    return None


def study(path):
    UNPARSED.clear()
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
        zname = zone_net_name(z, nets)
        if zname and re.search(r"gnd|ground|vss", zname, re.I):
            gnd_zones.append({"net": zname, "layer": (find(z, "layer") or [[None, None]])[0][1] if find(z, "layer") else None})
    # footprints: reference, value, position, pads (absolute, net)
    fps = []
    for f in find(tree, "footprint") + find(tree, "module"):   # 2026-11-27: KiCad 5 boards use (module …): they gave ZERO footprints before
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
    su = stackup(tree)
    cu = [l for l in su if l["type"] == "copper"]; die = [l for l in su if l["type"] in ("core", "prepreg") and l.get("epsilon_r")]
    cu_um = (cu[0]["thickness_mm"] * 1000 if cu and cu[0]["thickness_mm"] else 35.0)
    ipc = {str(w): {"max_current_a_external_10c": round(ipc2221_max_current(w, cu_um), 3), "max_current_a_internal_10c": round(ipc2221_max_current(w, cu_um, external=False), 3)} for w in wh}
    imp = None
    if die and cu:
        h, er = die[0]["thickness_mm"], die[0]["epsilon_r"]
        imp = {"assumed": {"dielectric_h_mm": h, "epsilon_r": er, "copper_um": cu_um, "source": "board stackup (first dielectric under the top copper)"},
               "microstrip_ohm": {str(w): {"z0": round(microstrip_z0(w, h, cu_um / 1000, er), 1), "valid_w_over_h_0.1_to_2": bool(0.1 < w / h < 2.0)} for w in wh}}
    sp = spacing_3w(segs)
    xs = [p[0] for f in fps for p in f["pads"]] or [0]
    ys = [p[1] for f in fps for p in f["pads"]] or [0]
    return {
        "file": path.split("/")[-1],
        "copper_layers": len(copper), "copper_layer_names": copper,
        "footprints": len(fps), "footprints_by_prefix": by_prefix, "nets": len(all_net_names(tree, nets)),
        "pad_extent_mm": [round(max(xs) - min(xs), 1), round(max(ys) - min(ys), 1)],
        "tracks": len(segs), "track_width_histogram_mm": dict(sorted(wh.items())), "vias": len(vias),
        "arc_tracks_not_analysed": len(find(tree, "arc")), "unparsed_numbers_defaulted_to_0": len(UNPARSED),   # 2026-11-27: KiCad 7+ arcs were silently ignored; now counted (the native ReadKicadPcb measures them)
        "corners": {"right_angle": right, "forty_five": diag, "other": other},
        "ground_zones": gnd_zones, "has_ground_plane": bool(gnd_zones),
        "decoupling_100n": {"count": len(dec), "within_3mm": sum(1 for d in dist if d <= 3.0), "farther_than_10mm": sum(1 for d in dist if d > 10.0), "median_mm": dist[len(dist) // 2] if dist else None, "worst": dec and max(dec, key=lambda d: d["distance_mm"])},
        "ipc2221_by_track_width": ipc, "microstrip_impedance": imp if imp else "no stackup with dielectric epsilon_r in the file — not estimated", "spacing_3w": {"violating_pairs": len(sp), "examples": sp[:5], "note": "parallel segments of different nets only; guide rule: centre-to-centre >= 3 x width"},
        "not_computed": ["return-path continuity / plane splits", "differential impedance", "via inductance", "stack-up quality", "current per net (the file does not say how much current each net carries)"],
    }


if __name__ == "__main__":
    print(json.dumps(study(sys.argv[1])))
