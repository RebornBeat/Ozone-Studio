#!/usr/bin/env python3
"""Fetch named members of a remote zip WHOLE (HTTP ranges). No time limit; a network error is retried; a member is kept only when its
size and CRC equal what the archive states (it is written beside the target as .part until then).
usage: python3 -I tools/calibration/fetch_zip_members.py <zip url> <out dir> <member file name> [...]"""
import io, os, sys, time, urllib.request, zipfile

def retry(f):
    wait = 2
    while True:
        try: return f()
        except Exception as e:
            print(f"  retry in {wait}s: {e}", flush=True); time.sleep(wait); wait = min(wait * 2, 120)

class Remote(io.RawIOBase):
    def __init__(self, url):
        self.url, self.pos = url, 0
        self.size = retry(lambda: int(urllib.request.urlopen(urllib.request.Request(url, method="HEAD", headers={"User-Agent": "data-fetch"}), timeout=60).headers["Content-Length"]))
    def seekable(self): return True
    def readable(self): return True
    def tell(self): return self.pos
    def seek(self, o, w=0):
        self.pos = o if w == 0 else (self.pos + o if w == 1 else self.size + o); return self.pos
    def readinto(self, b):
        if self.pos >= self.size: return 0
        end = min(self.size, self.pos + len(b)) - 1
        def get():
            d = urllib.request.urlopen(urllib.request.Request(self.url, headers={"Range": f"bytes={self.pos}-{end}", "User-Agent": "data-fetch"}), timeout=300).read()
            if len(d) != end - self.pos + 1: raise IOError(f"short range: {len(d)} of {end - self.pos + 1}")
            return d
        d = retry(get); b[:len(d)] = d; self.pos += len(d); return len(d)

url, out, *names = sys.argv[1:]
z = zipfile.ZipFile(io.BufferedReader(Remote(url), 1 << 23))
# a name ending in "/" takes every member under that folder (a whole sequence), keeping its path; otherwise a member by file name
wanted = []
for n in names:
    if n.endswith("/"):
        wanted += [(i.filename, i) for i in z.infolist() if i.filename.startswith(n) and not i.is_dir()]
    else:
        hits = [i for i in z.infolist() if os.path.basename(i.filename) == n]
        wanted += [(n, hits[0])] if hits else []
        if not hits: print("not in archive:", n)
for n, i in wanted:
    os.makedirs(os.path.dirname(os.path.join(out, n)) or out, exist_ok=True)
    target = os.path.join(out, n)
    if os.path.exists(target) and os.path.getsize(target) == i.file_size: print("already whole", n); continue
    with z.open(i) as src, open(target + ".part", "wb") as dst:      # zipfile checks the CRC at the end of the member
        while chunk := src.read(1 << 22): dst.write(chunk)
    if os.path.getsize(target + ".part") != i.file_size: sys.exit(f"{n}: size differs from the archive")
    os.replace(target + ".part", target); print("got", n, i.file_size, flush=True)
