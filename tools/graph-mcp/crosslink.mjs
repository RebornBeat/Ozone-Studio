// graph_crosslink {a, b, types?}: CROSS-MODALITY links between two recorded graphs (queue "Cross-links": CAD <-> mesh <-> PCB). Written 2026-11-22, NOT yet run.
// Reads both ModalityGraph containers' graph files, matches nodes by a NORMALISED HANDLE (lowercase alphanumerics of the name, plus a "reference" / "value" / "label" property when present;
// e.g. a PCB Component "U1" or mounting-hole part "mh1" with a CAD solid labelled "U1"/"MH1", or a mesh object named like a CAD feature). A match is a present edge; a pair with no match
// has none — there is no score. Exact-handle matching only (no fuzzy guessing); handles shorter than 2 characters and generic words are skipped and counted in `skipped`.
// Records one small "CrossLink" graph (Link nodes with the two node ids + types) and RelatedTo edges between the two graph containers (discovered_via ToolOutput).
import fs from "node:fs";
import path from "node:path";
import { getContainer, addEdges, edge } from "../shared/study_record.mjs";
import { recordGraph, dataDir } from "../shared/graph_record.mjs";
import { internalTokenValue } from "../shared/guard.mjs";

const GENERIC = new Set(["body", "part", "mesh", "object", "node", "group", "default", "none", "board", "sketch", "cube", "plane", "origin", "scene", "root"]);
// K17 CROSS (EDITED 2026-11-25, not run): TYPED cross-modal relationships. When an exact-handle (or Lexeme-hub) link joins two graphs of these modalities, the Link carries the
// declared relationship type of the modality that owns it (direction from → to), and the two graph containers get one container edge of that type. No rule = plain Link.
// ExportsToMJCF additionally requires the kinematics graph's subject to be an MJCF file (.xml / .mjcf); ThermalBridgeTo is NOT here (it needs zone adjacency in the thermal graph).
const TYPED = [
  { a: ["image", "video", "chemistry", "dna"], b: ["text", "document"], type: "DescribedBy", from: "a" },
  { a: ["video"], b: ["audio", "speech", "music"], type: "SynchronizedWith", from: "a" },
  // 2026-12-03: audio and EEG graphs are described by text through the same exact-handle link as image / video (the reserved reasons claimed this rule; it did not exist)
  { a: ["audio", "speech", "music", "eeg"], b: ["text", "document"], type: "DescribedBy", from: "a" },
  { a: ["geospatial"], b: ["text", "document"], type: "GeocodedFrom", from: "a" },
  { a: ["sonar", "radar"], b: ["image"], type: "FormsImageOf", from: "a" },
  { a: ["sonar"], b: ["geospatial"], type: "GeoreferencedAt", from: "a" },
  { a: ["3D", "3d", "mesh"], b: ["audio", "speech", "music"], type: "SoundDescribes", from: "b" },
  { a: ["3D", "3d", "mesh"], b: ["hyperspectral"], type: "MaterialFrom126", from: "a" },
  { a: ["3D", "3d", "mesh"], b: ["kinematics"], type: "ExportsToMJCF", from: "a", when: (A, B) => /\.(xml|mjcf)$/i.test(String(B.subject ?? "")) },
];
function typedRule(A, B) {
  for (const r of TYPED) {
    if (r.a.includes(A.modality) && r.b.includes(B.modality) && (!r.when || r.when(A, B))) return { type: r.type, swap: r.from === "b" };
    if (r.a.includes(B.modality) && r.b.includes(A.modality) && (!r.when || r.when(B, A))) return { type: r.type, swap: r.from === "a" };
  }
  return null;
}

