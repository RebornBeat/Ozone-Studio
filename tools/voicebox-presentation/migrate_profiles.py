#!/usr/bin/env python3
"""H10 (written 2026-11-25, EDITED — not run): migrate EVERY existing profile-like artifact into the unified Profile graph input (`graph_build modality=profile`) without losing a field: custom voice profiles (`zsei_data/voice/profiles/*.json`), baseline files (`zsei_data/voice/baselines/*.json` → descriptors), the per-class
profiles made by make_class_profiles.py, installed phone tables and duration rules (as Table records with sha256), gate records (`~/ozone-data/voicebox/gates/*.json`), and the per-language Lexicon profile (`zsei_data/lexicon/<lang>/profile.json`). RETarget containers (reverse engineering) and sound-taxonomy classes are read from their own sources by their own scripts and appended with `--extra`. Usage: migrate_profiles.py <out.json> [--extra extra.json]"""
import glob, hashlib, json, os, sys
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."); Z = os.path.join(ROOT, "zsei_data")
def sha(p): return hashlib.sha256(open(p, "rb").read()).hexdigest()
def main(a):
    out = os.path.expanduser(a[0]); P = {}
    def prof(name, kind, **kw):
        P.setdefault(name, {"name": name, "kind": kind, "properties": {}, "descriptors": {}, "tables": [], "gates": [], "derived_from": [], "uses": [], "selects": []}); P[name].update({k: v for k, v in kw.items() if k != "properties"}); P[name]["properties"].update(kw.get("properties", {})); return P[name]
    for f in sorted(glob.glob(f"{Z}/voice/profiles/*.json")):
        d = json.load(open(f)); n = d.get("name") or os.path.basename(f)[:-5]; prof(n, "speaker_class" if n.count("-") >= 2 else "voice", properties={k: v for k, v in d.items() if not isinstance(v, (dict, list))}, uses=["lexicon:en"])
    for f in sorted(glob.glob(f"{Z}/voice/baselines/*.json")):
        d = json.load(open(f)); n = d.get("profile") or os.path.basename(f)[:-5]; p = prof(n, "voice"); p["descriptors"].update(d.get("overall", {})); p["derived_from"].append({"baseline_file": os.path.basename(f), "partition": d.get("partition"), "speakers": d.get("speakers")})
        if d.get("timing"): p["descriptors"]["timing"] = {"value": json.dumps(d["timing"])}
    for f in sorted(glob.glob(f"{Z}/voice/phone_tables/*.json")) + ([f"{Z}/voice/duration_rules.json"] if os.path.exists(f"{Z}/voice/duration_rules.json") else []):
        p = prof("ozone-default", "voice"); p["tables"].append({"name": os.path.basename(f), "group": "phone_tables" if "phone_tables" in f else "duration_rules", "path": os.path.relpath(f, ROOT), "sha256": sha(f)})
    for f in sorted(glob.glob(os.path.expanduser("~/ozone-data/voicebox/gates/*.json"))):
        g = json.load(open(f)); prof("ozone-default", "voice")["gates"].append({"name": os.path.basename(f)[:-5], "accepted": bool(g.get("accept")), "group": g.get("group"), "baseline_wer": g.get("baseline_wer"), "candidate_wer": g.get("candidate_wer"), "delta_ci95_points": json.dumps(g.get("delta_ci95_points"))})
    for d in glob.glob(f"{Z}/lexicon/*/profile.json"):
        lg = os.path.basename(os.path.dirname(d)); prof(f"language:{lg}", "language", properties={k: v for k, v in json.load(open(d)).items() if not isinstance(v, (dict, list))}, uses=[f"lexicon:{lg}"])
    if "--extra" in a: P.update({x["name"]: x for x in json.load(open(os.path.expanduser(a[a.index("--extra") + 1]))).get("profiles", [])})
    for n, p in P.items():                                    # selection: a class profile is selected by the pooled voice when a class is requested; a reply to a person selects the human voice profile
        if n.startswith("ozone-") and n.count("-") >= 2 and "ozone-default" in P: P["ozone-default"].setdefault("selects", []).append(n)
    json.dump({"profiles": list(P.values())}, open(out, "w"), indent=1); print(len(P), "profiles →", out)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
