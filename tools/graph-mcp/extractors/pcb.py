"""PCB graph from a .kicad_pcb — CONVERGED onto the native CAD engine (2026-11-27; EDITED, not run). Reading is native: `ReadKicadPcb`
(kicad.rs: KiCad 5 `module` and 6–9 `footprint`; segments AND arcs (true arc length) grouped per net; vias; zones; unparseable numbers
absent and counted, never 0.0). Graph: Board > Component > Pad, Net, per-net TrackGroup and ViaGroup, Zone. Edges: Contains, ConnectedTo
(pad / track group / via group / zone -> net), Supports{kind: decoupling, distance_mm} from the engine's decoupling candidates (a stated
name / value RULE — 100 nF-class C* to the nearest U* pad on the same non-ground net — not a judgement)."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_CAD_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "CAD"))

def extract(path):
    p = subprocess.run([BIN], input=json.dumps({"type": "ReadKicadPcb", "path": os.path.abspath(path)}), capture_output=True, text=True, timeout=86400)
    if not p.stdout.strip(): raise RuntimeError(f"native CAD engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native CAD engine: {o.get('error')}")
    r = o["query_result"]; g = G()
    board = g.node("Board", os.path.basename(path), "KiCad PCB", unparsed_numbers=r["unparsed_numbers"])
    nets = {n["name"]: g.node("Net", n["name"], f"net {n['name']}", code=n["code"]) for n in r["nets"] if n["name"]}
    comps = []
    for f in r["footprints"]:
        c = g.node("Component", f["reference"] or "?", f"{f['reference']} {f['value']}".strip(), reference=f["reference"], value=f["value"], x=f["x"], y=f["y"], rotation=f["rotation"], kind=f["kind"])
        g.edge(board, c, "Contains"); comps.append(c)
    for pd in r["pads"]:
        pn = g.node("Pad", f"{pd['reference']}.{pd['number']}", f"pad {pd['number']} of {pd['reference']}", x=pd["x"], y=pd["y"], net=pd["net"], pad_rotation=pd["pad_rotation"])
        g.edge(comps[pd["footprint"]], pn, "Contains")
        if pd["net"] in nets: g.edge(pn, nets[pd["net"]], "ConnectedTo")
    for t in r["track_groups"]:
        tn = g.node("TrackGroup", f"tracks net {t['net']}", f"{t['segments']} segments + {t['arcs']} arcs, {t['length_mm']:.2f} mm", segments=t["segments"], arcs=t["arcs"], length_mm=round(t["length_mm"], 3), widths_mm=sorted(t["widths_mm"]), layers=sorted(t["layers"]))
        g.edge(board, tn, "Contains")
        if t["net"] in nets: g.edge(tn, nets[t["net"]], "ConnectedTo")
    for v in r["via_groups"]:
        vn = g.node("ViaGroup", f"vias net {v['net']}", f"{v['count']} vias", count=v["count"]); g.edge(board, vn, "Contains")
        if v["net"] in nets: g.edge(vn, nets[v["net"]], "ConnectedTo")
    for z in r["zones"]:
        zn = g.node("Zone", f"zone {z['net'] or '(no net)'}", "copper zone", layer=z["layer"], layers=z["layers"]); g.edge(board, zn, "Contains")
        if z["net"] in nets: g.edge(zn, nets[z["net"]], "ConnectedTo")
    # §A 57 (2026-12-01): a candidate is a NOMINATION (name / value / nearest-pad rule). A judged NO makes no edge; a judged YES is a judged
    # edge; an unjudged candidate (this route runs without model access) is an edge that SAYS it is a nomination.
    for d in r["decoupling_candidates"]:
        j = d.get("judgement") or {}
        if j.get("verdict") == "no": continue
        extra = {"judgement": j} if j else {"nominated": True}
        g.edge(comps[d["capacitor"]], comps[d["ic"]], "Supports", kind="decoupling", distance_mm=round(d["distance_mm"], 2), net=d["net"], rule="name / value pattern + nearest same-net pad (a nomination unless judged)", **extra)
    copper = [l for l in r["layers"] if l.endswith(".Cu")]
    return g.out([f"PCB {os.path.basename(path)}: {len(comps)} components, {len(r['pads'])} pads, {len(nets)} nets, {sum(t['segments'] for t in r['track_groups'])} segments + {sum(t['arcs'] for t in r['track_groups'])} arcs, {sum(v['count'] for v in r['via_groups'])} vias, {len(r['decoupling_candidates'])} decoupling candidates (native engine)."],
                 copper_layers=copper, rules=r.get("rules"), engine="native CAD ReadKicadPcb", entry_points=[board])
