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
            if spk.get(rid) in EXCL or N[rid]["properties"].get("split") in ("heldout", "reference"): continue   # K10: `reference` recordings (Piper/other voices) are COMPARISON ONLY — never fitted on   # H12: held-out is a graph fact (Recording.split) as well as the declared speaker list
            pl.sort(key=lambda n: n["properties"]["index"]); r = N[rid]["properties"]
            toks = [{"ph": p["name"], "start_ms": p["properties"]["start_ms"], "end_ms": p["properties"]["end_ms"], "ms": p["properties"]["duration_ms"], "stress": stress_of.get(p["node_id"])} for p in pl if p["name"] != "SIL"]
            yield {"id": N[rid]["name"], "audio_path": r["audio_path"], "speaker": spk.get(rid, "unknown"), "tokens": toks}
        del g, N, phones, word_phones, spk   # one container's graph is released before the next is read
def load(ids, cache): return list(iter_load(ids, cache))   # small sets only (sanity samples); fitters use stream()
CACHE = os.path.expanduser("~/ozone-data/voicebox/measure_cache"); SPEC = os.environ.get("OZONE_MEASURE_SPEC", "acoustics-4")
def _ckey(rid, track, moments): return os.path.join(CACHE, SPEC, f"t{track or 0}m{int(bool(moments))}", rid.replace("/", "_") + ".json")
def measure(recs, track=None, moments=False):
    """H4: spec-versioned CACHE — a recording's `Measure` result is stored once per (measure spec, options) and reused by every fitter; only uncached recordings go to the engine. Token boundaries are part of the key through the recording id + token count (a re-alignment changes the count or the cache is cleared by spec)."""
    out = {}; todo = []
    for r in recs:
        p = _ckey(r["id"], track, moments)
        if os.path.exists(p):
            try:
                c = json.load(open(p))
                if c.get("n") == len(r["tokens"]) and c.get("bounds") == [round(t["start_ms"]) for t in r["tokens"][:3]]: out[r["id"]] = c["spans"]; continue
            except Exception: pass
        todo.append(r)
    for k in range(0, len(todo), CHUNK):
        part = todo[k:k + CHUNK]
        items = [{"id": r["id"], "audio_path": r["audio_path"], "spans": [{"label": t["ph"], "start_ms": t["start_ms"], "end_ms": t["end_ms"]} for t in r["tokens"]]} for r in part]
        act = {"type": "Measure", "items": items, **({"track": track} if track else {}), **({"moments": True} if moments else {})}
        p = subprocess.run([BIN], input=json.dumps({"action": act}), capture_output=True, text=True, timeout=86400)
        m = json.loads(p.stdout)["result"]["metadata"]
        if m.get("skipped"): print("skipped:", m["skipped"][:3], file=sys.stderr)
        for it in m["items"]:
            out[it["id"]] = it["spans"]; r0 = next(x for x in part if x["id"] == it["id"]); cp = _ckey(it["id"], track, moments); os.makedirs(os.path.dirname(cp), exist_ok=True)
            json.dump({"n": len(r0["tokens"]), "bounds": [round(t["start_ms"]) for t in r0["tokens"][:3]], "spans": it["spans"]}, open(cp, "w"))
    return out
# ---- H5: map–reduce version (one container = one task; mergeable sketches; checkpoints in ~/ozone-data/voicebox/fanout/<job>) -------------------------------------------------------------------------------------------
def _sk(lo, hi, nb=1000):
    from sketch import Sk
    return Sk(lo, hi, nb)
