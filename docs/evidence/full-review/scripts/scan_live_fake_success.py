"""READ-ONLY. Live "says it did the work" scan: every arm of every modality pipeline's production dispatcher, measured on its own text.
An arm is flagged when it reports success and (a) its body is at most 4 code lines, or (b) it states a status word for the work
("solved", "evaluated", …), or (c) it binds a value with `let name = …` that the rest of the arm never names again (computed, then dropped).
A flagged arm is a CANDIDATE: text only — reading the arm decides whether the work is real. Writes JSON to argv[2]."""
import re, os, sys, json, collections
ROOT, OUT = sys.argv[1], sys.argv[2]; os.chdir(ROOT)
def strip_strings(l): return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)
def read(f): return open(f, errors="replace").read().split("\n")
def block_end(src, start):
    depth = strip_strings(src[start]).count("{") - strip_strings(src[start]).count("}")
    for j in range(start + 1, len(src)):
        depth += strip_strings(src[j]).count("{") - strip_strings(src[j]).count("}")
        if depth <= 0: return j
    return len(src) - 1
def dispatcher(src):
    heads = [i for i, l in enumerate(src) if re.search(r"\bfn execute\(", l)]
    for h in heads:
        for i in range(h, len(src)):
            if re.search(r"\bmatch (input|input\.action) \{\s*$", src[i]):
                end = block_end(src, i)
                for j in range(i + 1, end + 1):
                    m = re.match(r"^\s*([A-Z]\w*)::([A-Z]\w*)", src[j])
                    if m: return m.group(1), i, end
    return None, None, None
def arms(src, ds, de, enum):
    """yield (variant, [lines]) for each top-level arm; several variants may share one body"""
    i = ds + 1
    while i <= de:
        m = re.match(r"^(\s*)([A-Z]\w*)::([A-Z]\w*)\s*(\(|\{|=>)", src[i])
        if m and m.group(2) == enum:
            ind = m.group(1)
            # collect the head (until the line that has the closing of the pattern) and find `=>`
            j = i
            while j <= de and "=>" not in src[j]: j += 1
            head = src[i:j + 1]
            variants = re.findall(rf"{enum}::([A-Z]\w*)", "\n".join(src[i:j + 1]))
            # body: after `=>`
            tail = src[j].split("=>", 1)[1]
            body = []
            if tail.strip().startswith("{"):
                depth = 1
                body.append(tail)
                k = j + 1
                while k <= de:
                    body.append(src[k])
                    depth += strip_strings(src[k]).count("{") - strip_strings(src[k]).count("}")
                    if depth <= 0: break
                    k += 1
                i = k + 1
            else:
                # expression body without braces: ends at the line whose depth returns to 0 / a line ending with `,` at depth 0
                body.append(tail); depth = 0; k = j
                while k <= de:
                    depth += strip_strings(src[k]).count("{") - strip_strings(src[k]).count("}") + strip_strings(src[k]).count("(") - strip_strings(src[k]).count(")")
                    if depth <= 0 and k > j or (k == j and depth <= 0 and tail.rstrip().endswith(",")): break
                    k += 1; body.append(src[k])
                i = k + 1
            yield variants, head, body, j
        else:
            i += 1
DONE = re.compile(r'"status"\s*:\s*"([a-zA-Z_ ]+)"|status:\s*"([a-zA-Z_ ]+)"|"status"\s*=>\s*"([a-zA-Z_ ]+)"')
out = {}
tot = 0
for d in sorted(os.listdir("assets/pipelines/modalities")):
    p = f"assets/pipelines/modalities/{d}/main.rs"
    if not os.path.isfile(p): continue
    src = read(p); enum, ds, de = dispatcher(src)
    if not enum: print(f"{d}: NO DISPATCHER"); continue
    res = []
    for vs, head, body, j in arms(src, ds, de, enum):
        text = "\n".join(body)
        code = [l for l in body if l.strip() and not l.strip().startswith("//")]
        has_true = "success: true" in text or "success: ok" in text
        # unconditional refusal first?
        depth = strip_strings(head[-1].split("=>", 1)[0]).count("{") - strip_strings(head[-1].split("=>", 1)[0]).count("}")
        refuses = False
        dd = 1
        for l in body:
            s = strip_strings(l)
            if dd == 1 and re.search(r"(^|\s|\{)return\b", l) and not ("success: true" in text[:text.find(l)]):
                if "success: false" in l or "Err(" in l or "unreachable_code" in "\n".join(body[max(0, body.index(l) - 1):body.index(l) + 1]):
                    refuses = True; break
            if dd == 1 and "unreachable_code" in l: refuses = True; break
            dd += s.count("{") - s.count("}")
        # (b) status claims
        claims = sorted({(a or b or c).strip() for a, b, c in DONE.findall(text)})
        # (c) computed and dropped
        dropped = []
        for k, l in enumerate(body):
            m = re.match(r"^\s*let (mut )?\(?\s*([a-z_][a-z0-9_]*)", l)
            if not m: continue
            name = m.group(2)
            if name.startswith("_"): continue
            rest = "\n".join(body[k:]).split("=", 1)[-1] if "=" in l else ""
            rest2 = "\n".join(body[k + 1:]) + (" " + l.split("=", 1)[1] if "=" in l else "")
            if not re.search(rf"\b{name}\b", rest2): dropped.append(name)
        # (a) trivial
        trivial = has_true and len(code) <= 4
        flags = []
        if trivial: flags.append("TRIVIAL-SUCCESS")
        if claims: flags.append("STATUS:" + ",".join(claims))
        if dropped: flags.append("DROPPED:" + ",".join(sorted(set(dropped))))
        if flags and not refuses:
            res.append({"variants": vs, "line": j + 1, "code_lines": len(code), "flags": flags})
            tot += len(vs)
    out[d] = {"enum": enum, "arms": res}
    n_arms = len(res)
    print(f"{d:<15} flagged arms {n_arms:>2}  (actions {sum(len(x['variants']) for x in res):>2})")
json.dump(out, open(OUT, "w"), indent=1)
print(f"\nTOTAL flagged arms {sum(len(v['arms']) for v in out.values())} covering {tot} actions")
