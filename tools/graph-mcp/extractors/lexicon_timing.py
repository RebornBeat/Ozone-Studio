"""W7 (written 2026-11-24, EDITED — not run): LEXICON TIMING relationships from aligned real speech. Input = an aligned speech_corpus manifest JSONL (rows with `alignment` [{label,start_ms,end_ms,word_index}] from the own aligner).
Nodes: Lexeme (the word; properties: tokens, recordings (ids, ALL of them), per-position phone timing [{ph, n, median_ms, p10_ms, p90_ms}] , utterance-final share) and Pause nodes for word pairs that were followed by a pause.
Edges: Precedes (Lexeme A -> Lexeme B, properties: n occurrences, pause_n (pauses >= 100 ms between them), pause_ms_median) — the measured gap between neighbours; MeasuredIn is expressed as the `recordings` property
(ids of every recording the facts come from, no sampling). Language `en`; a Lexeme here is a measurement record keyed by the surface word and does not replace the Lexicon entry (pronunciations stay in the Lexicon shard).
Modality `lexicon_timing` (ext .jsonl)."""
import re, collections, json, statistics as st
from graph_extract import G
PAUSE_MS = 100
def aligned_words(r):
    """The aligner's word list for an ALIGNED row (`word_index` counts these): the manifest's `aligned_words`, else the aligner's own rule
    (re.findall(r"[a-z']+", text.lower())). 2026-11-26: extractors used a whitespace split, which disagrees whenever a token carries a
    hyphen / digit / punctuation and attached phones to the WRONG words."""
    if r.get("aligned_words"): return r["aligned_words"]
    t = r.get("text") or ""   # older manifests: the aligner's rule for the row's language (tools/voicebox-presentation/align_tokens.py)
    return re.findall(r"[a-z']+", t.lower()) if (r.get("language") or "en").lower().startswith("en") else re.findall(r"[^\W\d_]+(?:['\u2019][^\W\d_]+)*", t.casefold())

def extract(path):
    rows = [json.loads(l) for l in open(path) if l.strip()]
    stats = collections.defaultdict(lambda: {"tokens": 0, "recs": [], "pos": collections.defaultdict(list), "final": 0})
    pair = collections.defaultdict(lambda: {"n": 0, "pauses": []})
    for r in rows:
        words = aligned_words(r); al = r.get("alignment") or []
        by_w = collections.defaultdict(list); sil_after = {}
        wi = -1
        for i, p in enumerate(al):
            if p["label"] == "SIL":
                if 0 < i < len(al) - 1: sil_after[wi] = p["end_ms"] - p["start_ms"]
                continue
            wi = p.get("word_index", wi); by_w[wi].append(p)
        for w_i, ps in by_w.items():
            if w_i is None or w_i >= len(words): continue
            s = stats[words[w_i]]; s["tokens"] += 1; s["recs"].append(r["id"]); s["final"] += 1 if w_i == len(words) - 1 else 0
            # keyed by (position, label, STRESS): stressed and unstressed realisations are separate (2026-11-26; None = not recorded)
            for k, p in enumerate(ps): s["pos"][(k, p["label"], p.get("stress"))].append(p["end_ms"] - p["start_ms"])
        for w_i in range(len(words) - 1):
            if w_i in by_w and (w_i + 1) in by_w:
                e = pair[(words[w_i], words[w_i + 1])]; e["n"] += 1
                if sil_after.get(w_i, 0) >= PAUSE_MS: e["pauses"].append(sil_after[w_i])
    g = G(); node = {}
    q = lambda v, p: sorted(v)[int(p * (len(v) - 1))]
    for w, s in stats.items():
        pos = [{"index": k, "ph": ph, "stress": sx, "n": len(v), "median_ms": st.median(v), "p10_ms": q(v, .1), "p90_ms": q(v, .9)} for (k, ph, sx), v in sorted(s["pos"].items(), key=lambda kv: (kv[0][0], kv[0][1], -1 if kv[0][2] is None else kv[0][2]))]
        node[w] = g.node("Lexeme", w, f"{w}: {s['tokens']} aligned tokens", tokens=s["tokens"], recordings=s["recs"], utterance_final_tokens=s["final"], phone_timing=pos, language="en")
    for (a, b), e in pair.items():
        if a in node and b in node: g.edge(node[a], node[b], "Precedes", n=e["n"], pause_n=len(e["pauses"]), pause_ms_median=(st.median(e["pauses"]) if e["pauses"] else None))
    return g.out([f"Lexicon timing: {len(node)} lexemes, {len(pair)} neighbour pairs from {len(rows)} aligned recordings."], domain="lexicon timing", recordings=len(rows), entry_points=[w for w in list(node)[:1]])
