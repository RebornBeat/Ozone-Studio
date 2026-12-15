#!/usr/bin/env python3
"""Is every data file whole? Containers that declare their own length or checksum are checked against the bytes present
(WAV/RIFF, zip, gzip, PNG, JPEG, EDF, EK80 datagrams, GLB, TIFF-less others are listed as unchecked). usage: python3 -I tools/calibration/audit_data.py [root]"""
import collections, gzip, os, struct, sys, zipfile
root = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/ozone-data/real")

def check(p, size):
    with open(p, "rb") as f:
        h = f.read(16)
        if h[:4] == b"RIFF" and h[8:12] == b"WAVE":
            f.seek(12)
            while f.tell() + 8 <= size:
                cid = f.read(4); n = struct.unpack("<I", f.read(4))[0]
                if cid == b"data": return None if f.tell() + n <= size else f"WAV data declares {n} bytes, {size - f.tell()} present"
                f.seek(n + (n & 1), 1)
            return "WAV without a data chunk"
        if h[:4] == b"PK\x03\x04":
            try:
                with zipfile.ZipFile(p) as z: bad = z.testzip()
                return f"zip member fails CRC: {bad}" if bad else None
            except Exception as e: return f"zip unreadable: {e}"
        if h[:2] == b"\x1f\x8b":
            try:
                with gzip.open(p) as g:
                    while g.read(1 << 20): pass
                return None
            except Exception as e: return f"gzip cut: {e}"
        if h[:8] == b"\x89PNG\r\n\x1a\n": f.seek(-12, 2); return None if f.read(12)[4:8] == b"IEND" else "PNG without IEND"
        if h[:3] == b"\xff\xd8\xff": f.seek(max(0, size - 65536)); return None if b"\xff\xd9" in f.read() else "JPEG without end marker"
        if h[:4] == b"glTF": n = struct.unpack("<I", h[8:12])[0]; return None if n <= size else f"GLB declares {n} bytes, {size} present"
        if h[:8] == b"0       " and p.lower().endswith((".edf", ".bdf")):
            f.seek(0); head = f.read(256); hl = int(head[184:192]); nr = int(head[236:244]); ns = int(head[252:256])
            f.seek(256 + ns * 216); per = sum(int(f.read(8)) for _ in range(ns))
            need = hl + nr * per * (3 if p.lower().endswith(".bdf") else 2)
            return None if nr < 0 or need <= size else f"EDF declares {need} bytes, {size} present"
        if h[4:8] == b"CON0":
            f.seek(0)
            while True:
                at = f.tell(); l = f.read(4)
                if not l: return None
                n = struct.unpack("<I", l)[0]
                if at + 8 + n > size: return f"EK80 datagram at {at} runs past the end"
                f.seek(n + 4, 1)
    return "unchecked"

res = collections.Counter(); bad = []
for d, _, files in os.walk(root):
    for name in files:
        p = os.path.join(d, name); size = os.path.getsize(p)
        if size == 0: bad.append((p, "empty")); continue
        try: r = check(p, size)
        except Exception as e: r = f"check failed: {e}"
        if r == "unchecked": res["no declared length to check"] += 1
        elif r: bad.append((p, r))
        else: res["whole"] += 1
print(dict(res), "| damaged:", len(bad))
for p, r in bad: print("  ", os.path.relpath(p, root), "—", r)
