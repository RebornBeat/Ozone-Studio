#!/usr/bin/env python3
"""E1 / E2 (written 2026-11-26, EDITED, not run). This is the EVIDENCE-REVIEW CALL SITE: the one reader for the review flags the feedback loops write onto graph nodes and
edges. Before it existed nothing read them (capture §4), and evidence that reaches no review is as good as dropped.

Scans EVERY recorded graph (zsei_data/graphs/*.json, or --graphs DIR), with no cap, and turns each flag into one review item with its evidence:

  flag (writer)                                    judge site            question (YES = the finding holds)
  `diarization_review` (audio F5, Segment)         diarization_review    is this segment mis-attributed or not speech by the labelled speaker?
  `suspect_channel` (EEG F6, Channel)              channel_suspect       is this channel bad (to be excluded)?
  `candidate_track` (radar/sonar F10, Target)      track_association     does this untracked detection belong to the named track?
  `transfer_candidates_*` (proteomics F13, edge)   annotation_transfer   does the motif annotation transfer to the ortholog?
  `atom_balance` (chemistry F8, balanced=false)    reaction_balance      is the imbalance explained by missing stoichiometric coefficients only?
  `isomer_undecided` (chemistry K17, Molecule)     isomer_review         are these two notations the same molecule (stereo included)?

Each item goes to the host's strength-N yes/no vote (`judge_yes_no` through graph-mcp; the internal token stays in the tool server). Answers are written to
<out>.reviews.json (one row each: answer YES/NO, tokens; a vote that reached no model is an ERROR row, never a silent NO). The run is recorded (record_run.py).

YES answers only are APPLIED, as a NEW graph (modality `evidence_review`): one ReviewedFinding per YES, pointing at the source graph and node. The originals are never
rewritten (the I8 pattern), and the source graph container is linked to the review graph (Mentions / ReferencedBy). NO answers are recorded and nothing is applied.

E2: a flag that shows a MISSING CAPABILITY rather than a data question is also sent to the capability-gap record (`capability_gap` through graph-mcp → POST
/capability/gap). Today these are the undecided isomorphism results (`isomer_undecided`, `undecided_components`): the search budget ran out, so a stronger canonicaliser is
the missing tool. `unresolved_components` (a compound not present in this graph) is a DATA gap: listed in the report, not judged and not a capability gap.

Not covered, and why: `candidate_cuts_near_audio_onsets_s` (video F3) has its own reader, the F3 gate (eval_video_feedback.py, labelled cuts). A text vote on a bare
timestamp has no evidence to judge.

Usage: review_evidence_flags.py <out.json> [--graphs DIR] [--n 3] [--kinds diarization_review,channel_suspect,...] [--dry]   (--dry: scan + write items, no votes)"""
import glob, json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
GR = os.path.join(HERE, "..", "..", "zsei_data", "graphs")
SITES = ("diarization_review", "channel_suspect", "track_association", "annotation_transfer", "reaction_balance", "isomer_review")

def node_brief(n):
    p = dict(n.get("properties") or {})
    return {"node_id": n.get("node_id"), "type": n.get("node_type"), "name": n.get("name"), "label": n.get("label"), "content": (n.get("content") or "")[:2000], "properties": p}

def scan(gdir):
    items, data_gaps, cap_gaps = [], [], []
    for f in sorted(glob.glob(os.path.join(gdir, "*.json"))):
        try: g = json.load(open(f))
        except Exception as e: data_gaps.append({"graph_file": os.path.basename(f), "error": f"unreadable graph file: {e!r}"[:300]}); continue
        cid = os.path.basename(f).rsplit("_", 1)[-1].split(".")[0]; cid = int(cid) if cid.isdigit() else cid
        nodes = {n.get("node_id"): n for n in g.get("nodes", [])}; base = {"graph": cid, "graph_file": os.path.basename(f), "modality": g.get("modality")}
        for n in g.get("nodes", []):
            p = n.get("properties") or {}; nid = n.get("node_id"); ref = {**base, "node_id": nid}
            if p.get("diarization_review"):
                items.append({**ref, "site": "diarization_review", "label": f"{cid}:{nid} segment", "question": "Is this audio segment mis-attributed to its labelled speaker, or not speech by that speaker at all?", "evidence": {"flag": p["diarization_review"], "segment": node_brief(n)}})
            if p.get("suspect_channel"):
                items.append({**ref, "site": "channel_suspect", "label": f"{cid}:{nid} channel {n.get('name')}", "question": "Is this EEG channel bad (disconnected, bridged or dominated by artefact) and to be excluded from analysis?", "evidence": {"flag": p["suspect_channel"], "channel": node_brief(n)}})
            for c in p.get("candidate_track") or []:
                items.append({**ref, "site": "track_association", "label": f"{cid}:{nid} → track {c.get('track_id')}", "question": f"Does this untracked detection belong to track {c.get('track_id')}?", "evidence": {"candidate": c, "detection": node_brief(n)}, "apply": {"track_id": c.get("track_id")}})
            ab = p.get("atom_balance")
            if isinstance(ab, dict) and ab.get("balanced") is False:
                items.append({**ref, "site": "reaction_balance", "label": f"{cid}:{nid} reaction", "question": "Is this reaction's atom imbalance explained ONLY by missing stoichiometric coefficients (the reaction as written is otherwise chemically correct)?", "evidence": {"atom_balance": ab, "reaction": node_brief(n)}})
            for other in p.get("isomer_undecided") or []:
                m = nodes.get(other)
                items.append({**ref, "site": "isomer_review", "label": f"{cid}:{nid} ? {cid}:{other}", "question": "Do these two notations describe the SAME molecule, stereochemistry included?", "evidence": {"a": node_brief(n), "b": node_brief(m) if m else {"node_id": other, "missing": True}}, "apply": {"other_node_id": other}})
                cap_gaps.append({**ref, "flag": "isomer_undecided", "other": other})
            if p.get("undecided_components"): cap_gaps.append({**ref, "flag": "undecided_components", "components": p["undecided_components"]})
            if p.get("unresolved_components"): data_gaps.append({**ref, "flag": "unresolved_components", "components": p["unresolved_components"], "kind": "compound not present in this graph (reference data)"})
        for e in g.get("edges", []):
            p = e.get("properties") or {}
            for k, a, b in (("transfer_candidates_a_to_b", e.get("from_node"), e.get("to_node")), ("transfer_candidates_b_to_a", e.get("to_node"), e.get("from_node"))):
                for motif in p.get(k) or []:
                    items.append({**base, "edge_id": e.get("edge_id"), "node_id": b, "site": "annotation_transfer", "label": f"{cid}: {motif} {a} → {b}", "question": f"Does the '{motif}' annotation of the source protein transfer to its ortholog (the target protein has this motif too)?",
                                  "evidence": {"motif": motif, "sequence_identity": p.get("sequence_identity"), "orthology_type": p.get("orthology_type"), "source": node_brief(nodes.get(a, {})), "target": node_brief(nodes.get(b, {}))}, "apply": {"motif": motif, "from_node": a}})
    return items, data_gaps, cap_gaps

