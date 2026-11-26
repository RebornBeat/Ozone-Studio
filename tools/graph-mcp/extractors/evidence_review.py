"""E1 (written 2026-11-26, EDITED, not run): the ACCEPTED-EVIDENCE graph (modality `evidence_review`, input JSON written by voicebox-presentation/review_evidence_flags.py).
{"reviews_file": path, "accepted": [{site, label, question, graph, graph_file, modality, node_id, edge_id?, evidence, apply?, answer: "YES", tokens}]}
Nodes: EvidenceReview (the run) > ReviewedFinding (one per YES answer: site, question, the evidence as judged, the vote's tokens, `apply` = what the finding means for its
source, e.g. track_id or motif) > SourceRef (graph container + node id, one per distinct source node).
Edges: Contains (review → finding), Mentions (finding → SourceRef); for a judged relationship also the TYPED edge SourceRef(A) —type→ SourceRef(B).
This graph IS the applied version: the source graphs are never rewritten. A reader of a source node finds its accepted findings through the container link
(source —Mentions→ review) and the SourceRef. Only YES answers are present: NO answers and errors stay in the reviews file and its Run record."""
import json
from graph_extract import G
def extract(path):
    d = json.load(open(path)); acc = d.get("accepted", []); g = G()
    root = g.node("EvidenceReview", "evidence review", f"{len(acc)} accepted findings", reviews_file=d.get("reviews_file"), sites=sorted({a["site"] for a in acc}))
    refs = {}
    for a in acc:
        f = g.node("ReviewedFinding", a.get("label", "?"), a.get("question", ""), site=a["site"], answer=a.get("answer"), tokens=a.get("tokens"), evidence_json=json.dumps(a.get("evidence")), apply=a.get("apply"), edge_id=a.get("edge_id"))
        g.edge(root, f, "Contains")
        key = (a.get("graph"), a.get("node_id"))
        if key not in refs: refs[key] = g.node("SourceRef", f"{key[0]}:{key[1]}", a.get("modality") or "", graph=key[0], graph_file=a.get("graph_file"), node_id=key[1], modality=a.get("modality"))
        g.edge(f, refs[key], "Mentions")
        rel = (a.get("apply") or {}).get("relationship")   # 2026-11-26: a judged RELATIONSHIP (judge_relationships.py) — the typed edge between the two SourceRefs
        if rel:
            t = a["apply"]["to"]; k2 = (t.get("graph"), t.get("node_id"))
            if k2 not in refs: refs[k2] = g.node("SourceRef", f"{k2[0]}:{k2[1]}", t.get("modality") or "", graph=k2[0], graph_file=t.get("graph_file"), node_id=k2[1], modality=t.get("modality"))
            g.edge(f, refs[k2], "Mentions"); g.edge(refs[key], refs[k2], rel, judged_by="relationship_judgement (strength-N yes/no)", finding=a.get("label"))
    by = {}
    for a in acc: by[a["site"]] = by.get(a["site"], 0) + 1
    return g.out([f"Evidence review: {len(acc)} findings accepted (YES) — " + ", ".join(f"{k} {v}" for k, v in sorted(by.items())) + "; source graphs unchanged."], domain="evidence review", entry_points=["evidence review"])
