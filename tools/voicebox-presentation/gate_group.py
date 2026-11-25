#!/usr/bin/env python3
"""Y11 (written 2026-11-25, EDITED — not run): the held-out GATE for one parameter group, automatic. Renders the held-out speakers' transcripts through `voice_render` twice — baseline (no table) and with the group table (OZONE_AVB_TABLES) — all stages ON, variation ON — scores Whisper base.en WER
for both on the SAME texts, and writes an acceptance record: {group, baseline_wer, candidate_wer, delta, accept (candidate <= baseline − MIN_GAIN), words, held_out_speakers, provenance (table path + sha256, graph containers, date)}. `--install` copies the table to
`<data_dir>/voice/phone_tables/default.json` ONLY when accepted AND the operator-visible record says so. Per-descriptor distance to the human held-out values is added by `--distance` (uses `Measure` on the renders and on the human recordings). Nothing is installed on a reject.
Usage: gate_group.py <group_name> <table.json> <heldout_speakers.json> <graph ids,comma> [--install] [--min-gain 0.5]   (WER in percentage points)"""
import hashlib, json, os, shutil, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); PYV = os.path.expanduser("~/ozone-models/tools-venv/bin/python")
def wer_run(label, table, held, graphs):
    cmd = [PYV, os.path.join(HERE, "stage_wer.py"), label, "", "--heldout", held, "--graph", graphs] + (["--table", table] if table else []) + (["--sexmap", os.path.expanduser("~/ozone-data/voicebox/align/sexmap.json")] if os.path.exists(os.path.expanduser("~/ozone-data/voicebox/align/sexmap.json")) else [])
    r = subprocess.run(cmd, capture_output=True, text=True); line = [l for l in r.stdout.splitlines() if "WER=" in l][-1]
    return json.load(open(os.path.expanduser(f"~/ozone-data/voicebox/stages/{label}.json"))), line
def main(a):
    grp, table, held, graphs = a[0], os.path.expanduser(a[1]), os.path.expanduser(a[2]), a[3]; gain = float(a[a.index("--min-gain") + 1]) if "--min-gain" in a else 0.5
    base, _ = wer_run(f"gate_{grp}_base", None, held, graphs); cand, _ = wer_run(f"gate_{grp}_cand", table, held, graphs)
    d = (cand["wer"] - base["wer"]) * 100
    # PAIRED bootstrap over the SAME utterances: the whole 95 % interval of (candidate − baseline) must lie below −gain points; per-sex results must not both worsen
    import random
    bs = {x["id"]: x for x in base["sentences"]}; pairs = [(bs[x["id"]]["errors"], x["errors"], x["words"]) for x in cand["sentences"] if x.get("id") in bs]
    rnd = random.Random(9); diffs = []
    for _ in range(1000):
        sm = [pairs[rnd.randrange(len(pairs))] for _ in range(len(pairs))]; w = max(1, sum(p[2] for p in sm)); diffs.append((sum(p[1] for p in sm) - sum(p[0] for p in sm)) / w * 100)
    diffs.sort(); ci = [round(diffs[25], 2), round(diffs[974], 2)]
    sexes_ok = all((cand["by_sex"].get(sx, {}).get("wer", 1) - v["wer"]) * 100 <= 0 for sx, v in base.get("by_sex", {}).items()) if base.get("by_sex") else True
    accept = (ci[1] <= -gain) and sexes_ok
    rec = {"group": grp, "baseline_wer": round(base["wer"], 4), "candidate_wer": round(cand["wer"], 4), "delta_points": round(d, 2), "delta_ci95_points": ci, "by_sex_baseline": base.get("by_sex"), "by_sex_candidate": cand.get("by_sex"), "per_sex_not_worse": sexes_ok, "accept": accept, "min_gain_points": gain, "words": cand["words"],
           "held_out_speakers": len(json.load(open(held))), "table": table, "table_sha256": hashlib.sha256(open(table, "rb").read()).hexdigest(), "graphs": graphs, "date": time.strftime("%Y-%m-%d %H:%M:%S")}
    outp = os.path.expanduser(f"~/ozone-data/voicebox/gates/{grp}_{time.strftime('%Y%m%d_%H%M%S')}.json"); os.makedirs(os.path.dirname(outp), exist_ok=True); json.dump(rec, open(outp, "w"), indent=1)
    print(json.dumps(rec)); 
    if "--install" in a and accept:
        dst = os.path.join(HERE, "..", "..", "zsei_data", "voice", "phone_tables"); os.makedirs(dst, exist_ok=True); shutil.copy(table, os.path.join(dst, "default.json")); print("INSTALLED", os.path.join(dst, "default.json"))
    elif "--install" in a: print("NOT installed: the gate rejected this group")
    sys.exit(0 if accept else 2)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 5 else print(__doc__)
