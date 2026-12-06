"""Read-only: for each row of docs/SALVAGE_LEDGER_2026-11-26.md, does the SAME action have a real success path today, or does it still fail unconditionally?"""
import re, collections, os, subprocess, sys
os.chdir(sys.argv[1])
LED = "docs/SALVAGE_LEDGER_2026-11-26.md"
rows = []
for line in open(LED, encoding="utf-8"):
    m = re.match(r"^\| ([A-Za-z0-9_]+) \| (\d+) \| (\d+) \| ([^|]+) \| (.*) \|$", line.rstrip("\n"))
    if m and m.group(1) != "crate":
        rows.append((m.group(1), int(m.group(2)), m.group(4).strip(), m.group(5).strip()))

def dir_of(crate):
    for name in (crate, crate.lower(), crate.upper()):
        if os.path.isdir(f"assets/pipelines/modalities/{name}"):
            return name

def strip_strings(l):
    return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)

def classify(name, variant):
    cur = open(f"assets/pipelines/modalities/{name}/main.rs", encoding="utf-8").read().split("\n")
    ea = [i for i, l in enumerate(cur) if re.search(r"fn execute_action\(", l)]
    start = ea[-1] if ea else min(i for i, l in enumerate(cur) if re.search(r"pub async fn execute\(", l))
    heads = [i for i in range(start, len(cur)) if re.search(rf"Action::{variant}\b", cur[i]) and "=>" in cur[i]]
    if not heads:
        return "ARM GONE", 0
    h = heads[0]
    depth = strip_strings(cur[h]).count("{") - strip_strings(cur[h]).count("}")
    i = h + 1
    while i < len(cur) and depth >= 1:
        l = strip_strings(cur[i])
        if depth == 1 and re.search(r"(^|\s|\{)return\b", l):
            before = "\n".join(cur[h + 1:i + 1])
            if "success: true" in before or "success: ok" in before:
                return "REAL", i - h
            return "REFUSES", i - h
        if depth == 1 and re.search(r"Action::[A-Za-z0-9_]+.*=>", l):
            break
        depth += l.count("{") - l.count("}")
        i += 1
    return "OWN PATHS", i - h

manual = {("eeg", 1076): "DetectEvents", ("eeg", 1210): "DetectEvents", ("eeg", 1321): "ExtractBands", ("eeg", 1361): "ComputeConnectivity",
          ("eeg", 1421): "StageSleep", ("eeg", 1511): "ComputeErp", ("radar", 2203): "Analyze"}

def old_arm(crate, ln):
    name = dir_of(crate)
    src = subprocess.run(["git", "show", f"a175220^:assets/pipelines/modalities/{name}/main.rs"], capture_output=True, text=True).stdout.split("\n")
    for i in range(min(ln, len(src)) - 1, max(0, min(ln, len(src)) - 400), -1):
        m = re.search(r"Action::([A-Za-z0-9_]+)\s*(\(|\{)", src[i])
        if m and "=>" in "".join(src[i:i + 2]):
            return m.group(1)

out = collections.Counter(); table = []
for crate, ln, verdict, what in rows:
    name = dir_of(crate)
    variant = manual.get((crate, ln)) or old_arm(crate, ln)
    st, n = classify(name, variant) if variant else ("UNMAPPED", 0)
    out[st] += 1
    table.append((crate, variant, st, verdict, what[:58]))
for k, v in sorted(out.items()):
    print(f"{k}: {v}")
print()
for r in table:
    print(f"{r[0]:<14} {str(r[1]):<22} {r[2]:<10} | {r[3]:<26} | {r[4]}")
