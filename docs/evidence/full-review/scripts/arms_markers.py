"""Read-only: for each ledger action arm today, list its outcome markers in body order (first real success vs unconditional refusal)."""
import re, os, sys
os.chdir(sys.argv[1])
pairs = [p.split(":") for p in sys.argv[2:]]
def strip_strings(l):
    return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
def depth_of(cur, h):
    depth = strip_strings(cur[h]).count("{") - strip_strings(cur[h]).count("}")
    body = []
    i = h + 1
    while i < len(cur) and depth >= 1:
        l = cur[i]
        if depth == 1 and re.search(r"Action::[A-Za-z0-9_]+.*=>", l):
            break
        body.append((i + 1, l, depth))
        depth += strip_strings(l).count("{") - strip_strings(l).count("}")
        i += 1
    return body
for crate, variant in pairs:
    d = next(n for n in (crate, crate.lower(), crate.upper()) if os.path.isdir(f"assets/pipelines/modalities/{n}"))
    cur = open(f"assets/pipelines/modalities/{d}/main.rs", encoding="utf-8").read().split("\n")
    ea = [i for i, l in enumerate(cur) if re.search(r"fn execute_action\(", l)]
    start = ea[-1] if ea else min(i for i, l in enumerate(cur) if re.search(r"pub async fn execute\(", l))
    heads = [i for i in range(start, len(cur)) if re.search(rf"Action::{variant}\b", cur[i]) and "=>" in cur[i]]
    if not heads:
        print(f"##### {crate}::{variant}: NO ARM"); continue
    body = depth_of(cur, heads[0])
    print(f"##### {crate}::{variant} (arm at {heads[0] + 1}, {len(body)} lines)")
    shown = 0
    for (ln, l, depth) in body:
        s = l.strip()
        if s.startswith("//"):
            continue
        if "success: true" in l or "success: ok" in l:
            tag = "TRUE "
        elif "success: false" in l:
            tag = "FALSE"
        elif "unreachable_code" in l:
            tag = "UNREACH"
        elif re.search(r"(^|\s|\{)return Err\(", l) or re.search(r"^\s*Err\(", l):
            tag = "ERR  "
        elif "=> " in l and depth <= 1:
            tag = "     "
        else:
            continue
        print(f"  L{ln:<5} d{depth} {tag} {s[:150]}")
        shown += 1
        if shown >= 9:
            print("  …"); break
