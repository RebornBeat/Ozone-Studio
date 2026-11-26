#!/usr/bin/env python3
"""SimilarTo NOMINATORS (written 2026-11-26, EDITED, not run): one script, one evidence source per modality, every recorded graph scanned (no cap). Each writes CANDIDATE rows
for judge_relationships.py; a score is EVIDENCE for the judge, never an edge, and there is no similarity threshold (k = the stated breadth: each item's k nearest, ties kept).

  chemistry   nodes with a SMILES (Molecule / Ligand / any `smiles` property) → chemistry pipeline `SimilarityNeighbours`, Tanimoto on the native circular fingerprint
  dna         Sequence nodes → the record's nucleotide sequence, read from the graph's SUBJECT FASTA (sequences are not stored on nodes) → dna pipeline
              `SimilarityNeighbours`, Jaccard of canonical k-mers (--kmer, default 11)
  code        Function nodes with module + line + lines → the function's source text from the graph's subject tree → code pipeline `SimilarityNeighbours`, Jaccard of token 3-shingles
  features    any modality: nodes of --node-type with the numeric properties --features a,b,… (values the native engines already measured) → each feature z-scored over ALL
              those nodes, Euclidean distance, k nearest. The ranking only nominates; it measures nothing new. Nodes missing a feature are listed, not imputed.

Usage: nominate_similar.py <chemistry|dna|code|features> <candidates.jsonl> [--k 3] [--graphs DIR] [--kmer 11] [--node-type T --features a,b,c [--modality m]]"""
import glob, json, math, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
GR = os.path.join(HERE, "..", "..", "zsei_data", "graphs")
BIN = lambda m: os.environ.get(f"OZONE_{m.upper()}_BIN", os.path.join(HERE, "..", "..", "target", "pipelines", "release", m))

def graphs(gdir):
    for f in sorted(glob.glob(os.path.join(gdir, "*.json"))):
        try: g = json.load(open(f))
        except Exception: continue
        cid = os.path.basename(f).rsplit("_", 1)[-1].split(".")[0]; yield (int(cid) if cid.isdigit() else cid), os.path.basename(f), g

def fasta(path):
    name, seq = None, []
    for line in open(path, encoding="utf8", errors="ignore"):
        line = line.strip()
        if line.startswith(">"):
            if name is not None: yield name, "".join(seq)
            name, seq = line[1:], []
        elif line: seq.append(line)
    if name is not None: yield name, "".join(seq)

def subject_path(g):
    s = g.get("subject")
    return s if isinstance(s, str) else (s or {}).get("path") if isinstance(s, dict) else None

def native(modality, action, key):
    p = subprocess.run([BIN(modality)], input=json.dumps({"action": action}), capture_output=True, text=True, timeout=86400)
    j = json.loads(p.stdout or "{}")
    if not j.get("success"): raise SystemExit(f"{modality} SimilarityNeighbours failed: {j.get('error') or p.stderr[-300:]}")
    return j[key] if key in j else j["result"]

def collect(kind, gdir, opt):
    items, where, notes = [], {}, []
    for cid, gf, g in graphs(gdir):
        sp = subject_path(g)
        if kind == "dna":
            seqs = None
            for n in g.get("nodes", []):
                if n.get("node_type") != "Sequence": continue
                if seqs is None:
                    seqs = {nm.split()[0]: s for nm, s in fasta(sp)} if sp and os.path.isfile(sp) else {}
                    if not seqs: notes.append({"graph": cid, "reason": "subject FASTA not found — sequences are not stored on nodes"}); break
                s = seqs.get(n.get("name"))
                if s: iid = f"{cid}:{n['node_id']}"; items.append([iid, s]); where[iid] = (cid, gf, g.get("modality") or "dna", n)
        for n in g.get("nodes", []):
            pr = n.get("properties") or {}; iid = f"{cid}:{n.get('node_id')}"
            if kind == "chemistry":
                sm = n.get("smiles") or pr.get("smiles") or pr.get("ligand_smiles")
                if isinstance(sm, str) and sm.strip(): items.append([iid, sm.strip()]); where[iid] = (cid, gf, "chemistry", n)
            elif kind == "code" and n.get("node_type") == "Function" and pr.get("module") and pr.get("line") and pr.get("lines"):
                root = sp if sp and os.path.isdir(sp) else None
                if not root: continue
                try: lines = open(os.path.join(root, pr["module"]), encoding="utf8", errors="ignore").read().split("\n")
                except OSError: notes.append({"node": iid, "reason": "module file not readable"}); continue
                items.append([iid, "\n".join(lines[pr["line"] - 1: pr["line"] - 1 + pr["lines"]])]); where[iid] = (cid, gf, "code", n)
            elif kind == "features" and n.get("node_type") == opt["node_type"]:
                fs = opt["features"]; v = [pr.get(f) for f in fs]
                if all(isinstance(x, (int, float)) and math.isfinite(x) for x in v): items.append([iid, v]); where[iid] = (cid, gf, opt.get("modality") or g.get("modality"), n)
                else: notes.append({"node": iid, "missing_or_non_numeric": [f for f, x in zip(fs, v) if not isinstance(x, (int, float))]})
    return items, where, notes

