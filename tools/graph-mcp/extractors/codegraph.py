"""Code graph — Python files are parsed with the stdlib `ast` (exact); .rs / .js / .mjs / .ts get a light regex pass (approximate, said so in `analysis`).
Sources (web 2026-11-18; the guides covered cyclomatic complexity (McCabe 1976; >10 per function as a warning sign), coupling/cohesion (Chidamber-Kemerer, CBO, LCOM) and the maintainability index
(Oman-Hagemeister 1992, 171-based) but NOTHING on dead-code detection, call graphs or test-coverage mapping — those three are plain definitions here, not sourced).
Nodes: Module (File) > Class > Function with cyclomatic complexity (1 + if / elif / for / while / except / with-free / boolean operators / comprehension conditions / match cases), line count, parameters,
docstring present. Edges: Contains, Calls (name-resolved within the analysed set: simple names and self.method), Imports (module -> module), Tests (a test_* function -> every function it calls: the
test-coverage MAPPING, not measured coverage). `dead_candidate` is set on functions never called, not a test, not dunder, not named main and not decorated — a CANDIDATE only (dynamic use is invisible).
Accepts a file or a directory (<= 400 files)."""
import ast, os, re
from graph_extract import G
EXT = (".py", ".rs", ".js", ".mjs", ".ts")
def complexity(fn):
    c = 1
    for n in ast.walk(fn):
        if isinstance(n, (ast.If, ast.For, ast.AsyncFor, ast.While, ast.IfExp, ast.ExceptHandler, ast.Assert)): c += 1
        elif isinstance(n, ast.BoolOp): c += len(n.values) - 1
        elif isinstance(n, ast.comprehension): c += 1 + len(n.ifs)
        elif hasattr(ast, "match_case") and isinstance(n, ast.match_case): c += 1
    return c
def calls(fn):
    out = set()
    for n in ast.walk(fn):
        if isinstance(n, ast.Call):
            f = n.func
            if isinstance(f, ast.Name): out.add(f.id)
            elif isinstance(f, ast.Attribute): out.add(f.attr)
    return out
def files_of(path):
    if os.path.isfile(path): return [path]
    out = []
    for root, ds, fs in os.walk(path):
        ds[:] = [d for d in ds if d not in (".git", "node_modules", "target", "__pycache__", ".venv", "venv")]
        for f in sorted(fs):
            if f.endswith(EXT): out.append(os.path.join(root, f))
        if len(out) > 400: break
    return out[:400]
def extract(path):
    g = G(); base = path if os.path.isdir(path) else os.path.dirname(path)
    root = g.node("Codebase", os.path.basename(path.rstrip("/")), "analysed code")
    funcs = {}; mods = {}; tests = []; imports = []; n_approx = 0
    for fp in files_of(path):
        rel = os.path.relpath(fp, base); text = open(fp, encoding="utf8", errors="ignore").read()
        m = g.node("Module", rel, f"{text.count(chr(10)) + 1} lines", path=rel, lines=text.count("\n") + 1, language=os.path.splitext(fp)[1][1:]); g.edge(root, m, "Contains"); mods[rel] = m
        if fp.endswith(".py"):
            try: tree = ast.parse(text)
            except SyntaxError as e: g.nodes[m - 1]["properties"]["parse_error"] = str(e)[:80]; continue
            for node in ast.walk(tree):
                if isinstance(node, ast.Import): imports += [(rel, a.name) for a in node.names]
                elif isinstance(node, ast.ImportFrom) and node.module: imports.append((rel, node.module))
            for top in tree.body:
                items = [(top, m)]
                if isinstance(top, ast.ClassDef):
                    cn = g.node("Class", top.name, f"class {top.name}", line=top.lineno, methods=sum(isinstance(b, (ast.FunctionDef, ast.AsyncFunctionDef)) for b in top.body)); g.edge(m, cn, "Contains")
                    items = [(b, cn) for b in top.body]
                for node, parent in items:
                    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                        fnn = g.node("Function", node.name, f"def {node.name}", module=rel, line=node.lineno, lines=(node.end_lineno or node.lineno) - node.lineno + 1, cyclomatic_complexity=complexity(node),
                                     params=len(node.args.args) + len(node.args.kwonlyargs), has_docstring=ast.get_docstring(node) is not None, decorated=bool(node.decorator_list))
                        g.edge(parent, fnn, "Contains"); funcs.setdefault(node.name, []).append((fnn, calls(node), node))
                        if node.name.startswith("test"): tests.append((fnn, calls(node)))
        else:
            n_approx += 1
            for mm in re.finditer(r"^\s*(?:pub\s+)?(?:async\s+)?(?:fn|function)\s+(\w+)|^\s*(?:export\s+)?(?:async\s+)?function\s+(\w+)|^\s*(?:export\s+)?const\s+(\w+)\s*=\s*(?:async\s*)?\(", text, re.M):
                nm = next(x for x in mm.groups() if x); body = text[mm.end():mm.end() + 3000]
                cx = 1 + len(re.findall(r"\b(?:if|for|while|match|case|catch)\b|&&|\|\||\?\s", body.split("\n\n")[0]))
                fnn = g.node("Function", nm, f"function {nm}", module=rel, cyclomatic_complexity=cx, approximate=True); g.edge(m, fnn, "Contains"); funcs.setdefault(nm, []).append((fnn, set(re.findall(r"\b(\w+)\(", body[:1500])), None))
    called = set()
    for name, lst in funcs.items():
        for fnn, cs, _ in lst:
            for c in cs:
                if c in funcs and c != name:
                    for tgt, _, _ in funcs[c]: g.edge(fnn, tgt, "Calls"); called.add(c)
    for tfn, cs in tests:
        for c in cs:
            if c in funcs and not c.startswith("test"):
                for tgt, _, _ in funcs[c]: g.edge(tfn, tgt, "Tests")
    names = {os.path.splitext(os.path.basename(r))[0]: m for r, m in mods.items()}
    for rel, mod in imports:
        tgt = names.get(mod.split(".")[-1])
        if tgt and tgt != mods[rel]: g.edge(mods[rel], tgt, "Imports")
    dead = 0
    for name, lst in funcs.items():
        for fnn, _, node in lst:
            if name not in called and not name.startswith(("test", "__")) and name != "main" and not (node is not None and node.decorator_list):
                g.nodes[fnn - 1]["properties"]["dead_candidate"] = True; dead += 1
    hi = sum(1 for lst in funcs.values() for fnn, _, _ in lst if g.nodes[fnn - 1]["properties"]["cyclomatic_complexity"] > 10)
    return g.out([f"Code {os.path.basename(path.rstrip('/'))}: {len(mods)} modules, {sum(len(v) for v in funcs.values())} functions ({hi} above complexity 10), {len(tests)} tests, {dead} dead-code candidates."],
                 approximate_languages=n_approx > 0, rules="cyclomatic = 1 + decisions; dead candidate = never called by name in the set", entry_points=[root])
