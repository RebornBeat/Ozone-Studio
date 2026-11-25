#!/usr/bin/env python3
"""H19 (written 2026-11-25, EDITED — not run): ACTIVE DATA ACQUISITION from the context cells. Reads the cell JSONL files (build_context_cells.py) and ranks cells by EVIDENCE: a cell is THIN when its token count n is below the fit threshold (30) or when it exists for one speaker class but not the other. The report groups thin cells by phone and context (left/right class, stress, position)
and names what real data would fill them (e.g. "female speakers, stressed AA before nasal, word-final") — a wishlist for the next acquisition (corpus search terms / speaker types), written as JSON and as a Wanted record (graph, modality `span_events`-free: a plain `run_record` Record with kind `wanted`). Counts only; no scores.
Usage: thin_cells_report.py <cells_dir> <out.json> [--min-n 30]"""
import collections, glob, json, os, sys
def main(a):
    d, out = os.path.expanduser(a[0]), os.path.expanduser(a[1]); mn = int(a[a.index("--min-n") + 1]) if "--min-n" in a else 30
    cells = {}
    for f in sorted(glob.glob(f"{d}/cells_*.jsonl")):
        for l in open(f):
            r = json.loads(l); cells[r["key"]] = r
    thin = [r for r in cells.values() if r["n"] < mn]; single = []
    base = collections.defaultdict(dict)
    for r in cells.values(): base[(r["phone"], r["left_class"], r["right_class"], r["stress"], r["word_pos"], r["phrase_final"])][r["speaker_class"]] = r["n"]
    for k, v in base.items():
        if len(v) == 1 or (len(v) >= 2 and min(v.values()) < mn <= max(v.values())): single.append({"cell": k, "n_by_class": v})
    by_phone = collections.Counter(r["phone"] for r in thin)
    wish = [{"phone": ph, "thin_cells": n, "examples": [{k: r[k] for k in ("left_class", "right_class", "stress", "word_pos", "phrase_final", "speaker_class", "n")} for r in thin if r["phone"] == ph][:5]} for ph, n in by_phone.most_common()]
    rep = {"cells": len(cells), "min_n": mn, "thin_cells": len(thin), "classes_unbalanced": len(single), "wanted_by_phone": wish, "unbalanced_examples": single[:30], "note": "counts only; thin = fewer than min_n real tokens; fill with REAL recordings (new corpora/speakers), never synthetic"}
    json.dump(rep, open(out, "w"), indent=1); print(len(cells), "cells;", len(thin), "thin;", len(single), "class-unbalanced;", "top phones:", [(w["phone"], w["thin_cells"]) for w in wish[:8]])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
