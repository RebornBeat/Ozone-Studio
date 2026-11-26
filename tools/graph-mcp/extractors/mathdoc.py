"""Math graph (NATIVE math pipeline ExprStudy since 2026-11-25; sympy removed): each non-empty line of the file is an expression or an equation (`lhs = rhs`); `Definition n:` / `Lemma n:` / `Theorem n:` / `Proposition n:` / `Corollary n:` lines are labelled
STATEMENTS whose text may cite earlier labels ("by Lemma 2", "using Definition 1").
Nodes: Equation (original text, natively simplified form, free symbols, solutions when solvable for one symbol) > expression-tree nodes (Add / Mul / Pow / functions / Symbol / Number, depth <= 6); Statement
nodes for the labelled lines. Edges: Contains (equation -> top operation -> operands), Derives (an equation's lhs differentiated w.r.t. its first symbol -> a new Equation node, only for explicit `diff:` lines
`diff: <expr> wrt <symbol>`), Requires (statement -> each earlier statement it cites; the cited label must exist), Mentions (equation -> Symbol shared by other equations: RelatesTo between equations sharing >= 1 symbol).
Parsing is the native math pipeline (mexpr; `**` and implicit multiplication normalised first); LaTeX lines are converted by a documented SUBSET converter (latex_to_py; unsupported constructs -> Unparsed node with the reason). Not computed: proof checking, type/definition semantics."""
import os, re
import json, subprocess
from graph_extract import G
LABEL = re.compile(r"^\s*(Definition|Lemma|Theorem|Proposition|Corollary|Axiom)\s+(\d+)\s*[:.]\s*(.*)$", re.I)

# LaTeX -> sympy-python converter (written 2026-11-22, untested): a deliberate SUBSET so LaTeX lines are no longer skipped as unparsed. Handles $..$ delimiters, \left/\right, \frac, \dfrac,
# \sqrt[n]{}, ^{}/_{} grouping, \cdot/\times/\div, \pi, Greek letters, \sin/\cos/\tan/\ln/\log/\exp, \mathrm/\text wrappers, \le/\ge are NOT equations (line left unparsed).
# Anything it cannot convert raises, and the line is recorded as an Unparsed node with the error — never silently dropped, never guessed.
GREEK = {g: g for g in "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi rho sigma tau phi chi psi omega".split()}
def _group(t, i):
    """return (content, next_index) of the {..} group starting at t[i]"""
    if i >= len(t) or t[i] != "{": raise ValueError("expected { group")
    d = 0
    for j in range(i, len(t)):
        if t[j] == "{": d += 1
        elif t[j] == "}":
            d -= 1
            if d == 0: return t[i + 1:j], j + 1
    raise ValueError("unbalanced braces")
def latex_to_py(t):
    t = t.strip().strip("$").strip()
    t = re.sub(r"\\(left|right|,|;|!|quad|qquad)\b|\\[,;!]", "", t)
    t = t.replace("\\cdot", "*").replace("\\times", "*").replace("\\div", "/").replace("\\pi", "pi")
    if re.search(r"\\(le|ge|leq|geq|neq|sum|int|prod|lim|partial|nabla|infty)\b", t): raise ValueError("unsupported LaTeX construct")
    out = ""; i = 0
    while i < len(t):
        if t.startswith("\\", i):
            m = re.match(r"\\([A-Za-z]+)", t[i:])
            if not m: raise ValueError("bad escape")
            cmd = m.group(1); i += len(m.group(0))
            while i < len(t) and t[i] == " ": i += 1
            if cmd in ("frac", "dfrac", "tfrac"):
                a, i = _group(t, i); b, i = _group(t, i); out += "((%s)/(%s))" % (latex_to_py(a), latex_to_py(b))
            elif cmd == "sqrt":
                n = None
                if i < len(t) and t[i] == "[":
                    k = t.index("]", i); n = t[i + 1:k]; i = k + 1
                a, i = _group(t, i); out += ("(%s)**(1/(%s))" % (latex_to_py(a), n)) if n else "sqrt(%s)" % latex_to_py(a)
            elif cmd in ("sin", "cos", "tan", "ln", "exp", "sinh", "cosh", "tanh", "arcsin", "arccos", "arctan"):
                out += {"arcsin": "asin", "arccos": "acos", "arctan": "atan"}.get(cmd, cmd)
            elif cmd == "log": out += "log"
            elif cmd in ("mathrm", "text", "mathit", "operatorname"):
                a, i = _group(t, i); out += a
            elif cmd in GREEK: out += cmd
            else: raise ValueError("unsupported LaTeX command \\" + cmd)
        elif t[i] == "^" or t[i] == "_":
            op = t[i]; i += 1
            if i < len(t) and t[i] == "{": a, i = _group(t, i)
            else: a, i = t[i], i + 1
            out += ("**(%s)" % latex_to_py(a)) if op == "^" else "_" + re.sub(r"\W", "", a)
        elif t[i] in "{}":
            out += "(" if t[i] == "{" else ")"; i += 1
        else: out += t[i]; i += 1
    return out