def main(a):
    out = a[0]; opt = lambda k, d=None: a[a.index(k) + 1] if k in a else d
    gdir, n = opt("--graphs", GR), int(opt("--n", "3")); kinds = set(opt("--kinds", ",".join(SITES)).split(","))
    unknown = kinds - set(SITES)
    if unknown: raise SystemExit(f"unknown kinds {sorted(unknown)} (allowed: {', '.join(SITES)})")
    items, data_gaps, cap_gaps = scan(gdir); items = [i for i in items if i["site"] in kinds]
    rep = {"graphs_dir": os.path.abspath(gdir), "items": len(items), "by_site": {s: sum(1 for i in items if i["site"] == s) for s in SITES}, "data_gaps": data_gaps, "capability_gap_evidence": cap_gaps, "reviews": []}
    if "--dry" in a:
        rep["reviews"] = [{**i, "answer": None, "status": "not reviewed (--dry)"} for i in items]; json.dump(rep, open(out, "w"), indent=1); print(json.dumps(rep["by_site"]), "→", out); return
    from host_call import call
    for i in items:
        try:
            r = call("judge_yes_no", {"site": i["site"], "question": i["question"], "context": json.dumps(i["evidence"]), "n": n})
            rep["reviews"].append({**i, "answer": r.get("answer"), "tokens": r.get("tokens")})
        except Exception as e: rep["reviews"].append({**i, "answer": None, "error": repr(e)[:300]})
    # E2: one capability gap for the whole undecided-isomorphism evidence (record_capability_gaps dedupes by kind+name), with every occurrence in the detail
    if cap_gaps:
        try: rep["capability_gap"] = call("capability_gap", {"name": "molecular-graph canonicaliser beyond the isomorphism search budget", "detail": json.dumps({"why": "the native isomorphism search returned undecided — its budget ran out, or (I2b) a / \\ stereo mark sits on a ring-closure bond, which is not interpreted yet; a canonical labelling (a native nauty-style canonicaliser) with ring-closure bond-direction handling decides these", "occurrences": cap_gaps})[:60000]})
        except Exception as e: rep["capability_gap"] = {"error": repr(e)[:300]}
    yes = [r for r in rep["reviews"] if r["answer"] == "YES"]
    rep["summary"] = {"reviewed": len(rep["reviews"]), "yes": len(yes), "no": sum(1 for r in rep["reviews"] if r["answer"] == "NO"), "errors": sum(1 for r in rep["reviews"] if r["answer"] is None)}
    p = out if out.endswith(".reviews.json") else out + ".reviews.json"; json.dump(rep, open(p, "w"), indent=1)
    print(json.dumps(rep["summary"]), "→", p)
    subprocess.run([sys.executable, os.path.join(HERE, "record_run.py"), "validation", p, "--run-name", "evidence-review"])
    if yes:   # APPLY: YES answers only → a NEW review graph (originals untouched) + container links from every source graph
        rg = out[:-5] + ".accepted.json" if out.endswith(".json") else out + ".accepted.json"
        json.dump({"reviews_file": os.path.abspath(p), "accepted": yes}, open(rg, "w"), indent=1)
        hub = call("graph_build", {"modality": "evidence_review", "path": os.path.abspath(rg)})["recorded_container_id"]
        links = [{"from": s, "to": hub, "type": "Mentions", "inverse": "ReferencedBy"} for s in sorted({r["graph"] for r in yes if isinstance(r["graph"], int)})]
        for k in range(0, len(links), 200): call("graph_link", {"links": links[k:k + 200]})
        print(len(yes), "accepted findings → review graph container", hub)

if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
