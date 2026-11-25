#!/usr/bin/env python3
"""Corpus acquisition (written 2026-11-24, operator greenlight: download the remaining data). URLs come from a VERIFIED directory listing (never guessed); each archive goes to ~/ozone-data/quarantine/<corpus>/, its md5 is
checked against the publisher's own md5sum.txt, members are checked for path traversal / links / device files before a SAFE extraction into a fresh directory, and only then is it moved under ~/ozone-data/real/<corpus>/.
Untrusted: nothing in the archive is executed. Usage: fetch_corpora.py <name> [...]   (names from LISTING below)"""
import hashlib, os, shutil, subprocess, sys, tarfile, urllib.request
H = os.path.expanduser("~/ozone-data"); Q = f"{H}/quarantine"; R = f"{H}/real"
BASE = "https://www.openslr.org/resources/12/"   # listing verified 2026-11-24 (index page + md5sum.txt)
LISTING = {"dev-other": "dev-other.tar.gz", "test-clean": "test-clean.tar.gz", "test-other": "test-other.tar.gz", "train-clean-100": "train-clean-100.tar.gz",
           "train-clean-360": "train-clean-360.tar.gz", "train-other-500": "train-other-500.tar.gz"}   # 360 (21 GB) / 500 (82 GB) need disk the host does not have yet — listed, not fetched
def md5_of(p):
    h = hashlib.md5()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()
def fetch(name):
    fn = LISTING[name]; d = f"{Q}/librispeech_{name.replace('-', '_')}"; os.makedirs(d, exist_ok=True); arc = f"{d}/{fn}"
    sums = {l.split()[1].lstrip("*"): l.split()[0] for l in urllib.request.urlopen(BASE + "md5sum.txt", timeout=60).read().decode().splitlines() if l.strip()}
    for attempt in range(1, 41):   # the server resets long transfers: resume (-C -) until complete; every failed attempt is printed
        r = subprocess.run(["curl", "-sSL", "-C", "-", "--retry", "5", "--connect-timeout", "30", "-o", arc, BASE + fn])
        if r.returncode == 0: break
        print(f"{name}: attempt {attempt} failed (curl exit {r.returncode}); resuming", flush=True)
    else: raise SystemExit(f"{name}: download did not complete after 40 attempts — partial file left in quarantine, NOT used")
    if md5_of(arc) != sums[fn]: raise SystemExit(f"{name}: md5 mismatch (publisher {sums[fn]}) — left in quarantine, NOT used")
    out = f"{d}/extract"; shutil.rmtree(out, ignore_errors=True); os.makedirs(out)
    with tarfile.open(arc) as t:
        for m in t.getmembers():
            tgt = os.path.realpath(os.path.join(out, m.name))
            if not tgt.startswith(os.path.realpath(out) + os.sep) or not (m.isfile() or m.isdir()): raise SystemExit(f"{name}: unsafe member {m.name!r} — NOT extracted")
        t.extractall(out)
    dest = f"{R}/librispeech_{name.replace('-', '_')}"; shutil.rmtree(dest, ignore_errors=True); shutil.move(out, dest); os.remove(arc)
    print(name, "ok ->", dest)
if __name__ == "__main__":
    failed = []
    for n in sys.argv[1:]:
        try: fetch(n)
        except SystemExit as e: print("FAILED", n, e, flush=True); failed.append(n)
    print("done; failed:", failed or "none")