// JUDGE (2026-12-15, EDITED not run): an exact-handle match only NOMINATES. The host's yes/no strength-N vote (POST /judge/yes_no) sees BOTH nodes' real content (type, name, properties, the
// handle that nominated them) and decides: YES keeps the link, NO records it as `rejected_by_judge` (kept in the output, no edge), and when no judgment could be obtained (no token, host down,
// every vote failed) the link stays NOMINATED and is marked judged:false — never silently accepted as confirmed, never dropped. Site: identity_equivalence for a shared identifier handle,
// relationship_judgement when a typed rule names the relationship. The tools-are-guests doctrine: a tool's output nominates, the judge decides.
const brief = (n, g) => JSON.stringify({ graph_kind: g.kind, graph_subject: g.subject, modality: g.modality, node_type: n.node_type, name: n.name, content: String(n.content ?? "").slice(0, 400), properties: Object.fromEntries(Object.entries(n.properties ?? {}).filter(([, v]) => ["string", "number", "boolean"].includes(typeof v)).slice(0, 20)) });
async function judgeLink(site, question, context) {
  const tok = internalTokenValue(); if (!tok) return { judged: false, why: "no internal token available" };
  const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
  try {
    const res = await fetch(`${host}/judge/yes_no`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify({ site, question, context }) });
    const j = await res.json().catch(() => ({}));
    if (!j.success) return { judged: false, why: j.error ?? `host answered ${res.status}` };
    return { judged: true, yes: j.answer === "YES" };
  } catch (e) { return { judged: false, why: String(e.message ?? e) }; }
}
const norm = (s) => String(s ?? "").toLowerCase().replace(/[^a-z0-9]+/g, "");
async function loadGraph(id) {
  const c = await getContainer(id);
  const rel = c?.local_state?.storage?.object_store_path;
  if (!rel) throw new Error(`container ${id} has no graph file (is it a ModalityGraph?)`);
  return { c, g: JSON.parse(fs.readFileSync(path.join(dataDir(), rel), "utf8")) };
}
function handles(g, types) {
  const m = new Map(); let skipped = 0;
  for (const n of g.nodes) {
    if (types && !types.includes(n.node_type)) continue;
    const hs = new Set([norm(n.name), norm(n.properties?.reference), norm(n.properties?.label), norm(n.properties?.value), norm(n.properties?.accession), norm(n.properties?.gene), norm(n.properties?.identifier), norm(n.properties?.inchikey), norm(n.properties?.cid),
      // 2026-12-16 (call site 169, step A): more STATED identifiers a file can carry: a UniProt / PDB / Ensembl id, the file's own content hash (the same file in two modalities), and a gene symbol
      norm(n.properties?.uniprot), norm(n.properties?.pdb_id), norm(n.properties?.ensembl_id), norm(n.properties?.symbol), norm(n.properties?.sha256), norm(n.properties?.content_hash), norm(n.properties?.file_hash)].filter(Boolean));
    // an ORF's translation equal to a protein sequence (exact residue-for-residue equality of two STATED sequences, 20 residues or more so a short motif never links two records by chance)
    for (const k of ["translation", "protein_sequence", "sequence"]) { const q = norm(n.properties?.[k]); if (q.length >= 20) hs.add(`seq:${q}`); }
    // J14 (EDITED 2026-11-25, uncompiled/untested): the LEXEME HUB join — two nodes that reference the SAME Lexeme container (property `lexeme_container`, written by speech_links / eeg_trials) are linked even when their names differ (e.g. an EEG Trial's LexemeRef "pat" and an audio Word "Pat"). Exact container id, no fuzziness.
    if (n.properties?.lexeme_container != null) { const h = `lex:${n.properties.lexeme_container}`; (m.get(h) ?? m.set(h, []).get(h)).push(n); }
    for (const h of hs) { if (h.length < 2 || GENERIC.has(h) || /^\d+$/.test(h)) { skipped++; continue; } (m.get(h) ?? m.set(h, []).get(h)).push(n); }
  }
  return { m, skipped };
}
export async function crosslink(input) {
  const a = Number(input.a), b = Number(input.b);
  if (!Number.isFinite(a) || !Number.isFinite(b) || a === b) throw new Error("`a` and `b` must be two different graph container ids");
  const [A, B] = [await loadGraph(a), await loadGraph(b)];
  const types = Array.isArray(input.types) ? input.types.map(String) : null;
  const ha = handles(A.g, types), hb = handles(B.g, types);
  const nodes = [{ node_type: "CrossLink", name: `${A.g.kind} <-> ${B.g.kind}`, content: `links between graph ${a} (${A.g.subject}) and graph ${b} (${B.g.subject})`, properties: { graph_a: a, graph_b: b, modality_a: A.g.modality, modality_b: B.g.modality } }];
  const edges = []; const rule = typedRule(A.g, B.g);
  const rejected = [], unjudged = []; let yes = 0;
  const judge = input.judge !== false;   // default ON; `judge:false` records the nominations unjudged (marked), for an offline run
  for (const [h, na] of ha.m) {
    const nb = hb.m.get(h); if (!nb) continue;
    for (const x of na) for (const y of nb) {
      let verdict = { judged: false, why: "judge switched off by the caller" };
      if (judge) {
        const site = rule ? "relationship_judgement" : "identity_equivalence";
        const question = rule ? `Does the relationship ${rule.type} hold between record A (graph ${A.g.kind}) and record B (graph ${B.g.kind})? The pair was nominated because both carry the exact handle "${h}".` : `Do record A and record B name the SAME real-world thing? They were nominated because both carry the exact handle "${h}"; a shared name alone is not proof.`;
        verdict = await judgeLink(site, question, `A: ${brief(x, A.g)}\nB: ${brief(y, B.g)}`);
      }
      if (verdict.judged && !verdict.yes) { rejected.push({ handle: h, a: `${x.node_type} ${x.name}`, b: `${y.node_type} ${y.name}` }); continue; }   // NO: no edge; reported, not hidden
      if (verdict.judged) yes++; else unjudged.push({ handle: h, why: verdict.why });
      const id = nodes.push({ node_type: "Link", name: h, content: `${A.g.kind}:${x.node_type} "${x.name}" = ${B.g.kind}:${y.node_type} "${y.name}"`, properties: { handle: h, a_node: x.node_id, a_type: x.node_type, a_name: x.name, b_node: y.node_id, b_type: y.node_type, b_name: y.name, judged: verdict.judged, ...(rule ? { relationship: rule.type, relationship_from: rule.swap ? "b" : "a" } : {}) } });
      edges.push({ from_node: 1, to_node: id, edge_type: "Contains" });
    }
  }
  const links = nodes.length - 1;
  // the TYPED container edge needs at least one link the judge CONFIRMED; nominated-only links give the plain RelatedTo edge
  const typed = rule && yes > 0 ? rule.type : null;
  const out = { typed_relationship: typed, graph_a: { id: a, kind: A.g.kind, subject: A.g.subject, handles: ha.m.size }, graph_b: { id: b, kind: B.g.kind, subject: B.g.subject, handles: hb.m.size }, links, judged_yes: yes, rejected_by_judge: rejected, nominated_unjudged: unjudged.length, unjudged_reasons: [...new Set(unjudged.map((u) => u.why))], skipped_handles: ha.skipped + hb.skipped,
    not_computed: ["geometric correspondence (a shared name is not proof the shapes match; compare bbox/volume with mesh_study/cad_study)", "fuzzy / translated names", "positional alignment between CAD and PCB coordinate frames", "STEP C (resolving a CrossModalRef placeholder node inside a recorded graph to its target) is NOT done: the Link nodes of the CrossLink graph carry both node ids and both containers get the typed edge, but the recorded graph files themselves are not rewritten", "time-based nominators (a video frame at a timestamp = an image keyframe; sensor coordinates and time inside a region) need each modality's own stated time / position properties and are NOT built here"] };
  if (input.record !== false) {
    const rec = await recordGraph({ modality: "crosslink", kind: "crosslink", subject: `${A.g.subject}+${B.g.subject}`, nodes, edges, summary: [`CrossLink ${A.g.kind}(${a}) <-> ${B.g.kind}(${b}): ${links} exact-handle links.`] });
    out.recorded_container_id = rec.id;
    if (rec.id) { await addEdges(a, [edge(b, "RelatedTo")]); await addEdges(b, [edge(a, "RelatedTo")]); await addEdges(rec.id, [edge(a, "References"), edge(b, "References")]);
      if (typed) { const [f, t] = rule.swap ? [b, a] : [a, b]; await addEdges(f, [edge(t, typed)]); } }
  }
  return out;
}
