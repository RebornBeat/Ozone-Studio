// Ozone-Studio Chemistry MCP — real cheminformatics (docs/CAPABILITY_
// EXPANSION_REVIEW.md §3, item 2: "RDKit + PubChem PUG REST... closest
// match to connectome-mcp's own real-API+local-analysis-lib shape").
//
// Two tools:
//   chem_lookup  {input:{name_or_cid_or_smiles}} → PubChem PUG REST lookup (public API, the one network call here): an AUTHORITATIVE IDENTITY source
//     (CID, names, InChIKey) — feeds the Compound identity hub as alternates; it does not parse structures.
//   chem_analyze {input:{smiles}} → NATIVE analysis by the chemistry pipeline (molparse). RDKit was REMOVED 2026-11-25 (operator: native parsers only, drop
//     nothing): hybridization and SSSR rings were ported into molparse; identity is molecular-graph isomorphism (replaces canonical SMILES); what is not
//     native yet is listed in every result as `not_native_yet` (conjugation-aware hybridization, full SMARTS, MACCS keys, ring-closure stereo marks; 2026-11-26: cis/trans stereo, circular-fingerprint similarity and SMILES-syntax substructure search are native).
// Refusals are surfaced, never fabricated. Env: OZONE_CHEM_PORT (default 3272), OZONE_CHEM_BIN (native chemistry pipeline binary).

import { createServer } from "node:http";
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const PORT = Number(process.env.OZONE_CHEM_PORT ?? 3272);
const SELF_DIR = path.dirname(fileURLToPath(import.meta.url));
const PUBCHEM_BASE = "https://pubchem.ncbi.nlm.nih.gov/rest/pug";

// Native atoms and bonds as a graph block: atoms and bonds are entities under
// the molecule, and each bond references both of its atoms.
function chemGraph(data, smiles) {
  const nodes = [{ key: "molecule", kind: "Molecule", label: smiles, attributes: { num_atoms: data.num_atoms, num_heavy_atoms: data.num_heavy_atoms } }];
  for (const a of data.atoms) {
    nodes.push({ key: `atom-${a.atom_id}`, kind: "Atom", label: `${a.element}${a.atom_id}`, parent: "molecule", attributes: a });
  }
  const edges = [];
  for (const b of data.bonds) {
    const key = `bond-${b.bond_id}`;
    nodes.push({ key, kind: "Bond", label: b.bond_type, parent: "molecule", attributes: b });
    edges.push({ from: `atom-${b.atom1_id}`, to: key, relation: "References" });
    edges.push({ from: `atom-${b.atom2_id}`, to: key, relation: "References" });
  }
  return { nodes, edges };
}

function reply(res, code, body) {
  res.writeHead(code, { "Content-Type": "application/json" });
  res.end(JSON.stringify(body));
}

