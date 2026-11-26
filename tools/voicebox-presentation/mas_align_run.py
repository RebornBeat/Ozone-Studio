#!/usr/bin/env python3
"""V5 driver (written 2026-11-24; EDITED, not run): run OUR OWN aligner (audio pipeline `Align`, shared/align.rs) in two modes.
  selftest <n_sentences> [iterations]   — render sentences with the Voice Box through Ozone WITH exact phone boundaries (`return_segments`), align the renders with the aligner, report boundary error vs the exact
                                          boundaries. The aligner's OWN accuracy test; human audio is not touched until this passes (mean boundary error <= 30 ms, >= 80 % within 50 ms).
  human <manifest.jsonl> <out_dir> [iterations]  — manifest rows {id, audio_path, text, speaker}: words → Lexicon phones through the tool route (`lexicon_phones`), SIL at the ends, align the whole corpus
                                          by EM, write the per-utterance alignments + model (-> build_aligned_manifest.py -> speech_corpus graph -> fit_phone_acoustics.py / word_table.py; align_phones.py, dtw_align.py and fit_phone_tables.py are LEGACY — training / comparison only until this graph path has run and passed its gate; nothing new is built on them).
Binary: target/pipelines/release/audio (override OZONE_AUDIO_BIN). All outputs under ~/ozone-data."""
import collections
import align_tokens as AT  # 2026-11-26: shared tokenizer
import json, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
BIN = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
D = os.path.expanduser("~/ozone-data/voicebox/align")
SENT = ["The birch canoe slid on the smooth planks.", "Glue the sheet to the dark blue background.", "It's easy to tell the depth of a well.", "These days a chicken leg is a rare dish.", "Rice is often served in round bowls.",
        "The juice of lemons makes fine punch.", "The box was thrown beside the parked truck.", "The hogs were fed chopped corn and garbage.", "Four hours of steady work faced us.", "A large size in stockings is hard to sell."]
def run_align(items, iterations, out_model=None):
    hop = os.environ.get("OZONE_ALIGN_HOP_MS")   # X1: 5 for finer durations / transition timing (default 10)
    inp = {"action": {"type": "Align", "items": items, "iterations": iterations, **({"out_model": out_model} if out_model else {}), **({"hop_ms": float(hop)} if hop else {}), **({"feature_dir": os.environ["OZONE_ALIGN_FEATURE_DIR"]} if os.environ.get("OZONE_ALIGN_FEATURE_DIR") else {}), **({"refine": True} if os.environ.get("OZONE_ALIGN_REFINE") else {}), **({"out_items": os.environ["OZONE_ALIGN_OUT_ITEMS"]} if os.environ.get("OZONE_ALIGN_OUT_ITEMS") else {})}}
    r = subprocess.run([BIN], input=json.dumps(inp), capture_output=True, text=True, timeout=86400)  # stdin: the whole corpus never hits the argv limit (no cap)
    return json.loads(r.stdout)["result"]["metadata"]
