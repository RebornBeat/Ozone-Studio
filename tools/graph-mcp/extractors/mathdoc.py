"""Math graph (sympy): each non-empty line of the file is an expression or an equation (`lhs = rhs`); `Definition n:` / `Lemma n:` / `Theorem n:` / `Proposition n:` / `Corollary n:` lines are labelled
STATEMENTS whose text may cite earlier labels ("by Lemma 2", "using Definition 1").
Nodes: Equation (original text, sympy-simplified form, free symbols, solutions when solvable for one symbol) > expression-tree nodes (Add / Mul / Pow / functions / Symbol / Number, depth <= 6); Statement
nodes for the labelled lines. Edges: Contains (equation -> top operation -> operands), Derives (an equation's lhs differentiated w.r.t. its first symbol -> a new Equation node, only for explicit `diff:` lines
`diff: <expr> wrt <symbol>`), Requires (statement -> each earlier statement it cites; the cited label must exist), Mentions (equation -> Symbol shared by other equations: RelatesTo between equations sharing >= 1 symbol).
Parsing is sympy's parse_expr (python syntax: x**2, sin(x)); LaTeX lines are converted by a documented SUBSET converter (latex_to_py; unsupported constructs -> Unparsed node with the reason). Not computed: proof checking, type/definition semantics."""
import os, re
import sympy as sp
from sympy.parsing.sympy_parser import parse_expr, standard_transformations, implicit_multiplication_application
from graph_extract import G
TR = standard_transformations + (implicit_multiplication_application,)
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
def tree(g, e, depth=0):
    label = type(e).__name__
    n = g.node("Operation" if e.args else ("Number" if e.is_Number else "Symbol"), str(e)[:40] if not e.args else label, str(e)[:120], op=label)
    if depth < 6:
        for a in e.args[:12]: g.edge(n, tree(g, a, depth + 1), "Contains")
    return n
def extract(path):
    g = G(); doc = g.node("MathDocument", os.path.basename(path), "expressions, equations and statements")
    eqs = []; stm = {}; nerr = 0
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
        try:
            if dm:
                ex = parse_expr(dm.group(1), transformations=TR); d = sp.diff(ex, sp.Symbol(dm.group(2)))
                src = next((n for n, e_ in eqs if e_.get("expr") is not None and sp.simplify(e_["expr"] - ex) == 0), None)
                en = g.node("Equation", f"d/d{dm.group(2)} of {dm.group(1)}"[:60], f"{sp.simplify(d)}", simplified=str(sp.simplify(d)), symbols=sorted(map(str, d.free_symbols))); g.edge(doc, en, "Contains")
                if src: g.edge(src, en, "Derives", wrt=dm.group(2))
                eqs.append((en, {"expr": d, "syms": {str(x) for x in d.free_symbols}})); continue
            if "=" in s and "==" not in s:
                l, r = s.split("=", 1); lhs, rhs = parse_expr(l, transformations=TR), parse_expr(r, transformations=TR); expr = lhs - rhs
                simp = sp.simplify(expr); syms = sorted(map(str, expr.free_symbols)); sol = None
                if len(syms) == 1:
                    try: sol = [str(x) for x in sp.solve(sp.Eq(lhs, rhs), sp.Symbol(syms[0]))]
                    except Exception: sol = None
                en = g.node("Equation", s[:60], s, simplified=str(simp) + " = 0", symbols=syms, solutions=sol, is_identity=bool(simp == 0)); g.edge(doc, en, "Contains"); g.edge(en, tree(g, lhs), "Contains"); g.edge(en, tree(g, rhs), "Contains")
                eqs.append((en, {"expr": expr, "syms": set(syms)}))
            else:
                ex = parse_expr(s, transformations=TR); simp = sp.simplify(ex)
                en = g.node("Equation", s[:60], s, simplified=str(simp), symbols=sorted(map(str, ex.free_symbols)), simplifies=bool(str(simp) != str(ex))); g.edge(doc, en, "Contains"); g.edge(en, tree(g, ex), "Contains")
                eqs.append((en, {"expr": ex, "syms": {str(x) for x in ex.free_symbols}}))
        except Exception as e:
            nerr += 1; g.node("Unparsed", s[:60], s, error=str(e)[:100])
    for i in range(len(eqs)):
        for j in range(i + 1, len(eqs)):
            sh = eqs[i][1]["syms"] & eqs[j][1]["syms"]
            if sh: g.edge(eqs[i][0], eqs[j][0], "RelatesTo", shared_symbols=sorted(sh))
    return g.out([f"Math {os.path.basename(path)}: {len(eqs)} expressions/equations, {len(stm)} labelled statements, {nerr} unparsed lines."], parser="sympy parse_expr (python syntax) + latex_to_py subset; LaTeX outside the subset not parsed", entry_points=[doc])
