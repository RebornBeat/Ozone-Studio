"""READ-ONLY: print the body of an action arm today. usage: arm_body.py ROOT crate:Variant[:max_lines] ..."""
import re, os, sys
os.chdir(sys.argv[1])
def strip_strings(l): return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
for spec in sys.argv[2:]:
    crate, variant = spec.split(":")[0].split(".")
    mx = int(spec.split(":")[1]) if ":" in spec else 30
    f = f"assets/pipelines/modalities/{crate}/main.rs"
    src = open(f, errors="replace").read().split("\n")
    heads = [i for i, l in enumerate(src) if re.search(rf"Action::{variant}\b", l) and "=>" in l]
    h = heads[-1]
    depth = strip_strings(src[h]).count("{") - strip_strings(src[h]).count("}")
    body = []; i = h + 1
    while i < len(src) and depth >= 1:
        l = src[i]
        if depth == 1 and re.search(r"Action::[A-Za-z0-9_]+.*=>", l): break
        body.append(l); depth += strip_strings(l).count("{") - strip_strings(l).count("}"); i += 1
    code = [l for l in body if l.strip() and not l.strip().startswith("//")]
    print(f"######## {crate}::{variant} (line {h + 1}; {len(code)} code lines)")
    for l in code[:mx]: print("   " + l.strip()[:200])
    if len(code) > mx: print(f"   … (+{len(code) - mx} lines)")