def selftest(n, iterations):
    os.makedirs(D, exist_ok=True); texts = (SENT * (n // len(SENT) + 1))[:n]
    P = {"breathiness": 0.08, "brightness": 0.5, "f0_hz": 130.0, "intensity": 0.8, "intonation": 1.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
    if not all(os.path.exists(f"{D}/st_{i}.segments.json") for i in range(len(texts))): call("voice_render", {"items": [{"text": t, "out": f"{D}/st_{i}.wav"} for i, t in enumerate(texts)], "profile_params": P, "return_segments": True})
    items = []
    for i in range(len(texts)):
        seg = json.load(open(f"{D}/st_{i}.segments.json"))
        items.append({"id": f"st_{i}", "audio_path": f"{D}/st_{i}.wav", "phones": [s["label"] for s in seg], "reference_start_ms": [s["start_ms"] for s in seg]})
    m = run_align(items, iterations, f"{D}/selftest_model.json")
    print(json.dumps({"loglik_non_decreasing": m["loglik_non_decreasing"], "curve": m["loglik_per_frame_by_iteration"], "boundary_error_summary": m.get("boundary_error_summary"), "skipped": len(m["skipped"])}, indent=1))
GRAPHS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
def rows_from_graph(ids):
    """Training rows READ FROM THE GRAPH (speech_corpus shards recorded by graph-mcp): Recording nodes (audio_path = FileReference, transcript) with their Speaker via the Contains edge. Every Recording of every
    listed container, no sampling."""
    rows = []
    for gid in ids:
        g = json.load(open(f"{GRAPHS}/structured_{gid}.json")); nodes = {n["node_id"]: n for n in g["nodes"]}
        spk = {e["to_node"]: nodes[e["from_node"]] for e in g["edges"] if e["edge_type"] == "Contains" and nodes[e["from_node"]]["node_type"] == "Speaker"}
        for n in g["nodes"]:
            if n["node_type"] != "Recording": continue
            p = n["properties"]
            if p.get("split") == "reference": continue   # K10: comparison-only voices are never alignment/training rows
            rows.append({"id": n["name"], "audio_path": p["audio_path"], "text": p["transcript"], "speaker": spk[n["node_id"]]["name"] if n["node_id"] in spk else "unknown", "graph_container": gid})
    return rows
def human(manifest, out_dir, iterations):
    os.makedirs(out_dir, exist_ok=True)
    rows = rows_from_graph(manifest[len("graph:"):].split(",")) if manifest.startswith("graph:") else [json.loads(l) for l in open(manifest)]
    # PER-LANGUAGE Lexicon (2026-11-26: the lookup was hard-coded to "en" whatever the row's language). Cache keys: English words stay plain
    # (existing caches and every fitter reading them keep working); other languages are "<lang>|<word>" (no cross-language collision).
    lang_of = lambda r: (r.get("language") or "en").lower()
    key = lambda lang, w: w if lang.startswith("en") else f"{lang}|{w}"
    by_lang = collections.defaultdict(set)
    for r in rows:
        for w in AT.tokens(r["text"], lang_of(r)): by_lang[lang_of(r)].add(w)
    ph = {}; miss = set(); cache = f"{out_dir}/phones_cache.json"
    if os.path.exists(cache): ph = json.load(open(cache))
    for lang, ws_ in sorted(by_lang.items()):
        todo = sorted(w for w in ws_ if key(lang, w) not in ph)
        for k in range(0, len(todo), 1500):
            o = call("lexicon_phones", {"language": lang, "words": todo[k:k + 1500]})
            ph.update({key(lang, w): v for w, v in o["phones"].items()}); miss.update(key(lang, w) for w in o["missing"]); json.dump(ph, open(cache, "w"))
    items, dropped = [], []; stress_by_item = {}
    for r in rows:
        lg = lang_of(r); ws = [key(lg, w) for w in AT.tokens(r["text"], lg)]   # cache keys (English plain)
        if any(w not in ph for w in ws): dropped.append({"id": r["id"], "reason": "words with no Lexicon entry: " + ", ".join(w for w in ws if w not in ph)}); continue
        # a silence slot between EVERY word (monotone, non-skipping aligner: a real pause takes many frames, a non-pause takes the 1-frame minimum) so pauses are measured, not absorbed into neighbouring phones
        seq = ["SIL"]; st = [None]
        for wi, w in enumerate(ws):
            if wi: seq.append("SIL"); st.append(None)
            # acoustic models are SHARED across stress (the alignment symbol is stress-free), but the lexicon STRESS is KEPT per slot
            # (2026-11-26, operator: stress is translated, not stripped) and written to the sidecar so every aligned phone carries it
            for p in ph[w].split():
                seq.append(re.sub(r"\d", "", p)); d = re.search(r"\d", p); st.append(int(d.group()) if d else None)
        seq.append("SIL"); st.append(None)
        stress_by_item[r["id"]] = st
        items.append({"id": r["id"], "audio_path": r["audio_path"], "phones": seq})
    m = run_align(items, iterations, f"{out_dir}/model.json")
    # STREAMING: with OZONE_ALIGN_OUT_ITEMS the engine wrote one JSON line per item to that file and the response carries only the summary; the sidecar keeps everything else and points at the file
    items_file = os.environ.get("OZONE_ALIGN_OUT_ITEMS"); n_items = m.get("items_written_to_file") if items_file else len(m["items"])
    json.dump({"stress": stress_by_item, "curve": m["loglik_per_frame_by_iteration"], **({"items_file": items_file} if items_file else {"items": m["items"]}), "dropped_for_missing_words": dropped, "skipped": m["skipped"], "spec": m["spec"], "boundaries_refined": m.get("boundaries_refined")}, open(f"{out_dir}/alignments.json", "w"))
    print(json.dumps({"aligned": n_items, "dropped": len(dropped), "loglik_non_decreasing": m["loglik_non_decreasing"], "curve": m["loglik_per_frame_by_iteration"]}, indent=1))
if __name__ == "__main__":
    a = sys.argv
    if len(a) >= 3 and a[1] == "selftest": selftest(int(a[2]), int(a[3]) if len(a) > 3 else 8)
    elif len(a) >= 4 and a[1] == "human": human(a[2], a[3], int(a[4]) if len(a) > 4 else 8)
    else: print(__doc__)
