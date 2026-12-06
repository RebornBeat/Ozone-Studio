"""READ-ONLY. Invented-input / canned-label candidates in the NON-TEST code of every modality pipeline (file-level, then mapped to the enclosing function).
Flags: (e) a comment that admits a stand-in — default / simplified / placeholder / stub / for now / in production / hard-coded / assumed / illustrative …
       (g) a literal label placed in a result (Some("…".to_string()) / Some("…".into()) where the literal is not a unit, a status word of a real check, or an error)
       (h) stand-in words in strings: unknown_, placeholder, dummy, mock, example_, sample_, generic, toy, dummy
Text only: every line printed is a CANDIDATE to be read in context. Writes JSON to argv[2]."""
import re, os, sys, json
ROOT, OUT = sys.argv[1], sys.argv[2]; os.chdir(ROOT)
def strip_strings(l): return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
def test_mask(src):
    mask = [False] * len(src); i = 0
    while i < len(src):
        if src[i].strip() == "#[cfg(test)]":
            j = i + 1
            while j < len(src) and src[j].strip().startswith("#["): j += 1
            if j < len(src):
                mask[i] = mask[j] = True
                if src[j].rstrip().endswith("{"):
                    depth = 1
                    for k in range(j + 1, len(src)):
                        mask[k] = True; depth += strip_strings(src[k]).count("{") - strip_strings(src[k]).count("}")
                        if depth <= 0: break
                i = j + 1; continue
        i += 1
    return mask
E = re.compile(r"//.*\b(default|simplif|placeholder|stub|for now|in production|hard.?coded|assum|illustrat|todo|fixme|dummy|mock|fake|toy|na[ií]ve|not yet|approximat|临时)\b", re.I)
H = re.compile(r'"[^"]*\b(unknown_|placeholder|dummy|mock|example_|sample_|generic|toy|synthetic|dummy_)[^"]*"', re.I)
G = re.compile(r':\s*Some\(\s*"([A-Za-z][A-Za-z0-9_ \-]{2,})"\s*(?:\.to_string\(\)|\.into\(\))?\s*\)')
UNIT = re.compile(r"^(unknown|none|ok|success|failed|valid|invalid|revolute|prismatic|continuous|fixed|rad|mm|m|s|hz|kg|n|pa|k|c|ms|deg|voxel|mesh|point|line|polygon)$", re.I)
out = {}
for d in sorted(os.listdir("assets/pipelines/modalities")):
    base = f"assets/pipelines/modalities/{d}"
    rows = []
    for root, _, files in os.walk(base):
        if "/target" in root: continue
        for fn in sorted(files):
            if not fn.endswith(".rs"): continue
            p = os.path.join(root, fn); src = open(p, errors="replace").read().split("\n"); mk = test_mask(src)
            fn_name = "?"
            for i, l in enumerate(src):
                m = re.match(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)", l)
                if m: fn_name = m.group(1)
                if mk[i] or l.lstrip().startswith("//") and not E.search(l): continue
                hits = []
                if E.search(l): hits.append("E")
                for g in G.findall(l):
                    if not UNIT.match(g): hits.append("G:" + g)
                if H.search(l): hits.append("H")
                if hits: rows.append({"file": p, "line": i + 1, "fn": fn_name, "hits": hits, "text": l.strip()[:170]})
    out[d] = rows
    kinds = {}
    for r in rows:
        for h in r["hits"]: kinds[h.split(":")[0]] = kinds.get(h.split(":")[0], 0) + 1
    print(f"{d:<15} lines {len(rows):>3}  by kind {kinds}")
json.dump(out, open(OUT, "w"), indent=1)
print("TOTAL lines:", sum(len(v) for v in out.values()))