def worker(cid):
    """partial result for ONE graph container: per phone token counts + sketches of duration, level, tilt (all tokens) and F1–F3 (primary-stress tokens with all three measured)."""
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); part = {}
    for r, ms in stream([cid], cache):
        for t, m in zip(r["tokens"], ms):
            if "error" in m: continue
            e = part.get(t["ph"])
            if e is None: e = part[t["ph"]] = {"n": 0, "ms_all": _sk(0, 800, 800), "ms_s1": _sk(0, 800, 800), "ms_s0": _sk(0, 800, 800), "rel_db": _sk(-60, 30, 900), "tilt": _sk(-40, 30, 700), "f1": _sk(0, 1500, 1500), "f2": _sk(0, 4000, 2000), "f3": _sk(0, 5500, 2200)}
            e["n"] += 1; e["ms_all"].add(t["ms"]); e["rel_db"].add(m.get("rel_db")); e["tilt"].add(m.get("tilt_db_oct"))
            if t["stress"] == 1: e["ms_s1"].add(t["ms"])
            if t["stress"] == 0: e["ms_s0"].add(t["ms"])
            if t["stress"] == 1 and t["ph"] in VOW and m.get("f1_hz") and m.get("f2_hz") and m.get("f3_hz"): e["f1"].add(m["f1_hz"]); e["f2"].add(m["f2_hz"]); e["f3"].add(m["f3_hz"])
    return part
def main(a):
    install = "--install" in a; a = [x for x in a if x != "--install"]; workers = int(os.environ.get("OZONE_FIT_WORKERS", "4"))
    os.environ["OZONE_FIT_CACHE"] = os.path.abspath(os.path.expanduser(a[0])); out = a[1]; ids = [int(x) for x in a[2:]]
    import fanout
    merged = fanout.run("phone_acoustics_" + os.path.basename(out).replace(".json", ""), ids, worker, workers=workers)
    phones = {}; tokens = 0
    for ph, e in merged.items():
        tokens += e["n"]
        if e["n"] < MIN_N: continue
        prim = e["ms_s1"] if e["ms_s1"].n else e["ms_all"]
        ent = {"ms": prim.median(), "n": e["n"], "rel_db": round(e["rel_db"].median(), 2)}
        if e["tilt"].n: ent["tilt_db_oct"] = round(e["tilt"].median(), 2)
        if e["ms_s0"].n: ent["ms_unstressed"] = e["ms_s0"].median()
        if e["ms_s1"].n: ent["ms_stressed"] = e["ms_s1"].median()
        if ph in VOW and e["f1"].n >= MIN_FORMANT_TOKENS: ent["f"] = [round(e[k].median(), 1) for k in ("f1", "f2", "f3")]; ent["n_formant"] = e["f1"].n
        phones[ph] = ent
    res = {"profile": "default", "source": "graph:" + ",".join(map(str, ids)), "tokens": tokens, "containers": len(ids), "method": "map–reduce over containers; mergeable histogram sketches (exact merge, bin-width resolution); native Measure (cached by spec); primary-stress medians; absent = too few tokens", "measure_spec": SPEC, "phones": phones}
    # Y17 (2026-11-26): the instrument's measured uncertainty travels with every fit — the calibration grid table (path + sha256), or an
    # explicit "not calibrated" when the table does not exist (never silently absent).
    cal = os.path.expanduser(os.environ.get("OZONE_MEASURE_CALIBRATION", "~/ozone-data/voicebox/measure_calibration_grid.json"))
    if os.path.exists(cal):
        import hashlib
        res["instrument_calibration"] = {"table": cal, "sha256": hashlib.sha256(open(cal, "rb").read()).hexdigest(), "note": "per-(F1 band, F0) bias/uncertainty of Measure formants (calibrate_measure_grid.py)"}
    else:
        res["instrument_calibration"] = {"table": None, "note": "NOT CALIBRATED: run calibrate_measure_grid.py (Y17); formant uncertainty per cell unknown"}
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True); json.dump(res, open(out, "w"), indent=1)
    print(len(phones), "phones fitted from", tokens, "tokens /", len(ids), "containers")
    if install:
        dst = os.path.join(ROOT, "zsei_data", "voice", "phone_tables"); os.makedirs(dst, exist_ok=True); shutil.copy(out, os.path.join(dst, "default.json")); print("installed", os.path.join(dst, "default.json"))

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
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
