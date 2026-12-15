#!/usr/bin/env python3
"""Make a modality crate read back the unknown numbers it writes (NaN is JSON null): every plain f32 / f64 / (f32, f32) / Vec<f32|f64> / [f; N] field of a
Deserialize struct gets #[serde(deserialize_with = "crate::nan_null::..", default)], and the shared module is declared. Only for quantities already checked against the
source (a stated or computable value is filled in, never left to this). usage (repo root): python3 -I tools/calibration/nanfix.py <crate> [<crate> ...]"""
import re, sys
TY = r"(f32|f64|\(f32, f32\)|Vec<f32>|Vec<f64>|\[f(?:32|64); \d+\]|Option<\[f(?:32|64); \d+\]>)"
for c in sys.argv[1:]:
    f = f"assets/pipelines/modalities/{c}/main.rs"; L = open(f).read().split("\n"); out = []; in_deser = False; pending = False; depth = 0; n = 0
    for l in L:
        st = l.strip()
        if st.startswith("#[derive("): pending = "Deserialize" in st
        if re.match(r"\s*(pub )?struct \w+", l) and "{" in l: in_deser = pending; pending = False; depth = 0
        elif re.match(r"(pub )?(enum|fn) |impl\b", st): pending = False
        if in_deser:
            fm = re.match(rf"^(\s*)pub [a-z_0-9]+: {TY},", l)
            if fm:
                ind, ty = fm.groups(); j = len(out) - 1; attrs = []
                while j >= 0 and out[j].strip().startswith(("#[", "///")): attrs.append(out[j]); j -= 1
                if "deserialize_with" not in " ".join(attrs):
                    fn = "one" if ty in ("f32", "f64") else ("pair" if ty == "(f32, f32)" else ("list" if ty.startswith("Vec") else ("maybe" if ty.startswith("Option") else "many")))
                    out.append(f'{ind}#[serde(deserialize_with = "crate::nan_null::{fn}"{"" if "default" in " ".join(attrs) else ", default"})]'); n += 1
            depth += l.count("{") - l.count("}")
            if depth <= 0 and "}" in l: in_deser = False
        out.append(l)
    s = "\n".join(out)
    if "mod nan_null;" not in s:
        k = s.index("\nuse ") + 1
        s = s[:k] + '#[path = "../../shared/nan_null.rs"]\nmod nan_null;\n' + s[k:]
    open(f, "w").write(s); print(c, n, "fields")
