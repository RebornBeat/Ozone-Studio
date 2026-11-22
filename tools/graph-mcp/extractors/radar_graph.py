"""Radar domain graph (queue "Domain graphs"; written 2026-11-22, NOT yet run). Input: the JSON written by tools/craft-mcp/studies/radar_raw.py (`craft_study radar_raw <bin>` output saved to a .json file).
Nodes: Recording (stem, layout, frames, duration, range resolution) > StaticReflector (range_m, power_db; ranked), ChestTarget (range_m, respiration displacement), Window (t0_s, resp_bpm, heart_bpm and their
peak ratios), Reference (the PPG comparison: windows compared, median absolute heart error, within-3-bpm share) when present, QuickCheck (DARTscope's independent target range) when present,
NotComputed (one node per limit listed by the study — angle of arrival, Doppler map, motion gating, multi-person).
Edges: Contains; Precedes (window chain); Measures (Window -> ChestTarget); NearestTo (ChestTarget -> the StaticReflector closest in range, distance_m property: a measurement, not a score);
ComparedWith (Recording -> Reference); CrossChecks{delta_m} (ChestTarget -> QuickCheck, the range difference to DARTscope's own estimate). Windows whose heart peak ratio is low are NOT dropped: their ratio is a property."""
import json, os
from graph_extract import G

def extract(path):
    with open(path, encoding="utf8") as fh: s = json.load(fh)
    g = G(); rec = g.node("Recording", s.get("stem", os.path.basename(path)), f"radar recording {s.get('stem','')}", layout=s.get("layout"), frames=s.get("frames"), duration_s=s.get("duration_s"), range_resolution_m=s.get("range_resolution_m"), layout_sharpness=s.get("layout_sharpness"))
    refl = []
    for i, r in enumerate(s.get("static_reflectors") or [], 1):
        n = g.node("StaticReflector", f"reflector {i} @ {r['range_m']} m", f"static reflector at {r['range_m']} m, {r['power_db']} dB", rank=i, range_m=r["range_m"], power_db=r["power_db"]); g.edge(rec, n, "Contains"); refl.append((n, r["range_m"]))
    chest = s.get("chest"); cn = None
    if chest:
        cn = g.node("ChestTarget", f"chest @ {chest['range_m']} m", f"chest target at {chest['range_m']} m", range_m=chest["range_m"], respiration_displacement_mm_rms=chest.get("respiration_displacement_mm_rms")); g.edge(rec, cn, "Contains")
        if refl:
            nn, rr = min(refl, key=lambda t: abs(t[1] - chest["range_m"])); g.edge(cn, nn, "NearestTo", distance_m=round(abs(rr - chest["range_m"]), 3))
    prev = None
    for w in s.get("windows") or []:
        n = g.node("Window", f"t={w['t0_s']}s", f"resp {w['resp_bpm']} bpm, heart {w['heart_bpm']} bpm", t0_s=w["t0_s"], resp_bpm=w["resp_bpm"], resp_peak_ratio=w["resp_peak_ratio"], heart_bpm=w["heart_bpm"], heart_peak_ratio=w["heart_peak_ratio"])
        g.edge(rec, n, "Contains")
        if prev: g.edge(prev, n, "Precedes")
        if cn: g.edge(n, cn, "Measures")
        prev = n
    ref = s.get("reference")
    if ref:
        rn = g.node("Reference", "PPG pulse reference", "SOMNOtouch PPG pulse comparison", **{k: v for k, v in ref.items() if not isinstance(v, (list, dict))}); g.edge(rec, rn, "ComparedWith")
    qc = s.get("dartscope_quick_check")
    if qc:
        qn = g.node("QuickCheck", "DARTscope quick check", "independent target range estimate from DARTscope", target_range_m=qc.get("target_range_m"), range_p05_p95_m=qc.get("range_p05_p95_m"))
        g.edge(rec, qn, "Contains")
        if cn and chest and qc.get("target_range_m") is not None: g.edge(cn, qn, "CrossChecks", delta_m=round(chest["range_m"] - float(qc["target_range_m"]), 3))
    for lim in s.get("not_computed") or []:
        g.edge(rec, g.node("NotComputed", lim[:60], lim), "Contains")
    return g.out([f"Radar {s.get('stem','')}: {len(refl)} static reflectors, chest {'at %s m' % chest['range_m'] if chest else 'not found'}, {len(s.get('windows') or [])} windows."], domain="mmwave radar vital signs")