def _native_style(s):
    """the native lexer's syntax: `**` → `^`; implicit multiplication made explicit by a stated rule (digit or ')' followed by a letter or '(' → insert '*')."""
    s = s.replace("**", "^")
    s = re.sub(r"(\d)\s*([A-Za-z(])", r"\1*\2", s); s = re.sub(r"\)\s*([A-Za-z0-9(])", r")*\1", s)
    return s
def _study(lines, diffs):
    binp = os.environ.get("OZONE_MATH_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "math"))
    p = subprocess.run([binp], input=json.dumps({"action": {"type": "ExprStudy", "lines": lines, "diffs": diffs}}), capture_output=True, text=True, timeout=600)
    j = json.loads(p.stdout)
    if not j.get("success"): raise RuntimeError(f"native math ExprStudy failed: {j.get('error')}")
    return j["result"]
def extract(path):
    """NATIVE (2026-11-25): parsing, simplification, symbols, full expression trees (no depth/argument cap — sympy's tree was cut at depth 6 / 12 args), exact linear
    solutions, derivatives and derivative-source equivalence come from the math PIPELINE (`ExprStudy`, mexpr). sympy removed. Statements / citations stay here (text)."""
    g = G(); doc = g.node("MathDocument", os.path.basename(path), "expressions, equations and statements")
    stm = {}; nerr = 0; expr_lines, expr_src, diffs = [], [], []
    for line in open(path, encoding="utf8", errors="ignore").read().splitlines():
        s = line.strip()
        if not s or s.startswith("#"): continue
        s0 = s
        if ("\\" in s or s.startswith("$")) and not LABEL.match(s):
            try: s = latex_to_py(s)
            except Exception as e:
                nerr += 1; g.node("Unparsed", s0[:60], s0, error="latex: " + str(e)[:100]); continue
        m = LABEL.match(s)
        if m:
            kind, num, text = m.group(1).capitalize(), int(m.group(2)), m.group(3)
            n = g.node("Statement", f"{kind} {num}", text[:300], kind=kind, number=num); g.edge(doc, n, "Contains")
            for ck, cn in re.findall(r"\b(Definition|Lemma|Theorem|Proposition|Corollary|Axiom)\s+(\d+)\b", text, re.I):
                key = (ck.capitalize(), int(cn))
                if key in stm and key != (kind, num): g.edge(n, stm[key], "Requires")
            stm[(kind, num)] = n; continue
        dm = re.match(r"^diff:\s*(.+?)\s+wrt\s+(\w+)\s*$", s)
        if dm: diffs.append([_native_style(dm.group(1)), dm.group(2)]); continue
        expr_lines.append(_native_style(s)); expr_src.append(s0)
    res = _study(expr_lines, diffs); eqs = []
    for row in res["lines"]:
        src = expr_src[row["line"]]
        if row["status"] != "ok": nerr += 1; g.node("Unparsed", src[:60], src, error=str(row.get("error"))[:200]); continue
        sols = [x["solution"] for x in row["solutions"] if x.get("solution") is not None]
        en = g.node("Equation", src[:60], src, simplified=row["simplified"] + (" = 0" if row["is_equation"] else ""), symbols=row["symbols"], solutions=sols or None, is_identity=row["simplified"] == "0" and row["is_equation"], engine="native mexpr")
        g.edge(doc, en, "Contains"); ids = {}
        for t in row["tree"]:
            lab = t["label"]; kind = "Operation" if lab in "+-*/^" or lab == "neg" or (lab.isidentifier() and any(u["parent"] == t["i"] for u in row["tree"])) else ("Number" if re.match(r"^-?[0-9.]", lab) else "Symbol")
            ids[t["i"]] = g.node(kind, lab[:40], lab, op=lab); g.edge(ids[t["parent"]] if t["parent"] is not None else en, ids[t["i"]], "Contains")
        eqs.append((en, set(row["symbols"]), row["line"]))
    line_node = {ln: n for n, _, ln in eqs}
    for d in res["diffs"]:
        if d["status"] != "ok": nerr += 1; g.node("Unparsed", f"diff {d['expr']}"[:60], d["expr"], error=str(d.get("error"))[:200]); continue
        en = g.node("Equation", f"d/d{d['wrt']} of {d['expr']}"[:60], d["derivative"], simplified=d["derivative"], engine="native mexpr"); g.edge(doc, en, "Contains")
        for c in d["source_candidates"]:
            if c["line"] in line_node: g.edge(line_node[c["line"]], en, "Derives", wrt=d["wrt"], equivalence=c["equivalence_to_source"])
    for i in range(len(eqs)):
        for j in range(i + 1, len(eqs)):
            sh = eqs[i][1] & eqs[j][1]
            if sh: g.edge(eqs[i][0], eqs[j][0], "RelatesTo", shared_symbols=sorted(sh))
    return g.out([f"Math {os.path.basename(path)}: {len(eqs)} expressions/equations, {len(stm)} labelled statements, {nerr} unparsed lines."], parser="native math pipeline ExprStudy (mexpr) + latex_to_py subset (own code); sympy removed 2026-11-25")
