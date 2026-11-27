# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). The pre-convergence Python
# extractor; text.py now maps the native text engine's StructureDocument (structure.rs, a faithful port of this file). Register:
# docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Text graph — chunks -> graph: Document > Section (headings / CHAPTER lines) > Paragraph > Sentence (Follows chain), plus Entity, Definition and Citation nodes and discourse relations.
Sources (web 2026-11-18; they covered discourse, argument mining, NER and readability but NOTHING on citation extraction or definitions, so those two are pattern rules that are NOT sourced):
Stede, *Discourse Processing* (coherence relations are signalled by connectives; coreference + coherence relations make local coherence); Wachsmuth's computational-argumentation course
(argumentative units, supporting vs objecting); CareerFoundry / TextAnalysisR (NER classes; Flesch Reading Ease, Flesch-Kincaid, TTR vs MATTR).
Built (all computed from the raw text): readability — Flesch Reading Ease 206.835 - 1.015*W/S - 84.6*Syl/W and Flesch-Kincaid grade 0.39*W/S + 11.8*Syl/W - 15.59 (syllables by vowel-group counting: an
approximation, recorded); lexical diversity — MATTR (window 50); discourse relations from CUE-PHRASE connectives at a sentence start (contrast, cause, addition, example, condition, sequence -> edges Contrasts /
Causes / Elaborates / Supports / Follows between the sentence and the previous one; a connective lexicon is the standard approach in discourse processing but is a RULE, listed in `analysis`); entities = runs of
capitalised words not at a sentence start + years; Definition patterns ("X is a/an/the Y", "X refers to", "X means", "X, called Y", "defined as") -> Definition nodes with `Defines` edges; citations = [n], (Author, 2019),
(Author et al., 2019), doi:, URLs -> Citation nodes with `References` edges. Entities that share a sentence get RelatesTo{sentences}.
NOT computed: coreference, argument-unit classification (claim vs evidence), true NER classes, language identification, summarisation."""
import os, re
from graph_extract import G
CUES = {
    "Contrasts": ["however", "but", "although", "though", "whereas", "yet", "nevertheless", "on the other hand", "in contrast", "instead"],
    "Causes": ["because", "therefore", "thus", "hence", "consequently", "as a result", "so"],
    "Elaborates": ["for example", "for instance", "in particular", "specifically", "that is", "in other words"],
    "Supports": ["moreover", "furthermore", "in addition", "also", "besides", "similarly", "likewise"],
    "Follows": ["first", "second", "third", "then", "next", "finally", "afterwards", "subsequently"],
    "Conditions": ["if", "unless", "otherwise", "provided that"],
}
SENT = re.compile(r"(?<=[.!?])[\"')\]]*\s+(?=[\"'(\[]?[A-Z0-9])")
VOW = re.compile(r"[aeiouy]+")
def syll(w):
    w = re.sub(r"[^a-z]", "", w.lower())
    if not w: return 0
    n = len(VOW.findall(w))
    if w.endswith("e") and not w.endswith(("le", "ee")) and n > 1: n -= 1
    return max(1, n)
def words(s): return re.findall(r"[A-Za-z][A-Za-z'\-]*", s)
def readability(sents):
    W = sum(len(words(s)) for s in sents); S = max(1, len(sents)); Y = sum(syll(w) for s in sents for w in words(s))
    if W == 0: return {"words": 0}
    return {"words": W, "sentences": len(sents), "syllables": Y, "flesch_reading_ease": round(206.835 - 1.015 * W / S - 84.6 * Y / W, 2), "flesch_kincaid_grade": round(0.39 * W / S + 11.8 * Y / W - 15.59, 2)}
def mattr(ws, win=50):
    ws = [w.lower() for w in ws]
    if len(ws) < win: return round(len(set(ws)) / max(1, len(ws)), 4)
    v = [len(set(ws[i:i + win])) / win for i in range(len(ws) - win + 1)]; return round(sum(v) / len(v), 4)
DEF = [re.compile(r"\b([A-Z][\w\- ]{1,40}?|[a-z][\w\-]{2,30}) (?:is|are) (?:a|an|the) ([^.;]{3,80})"), re.compile(r"\b([\w\- ]{2,40}?) refers to ([^.;]{3,80})"), re.compile(r"\b([\w\- ]{2,40}?) means ([^.;]{3,80})"),
       re.compile(r"\b([\w\- ]{2,40}?),? (?:also )?called ([^.;,]{2,40})"), re.compile(r"\b([\w\- ]{2,40}?) (?:is|are) defined as ([^.;]{3,80})")]
CIT = [re.compile(r"\[(\d{1,3}(?:[,–\-\s]\s*\d{1,3})*)\]"), re.compile(r"\(([A-Z][A-Za-z\-]+(?: et al\.| and [A-Z][A-Za-z\-]+)?,? (?:19|20)\d\d[a-z]?)\)"), re.compile(r"\b(doi:\s*10\.\d{4,9}/\S+)", re.I), re.compile(r"(https?://[^\s)>\]]+)")]
ENT = re.compile(r"(?<![.!?]\s)(?<!^)\b([A-Z][a-z]+(?:\s+(?:of|the|de|von|van)?\s*[A-Z][a-z]+)*)\b")
def cue(sent):
    low = sent.lower().lstrip("\"'([ ")
    for rel, cs in CUES.items():
        for c in sorted(cs, key=len, reverse=True):
            if low.startswith(c + " ") or low.startswith(c + ","): return rel, c
    return None
def extract(path):
    raw = open(path, encoding="utf8", errors="ignore").read()
    # 2026-11-27: the fixed 5 MB refusal is REMOVED (no invented size); graph_build's memory-derived guard protects the machine
    lines = raw.splitlines(); g = G()
    doc = g.node("Document", os.path.basename(path), f"{len(raw)} characters", characters=len(raw))
    head = re.compile(r"^\s*(?:#{1,6}\s+.+|CHAPTER\s+[IVXLC\d]+\b.*|Chapter\s+[IVXLC\d]+\b.*|[A-Z][A-Z0-9 ,.'\-:]{3,60})\s*$")
    secs, cur, buf = [], None, []
    def flush():
        nonlocal buf
        if buf: secs[-1][1].append(" ".join(buf)) if secs else None
        buf = []
    secs.append(("(start)", []))
    i = 0
    while i < len(lines):
        ln = lines[i]; s = ln.strip(); i += 1
        is_chapter = bool(re.match(r"^(CHAPTER|Chapter)\s+[IVXLC\d]+\b", s))
        if head.match(ln) and len(s) < 80 and (s.startswith("#") or is_chapter or (s.isupper() and not s.endswith("."))):
            flush(); title = s.lstrip("# ").strip()
            # a chapter title often sits on the next non-empty line ("CHAPTER I." / "Down the Rabbit-Hole"): join it
            if is_chapter and len(title) < 14 and i < len(lines):
                j = i
                while j < len(lines) and not lines[j].strip(): j += 1
                nxt = lines[j].strip() if j < len(lines) else ""
                if nxt and len(nxt) < 60 and not nxt.endswith(".") and not head.match(lines[j]): title += " " + nxt; i = j + 1
            secs.append((title, []))
        elif not s: flush()
        else: buf.append(s)
    flush()
    secs = [x for x in secs if x[1]]
    allsent = []; ents = {}; sn = []; prev_sec = None; ncite = ndef = nrel = 0; gen_cites = {}
    for si, (title, paras) in enumerate(secs):
        sec = g.node("Section", title[:60], f"{len(paras)} paragraphs", index=si); g.edge(doc, sec, "Contains")
        if prev_sec: g.edge(prev_sec, sec, "Precedes")
        prev_sec = sec
        for pi, ptxt in enumerate(paras):
            para = g.node("Paragraph", f"{title[:24]} ¶{pi + 1}", ptxt[:160], words=len(words(ptxt))); g.edge(sec, para, "Contains")
            for sent in [x.strip() for x in SENT.split(ptxt) if x.strip()]:
                allsent.append(sent)
                s_ = g.node("Sentence", sent[:60], sent, words=len(words(sent)), syllables=sum(syll(w) for w in words(sent))); g.edge(para, s_, "Contains")
                if sn: g.edge(sn[-1], s_, "Follows")
                c = cue(sent)
                if c and sn: g.edge(s_, sn[-1], c[0], cue=c[1]); nrel += 1
                for rx in DEF:
                    m = rx.search(sent)
                    if m and len(m.group(1).split()) <= 5:
                        d = g.node("Definition", m.group(1).strip()[:50], sent, term=m.group(1).strip(), definition=m.group(2).strip()); g.edge(s_, d, "Defines"); ndef += 1; break
                for rx in CIT:
                    for m in rx.finditer(sent):
                        key = m.group(1).strip()
                        if key not in gen_cites: gen_cites[key] = g.node("Citation", key[:60], key, text=key)
                        g.edge(s_, gen_cites[key], "References"); ncite += 1
                found = {m.group(1) for m in ENT.finditer(sent) if len(m.group(1)) > 2} | set(re.findall(r"\b(1[5-9]\d\d|20\d\d)\b", sent))
                names = []
                for e in found:
                    if e not in ents: ents[e] = g.node("Entity", e, f"mentioned entity {e}", entity=e, mentions=0)
                    g.nodes[ents[e] - 1]["properties"]["mentions"] += 1; g.edge(s_, ents[e], "Mentions"); names.append(e)
                sn.append(s_)
    # entity co-occurrence (shared sentences) — only for entities mentioned together at least twice
    co = {}
    sent_ents = {}
    for e in g.edges:
        if e["edge_type"] == "Mentions": sent_ents.setdefault(e["from_node"], []).append(e["to_node"])
    for lst in sent_ents.values():
        for i in range(len(lst)):
            for j in range(i + 1, len(lst)): k = (min(lst[i], lst[j]), max(lst[i], lst[j])); co[k] = co.get(k, 0) + 1
    for (a, b), n in sorted(co.items(), key=lambda kv: -kv[1]):   # 2026-11-26: every co-occurring pair (the 500 cap and the section/paragraph caps removed; sentence content is the full sentence)
        if n >= 2: g.edge(a, b, "RelatesTo", sentences=n)
    rd = readability(allsent); rd["mattr_50"] = mattr([w for s in allsent for w in words(s)])
    g.nodes[doc - 1]["properties"].update(rd)
    return g.out([f"Text {os.path.basename(path)}: {len(secs)} sections, {len(allsent)} sentences, {len(ents)} entities, {ndef} definitions, {len(gen_cites)} citations, {nrel} discourse relations; Flesch reading ease {rd.get('flesch_reading_ease')}."],
                 readability=rd, rules="cue-phrase connectives; capitalised-run entities; definition / citation patterns", entry_points=[doc])
