#!/usr/bin/env python3
"""K1 / X7b (written 2026-11-25, EDITED — not run): are the class profiles (`ozone-<language>-<class>`, written by make_class_profiles.py as FILES in <data_dir>/voice/profiles) registered as profile CONTAINERS the host can resolve from the graph? The host registers every profile the voice pipeline's `GetProfiles` returns (builtin + custom files) in `ensure_profiles` at the next voice-loop tick and records `name -> container id` in <data_dir>/voice/profile_containers.json.
This is a READ-ONLY report: per class profile file → registered (container id) | NOT registered (the host has not ticked since the file was written, or the profile did not load — see GetProfiles `bad`) | STALE (the file is newer than the ledger: a re-fit does not update an existing container — recorded gap: the host only creates, it does not refresh; re-register by removing the ledger entry so ensure_profiles recreates it under review).
Exit 1 when any class profile is unregistered, so a pipeline can gate on it. Usage: check_class_profile_registration.py [--data-dir zsei_data]"""
import glob, json, os, sys
def main(a):
    dd = a[a.index("--data-dir") + 1] if "--data-dir" in a else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data")
    led_p = os.path.join(dd, "voice", "profile_containers.json"); led = json.load(open(led_p)) if os.path.exists(led_p) else {}; led_t = os.path.getmtime(led_p) if os.path.exists(led_p) else 0
    rows = []
    for f in sorted(glob.glob(os.path.join(dd, "voice", "profiles", "ozone-*.json"))):
        name = os.path.basename(f)[:-5]; clean = "".join(c if c.isalnum() else "-" for c in name.lower()).strip("-")[:48]
        cid = led.get(clean); st = "registered" if cid else "NOT registered"
        if cid and os.path.getmtime(f) > led_t: st = "STALE (file newer than the ledger)"
        rows.append({"profile": name, "container_id": cid, "status": st})
    print(json.dumps({"ledger": led_p, "ledger_entries": len(led), "class_profiles": rows}, indent=1)); sys.exit(1 if any(r["status"] == "NOT registered" for r in rows) else 0)
if __name__ == "__main__": main(sys.argv[1:])
