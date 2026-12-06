"""READ-ONLY. Static vs call sites, part 1 — every modality pipeline ACTION (the enum the production dispatcher matches) against every
place that names it. Writes JSON to the path given as argv[2]; prints a summary.
A NAME SITE is any tracked source line (outside docs/, articles/, CHECKLIST, .claude/, zsei_data/, build outputs) containing the bare word.
Kinds: CALL = the quoted name sits in a payload / table / action position (json!, one(...), "type":, action:, =>'Action'), TABLE = quoted
but in some other structure, WORD = bare word only (comments, types). Text scan: it cannot see names computed at run time."""
import re, os, subprocess, sys, collections, json
ROOT, OUT = sys.argv[1], sys.argv[2]; os.chdir(ROOT)
tracked = [f for f in subprocess.run(["git", "ls-files"], capture_output=True, text=True).stdout.split("\n") if f]
SKIP = ("docs/", "articles/", "target/", "node_modules/", ".claude/", "zsei_data/", ".ozone-context/", "llama.cpp/", "BitNet/", "dist/", "attach_tmp/", "ui/dist/", "CHECKLIST.md", "Modification_Guide", "Implementatino_Guide", "notes_prompt", "thought", "tepm", "pr", "prompt")
EXT = (".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".json", ".toml", ".yml", ".yaml", ".sh", ".proto")
corpus = [f for f in tracked if f.endswith(EXT) and not f.startswith(SKIP) and "/.venv/" not in f and "/target/" not in f and "node_modules" not in f]
_cache = {}
def text(f):
    if f not in _cache:
        try: _cache[f] = open(f, errors="replace").read().split("\n")
        except OSError: _cache[f] = []
    return _cache[f]
def strip_strings(l): return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
def block_end(src, start):
    depth = strip_strings(src[start]).count("{") - strip_strings(src[start]).count("}")
    for j in range(start + 1, len(src)):
        depth += strip_strings(src[j]).count("{") - strip_strings(src[j]).count("}")
        if depth <= 0: return j
    return len(src) - 1
def dispatcher(src):
    heads = [i for i, l in enumerate(src) if re.search(r"fn execute(_action)?\(", l)]
    if not heads: return None, None, None
    for i in range(heads[0], len(src)):
        if re.search(r"\bmatch (input|input\.action) \{\s*$", src[i]):
            end = block_end(src, i)
            for j in range(i + 1, end + 1):
                m = re.match(r"^\s*([A-Z]\w*)::([A-Z]\w*)", src[j])
                if m: return m.group(1), i, end
    return None, None, None
def variants(src, enum):
    for i, l in enumerate(src):
        if re.match(rf"^pub enum {enum} \{{\s*$", l):
            out = []
            for j in range(i + 1, len(src)):
                if src[j].startswith("}"): break
                v = re.match(r"^\s+([A-Z]\w*)\s*(\(|\{|,|$)", src[j])
                if v: out.append(v.group(1))
            return out
    return []
def kind(line, v):
    if f'"{v}"' in line or f"'{v}'" in line:
        if re.search(r'"type"\s*:|action\s*:|one\(|=>\s*\(?"|\bAction::|"action"', line): return "CALL"
        return "TABLE"
    return "WORD"
result = {}
ONLY = sys.argv[3].split(",") if len(sys.argv) > 3 else None
for d in sorted(os.listdir("assets/pipelines/modalities")):
    if ONLY and d not in ONLY: continue
    p = f"assets/pipelines/modalities/{d}/main.rs"
    if not os.path.isfile(p): continue
    src = text(p)
    enum, ds, de = dispatcher(src)
    if not enum:
        print(f"{d}: NO DISPATCHER"); continue
    vs = variants(src, enum)
    own = [f for f in tracked if f.startswith(f"assets/pipelines/modalities/{d}/") and f.endswith(".rs") and "/target/" not in f]
    acts = {}
    for v in vs:
        pat = re.compile(rf"\b{enum}::{v}\b")
        own_refs = [f"{f}:{k + 1}" for f in own for k, l in enumerate(text(f)) if not (f == p and ds <= k <= de) and pat.search(l)]
        sites = collections.defaultdict(list)
        for f in corpus:
            if f == p: continue
            for k, l in enumerate(text(f)):
                if re.search(rf"\b{v}\b", l) and len(sites[kind(l, v)]) < 400:
                    sites[kind(l, v)].append(f"{f}:{k + 1}")
        acts[v] = {"own_refs_outside_dispatch": own_refs, "CALL": sites["CALL"], "TABLE": sites["TABLE"], "WORD": sites["WORD"]}
    result[d] = {"enum": enum, "actions": acts}
    n = len(vs); call = sum(1 for a in acts.values() if a["CALL"]); table = sum(1 for a in acts.values() if not a["CALL"] and a["TABLE"])
    word = sum(1 for a in acts.values() if not a["CALL"] and not a["TABLE"] and a["WORD"]); none = sum(1 for a in acts.values() if not a["CALL"] and not a["TABLE"] and not a["WORD"])
    print(f"{d:<15} {enum:<28} actions {n:>3} | CALL sites {call:>3} | quoted only {table:>2} | bare word only {word:>2} | nothing anywhere {none:>3}")
tot = sum(len(r["actions"]) for r in result.values())
c = [sum(1 for a in r["actions"].values() if a["CALL"]) for r in result.values()]
t = [sum(1 for a in r["actions"].values() if not a["CALL"] and a["TABLE"]) for r in result.values()]
w = [sum(1 for a in r["actions"].values() if not a["CALL"] and not a["TABLE"] and a["WORD"]) for r in result.values()]
n = [sum(1 for a in r["actions"].values() if not a["CALL"] and not a["TABLE"] and not a["WORD"]) for r in result.values()]
print(f"\nTOTAL actions {tot} in {len(result)} pipelines | CALL sites {sum(c)} | quoted only {sum(t)} | bare word only {sum(w)} | nothing anywhere {sum(n)}")
json.dump(result, open(OUT, "w"), indent=1)
