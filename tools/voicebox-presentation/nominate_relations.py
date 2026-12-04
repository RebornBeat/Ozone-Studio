#!/usr/bin/env python3
"""NOMINATORS for the judged relationship types that had none (written 2026-12-03; `--selftest` run, never run on real graphs). `nominate_similar.py` covers SimilarTo; this
writes the same CANDIDATE rows for `judge_relationships.py` (a strength-N yes/no decides; accepted pairs go into a review graph, originals untouched). A nomination is never an
edge. No cap and no similarity threshold: `k` is the stated breadth (each item's k nearest, ties kept).

  statements  math: statement nodes (Theorem, ProofStep, Definition, Axiom, Assumption) of one graph → each statement's k nearest by Jaccard of word tokens →
              one candidate per type in --types (default Implies,Derives,Generalizes,Specializes,Contradicts), in BOTH directions (these are directed)
  regulation  dna: a feature the file calls promoter / enhancer / silencer / operator / attenuator → the nearest Gene on the same sequence (gap in bases, 0 = overlap;
              ties kept) → Regulates (element → gene) and RegulatedBy (gene → element)
  names       two modalities: nodes whose normalised names are equal → one candidate of --type from --from to --to (for Describes, Represents, RepresentedBy,
              ImplementedBy, AppearsIn, TranscribedTo, TranscribedAs and the like)

Usage: nominate_relations.py <statements|regulation|names> <candidates.jsonl> [--graphs DIR] [--k 3] [--types A,B] [--type T --from modality --to modality]
       nominate_relations.py --selftest"""
import glob, json, os, re, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
GRAPHS = os.path.join(HERE, "..", "..", "zsei_data", "graphs")
STATEMENT_TYPES = {"Theorem", "ProofStep", "Definition", "Axiom", "Assumption"}
REGULATORY = re.compile(r"promoter|enhancer|silencer|operator|attenuator", re.I)


def graphs(directory):
    for f in sorted(glob.glob(os.path.join(directory, "*.json"))):
        try:
            g = json.load(open(f, errors="replace"))
        except (OSError, ValueError):
            continue
        if not isinstance(g, dict) or not isinstance(g.get("nodes"), list):
            continue
        stem = os.path.basename(f)
        cid = stem.rsplit("_", 1)[-1].split(".")[0]
        modality = str(g.get("modality") or stem.split("_")[0]).lower()
        yield (int(cid) if cid.isdigit() else cid), stem, modality, g


def name_of(n):
    return n.get("name") or n.get("label") or ""


def text_of(n):
    return n.get("content") or name_of(n)


def end(graph_id, graph_file, node):
    return {"graph": graph_id, "graph_file": graph_file, "node_id": node.get("node_id"), "record": node}


def row(rtype, modality, a, b, nominated_by):
    return {"type": rtype, "modality": modality, "a": a, "b": b, "nominated_by": nominated_by}


def statements(directory, k, types):
    out = []
    for cid, gf, modality, g in graphs(directory):
        if modality != "math":
            continue
        items = [(n, set(re.findall(r"\w+", text_of(n).lower()))) for n in g["nodes"] if n.get("node_type") in STATEMENT_TYPES]
        items = [(n, t) for n, t in items if t]
        seen = set()
        for i, (a, ta) in enumerate(items):
            scored = sorted(((len(ta & tb) / len(ta | tb), j) for j, (_, tb) in enumerate(items) if j != i and ta & tb), reverse=True)
            if not scored:
                continue
            cut = scored[min(k, len(scored)) - 1][0]
            for score, j in scored:
                if score < cut:
                    break
                pair = tuple(sorted((i, j)))
                if pair in seen:
                    continue
                seen.add(pair)
                b = items[j][0]
                why = {"measure": "Jaccard of word tokens (k nearest, ties kept)", "score": score, "k": k}
                for rtype in types:
                    out.append(row(rtype, "math", end(cid, gf, a), end(cid, gf, b), why))
                    out.append(row(rtype, "math", end(cid, gf, b), end(cid, gf, a), why))
    return out


def regulation(directory):
    out = []
    for cid, gf, modality, g in graphs(directory):
        if modality != "dna":
            continue
        def seqid(n):
            return (n.get("properties") or {}).get("seqid")
        def kind(n):
            return f"{(n.get('properties') or {}).get('feature_type') or ''} {name_of(n)}"
        genes = [n for n in g["nodes"] if n.get("node_type") == "Gene" and n.get("position")]
        for element in g["nodes"]:
            if element.get("node_type") == "Gene" or not element.get("position") or not REGULATORY.search(kind(element)):
                continue
            p = element["position"]
            gaps = [(max(0, x["position"]["start"] - p["end"], p["start"] - x["position"]["end"]), x) for x in genes if seqid(x) == seqid(element)]
            if not gaps:
                continue
            nearest = min(d for d, _ in gaps)
            for d, gene in gaps:
                if d != nearest:
                    continue
                why = {"measure": "nearest gene on the same sequence (bases between them, 0 = overlap)", "distance": d}
                out.append(row("Regulates", "dna", end(cid, gf, element), end(cid, gf, gene), why))
                out.append(row("RegulatedBy", "dna", end(cid, gf, gene), end(cid, gf, element), why))
    return out


