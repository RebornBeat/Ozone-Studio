"""Code graph — Python files are parsed with the stdlib `ast` (exact); .rs / .js / .mjs / .ts get a light regex pass (approximate, said so in `analysis`).
Sources (web 2026-11-18; the guides covered cyclomatic complexity (McCabe 1976; >10 per function as a warning sign), coupling/cohesion (Chidamber-Kemerer, CBO, LCOM) and the maintainability index
(Oman-Hagemeister 1992, 171-based) but NOTHING on dead-code detection, call graphs or test-coverage mapping — those three are plain definitions here, not sourced).
Nodes: Module (File) > Class > Function with cyclomatic complexity (1 + if / elif / for / while / except / with-free / boolean operators / comprehension conditions / match cases), line count, parameters,
docstring present. Edges: Contains, Calls (name-resolved within the analysed set: simple names and self.method), Imports (module -> module), Tests (a test_* function -> every function it calls: the
test-coverage MAPPING, not measured coverage). `dead_candidate` is set on functions never called, not a test, not dunder, not named main and not decorated — a CANDIDATE only (dynamic use is invisible).
Accepts a file or a directory (EVERY file — the 400-file cap was removed 2026-11-25)."""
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
_TS = {}
def _native_rust(fp):
    """NATIVE exact Rust parse (2026-11-25): the code pipeline's `ParseRust` (syn, full grammar) — same tuple contract as the tree-sitter path. tree-sitter-rust removed."""
    import json as _j, subprocess as _sp
    binp = os.environ.get("OZONE_CODE_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "code"))
    r = _sp.run([binp], input=_j.dumps({"action": {"type": "ParseRust", "path": os.path.abspath(fp)}}), capture_output=True, text=True, timeout=600)
    try: j = _j.loads(r.stdout)
    except Exception: return None
    if not j.get("success"): return None
    return [(f["name"], f["line"], f["lines"], f["complexity"], set(f["calls"]), f.get("owner"), f["is_test"]) for f in j["rust_parse"]["functions"]]
def _treesitter(fp, text):
    if os.path.splitext(fp)[1] == ".rs": return _native_rust(fp)   # Rust: native syn parse; JS/TS below stay on tree-sitter (labelled) until a native ECMAScript parser exists
    """Exact function list + cyclomatic complexity for Rust / JS / TS with tree-sitter (tools-venv). Returns [(name, line, lines, complexity, called names, owner)] or None when unavailable."""
    ext = os.path.splitext(fp)[1]
    try:
        import tree_sitter as T
        if ext == ".rs": import tree_sitter_rust as L; lang = "rust"
        elif ext in (".js", ".mjs"): import tree_sitter_javascript as L; lang = "js"
        else: return None
    except Exception:
        return None
    if lang not in _TS: _TS[lang] = T.Parser(T.Language(L.language()))
    src = text.encode("utf8"); tree = _TS[lang].parse(src)
    FN = {"rust": ("function_item",), "js": ("function_declaration", "method_definition", "generator_function_declaration")}[lang]
    DEC = {"rust": {"if_expression", "for_expression", "while_expression", "loop_expression", "match_arm", "try_expression"}, "js": {"if_statement", "for_statement", "for_in_statement", "while_statement", "do_statement", "catch_clause", "switch_case", "ternary_expression"}}[lang]
    out = []
    def walk(n, owner):
        if n.type in FN:
            nm = n.child_by_field_name("name"); body = n.child_by_field_name("body")
            if nm is not None and body is not None:
                cx, cs = 1, set(); stack = [body]
                while stack:
                    x = stack.pop()
                    if x.type in FN and x is not n: continue          # nested fn items are their own functions
                    if x.type in DEC: cx += 1
                    elif x.type == "binary_expression" and any(c.type in ("&&", "||", "??") for c in x.children): cx += 1
                    elif x.type == "macro_invocation":      # macro arguments are a token tree (assert_eq!(f(1), 2)): scan them for `name(` — real Rust tests call the code under test inside macros
                        cs.update(re.findall(r"\b([A-Za-z_]\w*)\s*\(", x.text.decode("utf8", "ignore")))
                    elif x.type == "call_expression":
                        f = x.child_by_field_name("function")
                        if f is not None:
                            t = f.text.decode("utf8", "ignore"); cs.add(re.split(r"[.:]+", t)[-1])
                    stack.extend(x.children)
                prev = n.prev_named_sibling
                is_test = bool(prev is not None and prev.type == "attribute_item" and re.search(rb"\btest\b", prev.text)) or nm.text.decode("utf8", "ignore").startswith("test")
                out.append((nm.text.decode("utf8", "ignore"), n.start_point[0] + 1, n.end_point[0] - n.start_point[0] + 1, cx, cs, owner, is_test))
        for c in n.children:
            walk(c, (c.child_by_field_name("type").text.decode("utf8", "ignore") if lang == "rust" and c.type == "impl_item" and c.child_by_field_name("type") is not None else owner))
    walk(tree.root_node, None)
    return out

def files_of(path):
    if os.path.isfile(path): return [path]
    out = []
    for root, ds, fs in os.walk(path):
        ds[:] = [d for d in ds if d not in (".git", "node_modules", "target", "__pycache__", ".venv", "venv")]
        for f in sorted(fs):
            if f.endswith(EXT): out.append(os.path.join(root, f))
    return out   # 2026-11-25: every file (the [:400] cap removed)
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
            ts = _treesitter(fp, text)
            if ts is None:
                n_approx += 1
                for mm in re.finditer(r"^\s*(?:pub\s+)?(?:async\s+)?(?:fn|function)\s+(\w+)|^\s*(?:export\s+)?(?:async\s+)?function\s+(\w+)", text, re.M):
                    nm = next(x for x in mm.groups() if x); fnn = g.node("Function", nm, f"function {nm}", module=rel, approximate=True); g.edge(m, fnn, "Contains"); funcs.setdefault(nm, []).append((fnn, set(), None))
            else:
                for nm, line, lines_, cx, cs, owner, is_test in ts:
                    parent = m
                    fnn = g.node("Function", nm, f"fn {nm}", module=rel, line=line, lines=lines_, cyclomatic_complexity=cx, parser="tree-sitter", **({"owner": owner} if owner else {}))
                    g.edge(parent, fnn, "Contains"); funcs.setdefault(nm, []).append((fnn, cs, None))
                    if is_test: tests.append((fnn, cs)); g.nodes[fnn - 1]["properties"]["is_test"] = True
    called = set()
    owner_of = {}   # F11: function node -> impl owner (native Rust parse)
    for nd in g.nodes:
        if nd.get("node_type") == "Function" and (nd.get("properties") or {}).get("owner"): owner_of[nd["node_id"]] = nd["properties"]["owner"].split("::")[-1]
    for name, lst in funcs.items():
        for fnn, cs, _ in lst:
            typed = {c.split("::")[-1]: c.split("::")[-2] for c in cs if "::" in c}   # method -> receiver type (only when the parser knew it)
            for c in cs:
                if "::" in c: continue
                if c in funcs and c != name:
                    tg = funcs[c]
                    if c in typed:   # F11: receiver type known -> link ONLY the method on that type when it exists (else fall back to every same-named function, as before)
                        exact = [t for t in tg if owner_of.get(t[0]) == typed[c]]
                        if exact: tg = exact
                    for tgt, _, _ in tg: g.edge(fnn, tgt, "Calls", resolution="receiver type" if c in typed and tg and owner_of.get(tg[0][0]) == typed.get(c) else "name"); called.add(c)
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
            if name not in called and not name.startswith(("test", "__")) and name != "main" and not g.nodes[fnn - 1]["properties"].get("is_test") and not (node is not None and node.decorator_list):
                g.nodes[fnn - 1]["properties"]["dead_candidate"] = True; dead += 1
    hi = sum(1 for lst in funcs.values() for fnn, _, _ in lst if g.nodes[fnn - 1]["properties"]["cyclomatic_complexity"] > 10)
    return g.out([f"Code {os.path.basename(path.rstrip('/'))}: {len(mods)} modules, {sum(len(v) for v in funcs.values())} functions ({hi} above complexity 10), {len(tests)} tests, {dead} dead-code candidates."],
                 approximate_languages=n_approx > 0, rules="cyclomatic = 1 + decisions; dead candidate = never called by name in the set", entry_points=[root])
