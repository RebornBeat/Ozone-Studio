#!/usr/bin/env python3
"""X13 (written 2026-11-25, EDITED — not run): assemble PER-GROUP table files for the held-out gate (each parameter group is gated and installed on its own, never as one blob). Groups: `formants` (vowel `f` only from fit_phone_acoustics), `consonants`
(`noise_hz` / `burst_hz` from fit_consonants), `transitions` (the `transitions` section of fit_trajectories), `f0` (the `f0_model` section of fit_source). `--groups formants,consonants,...` picks which to include; the output is the table file the engine reads
(`OZONE_AVB_TABLES` for a gate run, `<data_dir>/voice/phone_tables/default.json` after acceptance). Also `sexmap <manifest.jsonl ...> <out.json>`: speaker → sex from corpus manifests (X13 speaker classes).
Usage: assemble_tables.py <out.json> --formants <f.json> [--consonants <c.json>] [--transitions <t.json>] [--source <s.json>] [--groups a,b]   |   assemble_tables.py sexmap <out.json> <manifest.jsonl> [...]"""
import json, os, sys
def load(p): return json.load(open(os.path.expanduser(p)))
def main(a):
    if a[0] == "sexmap":
        out = {}
        for p in a[2:]:
            for l in open(os.path.expanduser(p)):
                r = json.loads(l)
                if r.get("sex"): out[r["speaker"]] = r["sex"]
        json.dump(out, open(os.path.expanduser(a[1]), "w")); print(len(out), "speakers with a sex label"); return
    out = a[0]; opt = {a[i]: a[i + 1] for i in range(1, len(a) - 1) if a[i].startswith("--")}
    groups = set((opt.get("--groups") or "formants,consonants,transitions,f0").split(","))
    table = {"profile": "assembled:" + ",".join(sorted(groups)), "phones": {}}
    if "formants" in groups and "--formants" in opt:
        for ph, e in load(opt["--formants"])["phones"].items():
            if e.get("f"): table["phones"].setdefault(ph, {})["f"] = e["f"]          # durations deliberately NOT carried (gate: measured 10 ms medians as inherent durations hurt)
    if "consonants" in groups and "--consonants" in opt:
        for ph, e in load(opt["--consonants"])["phones"].items():
            d = table["phones"].setdefault(ph, [])
            if isinstance(d, list): d = table["phones"][ph] = {}
            for k in ("noise_hz", "burst_hz"):
                if e.get(k): d[k] = e[k]
    if "transitions" in groups and "--transitions" in opt: table["transitions"] = load(opt["--transitions"])["transitions"]
    if "f0" in groups and "--source" in opt:
        s = load(opt["--source"]);
        if s.get("f0_model"): table["f0_model"] = s["f0_model"]
    table["phones"] = {k: v for k, v in table["phones"].items() if v}
    json.dump(table, open(os.path.expanduser(out), "w"), indent=1)
    print("groups:", sorted(groups), "| phones:", len(table["phones"]), "| transitions:", "transitions" in table, "| f0_model:", table.get("f0_model"))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
