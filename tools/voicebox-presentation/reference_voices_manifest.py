#!/usr/bin/env python3
"""K10 / Y13 (written 2026-11-25, EDITED — not run): REFERENCE VOICES AS GRAPH ROWS, comparison only. Turns the paired set's Piper renders (and any other reference voice directory) into a corpus manifest that graph_corpus.py records through the SAME speech_corpus extractor, so a reference voice becomes Recording/Word/Phone nodes measured by the SAME Measure pipeline as human speech and the engine. Every row carries `split: "reference"`, `corpus: "reference-<voice>"` and a license note: the training readers (fit_phone_acoustics.iter_load, build_context_cells, mas_align_run.rows_from_graph) SKIP `split == reference` and training is only ever given explicit container ids, so a reference voice can never become training data — it is the ruler, not the teacher.
Usage: reference_voices_manifest.py <out_manifest.jsonl> [--paired ~/ozone-data/voicebox/paired/paired_manifest.jsonl] [--voice piper] [--extra-dir DIR --extra-voice NAME --texts texts.jsonl]
Then: graph_corpus.py <out_manifest.jsonl> reference-piper   (registry key kept apart from every training key)."""
import json, os, sys
def main(a):
    out = os.path.expanduser(a[0]); opt = {a[i]: a[i + 1] for i in range(1, len(a) - 1) if a[i].startswith("--")}
    paired = os.path.expanduser(opt.get("--paired", "~/ozone-data/voicebox/paired/paired_manifest.jsonl")); voice = opt.get("--voice", "piper"); n = 0; missing = []
    with open(out, "w") as fo:
        for l in open(paired):
            r = json.loads(l); p = r.get(f"{voice}_path")
            if not p or not os.path.exists(p): missing.append(r["id"]); continue
            fo.write(json.dumps({"id": f"{voice}-{r['id']}", "audio_path": p, "text": r["text"], "transcript": r["text"], "speaker": f"ref-{voice}", "language": "en", "sex": "reference", "corpus": f"reference-{voice}", "license": f"reference output of {voice} (comparison only; not training data)", "split": "reference", "role": "reference"}) + "\n"); n += 1
    if "--extra-dir" in opt and "--extra-voice" in opt and "--texts" in opt:
        v = opt["--extra-voice"]
        with open(out, "a") as fo:
            for l in open(os.path.expanduser(opt["--texts"])):
                r = json.loads(l); p = os.path.join(os.path.expanduser(opt["--extra-dir"]), r["id"] + ".wav")
                if os.path.exists(p): fo.write(json.dumps({"id": f"{v}-{r['id']}", "audio_path": p, "text": r["text"], "transcript": r["text"], "speaker": f"ref-{v}", "language": "en", "sex": "reference", "corpus": f"reference-{v}", "license": f"reference output of {v} (comparison only; not training data)", "split": "reference", "role": "reference"}) + "\n"); n += 1
                else: missing.append(r["id"])
    print(n, "reference rows ->", out, "| missing audio:", len(missing), missing[:5])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