def feature_neighbours(items, k):
    d = len(items[0][1]); cols = [[it[1][j] for it in items] for j in range(d)]
    mu = [sum(c) / len(c) for c in cols]; sd = [math.sqrt(sum((x - m) ** 2 for x in c) / len(c)) for c, m in zip(cols, mu)]
    z = [[(it[1][j] - mu[j]) / sd[j] if sd[j] > 0 else 0.0 for j in range(d)] for it in items]
    out = []
    for i, it in enumerate(items):
        ds = sorted(((math.dist(z[i], z[j]), items[j][0]) for j in range(len(items)) if j != i))
        cut = ds[min(k, len(ds)) - 1][0] if ds else None
        out.append({"id": it[0], "neighbours": [{"id": jd, "distance_z": dist} for dist, jd in ds if cut is not None and dist <= cut]})
    return {"items": out, "measure": "Euclidean distance of z-scored measured features (every node of the type; constant features contribute 0)"}

def main(a):
    kind, out = a[0], a[1]; opt = {a[i][2:].replace("-", "_"): a[i + 1] for i in range(2, len(a) - 1) if a[i].startswith("--")}
    k = int(opt.get("k", 3)); gdir = opt.get("graphs", GR)
    if kind == "features": opt["features"] = [f for f in opt.get("features", "").split(",") if f]
    if kind == "features" and not (opt.get("node_type") and opt["features"]): raise SystemExit("features mode needs --node-type and --features")
    items, where, notes = collect(kind, gdir, opt)
    if len(items) < 2: print(f"fewer than two {kind} items found — nothing to nominate", json.dumps(notes[:5])); return
    if kind == "chemistry": r = native("chemistry", {"type": "SimilarityNeighbours", "items": items, "k": k}, "result")
    elif kind == "dna": r = native("dna", {"type": "SimilarityNeighbours", "items": items, "k": k, "kmer": int(opt.get("kmer", 11))}, "result")
    elif kind == "code": r = native("code", {"type": "SimilarityNeighbours", "items": items, "k": k}, "similarity")
    elif kind == "features": r = feature_neighbours(items, k)
    else: raise SystemExit(__doc__)
    seen, rows = set(), 0
    with open(out, "w") as fo:
        for it in r["items"]:
            for nb in it["neighbours"]:
                pair = tuple(sorted((it["id"], nb["id"])))
                if pair in seen: continue
                seen.add(pair); A, B = where[pair[0]], where[pair[1]]
                val = {kk: vv for kk, vv in nb.items() if kk != "id"}
                fo.write(json.dumps({"type": "SimilarTo", "modality": A[2], "a": {"graph": A[0], "graph_file": A[1], "node_id": A[3].get("node_id"), "record": A[3]},
                                     "b": {"graph": B[0], "graph_file": B[1], "node_id": B[3].get("node_id"), "record": B[3]},
                                     "nominated_by": {"measure": r.get("measure"), **val, "k": k}}) + "\n"); rows += 1
    print(f"{len(items)} {kind} items → {rows} candidate pairs; {len(r.get('rejected', []))} rejected; {len(notes)} notes →", out)
    if notes: json.dump(notes, open(out + ".notes.json", "w"), indent=1)

if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
