"""READ-ONLY. Host routes registered (`.route("path", method(handler))` in src/) against clients that name the path:
ui/src (TypeScript), tools/ (python, js, mjs, sh), the pipeline crates (assets/pipelines/**, which call the host), src itself, tests/.
A client is any line containing the path string; a route used only by an external caller (curl, a walk's model, another machine) has no client here.
Text scan: a client that builds the path from parts is missed. Writes JSON to argv[2]."""
import re, os, subprocess, sys, json, collections
ROOT, OUT = sys.argv[1], sys.argv[2]; os.chdir(ROOT)
tracked = [f for f in subprocess.run(["git", "ls-files"], capture_output=True, text=True).stdout.split("\n") if f]
def area(f):
    if f.startswith("ui/"): return "ui"
    if f.startswith("tools/"): return "tools"
    if f.startswith("assets/pipelines"): return "pipelines"
    if f.startswith("src/"): return "host"
    if f.startswith("tests/"): return "tests"
    if f.startswith("scripts/") or f.startswith("deploy/"): return "scripts"
    return "other"
CLIENT_EXT = (".ts", ".tsx", ".js", ".jsx", ".mjs", ".py", ".rs", ".sh", ".json", ".md", ".toml", ".yml", ".html")
clients = [f for f in tracked if f.endswith(CLIENT_EXT) and "/.venv/" not in f and "node_modules" not in f and "/target/" not in f and not f.startswith(("docs/", "articles/", ".claude/", "zsei_data/", "dist/", "ui/dist/"))]
texts = {}
def text(f):
    if f not in texts:
        try: texts[f] = open(f, errors="replace").read().split("\n")
        except OSError: texts[f] = []
    return texts[f]
ROUTE = re.compile(r'\.route\(\s*"([^"]+)"\s*,\s*(get|post|put|delete|patch|any)\(\s*(\w+)')
routes = []
for f in tracked:
    if f.startswith("src/") and f.endswith(".rs"):
        for k, l in enumerate(text(f)):
            m = ROUTE.search(l)
            if m: routes.append({"path": m.group(1), "method": m.group(2).upper(), "handler": m.group(3), "file": f, "line": k + 1})
out = []
for r in routes:
    p = r["path"]
    # the literal path up to the first parameter, e.g. "/task/get" or "/graph/derive"
    base = p.split(":")[0].rstrip("/")
    uses = collections.defaultdict(list)
    for f in clients:
        a = area(f)
        if a == "host" and f == r["file"]: continue
        for k, l in enumerate(text(f)):
            if base and base in l and len(l.strip()) < 400:
                # the same line that registers it in another router file is not a client
                if a == "host" and ROUTE.search(l): continue
                uses[a].append(f"{f}:{k + 1}")
    r["clients"] = {a: v[:4] for a, v in uses.items()}
    r["n_clients"] = {a: len(v) for a, v in uses.items()}
    out.append(r)
json.dump(out, open(OUT, "w"), indent=1)
tot = len(out)
ui = sum(1 for r in out if r["n_clients"].get("ui"))
anyext = sum(1 for r in out if any(r["n_clients"].get(a) for a in ("ui", "tools", "pipelines", "scripts")))
none = [r for r in out if not any(r["n_clients"].get(a) for a in ("ui", "tools", "pipelines", "scripts", "host", "tests"))]
print(f"host routes registered: {tot} | named by the UI: {ui} | named by UI / tools / pipeline crates / scripts: {anyext} | named by nothing in the repository: {len(none)}")
print("routes named by nothing in the repository:")
for r in sorted(none, key=lambda r: r["path"]):
    print(f"   {r['method']:<6} {r['path']:<44} {r['handler']:<34} {r['file']}:{r['line']}")
