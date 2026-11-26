"""H15 (written 2026-11-25, EDITED — not run): CROSS-MODAL links for speech. Input JSONL = aligned speech manifest rows {id, audio_path, text, speaker, language, alignment:[…]}; env `OZONE_LEXICON_DIR` (default zsei_data/lexicon/<language>) supplies the Lexicon's materialised word → Lexeme container ids (`materialized.json`).
Nodes: Recording (id, audio_path) > Word (surface) ; LexemeRef (container id of the Lexeme, language) ; Realisation (phone label at position i of the word, from the alignment). Edges: Contains (Recording → Word), Mentions (Word → LexemeRef — only when the Lexicon has materialised that word; an unknown word has NO edge and is listed as a gap), Realises (Realisation → LexemeRef: which phone was realised at which position, with its measured duration),
References (Recording → File by audio_path). EEG pairing (KaraOne / Sentdex) is NOT created here — no pairing data has been inspected (captured). Modality `speech_links` (ext .jsonl)."""
import json, re, os
from graph_extract import G
def aligned_words(r):
    """The aligner's word list for an ALIGNED row (`word_index` counts these): the manifest's `aligned_words`, else the aligner's own rule
    (re.findall(r"[a-z']+", text.lower())). 2026-11-26: extractors used a whitespace split, which disagrees whenever a token carries a
    hyphen / digit / punctuation and attached phones to the WRONG words."""
    if r.get("aligned_words"): return r["aligned_words"]
    t = r.get("text") or ""   # older manifests: the aligner's rule for the row's language (tools/voicebox-presentation/align_tokens.py)
    return re.findall(r"[a-z']+", t.lower()) if (r.get("language") or "en").lower().startswith("en") else re.findall(r"[^\W\d_]+(?:['\u2019][^\W\d_]+)*", t.casefold())

def extract(path):
    g = G(); ledgers = {}; lex_ref = {}; n_words = n_links = n_gap = 0; rec_names = []
    def ledger(lang):
        if lang not in ledgers:
            p = os.path.join(os.environ.get("OZONE_LEXICON_DIR", os.path.join(os.environ.get("OZONE_ZSEI_DATA_DIR", "zsei_data"), "lexicon")), lang, "materialized.json")
            ledgers[lang] = json.load(open(p)) if os.path.exists(p) else {}
        return ledgers[lang]
    for l in open(path):
        if not l.strip(): continue
        r = json.loads(l); lang = r.get("language", "en"); led = ledger(lang)
        rec_names.append(r["id"]); rec = g.node("Recording", r["id"], r.get("audio_path", ""), audio_path=r.get("audio_path"), speaker=r.get("speaker"), language=lang)
        f = g.node("File", r.get("audio_path", ""), "audio file reference"); g.edge(rec, f, "References")
        words = aligned_words(r); phones_by_word = {}
        for p in r.get("alignment") or []:
            if p["label"] != "SIL" and p.get("word_index") is not None: phones_by_word.setdefault(p["word_index"], []).append(p)
        for i, w in enumerate(words):
            wn = g.node("Word", w, w, index=i); g.edge(rec, wn, "Contains"); n_words += 1
            cid = led.get(w.strip(".,;:!?\"'()-"))
            if cid is None: n_gap += 1; continue
            if cid not in lex_ref: lex_ref[cid] = g.node("LexemeRef", w, f"Lexeme container {cid}", lexeme_container=cid, language=lang)
            g.edge(wn, lex_ref[cid], "Mentions"); n_links += 1
            for pos, p in enumerate(phones_by_word.get(i, [])):
                rn = g.node("Realisation", p["label"], f"{w}[{pos}] = {p['label']}", position=pos, start_ms=p["start_ms"], end_ms=p["end_ms"], duration_ms=p["end_ms"] - p["start_ms"], **({"stress": p["stress"]} if p.get("stress") is not None else {})); g.edge(rn, lex_ref[cid], "Realises"); g.edge(wn, rn, "Contains")
    return g.out([f"Speech links: {n_words} words, {n_links} Mentions edges to Lexemes, {n_gap} words with no materialised Lexeme."], domain="speech links", gap_words=n_gap, entry_points=rec_names)
