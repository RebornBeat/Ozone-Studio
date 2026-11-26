#!/usr/bin/env python3
"""Real DNA analysis worker — the NATIVE DNA pipeline (Biopython removed 2026-11-25) over a real, bundled, public-domain
GenBank record (NCBI RefSeq NC_000908.2, Mycoplasmoides genitalium G37,
580,076 bp, the smallest known free-living bacterial genome — see this
dir's README for full real provenance). Three real actions, zero
fabrication: every number here is computed from the real sequence/features,
never invented.
"""
import sys
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
GENBANK_PATH = os.path.join(HERE, "data", "mycoplasma_genitalium_G37.gb")
FASTA_PATH = os.path.join(HERE, "data", "mycoplasma_genitalium_G37.fasta")



# NATIVE (2026-11-25): Biopython removed — every action runs the DNA PIPELINE's own GenBank reader / genetic-code translation (genbank.rs). Same actions, same
# output keys; translation now names its genetic-code table (default 1, as Biopython's default was; M. genitalium's real code is table 4 — pass "table": 4).
import subprocess
BIN = os.environ.get("OZONE_DNA_BIN", os.path.join(HERE, "..", "..", "target", "pipelines", "release", "dna"))
def native(action):
    p = subprocess.run([BIN], input=json.dumps({"action": action}), capture_output=True, text=True, timeout=600)
    try: j = json.loads(p.stdout)
    except Exception: return {"success": False, "error": f"native DNA pipeline returned no JSON: {(p.stderr or p.stdout)[:300]}"}
    if not j.get("success"): return {"success": False, "error": j.get("error")}
    return {"success": True, **(j.get("result") or {})}


def action_sequence_info(_input):
    return native({"type": "GenBankInfo", "path": GENBANK_PATH, "fasta_path": FASTA_PATH})


def action_find_gene(input_obj):
    name = (input_obj.get("gene_name") or "").strip()
    if not name:
        return {"success": False, "error": "gene_name is required"}
    return native({"type": "FindGene", "path": GENBANK_PATH, "gene_name": name})


def action_translate(input_obj):
    sequence = (input_obj.get("sequence") or "").strip().upper()
    if not sequence:
        return {"success": False, "error": "sequence is required"}
    bad = set(sequence) - set("ACGTN")
    if bad:
        return {"success": False, "error": f"invalid DNA sequence — unexpected character(s): {sorted(bad)}"}
    return native({"type": "Translate", "sequence": sequence, "table": int(input_obj.get("table", 1))})


def main():
    try:
        req = json.loads(sys.stdin.read() or "{}")
    except Exception as e:  # noqa: BLE001
        print(json.dumps({"success": False, "error": f"invalid input JSON: {e}"}))
        return
    action = req.get("action", "")
    try:
        if action == "sequence_info":
            result = action_sequence_info(req)
        elif action == "find_gene":
            result = action_find_gene(req)
        elif action == "translate":
            result = action_translate(req)
        else:
            result = {"success": False, "error": f"unknown action '{action}'"}
    except Exception as e:  # noqa: BLE001
        result = {"success": False, "error": str(e)}
    print(json.dumps(result))


if __name__ == "__main__":
    main()
