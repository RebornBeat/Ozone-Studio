"""X6 (written 2026-11-25, EDITED — not run): a fitted PHONE PROFILE (the output of assemble_tables.py / fit_*.py) becomes a graph the engine can load from. Input = a table JSON ({"profile","source","phones":{PH:{f,ms?,noise_hz?,burst_hz?,n,rel_db?,tilt_db_oct?}},
"transitions":{in_ms,out_ms,onset,offset,…}, "f0_model":{…}}). Nodes: PhoneProfile (root: profile name, source containers, recordings, speakers, held-out note) > Phone (one per phone; properties = every measured value + n) > Descriptor (one per measured value with n, so a descriptor
is present or absent — never defaulted); Transition nodes (kind in/out/onset/offset, place or vowel|place, value, n) under a Transitions node; F0Model node with each fitted value; edges Contains / DerivedFrom (PhoneProfile -> the source Corpus names) / RelatedTo (Phone -> Transition cells that mention it).
No confidence scores; counts and measured values only. Modality `phone_profile` (ext .json)."""
import json, os
from graph_extract import G
def extract(path):
    t = json.load(open(path)); g = G()
    root = g.node("PhoneProfile", t.get("profile", os.path.basename(path)), f"fitted phone profile from {t.get('source')}", source=t.get("source"), recordings=t.get("recordings"), speakers=t.get("speakers"), tokens=t.get("tokens"), method=t.get("method"))
    pn = {}
    for ph, e in (t.get("phones") or {}).items():
        n = g.node("Phone", ph, f"phone {ph}", **{k: v for k, v in e.items() if not isinstance(v, (list, dict))}, formants_hz=e.get("f")); g.edge(root, n, "Contains"); pn[ph] = n
        for k, v in e.items():
            if k in ("n",): continue
            d = g.node("Descriptor", k, f"{ph} {k}", value=v, n=e.get("n_formant") if k == "f" else e.get("n")); g.edge(n, d, "Contains")
    tr = t.get("transitions")
    if tr:
        tn = g.node("Transitions", "transitions", "fitted formant transitions", counts=t.get("counts")); g.edge(root, tn, "Contains")
        for kind in ("in_ms", "out_ms", "onset", "offset"):
            for key, val in (tr.get(kind) or {}).items():
                c = g.node("Transition", f"{kind}:{key}", f"{kind} {key}", kind=kind, key=key, value=val); g.edge(tn, c, "Contains")
                ph = key.split("|")[0]
                if ph in pn: g.edge(c, pn[ph], "RelatedTo")
        for k in ("default_in_ms", "default_out_ms"):
            if tr.get(k) is not None: c = g.node("Transition", k, k, kind="default", value=tr[k]); g.edge(tn, c, "Contains")
    if t.get("f0_model"):
        m = g.node("F0Model", "f0_model", "fitted F0 model", **t["f0_model"]); g.edge(root, m, "Contains")
    for s in str(t.get("source", "")).replace("graph:", "").split(","):
        if s.strip(): c = g.node("Corpus", f"container {s.strip()}", f"source graph container {s.strip()}"); g.edge(root, c, "DerivedFrom")
    return g.out([f"Phone profile {t.get('profile')}: {len(pn)} phones."], domain="phone profile", entry_points=[t.get("profile", "profile")])
