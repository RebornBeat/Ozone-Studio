"""H14 (written 2026-11-25, EDITED — not run): GENERIC span/event graph for the modalities whose graphs have no edges today (control, electromagnetic, haptic, hyperspectral, network, proteomics, radar, video, and any new signal modality). Input JSONL, one row per RECORDING or SERIES:
{"id", "path", "modality", "class"?, "subject"?, "spans": [{"label", "start", "end", "props"?: {…measured values…}}], "unit": "s"|"ms"|"index"}. Nodes: Recording > Segment (one per span; start/end/duration + props). Edges: Contains (Recording → Segment), Precedes (consecutive non-overlapping segments), OccursDuring (a segment fully inside another), Overlaps (partial overlap).
It supplies the RELATIONSHIP SKELETON the fan-out needs; the per-modality MEASUREMENT of each span remains modality-specific (native engine `Measure`-style action per modality — captured in the ledger). Modality `span_events` (ext .jsonl)."""
import json
from graph_extract import G
def extract(path):
    g = G(); n_seg = 0; n_rec = 0; entries = []
    for l in open(path):
        if not l.strip(): continue
        r = json.loads(l); n_rec += 1
        entries.append(r.get("id", f"rec{n_rec}")); rec = g.node("Recording", r.get("id", f"rec{n_rec}"), r.get("path", ""), modality=r.get("modality"), unit=r.get("unit", "s"), cls=r.get("class"), subject=r.get("subject"))
        segs = sorted(r.get("spans", []), key=lambda s: (s["start"], s["end"])); ids = []
        for s in segs:
            nd = g.node("Segment", s["label"], f"{s['label']} {s['start']}–{s['end']}", start=s["start"], end=s["end"], duration=s["end"] - s["start"], **{k: v for k, v in (s.get("props") or {}).items() if not isinstance(v, (dict, list))})
            g.edge(rec, nd, "Contains"); ids.append((nd, s["start"], s["end"])); n_seg += 1
        for i, (nd, a, b) in enumerate(ids):
            if i + 1 < len(ids) and ids[i + 1][1] >= b: g.edge(nd, ids[i + 1][0], "Precedes")
            for (m, c, d) in ids[i + 1:]:
                if c >= b: break
                if c >= a and d <= b: g.edge(m, nd, "OccursDuring")
                elif c < b and d > a: g.edge(nd, m, "Overlaps")
    return g.out([f"Span events: {n_rec} recordings, {n_seg} segments."], domain="span events", entry_points=entries)
