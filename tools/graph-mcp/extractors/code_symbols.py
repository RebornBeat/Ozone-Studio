"""I7 (written 2026-11-25, EDITED — not run): CODE-SYMBOL identity hub for a Rust project (modality `code_symbols`, input = a directory or a .json path list). Every .rs
file is parsed by the code pipeline's NATIVE `ParseRust` (syn). Symbol identity = the fully qualified path `crate::<module path>::<item>` (module path from the file's
location under src/ or the crate root; `mod.rs` / `lib.rs` / `main.rs` handled); a `use` path resolves to a symbol when its qualified path equals a defined symbol's
(after `crate::` / `super::` / `self::` are made absolute from the using file's module). Nodes: SymbolHub > Symbol (kind fn / struct / enum / trait / method, defining
file, line) and File; edges DefinedIn (symbol → file), UsedBy (symbol → file that `use`s it), Unresolved (a `use` path with no defined symbol in the project — external
crates or re-exports, kept and listed, never guessed). Every file, no cap."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_CODE_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "code"))
def modpath(root, f):
    rel = os.path.relpath(f, root).replace(os.sep, "/"); parts = rel[:-3].split("/")
    if parts and parts[0] == "src": parts = parts[1:]
    if parts and parts[-1] in ("mod", "lib", "main"): parts = parts[:-1]
    return ["crate"] + parts
def absolute(path, here):
    p = path.split("::"); out = list(here)
    if p[0] == "crate": return p
    if p[0] == "self": return here + p[1:]
    while p and p[0] == "super": out = out[:-1]; p = p[1:]
    return out + p if out != here else p   # a bare path is external or crate-root relative
def extract(path):
    root = path if os.path.isdir(path) else os.path.dirname(path)
    files = [os.path.join(d, f) for d, ds, fs in os.walk(root) for f in fs if f.endswith(".rs") and "/target/" not in os.path.join(d, f)]
    g = G(); hub = g.node("SymbolHub", os.path.basename(os.path.abspath(root)), f"{len(files)} Rust files", files=len(files)); syms, fnode, uses, perr = {}, {}, [], 0
    for f in sorted(files):
        r = subprocess.run([BIN], input=json.dumps({"action": {"type": "ParseRust", "path": f}}), capture_output=True, text=True, timeout=600)
        try: j = json.loads(r.stdout)
        except Exception: perr += 1; continue
        if not j.get("success"): perr += 1; continue
        here = modpath(root, f); rel = os.path.relpath(f, root); fnode[rel] = g.node("File", rel, "::".join(here)); g.edge(hub, fnode[rel], "Contains"); rp = j["rust_parse"]
        for kind, name, line in rp["types"]: q = "::".join(here + [name]); syms[q] = g.node("Symbol", q, f"{kind} {name}", kind=kind, line=line); g.edge(syms[q], fnode[rel], "DefinedIn"); g.edge(hub, syms[q], "Contains")
        for fn in rp["functions"]:
            q = "::".join(here + ([fn["owner"].split("::")[-1]] if fn.get("owner") else []) + [fn["name"]])
            if q not in syms: syms[q] = g.node("Symbol", q, ("method " if fn.get("owner") else "fn ") + fn["name"], kind="method" if fn.get("owner") else "fn", line=fn["line"]); g.edge(syms[q], fnode[rel], "DefinedIn"); g.edge(hub, syms[q], "Contains")
        for u in rp["uses"]: uses.append((rel, "::".join(absolute(u, here))))
    unresolved = 0
    for rel, q in uses:
        if q in syms: g.edge(syms[q], fnode[rel], "UsedBy")
        else:
            unresolved += 1; n = g.node("Unresolved", q, f"use in {rel}", reason="no symbol with this path defined in the project (external crate or re-export)"); g.edge(hub, n, "Contains"); g.edge(n, fnode[rel], "UsedBy")
    return g.out([f"Code symbols {os.path.basename(os.path.abspath(root))}: {len(syms)} symbols in {len(fnode)} files; {len(uses) - unresolved} uses resolved, {unresolved} unresolved; {perr} files not parsed."], domain="code symbols", entry_points=[os.path.basename(os.path.abspath(root))])
