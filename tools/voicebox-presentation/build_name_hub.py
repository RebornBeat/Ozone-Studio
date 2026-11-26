#!/usr/bin/env python3
"""I3 / I4 / I5 / I8 (written 2026-11-25, EDITED — not run): IDENTITY HUBS for domains identified by AUTHORITATIVE IDS — taxon (NCBI taxid), gene (HGNC id / symbol
with id), protein (UniProt accession), drug (DrugBank id). Scans every recorded graph (no cap) for nodes carrying those ids or names (properties: taxid / ncbi_taxid,
hgnc_id, gene_symbol / gene_name, accession / uniprot_id, drugbank_id, drug_name, scientific_name / species_name). GROUPING RULE: only an equal authoritative ID makes
one identity (alternate names kept on it). Everything weaker is a REVIEW CANDIDATE (I8), never a merge: (a) the same exact name under different ids, (b) a name with no
id that equals a name of an identified entity, (c) one id carried with different names (alternates — kept, and listed for review if they differ beyond case/space).
Candidates go to the yes/no review (call-site expansion, strength-N) with this record as the evidence; only a yes writes an equivalence. Missing backbones (NCBI
taxonomy, HGNC, UniProt, DrugBank — download only through quarantine / download_check) are named as gaps: ids are taken as given in the graphs, not validated, until then.
Usage: build_name_hub.py <taxon|gene|protein|drug|speaker> <out_hub.json> [--accepted <hub.json.reviews.json>]"""
import glob, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
DOM = {"taxon": (("taxid", "ncbi_taxid", "taxon_id"), ("scientific_name", "species_name", "species"), "Taxon"), "gene": (("hgnc_id", "gene_id", "ensembl_gene_id"), ("gene_symbol", "gene_name", "symbol"), "Gene"),
       "protein": (("accession", "uniprot_id", "uniprot_accession"), ("protein_name", "entry_name"), "Protein"), "drug": (("drugbank_id", "chembl_id"), ("drug_name", "ligand_name"), "Drug"),
       # I10 (EDITED 2026-11-26, not run): SPEAKER — the corpus-scoped id (`corpus:speaker`, written on Speaker nodes by the speech_corpus extractor) is authoritative within its
       # corpus, so the same speaker across shards / graphs becomes ONE identity. Speakers in different corpora are never merged by id (a judgement → review only when a
       # name is shared). Diarization labels (audio `speaker_id` = SPEAKER_00 …) are recording-local and are deliberately NOT keys.
       "speaker": (("corpus_speaker_id",), ("speaker_name",), "Speaker")}
