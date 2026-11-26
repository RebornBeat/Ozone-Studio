#!/usr/bin/env python3
"""I8 (written 2026-11-25, EDITED — not run): the REVIEW CALL SITE for identity-hub equivalence candidates. Each `review_candidates` row of a hub JSON (build_name_hub.py /
build_identity_hub.py) is put to the host's strength-N yes/no vote (`judge_yes_no`, site `identity_equivalence`, through graph-mcp — the internal token stays in the
tool server) with the candidate's evidence as context. Answers are recorded (`<hub>.reviews.json`: label, answer YES/NO, tokens) and as a graph Run record; the hub
builders merge ONLY YES answers on their next run (`--accepted`). A vote that did not reach a model is an ERROR row (never a silent NO).
Usage: review_identity_candidates.py <hub.json> [--n 3]"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
def main(a):
    hub = json.load(open(a[0])); n = int(a[a.index("--n") + 1]) if "--n" in a else 3; out = []
    for rc in hub.get("review_candidates", []):
        try:
            r = call("judge_yes_no", {"site": "identity_equivalence", "question": f"Do these records name the same {hub.get('domain')}? {rc['label']}", "context": json.dumps(rc), "n": n})
            out.append({"label": rc["label"], "answer": r.get("answer"), "tokens": r.get("tokens"), "reason": rc.get("reason")})
        except Exception as e: out.append({"label": rc["label"], "answer": None, "error": repr(e)[:300]})
    p = a[0] + ".reviews.json"; json.dump({"domain": hub.get("domain"), "reviews": out}, open(p, "w"), indent=1)
    print(len(out), "reviewed;", sum(1 for x in out if x["answer"] == "YES"), "YES;", sum(1 for x in out if x["answer"] is None), "errors →", p)
    os.system(f'{sys.executable} {os.path.join(os.path.dirname(os.path.abspath(__file__)), "record_run.py")} validation {p} --run-name identity-review-{hub.get("domain")}')
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
