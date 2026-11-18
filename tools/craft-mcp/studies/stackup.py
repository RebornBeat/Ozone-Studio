"""Tolerance stack-up study — what GD&T / tolerancing guides teach: a part can have every feature in tolerance and still fail to assemble, so the CUMULATIVE effect of individual variations has to be calculated. Input JSON:
{"dims":[{"name":"a","nominal":10.0,"plus":0.1,"minus":0.1,"direction":1}, ...]} where direction +1 adds to the gap and -1 subtracts (a loop around the assembly). Stdlib only.
Sources (web, 2026-11-18): mfgrobots "Mastering GD&T: datum fundamentals ... 3-2-1", Formlabs "GD&T basics", UArk "Introduction to Geometric Dimensions and Tolerances", Wevolver "GD&T explained", Quality Magazine GD&T workshop, a Scribd GD&T manual. They agree on: a datum is a
theoretical reference taken from a real feature; datum order A (primary), B, C matters; ASME Y14.5 (US) / ISO 1101; a position tolerance zone is cylindrical (diameter symbol) and gives more usable area than a square +/- zone; stack-up = the cumulative effect of individual variations,
translated from GD&T symbols into chains of variation that can be calculated; tolerance the functional features and their relationships first. The searches returned NOTHING on design-for-manufacturability numbers (minimum wall thickness, fillet radius, hole depth) or flatness specifics,
and GD&T lives on DRAWINGS, not in a B-rep solid, so it cannot be read off a CAD solid: only the stack-up arithmetic is computed. WORST CASE and RSS (root-sum-square) are the two standard methods; RSS assumes independent, centred, roughly normal variations (stated, not hidden).
Measured: nominal gap, worst-case min/max, RSS min/max (statistical, ~99.7 % if the inputs are 3-sigma tolerances), the largest contributor and its share of the squared-variation budget.
NOT computed: GD&T symbol interpretation, datum-reference-frame checks, 3-D / geometric (non-linear) stack-ups, Monte Carlo, bonus tolerances."""
import json, math


def stack(dims):
    nom = sum(d["direction"] * d["nominal"] for d in dims)
    hi = sum(d["plus"] if d["direction"] > 0 else d["minus"] for d in dims); lo = sum(d["minus"] if d["direction"] > 0 else d["plus"] for d in dims)
    sym = [(d["plus"] + d["minus"]) / 2 for d in dims]; rss = math.sqrt(sum(x * x for x in sym)); sq = sum(x * x for x in sym) or 1.0
    j = max(range(len(dims)), key=lambda i: sym[i])
    return {"nominal_gap": round(nom, 6), "worst_case": [round(nom - lo, 6), round(nom + hi, 6)], "rss": [round(nom - rss, 6), round(nom + rss, 6)], "rss_plus_minus": round(rss, 6),
            "largest_contributor": {"name": dims[j].get("name", str(j)), "share_of_squared_budget": round(sym[j] ** 2 / sq, 3)}}


def study(path):
    with open(path, encoding="utf8") as fh: r = stack(json.load(fh)["dims"])
    r["not_computed"] = ["GD&T symbol interpretation", "datum-reference-frame checks", "3-D / non-linear stack-ups", "Monte Carlo", "bonus tolerances", "design-for-manufacturability rules (no source found)"]
    return r
