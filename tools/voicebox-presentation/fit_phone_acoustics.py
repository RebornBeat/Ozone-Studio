#!/usr/bin/env python3
"""W2 (written 2026-11-24, EDITED — not run): ACOUSTIC FIT from the graph. Reads aligned speech_corpus containers (own aligner on REAL human speech; all recordings, no sampling), has the audio engine MEASURE every phone
token natively (`Measure`: F1–F3 by LPC on the span's central half, level relative to the recording, tilt, F0), and writes per-phone medians in the `phone_tables_<profile>.json` format the Voice Box already loads
(`{"profile","source","speakers","phones":{PH:{"ms","ms_stressed","ms_unstressed","f":[f1,f2,f3],"rel_db","tilt_db_oct","n","n_formant"}}}`). `ms` is the PRIMARY-STRESS median (the inherent duration the V1 rules then shorten);
`f` only for vowels with >= MIN_FORMANT_TOKENS measurable tokens (stressed tokens only, cleaner targets); a phone with too few tokens is ABSENT (the engine keeps its hand value — nothing invented). Stress comes from the real
Lexicon phones (stress digits). Output goes to ~/ozone-data/voicebox/tables/ and is INSTALLED (zsei_data/voice/phone_tables/default.json) only by the explicit `--install` after the WER + distance gate has accepted it.
Usage: fit_phone_acoustics.py <phones_cache.json> <out.json> <graph_container_id> [...] [--install]   (audio engine binary: OZONE_AUDIO_BIN or target/pipelines/release/audio)"""
import collections, json, os, shutil, statistics as st, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.join(HERE, "..", "..")
GR = os.path.join(ROOT, "zsei_data", "graphs"); BIN = os.environ.get("OZONE_AUDIO_BIN", os.path.join(ROOT, "target", "pipelines", "release", "audio"))
VOW = set("IY IH EH AE AA AO UH UW AH ER EY AY AW OW OY".split()); MIN_N = 30; MIN_FORMANT_TOKENS = 30; CHUNK = 40
def iter_load(ids, cache):
    """-> list of recordings {id, audio_path, speaker, tokens:[{ph, start_ms, end_ms, ms, stress}]} (SIL excluded)."""
    EXCL = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()   # declared held-out speakers (W9)
    for gid in ids:
        g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
        phones = collections.defaultdict(list); word_phones = collections.defaultdict(list); spk = {}
        for e in g["edges"]:
            a, b = N[e["from_node"]], N[e["to_node"]]
            if e["edge_type"] != "Contains": continue
            if a["node_type"] == "Recording" and b["node_type"] == "Phone": phones[e["from_node"]].append(b)
            elif a["node_type"] == "Word" and b["node_type"] == "Phone": word_phones[e["from_node"]].append(b)
            elif a["node_type"] == "Speaker" and b["node_type"] == "Recording": spk[e["to_node"]] = a["name"]
        stress_of = {}
        for w, pl in word_phones.items():
            pl.sort(key=lambda n: n["properties"]["index"]); lex = cache.get((N[w]["name"] or "").strip(".,;:!?\"'()-").lower(), "").split()
            if len(lex) == len(pl):
                for p, l in zip(pl, lex): stress_of[p["node_id"]] = int(l[-1]) if l[-1].isdigit() else None
        for rid, pl in phones.items():
            if spk.get(rid) in EXCL: continue
            pl.sort(key=lambda n: n["properties"]["index"]); r = N[rid]["properties"]
            toks = [{"ph": p["name"], "start_ms": p["properties"]["start_ms"], "end_ms": p["properties"]["end_ms"], "ms": p["properties"]["duration_ms"], "stress": stress_of.get(p["node_id"])} for p in pl if p["name"] != "SIL"]
            yield {"id": N[rid]["name"], "audio_path": r["audio_path"], "speaker": spk.get(rid, "unknown"), "tokens": toks}
        del g, N, phones, word_phones, spk   # one container's graph is released before the next is read
