"""Speech corpus graph (written 2026-11-24): a manifest JSONL (one row per recording: {id, audio_path, text, speaker, language?, corpus?, sex?, license?, source?}) becomes the graph training reads FROM
(operator 2026-11-24: training works on graphed data, capless — every row, no sampling). Nodes: Corpus > Speaker > Recording (properties: audio_path = FileReference to the raw file (never copied), language, license,
sex, transcript) ; Word nodes per recording in reading order (Precedes chain, Recording Contains Word). Optional per-row `alignment` ([{label,start_ms,end_ms,word_index?}]) adds Phone nodes (Precedes chain,
Word Contains Phone, OccursDuring when the phone falls in the word's span) so the aligner's output and the fitted durations/pauses live on the graph with relationships; optional `pause_before_ms` on a word is kept as
a property and a `Follows` gap edge. No scores; counts/measured values only. Modality `speech_corpus` (ext .jsonl)."""
import json, os, re
from graph_extract import G
def aligned_words(r):
    """The aligner's word list for an ALIGNED row (`word_index` counts these): the manifest's `aligned_words`, else the aligner's own rule
    (re.findall(r"[a-z']+", text.lower())). 2026-11-26: extractors used a whitespace split, which disagrees whenever a token carries a
    hyphen / digit / punctuation and attached phones to the WRONG words."""
    if r.get("aligned_words"): return r["aligned_words"]
    t = r.get("text") or ""   # older manifests: the aligner's rule for the row's language (tools/voicebox-presentation/align_tokens.py)
    return re.findall(r"[a-z']+", t.lower()) if (r.get("language") or "en").lower().startswith("en") else re.findall(r"[^\W\d_]+(?:['\u2019][^\W\d_]+)*", t.casefold())

def extract(path):
    g = G(); rows = [json.loads(l) for l in open(path) if l.strip()]
    corp, spk, n_words, n_phones = {}, {}, 0, 0; corp_names = []
    for r in rows:
        c = r.get("corpus") or "unspecified"
        if c not in corp: corp_names.append(c); corp[c] = g.node("Corpus", c, f"corpus {c}", license=r.get("license"), source=r.get("source"))
        k = (c, r.get("speaker") or "unknown")
        if k not in spk: spk[k] = g.node("Speaker", k[1], f"speaker {k[1]} in {c}", sex=r.get("sex"), language=r.get("language"), corpus=c, corpus_speaker_id=f"{c}:{k[1]}");   # I10 2026-11-26: corpus-scoped speaker id (the speaker identity hub groups the same speaker across shards/graphs) g.edge(corp[c], spk[k], "Contains")
        rec = g.node("Recording", r.get("id") or os.path.basename(r["audio_path"]), (r.get("text") or ""), audio_path=r["audio_path"], language=r.get("language"), license=r.get("license"), transcript=r.get("text"), split=r.get("split"))
        g.edge(spk[k], rec, "Contains")
        # aligned rows: the aligner's tokens (word_index counts them); unaligned rows keep the whitespace tokens (no index to agree with)
        words = aligned_words(r) if r.get("alignment") else re.findall(r"[^\s]+", r.get("text") or ""); prev = None; wn = []
        for i, w in enumerate(words):
            n = g.node("Word", w.lower(), w, index=i); g.edge(rec, n, "Contains"); n_words += 1
            if prev: g.edge(prev, n, "Precedes")
            prev = n; wn.append(n)
        pv = None; piw = {}
        for j, p in enumerate(r.get("alignment") or []):
            # index = position in the RECORDING (kept); pos_in_word = position inside its word (2026-11-26: what same-word retrieval needs);
            # stress = the Lexicon stress of this phone when the alignment carries it (absent = not known, never assumed)
            extra = {}
            if p.get("word_index") is not None: extra["pos_in_word"] = piw.get(p["word_index"], 0); piw[p["word_index"]] = extra["pos_in_word"] + 1
            if p.get("stress") is not None: extra["stress"] = p["stress"]
            n = g.node("Phone", p["label"], p["label"], start_ms=p["start_ms"], end_ms=p["end_ms"], duration_ms=p["end_ms"] - p["start_ms"], index=j, **extra); n_phones += 1
            g.edge(rec, n, "Contains")
            if pv: g.edge(pv, n, "Precedes")
            pv = n
            wi = p.get("word_index")
            if wi is not None and 0 <= wi < len(wn): g.edge(wn[wi], n, "Contains"); g.edge(n, wn[wi], "OccursDuring")
    return g.out([f"Speech corpus: {len(corp)} corpora, {len(spk)} speakers, {len(rows)} recordings, {n_words} words, {n_phones} phones."], domain="speech corpus", recordings=len(rows), entry_points=list(corp_names))
