"""I1 (written 2026-11-25, EDITED — not run): IDENTITY HUB graph (modality `identity_hub`, input JSON written by voicebox-presentation/build_identity_hub.py).
{"domain": "compound", "groups": [{"identity_key", "members": [{"id": "<graph>:<node>", "smiles", "names"?}]}], "undecided_pairs": [...], "rejected": [...], "sources": [graph ids]}
Nodes: IdentityHub(domain) > Compound (one per CONFIRMED identity group; key, every member notation kept as an ALTERNATE) > MemberRef (graph container + node id + the notation);
Unresolved (an item the native parser rejected — kept with its error, never dropped); UndecidedPair (two notations the isomorphism search could not decide — for review).
Edges: Contains (hub → Compound / Unresolved / UndecidedPair), Mentions (Compound → MemberRef), RelatesTo (UndecidedPair → the two MemberRefs). Like the Lexicon's Lexeme: surface forms resolve to ONE entity, alternates kept, gaps visible."""
import json
from graph_extract import G
def extract(path):
    d = json.load(open(path)); g = G(); hub = g.node("IdentityHub", d.get("domain", "compound"), f"{len(d['groups'])} identities from {len(d.get('sources', []))} graphs", domain=d.get("domain"), sources=d.get("sources", []))
    ref = {}
    def mref(m):
        if m["id"] not in ref: ref[m["id"]] = g.node("MemberRef", m["id"], m.get("smiles", ""), notation=m.get("smiles"), names=m.get("names"))
        return ref[m["id"]]
    for k, grp in enumerate(d["groups"]):
        ent = d.get("entity", "Compound")   # 2026-11-25: generic — Compound | Taxon | Gene | Protein | Drug
        c = g.node(ent, grp["identity_key"], f"{len(grp['members'])} notation(s)", identity_key=grp["identity_key"], alternates=sorted({m.get("smiles") or m.get("name") or "" for m in grp["members"]}), basis=d.get("basis", "molecular-graph isomorphism (constitution)"))
        g.edge(hub, c, "Contains")
        for m in grp["members"]: g.edge(c, mref(m), "Mentions")
    for r in d.get("rejected", []): u = g.node("Unresolved", r.get("id", "?"), r.get("smiles", ""), error=r.get("error")); g.edge(hub, u, "Contains")
    for rc in d.get("review_candidates", []):   # I8: name-level equivalences waiting for a yes/no review — never merged
        u = g.node("ReviewCandidate", rc.get("label", "?"), rc.get("reason", ""), status=rc.get("status", "pending review"), reason=rc.get("reason")); g.edge(hub, u, "Contains")
    for p in d.get("undecided_pairs", []):
        u = g.node("UndecidedPair", f"{p['a']} ? {p['b']}", "isomorphism search budget exhausted — review"); g.edge(hub, u, "Contains")
        for x in (p["a"], p["b"]):
            if x in ref: g.edge(u, ref[x], "RelatesTo")
    return g.out([f"Identity hub ({d.get('domain')}): {len(d['groups'])} identities, {len(d.get('rejected', []))} unresolved, {len(d.get('undecided_pairs', []))} undecided pairs."], domain="identity hub", entry_points=[d.get("domain", "compound")])
