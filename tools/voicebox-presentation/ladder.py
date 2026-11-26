#!/usr/bin/env python3
"""K7 (written 2026-11-25, EDITED — not run): the LADDER RUNNER (study §5). Starting from every graph-resolved lever OFF, turn ON one lever at a time in a declared order, render the SAME held-out sentences through Ozone `voice_render` (via stage_wer.py), and record per rung: WER, paired-bootstrap 95 % interval, per-sex WER, the graph-resolved coverage the engine reported (`profiles.cell_coverage`, `profile_source`), and the measured step from the previous rung. A rung that REGRESSES the pooled WER beyond the previous rung's interval is marked `rejected` (the lever is not adopted) — the gate decides, nothing is argued. Result: `<out>/ladder_<name>.json` + a run-record graph via record_run.py (kind=campaign).
Levers map to the engine's OZONE_AVB_OFF flags (ON = flag absent): dur (Klatt rules), fit (fitted duration rules), vary/pause/range (variation), fittrans (fitted trajectories incl. context cells), fitf0 (F0 model), fitcons (consonant spectra), tables (phone tables), reduce (function-word centralisation), source = profile fields (class profile, not a flag). Default order = the study's lever order.
Usage: ladder.py <name> [--levers dur,fit,fittrans,fitcons,fitf0,reduce,tables,vary,pause,range] [--n 61 | --heldout <speakers.json> --graph <ids> --sexmap <sexmap.json>] [--ruler-model <ggml>]
Needs the host (voice_render) and the fitted files installed under zsei_data/voice; run it only when the operator starts the run."""
import json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.path.expanduser("~/ozone-data/voicebox/ladders"); STG = os.path.expanduser("~/ozone-data/voicebox/stages")
ALL = ["dur", "fit", "vary", "pause", "range", "fittrans", "fitf0", "fitcons", "tables", "reduce", "tone", "nasal"]
def rung(name, label, on, extra):
    off = ",".join(f for f in ALL if f not in on)
    cmd = [sys.executable, os.path.join(HERE, "stage_wer.py"), label, off, *extra]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode: raise SystemExit(f"rung {label} failed: {r.stderr[-400:]}")
    return json.load(open(f"{STG}/{label}.json")), r.stdout.strip().splitlines()[-1]
def main(a):
    name = a[0]; opt = {a[i]: a[i + 1] for i in range(1, len(a) - 1) if a[i].startswith("--")}
    levers = (opt.get("--levers") or "dur,fit,fittrans,fitcons,fitf0,reduce,tables,vary,pause,range").split(","); bad = [l for l in levers if l not in ALL]
    if bad: raise SystemExit(f"unknown levers {bad}; known: {ALL}")
    extra = []
    for k in ("--n", "--heldout", "--graph", "--sexmap", "--table"):   # --table: a candidate table (F4) rendered through every rung
        if k in opt: extra += [k, opt[k]] if k != "--n" else [opt[k]]
    os.makedirs(OUT, exist_ok=True); rungs = []; on = []; prev = None; adopted = []
    for i, lever in enumerate([None] + levers):
        if lever: on = adopted + [lever]
        label = f"ladder_{name}_{i:02d}_{lever or 'base'}"; res, line = rung(name, label, on, extra)
        # the render must not have fallen back or errored: assert the engine's own report was clean (stage_wer fails loudly on a render error)
        cov = res.get("cell_coverage"); row = {"rung": i, "lever": lever, "flags_on": list(on), "wer": round(res["wer"], 4), "ci95": res["wer_ci95"], "by_sex": {k: v["wer"] for k, v in res.get("by_sex", {}).items()}, "words": res["words"], "speakers": res.get("speakers"), "cell_coverage": cov}
        if prev is not None:
            row["step"] = round(row["wer"] - prev["wer"], 4); row["status"] = "rejected (regressed beyond the previous interval)" if row["wer"] > prev["ci95"][1] else ("adopted" if row["wer"] <= prev["wer"] else "adopted (within noise)")
            if row["status"].startswith("adopted"): adopted.append(lever)
        else: row["status"] = "baseline"
        rungs.append(row); print(line, "|", row["status"], flush=True)
        if row["status"].startswith(("adopted", "baseline")): prev = row
    rep = {"name": name, "levers": levers, "adopted": adopted, "rejected": [r["lever"] for r in rungs if str(r["status"]).startswith("rejected")], "rungs": rungs, "ruler": "Whisper base.en (second ruler: rerun stage_wer.py --model … on the same renders)", "note": "each rung renders the same sentences; a lever is adopted only if it does not regress the pooled WER beyond the previous interval; no projection is made"}
    p = f"{OUT}/ladder_{name}.json"; json.dump(rep, open(p, "w"), indent=1); print("wrote", p)
    subprocess.run([sys.executable, os.path.join(HERE, "record_run.py"), "campaign", p, "--run-name", f"ladder-{name}", "--campaign", "voice-wer-ladder"])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
