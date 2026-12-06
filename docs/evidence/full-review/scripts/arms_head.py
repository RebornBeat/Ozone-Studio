"""Read-only: print the first code lines of each named action arm today (to judge by reading whether it is real or refuses)."""
import re, os, sys
os.chdir(sys.argv[1])
pairs = [p.split(":") for p in sys.argv[2:]]
def strip_strings(l):
    return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
for crate, variant in pairs:
    d = next(n for n in (crate, crate.lower(), crate.upper()) if os.path.isdir(f"assets/pipelines/modalities/{n}"))
    cur = open(f"assets/pipelines/modalities/{d}/main.rs", encoding="utf-8").read().split("\n")
    ea = [i for i, l in enumerate(cur) if re.search(r"fn execute_action\(", l)]
    start = ea[-1] if ea else min(i for i, l in enumerate(cur) if re.search(r"pub async fn execute\(", l))
    heads = [i for i in range(start, len(cur)) if re.search(rf"Action::{variant}\b", cur[i]) and "=>" in cur[i]]
    if not heads:
        print(f"##### {crate}::{variant}: NO ARM (names containing it: {[l.strip()[:90] for l in cur if variant in l][:3]})"); continue
    h = heads[0]
    depth = strip_strings(cur[h]).count("{") - strip_strings(cur[h]).count("}")
    body = []
    i = h + 1
    while i < len(cur) and depth >= 1:
        l = cur[i]
        if depth == 1 and re.search(r"Action::[A-Za-z0-9_]+.*=>", l):
            break
        body.append(l)
        depth += strip_strings(l).count("{") - strip_strings(l).count("}")
        i += 1
    code = [l for l in body if l.strip() and not l.strip().startswith("//")]
    n_true = sum("success: true" in l or "success: ok" in l for l in body)
    n_false = sum("success: false" in l for l in body)
    print(f"##### {crate}::{variant}  (line {h + 1}, {len(body)} body lines; 'success: true' x{n_true}, 'success: false' x{n_false})")
    for l in code[:7]:
        print("   " + l.strip()[:175])
