#!/usr/bin/env python3
"""W6 (written 2026-11-24, EDITED — not run): corpus manifests for speech_corpus graphs, from any supported on-disk layout. Every utterance of the corpus is listed — no sampling, no cap.
  librispeech <dir containing LibriSpeech/<subset>/…> <corpus_name> <out.jsonl>   (…/<spk>/<chap>/<spk>-<chap>.trans.txt + .flac; SPEAKERS.TXT gives sex)
  vctk <VCTK-Corpus dir> <out.jsonl>                                              (txt/<spk>/<id>.txt + wav48*/<spk>/<id>.(wav|flac); speaker-info.txt gives sex)
  tsv <file.tsv> <corpus_name> <language> <license> <out.jsonl>                  (columns: path, text, speaker [, sex])
Rows: {id, audio_path, text, speaker, language, corpus, sex, license, source}. Rows whose audio file is missing are REPORTED (stderr), not silently dropped. Then: graph_build modality=speech_corpus."""
import csv, glob, json, os, sys
def write(rows, out):
    miss = 0
    with open(out, "w") as f:
        for r in rows:
            if not os.path.exists(r["audio_path"]): miss += 1; print("missing audio:", r["audio_path"], file=sys.stderr); continue
            f.write(json.dumps(r) + "\n")
    print(len(rows) - miss, "rows written;", miss, "reported missing")
def librispeech(d, corpus, out):
    sex = {}
    for sp in glob.glob(os.path.join(d, "LibriSpeech", "SPEAKERS.TXT")) + glob.glob(os.path.join(d, "SPEAKERS.TXT")):
        for l in open(sp):
            if l.startswith(";"): continue
            p = [x.strip() for x in l.split("|")]
            if len(p) >= 2: sex[p[0]] = {"F": "female", "M": "male"}.get(p[1])
    rows = []
    for t in sorted(glob.glob(os.path.join(d, "**", "*.trans.txt"), recursive=True)):
        base = os.path.dirname(t)
        for l in open(t):
            i, txt = l.strip().split(" ", 1); spk = i.split("-")[0]
            rows.append({"id": i, "audio_path": os.path.abspath(f"{base}/{i}.flac"), "text": txt, "speaker": "ls-" + spk, "language": "en", "corpus": corpus, "sex": sex.get(spk), "license": "CC BY 4.0", "source": "openslr.org/12"})
    write(rows, out)
def vctk(d, out):
    sex = {}
    for f in glob.glob(os.path.join(d, "**", "speaker-info.txt"), recursive=True):
        for l in open(f).read().splitlines()[1:]:
            p = l.split()
            if len(p) >= 3: sex[p[0]] = {"F": "female", "M": "male"}.get(p[2])
    rows = []
    for t in sorted(glob.glob(os.path.join(d, "**", "txt", "*", "*.txt"), recursive=True)):
        spk = os.path.basename(os.path.dirname(t)); i = os.path.splitext(os.path.basename(t))[0]
        cand = [c for c in glob.glob(os.path.join(d, "**", spk, f"{i}*.wav"), recursive=True) + glob.glob(os.path.join(d, "**", spk, f"{i}*.flac"), recursive=True)]
        rows.append({"id": i, "audio_path": os.path.abspath(cand[0]) if cand else "", "text": open(t).read().strip(), "speaker": "vctk-" + spk, "language": "en", "corpus": "vctk", "sex": sex.get(spk.lstrip("p")), "license": "CC BY 4.0", "source": "datashare.ed.ac.uk"})
    write(rows, out)
def tsv(f, corpus, lang, lic, out):
    rows = []
    for k, r in enumerate(csv.reader(open(f), delimiter="\t")):
        if len(r) < 3: continue
        rows.append({"id": f"{corpus}-{k}", "audio_path": r[0], "text": r[1], "speaker": f"{corpus}-{r[2]}", "language": lang, "corpus": corpus, "sex": r[3] if len(r) > 3 else None, "license": lic, "source": f})
    write(rows, out)
if __name__ == "__main__":
    a = sys.argv
    if len(a) == 5 and a[1] == "librispeech": librispeech(a[2], a[3], a[4])
    elif len(a) == 4 and a[1] == "vctk": vctk(a[2], a[3])
    elif len(a) == 7 and a[1] == "tsv": tsv(a[2], a[3], a[4], a[5], a[6])
    else: print(__doc__)
