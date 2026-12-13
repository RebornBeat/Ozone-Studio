#!/usr/bin/env python3
"""Union two tool registries (mcp_tool_registry.json) BY NAME: entries the target lacks are added; an entry the target has is never changed.
usage: python3 -I tools/sync/merge_tool_registry.py <target data dir> <source data dir> [--write]
Without --write it only reports. With --write the target's registry is backed up beside itself first. The host must be stopped."""
import json, os, shutil, sys

if len(sys.argv) < 3:
    sys.exit(__doc__)
tp, sp = (os.path.join(d, "mcp_tool_registry.json") for d in sys.argv[1:3])
target, source = json.load(open(tp)), json.load(open(sp))
if not (isinstance(target, list) and isinstance(source, list)):
    sys.exit("refused: both registries must be JSON lists")
have = {str(t.get("name")) for t in target}
add = [t for t in source if str(t.get("name")) not in have]
differ = sorted(str(t.get("name")) for t in source for x in target
                if x.get("name") == t.get("name") and (x.get("endpoint"), x.get("transport")) != (t.get("endpoint"), t.get("transport")))
print(f"target {len(target)} | source {len(source)} | to add {len(add)} | same name, different endpoint (kept as the target has it) {len(differ)}")
if differ:
    print("  differs:", ", ".join(differ[:20]))
if "--write" in sys.argv:
    shutil.copy2(tp, tp + ".before-merge")
    tmp = tp + ".tmp"
    with open(tmp, "w") as f:
        json.dump(target + add, f, indent=2)
    os.replace(tmp, tp)
    print(f"written: {len(target) + len(add)} entries (backup {tp}.before-merge)")
