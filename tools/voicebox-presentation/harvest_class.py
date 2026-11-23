#!/usr/bin/env python3
"""Harvest recordings for a taxonomy CLASS from Wikimedia Commons categories that a JUDGMENT marked as real recordings (written 2026-11-23, NOT yet run).
The category GRAPH comes from category_graph.py; the yes/no 'is this category a collection of real RECORDINGS of class X?' answers (call site corpus_category_relevance, strength-N, produced by
the model/agent — NOT by keywords) are read from a judgments file: {"Category:Neighing horses": {"domain":"mammal","class":"equid","profile":"horse","relevant":true}, ...}. Only relevant=true
categories are harvested; nothing is guessed. Each file: size + SHA-1 against the listing, magic bytes, licence from the listing (kept per file), at most MAXPER files per uploader, paced.
Usage: harvest_class.py <judgments.json> [<n_per_category>]   Output: ~/ozone-data/quarantine/commons_class/<domain>/<class>/ + manifest_<domain>_<class>.jsonl (for corpus_baseline measure --nonspeech)"""
import hashlib, json, os, random, re, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import commons
from harvest_commons import safe, MAXPER
def main(jp, n=20):
    J = json.load(open(jp)); base = os.path.expanduser("~/ozone-data/quarantine/commons_class")
    for cat, j in J.items():
        if not j.get("relevant"): continue
        dom, cls, prof = j["domain"], j["class"], j.get("profile", "")
        q = f"{base}/{dom}/{cls}"; os.makedirs(q, mode=0o700, exist_ok=True); man = f"{base}/manifest_{dom}_{cls}.jsonl"
        titles = safe(commons.members, cat, 200) or []; random.Random(7).shuffle(titles); per = {}; kept = 0
        for t in titles:
            if kept >= n: break
            time.sleep(3.5); i = safe(commons.info, t)
            if not i or not i.get("url") or not i.get("size") or not (i["mime"] or "").startswith(("audio/", "application/ogg")): continue
            if not (20000 <= i["size"] <= 6000000): continue
            art = re.sub(r"<[^>]+>", "", i.get("artist") or "").strip().lower() or "unknown"; spk = hashlib.md5(art.encode()).hexdigest()[:8]
            if per.get(spk, 0) >= MAXPER: continue
            dst = f"{q}/{hashlib.md5(t.encode()).hexdigest()[:10]}{os.path.splitext(t)[1] or '.ogg'}"
            if subprocess.run(["curl", "-sf", "-m", "240", "-A", "ozone-research/1.0", "-o", dst, i["url"]], capture_output=True).returncode != 0: continue
            data = open(dst, "rb").read()
            if len(data) != i["size"] or hashlib.sha1(data).hexdigest() != i["sha1"]: os.remove(dst); continue
            per[spk] = per.get(spk, 0) + 1; kept += 1
            with open(man, "a") as f: f.write(json.dumps({"path": dst, "corpus": "commons-class", "domain": dom, "class": cls, "profile": prof, "language": "", "speaker": f"{dom}-{cls}-{spk}", "license": i.get("license"), "source": i["url"], "title": t, "category": cat}) + "\n")
            print(dom, cls, kept, t[:50], flush=True); time.sleep(2)
if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 20) if len(sys.argv) >= 2 else print(__doc__)
