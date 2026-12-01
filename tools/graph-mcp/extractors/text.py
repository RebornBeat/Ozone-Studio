"""Text graph — CONVERGED onto the native text engine (2026-11-27; EDITED, not run). Measurement is native: the text pipeline's
`StructureDocument` (structure.rs — a faithful port of the previous Python extractor, now text_legacy.py) returns sections, paragraphs,
sentences, discourse cues, definitions, citations, entities + years, entity co-occurrence and readability. This extractor maps it to the
same graph: Document > Section (Precedes) > Paragraph > Sentence (Follows), cue relations (Contrasts / Causes / Elaborates / Supports /
Follows / Conditions) to the previous sentence, Definition (Defines), Citation (References), Entity (Mentions), RelatesTo between entities
sharing >= 2 sentences. Rules stay labelled as rules (connective lexicon, capitalised-run entities, definition / citation patterns)."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_TEXT_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "text"))

def extract(path):
    raw = open(path, encoding="utf8", errors="ignore").read()
    p = subprocess.run([BIN], input=json.dumps({"action": {"type": "StructureDocument", "text": raw}}), capture_output=True, text=True, timeout=86400)
    if p.returncode != 0: raise RuntimeError(f"native text engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout); o = o.get("output", o)
    if not o.get("success"): raise RuntimeError(f"native text engine: {o.get('error')}")
    d = o["document_structure"]; rd = d.get("readability") or {}
    g = G(); doc = g.node("Document", os.path.basename(path), f"{len(raw)} characters", characters=len(raw), **{k: v for k, v in rd.items() if k != "basis" and v is not None})
    ents, cites = {}, {}; prev_sec = None; sn = []
    for si, sec in enumerate(d.get("sections") or []):
        title = sec["title"]; sn_ = g.node("Section", title[:60], f"{len(sec['paragraphs'])} paragraphs", index=si); g.edge(doc, sn_, "Contains")
        if prev_sec: g.edge(prev_sec, sn_, "Precedes")
        prev_sec = sn_
        for pi, para in enumerate(sec["paragraphs"]):
            pn = g.node("Paragraph", f"{title[:24]} ¶{pi + 1}", para["text"][:160], words=para["words"]); g.edge(sn_, pn, "Contains")
            for st in para["sentences"]:
                s_ = g.node("Sentence", st["text"][:60], st["text"], words=st["words"]); g.edge(pn, s_, "Contains")
                if sn: g.edge(sn[-1], s_, "Follows")
                if st.get("cue") and sn: g.edge(s_, sn[-1], st["cue"]["relation"], cue=st["cue"]["connective"])
                if st.get("definition"):
                    df = st["definition"]; dn = g.node("Definition", df["term"][:50], st["text"], term=df["term"], definition=df["definition"]); g.edge(s_, dn, "Defines")
                for k in st.get("citations") or []:
                    if k not in cites: cites[k] = g.node("Citation", k[:60], k, text=k)
                    g.edge(s_, cites[k], "References")
                for e in st.get("entities") or []:
                    if e not in ents: ents[e] = g.node("Entity", e, f"mentioned entity {e}", entity=e, mentions=(d.get("entities") or {}).get(e))
                    g.edge(s_, ents[e], "Mentions")
                sn.append(s_)
    for pr in d.get("entity_cooccurrence") or []:
        # §A 55 (2026-12-01): the >= 2 shared sentences count only NOMINATES an entity relation (a relation is a judgement). On this graph-tool
        # (comparison) path the edge says so; the JUDGED entity relations come from the text pipeline's own call sites (text_entities /
        # text_sentence_relationships, strength-N yes/no) on the host route.
        if pr["a"] in ents and pr["b"] in ents: g.edge(ents[pr["a"]], ents[pr["b"]], "RelatesTo", sentences=pr["sentences"], nominated=True, basis="co-occurrence in >= 2 sentences (a nomination, not a judged relation)")
    c = d.get("counts") or {}
    return g.out([f"Text {os.path.basename(path)}: {c.get('sections')} sections, {c.get('sentences')} sentences, {len(ents)} entities, {c.get('definitions')} definitions, {len(cites)} citations, {c.get('discourse_relations')} discourse relations (native engine)."],
                 readability=rd, rules=d.get("rules"), engine="native text StructureDocument", entry_points=[doc])
