"""READ-ONLY. Static vs call sites, part 2 — functions DEFINED in non-test code against the places that REFERENCE the name.
Scope of the search for a function's references: its own unit (a pipeline crate's directory, or the host's src/ + tests/), plus — for a file that
other units pull in with #[path] / include! — every unit that pulls it in. Test modules (a `#[cfg(test)]` item and the block that follows it)
are excluded on both sides. Comment lines are not references. A function is reported when no non-test line of its scope names it.
TEXT SCAN: a method called through a trait object is found only because the name matches; a function used only via a macro or FFI is missed."""
import re, os, subprocess, sys, collections, json
ROOT, OUT = sys.argv[1], sys.argv[2]; os.chdir(ROOT)
tracked = [f for f in subprocess.run(["git", "ls-files"], capture_output=True, text=True).stdout.split("\n") if f]
def read(f):
    try: return open(f, errors="replace").read().split("\n")
    except OSError: return []
def strip_strings(l): return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
def test_mask(src):
    """True for lines that belong to a test item / module"""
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
                        mask[k] = True
                        depth += strip_strings(src[k]).count("{") - strip_strings(src[k]).count("}")
                        if depth <= 0: break
                    i = j + 1; continue
                # `#[cfg(test)] fn …` on one line / a one-line item
                i = j + 1; continue
        i += 1
    return mask
DEF = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:const\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)")
# units
units = {}
for group in ("modalities", "general", "consciousness"):
    for d in sorted(os.listdir(f"assets/pipelines/{group}")):
        if os.path.isfile(f"assets/pipelines/{group}/{d}/main.rs"):
            pre = f"assets/pipelines/{group}/{d}/"
            units[f"{group[:-1] if group != 'modalities' else 'pipeline'}:{d}"] = [f for f in tracked if f.startswith(pre) and f.endswith(".rs") and "/target/" not in f]
units["host"] = [f for f in tracked if (f.startswith("src/") or f.startswith("tests/")) and f.endswith(".rs")]
shared = [f for f in tracked if f.startswith("assets/pipelines/shared/") and f.endswith(".rs")]
# who pulls which file in
pulled_by = collections.defaultdict(set)   # file -> units
for u, files in units.items():
    for f in files:
        for l in read(f):
            m = re.search(r'#\[path\s*=\s*"([^"]+)"\]', l)
            if m:
                tgt = os.path.normpath(os.path.join(os.path.dirname(f), m.group(1)))
                pulled_by[tgt].add(u)
            m = re.search(r'include!\s*\(\s*"([^"]+)"\s*\)', l)
            if m:
                tgt = os.path.normpath(os.path.join(os.path.dirname(f), m.group(1)))
                pulled_by[tgt].add(u)
sources = {}; masks = {}
def src_of(f):
    if f not in sources: sources[f] = read(f); masks[f] = test_mask(sources[f])
    return sources[f]
# index: unit -> identifier -> count of non-test, non-comment lines naming it
def index(files):
    idx = collections.Counter(); idx_any = collections.Counter()
    for f in files:
        s = src_of(f); mk = masks[f]
        for k, l in enumerate(s):
            if mk[k] or l.lstrip().startswith("//"): continue
            for ident in set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", strip_strings(l))): idx[ident] += 1
            for ident in set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", l)): idx_any[ident] += 1
    return idx, idx_any
# a unit's index covers its own files AND the files it pulls in (so a shared helper used inside its own shared file is a reference)
unit_files = {u: sorted(set(files) | {f for f in set(pulled_by) if u in pulled_by[f]}) for u, files in units.items()}
indexes = {u: index(fs)[0] for u, fs in unit_files.items()}
indexes_any = {u: index(fs)[1] for u, fs in unit_files.items()}
index("shared-placeholder") if False else None
shared_idx = index(shared)
report = {}
def scope_units(f):
    s = set(pulled_by.get(f, ()))
    for u, files in units.items():
        if f in files: s.add(u)
    return s or {"host"}
def impl_trait(src, k):
    """is line k inside an `impl Trait for Type` block? (such methods are called through the trait)"""
    ind = len(src[k]) - len(src[k].lstrip())
    for j in range(k - 1, -1, -1):
        l = src[j]
        if not l.strip(): continue
        if (len(l) - len(l.lstrip())) < ind and l.lstrip().startswith("impl ") and "{" in l:
            return " for " in l
    return False
def scan(label, files):
    out = []
    for f in files:
        s = src_of(f); mk = masks[f]
        own = [u for u, fs in units.items() if f in fs]
        for k, l in enumerate(s):
            if mk[k]: continue
            m = DEF.match(l)
            if not m or l.rstrip().endswith(";"): continue
            name = m.group(1); is_pub = bool(re.match(r"^\s*pub", l))
            if name in ("main",) or name.startswith("visit_") or impl_trait(s, k): continue
            if k > 0 and re.search(r"#\[(\w+::)?test\]", s[k - 1]): continue  # a #[test] function outside a #[cfg(test)] module
            including = set(own) | set(pulled_by.get(f, ()))
            us = including  # a pulled-in file is compiled inside every pulling unit, so its private helpers are searched there too
            n = sum(indexes[u][name] for u in us)
            refs = n - len(us)
            if refs <= 0:
                test_refs = sum(1 for kk, ll in enumerate(s) if mk[kk] and re.search(rf"\b{name}\b", ll))
                named_in_string = any(indexes_any[u][name] > indexes[u][name] for u in us)
                out.append({"file": f, "line": k + 1, "fn": name, "pub": is_pub, "refs_non_test": refs, "refs_test_lines": test_refs, "named_in_string": named_in_string, "units": sorted(us), "pulled_by": sorted(pulled_by.get(f, []))})
    return out
for label, files in list(units.items()) + [("shared", shared)]:
    r = scan(label, files)
    report[label] = r
    print(f"{label:<26} files {len(files):>3} | defined, no non-test reference: {len(r):>4} | of which referenced from tests: {sum(1 for x in r if x['refs_test_lines']):>3}")
json.dump(report, open(OUT, "w"), indent=1)