def load(ids, cache): return list(iter_load(ids, cache))   # small sets only (sanity samples); fitters use stream()
def measure(recs, track=None, moments=False):
    out = {}
    for k in range(0, len(recs), CHUNK):
        items = [{"id": r["id"], "audio_path": r["audio_path"], "spans": [{"label": t["ph"], "start_ms": t["start_ms"], "end_ms": t["end_ms"]} for t in r["tokens"]]} for r in recs[k:k + CHUNK]]
        act = {"type": "Measure", "items": items, **({"track": track} if track else {}), **({"moments": True} if moments else {})}   # X3/X4: trajectories + spectral moments on request
        p = subprocess.run([BIN], input=json.dumps({"action": act}), capture_output=True, text=True, timeout=86400)
        m = json.loads(p.stdout)["result"]["metadata"]
        if m.get("skipped"): print("skipped:", m["skipped"][:3], file=sys.stderr)
        for it in m["items"]: out[it["id"]] = it["spans"]
        print(f"measured {min(k + CHUNK, len(recs))}/{len(recs)} recordings", file=sys.stderr)
    return out
def main(a):
    install = "--install" in a; a = [x for x in a if x != "--install"]
    cache = json.load(open(a[0])); out = a[1]; ids = a[2:]
    by = collections.defaultdict(list); n_rec = 0; speakers = set()
    for r, ms in stream(ids, cache):
        n_rec += 1; speakers.add(r["speaker"])
        for t, m in zip(r["tokens"], ms):
            if "error" in m: continue
            # only the fields the fit needs (not the whole row): memory stays flat per token
            by[t["ph"]].append({k: m.get(k) for k in ("f1_hz", "f2_hz", "f3_hz", "rel_db", "tilt_db_oct")} | {"stress": t["stress"], "ms": t["ms"]})
    phones = {}
    for ph, ts in by.items():
        if len(ts) < MIN_N: continue
        prim = [t for t in ts if t["stress"] == 1] or ts; med = lambda xs: st.median(xs) if xs else None
        e = {"ms": med([t["ms"] for t in prim]), "n": len(ts), "rel_db": round(med([t["rel_db"] for t in ts]), 2)}
        tl = [t["tilt_db_oct"] for t in ts if t.get("tilt_db_oct") is not None]
        if tl: e["tilt_db_oct"] = round(med(tl), 2)
        su = [t["ms"] for t in ts if t["stress"] == 0]; ss = [t["ms"] for t in ts if t["stress"] == 1]
        if su: e["ms_unstressed"] = med(su)
        if ss: e["ms_stressed"] = med(ss)
        if ph in VOW:
            ft = [t for t in prim if t.get("f1_hz") and t.get("f2_hz") and t.get("f3_hz")]
            if len(ft) >= MIN_FORMANT_TOKENS: e["f"] = [round(med([t[k] for t in ft]), 1) for k in ("f1_hz", "f2_hz", "f3_hz")]; e["n_formant"] = len(ft)
        phones[ph] = e
    res = {"profile": "default", "source": "graph:" + ",".join(ids), "speakers": len(speakers), "recordings": n_rec, "tokens": sum(len(v) for v in by.values()),
           "method": "native Measure per phone token on aligned real speech; primary-stress medians; absent = too few tokens", "phones": phones}
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True); json.dump(res, open(out, "w"), indent=1)
    print(len(phones), "phones fitted from", res["tokens"], "tokens /", n_rec, "recordings /", res["speakers"], "speakers")
    if install:
        dst = os.path.join(ROOT, "zsei_data", "voice", "phone_tables"); os.makedirs(dst, exist_ok=True); shutil.copy(out, os.path.join(dst, "default.json")); print("installed", os.path.join(dst, "default.json"))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)

def stream(ids, cache, track=None, moments=False, chunk=None):
    """STREAMING driver for every fitter: yields (recording, spans) for ALL recordings of the containers, one graph container and one chunk of recordings in memory at a time (the engine measures `CHUNK` recordings per call). Nothing is accumulated here."""
    chunk = chunk or CHUNK; buf = []
    def flush(b):
        res = measure(b, track=track, moments=moments)
        for r in b: yield r, res.get(r["id"], [])
    for r in iter_load(ids, cache):
        buf.append(r)
        if len(buf) >= chunk: yield from flush(buf); buf = []
    if buf: yield from flush(buf)