// Real namespace auto-detection: a bare integer = CID; anything with
// SMILES-only characters and no spaces, containing a ring/bond symbol or
// matching typical SMILES shape, is tried as SMILES; otherwise treated
// as a compound name. Honest, not clever — PubChem itself is the real
// arbiter (a wrong guess just 404s cleanly, per the refusal-path note).
function detectNamespace(q) {
  if (/^\d+$/.test(q.trim())) return "cid";
  if (/^[A-Za-z0-9@+\-\[\]()=#$:/\\.%]+$/.test(q.trim()) && /[=#\[\]@]/.test(q)) return "smiles";
  return "name";
}

async function pubchemLookup(query) {
  const ns = detectNamespace(query);
  const props = "MolecularFormula,MolecularWeight,ExactMass,CanonicalSMILES,ConnectivitySMILES,IUPACName,InChI,InChIKey";
  const url = `${PUBCHEM_BASE}/compound/${ns}/${encodeURIComponent(query)}/property/${props}/JSON`;
  const res = await fetch(url, { signal: AbortSignal.timeout(15000) });
  const body = await res.json();
  if (!res.ok) {
    const msg = body?.Fault?.Message ?? `PubChem HTTP ${res.status}`;
    throw new Error(msg);
  }
  const p = body?.PropertyTable?.Properties?.[0];
  if (!p) throw new Error("PubChem returned no property data");
  return {
    cid: p.CID,
    formula: p.MolecularFormula,
    molecular_weight: p.MolecularWeight ? Number(p.MolecularWeight) : null,
    exact_mass: p.ExactMass ? Number(p.ExactMass) : null,
    smiles: p.CanonicalSMILES ?? p.ConnectivitySMILES ?? null,
    iupac_name: p.IUPACName ?? null,
    inchi: p.InChI ?? null,
    inchi_key: p.InChIKey ?? null,
    namespace_used: ns,
  };
}

// NATIVE ANALYSIS (EDITED 2026-11-25, uncompiled/untested — operator: "remove the non-native parse, drop nothing"): `chem_analyze` no longer runs RDKit in Python.
// It calls the chemistry PIPELINE's own parser + perception (molparse: SMILES/molfile/XYZ/PDB/InChI-formula; ring bonds, aromatic flags, formal charge, formula,
// molecular weight, exact mass, functional groups; hybridization and SSSR rings PORTED from the RDKit path; identity = molecular-graph isomorphism, which replaces
// RDKit's canonical SMILES as the identity of a molecule). Everything RDKit returned is either produced natively now or listed in `not_native_yet` (never silently dropped).
const CHEM_BIN = process.env.OZONE_CHEM_BIN ?? path.join(SELF_DIR, "..", "..", "target", "pipelines", "release", "chemistry");
function runNativeAnalyze(smiles) {
  return new Promise((resolve) => {
    const child = spawn(CHEM_BIN, [], { timeout: 60000 });
    let out = "", err = "";
    child.stdout.on("data", (d) => (out += d)); child.stderr.on("data", (d) => (err += d));
    child.on("error", (e) => resolve({ ok: false, error: `native chemistry pipeline not runnable at ${CHEM_BIN}: ${e.message} (build it with tools/build_guarded.sh; RDKit is no longer used)` }));
    child.on("close", () => {
      let j; try { j = JSON.parse(out); } catch { return resolve({ ok: false, error: `native chemistry pipeline returned no JSON: ${(err || out).slice(0, 300)}` }); }
      if (!j.success) return resolve({ ok: false, error: j.error ?? "native analysis failed" });
      const r = j.result ?? {}; const mol = r.atoms ? r : (Array.isArray(r.molecules) ? r.molecules[0] : r.molecule);
      if (!mol?.atoms) return resolve({ ok: false, error: "native analysis returned no molecule (atoms missing)" });
      const rings = mol.rings ?? [];
      resolve({ ok: true, engine: "native (chemistry pipeline molparse)", smiles, formula: mol.formula, molecular_weight: mol.molecular_weight, exact_mass: mol.exact_mass, num_atoms: mol.atoms.length, num_heavy_atoms: mol.atoms.filter((a) => a.element !== "H").length, atoms: mol.atoms, bonds: mol.bonds ?? [], rings, ring_count: rings.length, num_aromatic_rings: rings.filter((x) => x.is_aromatic).length, functional_groups: mol.functional_groups ?? [], notes: mol.notes ?? j.result?.notes ?? [],
        not_native_yet: ["conjugation-aware hybridization (amide N / enol O)", "full SMARTS query syntax (patterns in SMILES syntax are native since 2026-11-26)", "MACCS keys (need SMARTS)", "ring-closure / \\ stereo marks (other cis/trans and tetrahedral stereo are native)"] });
    });
    child.stdin.end(JSON.stringify({ action: { type: "AnalyzeMolecule", molecule: { SMILES: smiles }, compute_properties: true, find_functional_groups: true, generate_3d: false } }));
  });
}

import { guardOk } from "../shared/guard.mjs";
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return; // loopback guard (tools/shared/guard.mjs)
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) {
    reply(res, 404, { error: "POST /call only" });
    return;
  }
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", async () => {
    let tool = "";
    let input = {};
    try {
      const body = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
      tool = String(body?.tool ?? "");
      input = body?.input ?? {};
    } catch {
      reply(res, 400, { success: false, error: "invalid JSON body" });
      return;
    }
    try {
      if (tool === "chem_lookup") {
        const q = String(input.name_or_cid_or_smiles ?? "").trim();
        if (!q) throw new Error("name_or_cid_or_smiles is required");
        const data = await pubchemLookup(q);
        reply(res, 200, { success: true, output: data });
      } else if (tool === "chem_analyze") {
        const smiles = String(input.smiles ?? "").trim();
        if (!smiles) throw new Error("smiles is required");
        const out = await runNativeAnalyze(smiles);
        reply(res, 200, out.ok ? { success: true, output: { ...out, graph: chemGraph(out, smiles) } } : { success: false, error: out.error });
      } else {
        reply(res, 200, { success: false, error: `unknown chemistry tool '${tool}' (chem_lookup, chem_analyze)` });
      }
    } catch (e) {
      reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) });
    }
  });
});

server.on("error", (err) => {
  if (err.code === "EADDRINUSE") { console.error(`[chemistry-mcp] :${PORT} in use — skipping`); return; }
  console.error("[chemistry-mcp] server error:", err);
});

server.listen(PORT, "127.0.0.1", () => {
  console.error(`[chemistry-mcp] /call on 127.0.0.1:${PORT} — chem_lookup (real PubChem PUG REST), chem_analyze (native chemistry pipeline — RDKit removed)`);
});