norm = lambda s: re.sub(r"\s+", " ", str(s).strip().lower())
def main(a):
    dom, out = a[0], a[1]; idk, namek, ent = DOM[dom]; by_id, noid, sources = {}, [], set()
    for f in sorted(glob.glob(os.path.join(GR, "*.json"))):
        try: g = json.load(open(f))
        except Exception: continue
        cid = os.path.basename(f).rsplit("_", 1)[-1].split(".")[0]
        for n in g.get("nodes", []):
            pr = {**(n.get("properties") or {}), **{k: v for k, v in n.items() if not isinstance(v, (dict, list))}}
            i = next((str(pr[k]) for k in idk if pr.get(k) not in (None, "")), None); nm = next((str(pr[k]) for k in namek if pr.get(k) not in (None, "")), None)
            if i is None and nm is None: continue
            sources.add(cid); m = {"id": f"{cid}:{n.get('node_id')}", "name": nm, "authoritative_id": i}
            (by_id.setdefault(i, []).append(m) if i else noid.append(m))
    name_ids_pre = {}
    for i_, ms_ in by_id.items():
        for m_ in ms_:
            if m_["name"]: name_ids_pre.setdefault(norm(m_["name"]), set()).add(i_)
    groups = [{"identity_key": f"{dom}:{i}", "members": ms} for i, ms in sorted(by_id.items())]
    # I8: apply ONLY review YES answers (from review_identity_candidates.py) — a YES on "one name, different ids" merges those ids' groups, with provenance
    accepted_noid, accepted_alt = set(), set()
    if "--accepted" in a:
        acc = [r for r in json.load(open(a[a.index("--accepted") + 1]))["reviews"] if r.get("answer") == "YES"]
        # I8b (EDITED 2026-11-26, not run): a YES on "<graph:node> ≟ <dom>:<id>" (a name WITHOUT an id equal to a name of ONE identified entity) adds that member to the
        # entity's group, with provenance; a YES on "<dom>:<id>" (one id, different names) confirms the names as alternates. Candidates are one per (member, id), so a YES is never ambiguous.
        noid_by_ref = {m["id"]: m for m in noid}
        for r in acc:
            mm = re.fullmatch(r"(\S+) ≟ " + re.escape(dom) + r":(.+)", r["label"])
            if mm and mm.group(1) in noid_by_ref:
                g_ = next((g for g in groups if g["identity_key"] == f"{dom}:{mm.group(2)}"), None)
                if g_: g_["members"].append({**noid_by_ref[mm.group(1)], "added_by_review": r["label"]}); accepted_noid.add(mm.group(1))
            elif r["label"].startswith(f"{dom}:") and any(g["identity_key"] == r["label"] for g in groups):
                next(g for g in groups if g["identity_key"] == r["label"])["alternates_confirmed_by_review"] = True; accepted_alt.add(r["label"])
        for r in acc:
            ids = sorted(name_ids_pre.get(r["label"], [])) if r["label"] in name_ids_pre else []
            if len(ids) > 1:
                keep = next(g for g in groups if g["identity_key"] == f"{dom}:{ids[0]}"); keep.setdefault("merged_by_review", [])
                for other in ids[1:]:
                    og = next((g for g in groups if g["identity_key"] == f"{dom}:{other}"), None)
                    if og: keep["members"] += og["members"]; keep["merged_by_review"].append({"id": other, "label": r["label"]}); groups.remove(og)
    name_ids = {}
    for i, ms in by_id.items():
        for m in ms:
            if m["name"]: name_ids.setdefault(norm(m["name"]), set()).add(i)
    rc = []
    for nm, ids in name_ids.items():
        if len(ids) > 1: rc.append({"label": nm, "reason": f"the same name carries different {dom} ids {sorted(ids)}", "status": "pending review"})
    for m in noid:
        if m["name"] and norm(m["name"]) in name_ids and m["id"] not in accepted_noid:
            for i in sorted(name_ids[norm(m["name"])]): rc.append({"label": f"{m['id']} ≟ {dom}:{i}", "reason": f"name '{m['name']}' without an id equals a name of the identified {dom} {i}", "status": "pending review"})
    for i, ms in by_id.items():
        names = {norm(m["name"]) for m in ms if m["name"]}
        if len(names) > 1 and f"{dom}:{i}" not in accepted_alt: rc.append({"label": f"{dom}:{i}", "reason": f"one id with different names {sorted(names)} (kept as alternates)", "status": "pending review"})
    doc = {"domain": dom, "entity": ent, "basis": f"equal authoritative {dom} id (taken as given — backbone not yet imported: a recorded gap)", "groups": groups, "review_candidates": rc, "rejected": [{"id": m["id"], "smiles": "", "error": "no authoritative id (unresolved)"} for m in noid if not (m["name"] and norm(m["name"]) in name_ids) and m["id"] not in accepted_noid], "undecided_pairs": [], "sources": sorted(int(s) for s in sources if s.isdigit())}
    json.dump(doc, open(out, "w"))
    hub = call("graph_build", {"modality": "identity_hub", "path": os.path.abspath(out)})["recorded_container_id"]
    links = [{"from": s, "to": hub, "type": "Mentions", "inverse": "ReferencedBy"} for s in doc["sources"]]
    for k in range(0, len(links), 200): call("graph_link", {"links": links[k:k + 200]})
    from identity_index import update_index; update_index(dom, hub, groups)   # I9
    print(dom, len(groups), "identities;", len(rc), "review candidates;", len(doc["rejected"]), "unresolved; hub", hub)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 and sys.argv[1] in DOM else print(__doc__)
