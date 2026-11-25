"""H10 (written 2026-11-25, EDITED — not run): the UNIFIED PROFILE graph. One Profile node type for everything that is "a thing described by measured data": kind ∈ voice | speaker_class | language | species | instrument | environment | device_target | reader | corpus_class.
Input JSON = {"profiles": [{"name", "kind", "properties": {…}, "derived_from": [{"corpus"|"container"|"speaker_set": …}], "descriptors": {name: {value…}}, "tables": [{"name", "group", "path"?, "sha256"?, "container"?}], "gates": [{"name", "accepted", "container"?}], "uses": ["lexicon:en", …], "selects": ["<other profile name>"…]}]}.
Nodes: Profile > Descriptor (one per measured value; absent = not measured, never defaulted), Table (a fitted parameter group with provenance), Gate (a decision record), Source (corpus / container / speaker set). Edges: HasDescriptor, HasTable, GatedBy, DerivedFrom (Profile → Source), Uses (Profile → Lexicon/language), Selects (Profile → Profile: a reply to a person selects the human profile; a speaker class selects its class profile).
No confidence scores. Modality `profile` (ext .json)."""
import json
from graph_extract import G
def extract(path):
    d = json.load(open(path)); g = G(); pn = {}; src = {}
    for p in d.get("profiles", []):
        pn[p["name"]] = g.node("Profile", p["name"], f"{p.get('kind')} profile {p['name']}", kind=p.get("kind"), **{k: v for k, v in (p.get("properties") or {}).items() if not isinstance(v, (dict, list))})
    for p in d.get("profiles", []):
        n = pn[p["name"]]
        for dn, dv in (p.get("descriptors") or {}).items():
            c = g.node("Descriptor", dn, f"{p['name']} {dn}", **(dv if isinstance(dv, dict) else {"value": dv})); g.edge(n, c, "HasDescriptor")
        for t in p.get("tables") or []:
            c = g.node("Table", t["name"], f"fitted parameter group {t.get('group')}", **{k: v for k, v in t.items() if k != "name"}); g.edge(n, c, "HasTable")
        for t in p.get("gates") or []:
            c = g.node("Gate", t["name"], f"gate {t['name']}: {'accepted' if t.get('accepted') else 'not accepted'}", **{k: v for k, v in t.items() if k != "name"}); g.edge(n, c, "GatedBy")
        for s in p.get("derived_from") or []:
            key = json.dumps(s, sort_keys=True)
            if key not in src: src[key] = g.node("Source", next(iter(s.values())) if s else "source", json.dumps(s), **{k: v for k, v in s.items() if not isinstance(v, (dict, list))})
            g.edge(n, src[key], "DerivedFrom")
        for u in p.get("uses") or []:
            key = "uses:" + u
            if key not in src: src[key] = g.node("Source", u, f"uses {u}", uses=u)
            g.edge(n, src[key], "Uses")
        for s in p.get("selects") or []:
            if s in pn: g.edge(n, pn[s], "Selects")
    return g.out([f"Profiles: {len(pn)}."], domain="profile", profiles=len(pn), entry_points=list(pn))