def names(directory, rtype, source, target):
    def key(n):
        return re.sub(r"[^0-9a-z]+", "", str(name_of(n)).lower())
    left, right = [], {}
    for cid, gf, modality, g in graphs(directory):
        for n in g["nodes"]:
            k = key(n)
            if not k:
                continue
            if modality == source.lower():
                left.append((k, cid, gf, n))
            if modality == target.lower():
                right.setdefault(k, []).append((cid, gf, n))
    out = []
    for k, cid, gf, n in left:
        for cid2, gf2, m in right.get(k, []):
            if (gf, n.get("node_id")) == (gf2, m.get("node_id")):
                continue
            out.append(row(rtype, source.lower(), end(cid, gf, n), end(cid2, gf2, m), {"measure": "equal names (letters and digits only, case ignored)", "name": name_of(n)}))
    return out


def selftest():
    with tempfile.TemporaryDirectory() as d:
        def put(name, modality, nodes):
            json.dump({"modality": modality, "nodes": nodes}, open(os.path.join(d, name), "w"))
        put("math_1.json", "math", [{"node_id": 1, "node_type": "Theorem", "content": "every finite group has an identity"},
                                    {"node_id": 2, "node_type": "ProofStep", "content": "the identity of the finite group is unique"},
                                    {"node_id": 3, "node_type": "Variable", "content": "x"},
                                    {"node_id": 4, "node_type": "Definition", "content": "unrelated words only"}])
        gene = lambda i, s, e: {"node_id": i, "node_type": "Gene", "label": f"g{i}", "position": {"start": s, "end": e}, "properties": {"seqid": "c1"}}
        put("dna_2.json", "dna", [gene(1, 500, 900), gene(2, 5000, 6000),
                                  {"node_id": 3, "node_type": "Feature", "label": "p", "position": {"start": 100, "end": 200}, "properties": {"seqid": "c1", "feature_type": "promoter"}},
                                  {"node_id": 4, "node_type": "Feature", "label": "q", "position": {"start": 100, "end": 200}, "properties": {"seqid": "c2", "feature_type": "enhancer"}}])
        put("code_3.json", "code", [{"node_id": 1, "name": "Gradient_Descent"}])
        put("math_4.json", "math", [{"node_id": 9, "label": "gradient descent", "node_type": "Expression"}])
        s = statements(d, 1, ["Implies"])
        assert sorted((r["a"]["node_id"], r["b"]["node_id"]) for r in s) == [(1, 2), (2, 1)], s
        r = regulation(d)
        assert [(x["type"], x["a"]["node_id"], x["b"]["node_id"], x["nominated_by"]["distance"]) for x in r] == [("Regulates", 3, 1, 300), ("RegulatedBy", 1, 3, 300)], r
        n = names(d, "ImplementedBy", "math", "code")
        assert [(x["a"]["graph"], x["b"]["graph"], x["type"]) for x in n] == [(4, 3, "ImplementedBy")], n
    print("selftest ok")


def main(argv):
    if argv[:1] == ["--selftest"]:
        return selftest()
    if len(argv) < 2:
        print(__doc__)
        return
    mode, out = argv[0], argv[1]
    opt = {argv[i][2:]: argv[i + 1] for i in range(2, len(argv) - 1) if argv[i].startswith("--")}
    directory = opt.get("graphs", GRAPHS)
    if mode == "statements":
        rows = statements(directory, int(opt.get("k", 3)), [t for t in opt.get("types", "Implies,Derives,Generalizes,Specializes,Contradicts").split(",") if t])
    elif mode == "regulation":
        rows = regulation(directory)
    elif mode == "names":
        if not all(opt.get(x) for x in ("type", "from", "to")):
            raise SystemExit("names mode needs --type, --from and --to")
        rows = names(directory, opt["type"], opt["from"], opt["to"])
    else:
        raise SystemExit(__doc__)
    with open(out, "w") as f:
        for r in rows:
            f.write(json.dumps(r) + "\n")
    print(f"{len(rows)} candidate pairs →", out)


if __name__ == "__main__":
    main(sys.argv[1:])
