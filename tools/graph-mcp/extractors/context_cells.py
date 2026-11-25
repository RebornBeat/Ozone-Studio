"""H3 (written 2026-11-25, EDITED — not run): CONTEXT CELLS as graph nodes. Input = a cells JSONL from build_context_cells.py (one row per cell: key, phone, left/right class, stress, word position, phrase-final, speaker class, n, duration mean/var/median/histogram, recordings = ids of EVERY contributing recording).
Nodes: Phone (one per phone) > ContextCell (properties = the row; the histogram and recording ids are kept whole) ; SpeakerClass (one per class). Edges: Contains (Phone → Cell), Contains (SpeakerClass → Cell), RelatedTo between cells that differ only in the right class (the neighbour-context relation), none else.
No scores; counts and measured values only; a cell with n below the fit threshold is still recorded (thin cells are the acquisition signal, H19). Modality `context_cells` (ext .jsonl)."""
import json
from graph_extract import G
def extract(path):
    rows = [json.loads(l) for l in open(path) if l.strip()]; g = G(); phones = {}; classes = {}; by_base = {}
    for r in rows:
        if r["phone"] not in phones: phones[r["phone"]] = g.node("Phone", r["phone"], f"phone {r['phone']}")
        if r["speaker_class"] not in classes: classes[r["speaker_class"]] = g.node("SpeakerClass", r["speaker_class"], f"speaker class {r['speaker_class']}")
        c = g.node("ContextCell", r["key"], f"{r['phone']} after {r['left_class']} before {r['right_class']} stress {r['stress']} {r['word_pos']}{' phrase-final' if r['phrase_final'] else ''} [{r['speaker_class']}] n={r['n']}",
                   **{k: v for k, v in r.items() if k != "key"})
        g.edge(phones[r["phone"]], c, "Contains"); g.edge(classes[r["speaker_class"]], c, "Contains")
        base = (r["phone"], r["left_class"], r["stress"], r["word_pos"], r["phrase_final"], r["speaker_class"]); by_base.setdefault(base, []).append(c)
    for cells in by_base.values():
        for a, b in zip(cells, cells[1:]): g.edge(a, b, "RelatedTo", relation="same phone and left context, different right class")
    return g.out([f"Context cells: {len(rows)} cells, {len(phones)} phones, {len(classes)} speaker classes."], domain="context cells", cells=len(rows), entry_points=list(phones))
