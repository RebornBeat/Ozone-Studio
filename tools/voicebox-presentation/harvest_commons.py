#!/usr/bin/env python3
"""Harvest many real speakers per language from Wikimedia Commons spoken articles (written 2026-11-23). Resolves from the category listings (never guessed URLs), paces calls (HTTP 429 -> back off),
verifies each download's size + SHA-1 against the listing and the Ogg signature, keeps at most MAXPER files per uploader (speaker proxy: md5 of the Artist field) so one reader does not dominate,
writes a manifest for corpus_baseline.py. Quarantine: ~/ozone-data/quarantine/commons/<lang>/. Usage: harvest_commons.py <lang> <category> [<n_files>]"""
import hashlib, json, os, random, subprocess, sys, time, urllib.error, re
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import commons
MAXPER = 3
def safe(f, *a):
    for k in range(5):
        try: return f(*a)
        except urllib.error.HTTPError as e:
            if e.code == 429: time.sleep(25 * (k + 1)); continue
            return None
        except Exception: time.sleep(5)
    return None
def main(lang, cat, n=30):
    q = os.path.expanduser(f"~/ozone-data/quarantine/commons/{lang}"); os.makedirs(q, mode=0o700, exist_ok=True)
    man = os.path.expanduser(f"~/ozone-data/quarantine/commons/manifest_{lang}.jsonl")
    titles = safe(commons.members, cat, 500) or []
    random.Random(42).shuffle(titles)
    per = {}; kept = 0; seen = set()
    for t in titles:
        if kept >= n: break
        time.sleep(3.5); i = safe(commons.info, t)
        if not i or not i.get("url") or not i.get("size"): continue
        if not (i["mime"] or "").startswith(("audio/", "application/ogg")): continue
        if not (150000 <= i["size"] <= 3500000): continue
        art = re.sub(r"<[^>]+>", "", i.get("artist") or "").strip().lower() or "unknown"
        spk = hashlib.md5(art.encode()).hexdigest()[:8]
        if per.get(spk, 0) >= MAXPER: continue
        dst = f"{q}/{hashlib.md5(t.encode()).hexdigest()[:10]}.ogg"
        r = subprocess.run(["curl", "-sf", "-m", "240", "-A", "ozone-research/1.0", "-o", dst, i["url"]], capture_output=True)
        if r.returncode != 0: continue
        data = open(dst, "rb").read()
        if len(data) != i["size"] or hashlib.sha1(data).hexdigest() != i["sha1"] or data[:4] != b"OggS":
            os.remove(dst); continue
        per[spk] = per.get(spk, 0) + 1; kept += 1
        with open(man, "a") as f: f.write(json.dumps({"path": dst, "corpus": "commons-spoken", "language": lang, "speaker": f"{lang}-{spk}", "license": i.get("license"), "source": i["url"], "title": t}) + "\n")
        print(lang, kept, len(per), t[:50], flush=True)
        time.sleep(2)
    print("DONE", lang, kept, "files", len(per), "speakers(proxy)", flush=True)
if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 30)
