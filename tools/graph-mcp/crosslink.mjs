// graph_crosslink {a, b, types?}: CROSS-MODALITY links between two recorded graphs (queue "Cross-links": CAD <-> mesh <-> PCB). Written 2026-11-22, NOT yet run.
// Reads both ModalityGraph containers' graph files, matches nodes by a NORMALISED HANDLE (lowercase alphanumerics of the name, plus a "reference" / "value" / "label" property when present;
// e.g. a PCB Component "U1" or mounting-hole part "mh1" with a CAD solid labelled "U1"/"MH1", or a mesh object named like a CAD feature). A match is a present edge; a pair with no match
// has none — there is no score. Exact-handle matching only (no fuzzy guessing); handles shorter than 2 characters and generic words are skipped and counted in `skipped`.
// Records one small "CrossLink" graph (Link nodes with the two node ids + types) and RelatedTo edges between the two graph containers (discovered_via ToolOutput).
import fs from "node:fs";
import path from "node:path";
import { getContainer, addEdges, edge } from "../shared/study_record.mjs";
import { recordGraph, dataDir } from "../shared/graph_record.mjs";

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
    const hs = new Set([norm(n.name), norm(n.properties?.reference), norm(n.properties?.label), norm(n.properties?.value)].filter(Boolean));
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
  for (const [h, na] of ha.m) {
    const nb = hb.m.get(h); if (!nb) continue;
    for (const x of na) for (const y of nb) {
      const id = nodes.push({ node_type: "Link", name: h, content: `${A.g.kind}:${x.node_type} "${x.name}" = ${B.g.kind}:${y.node_type} "${y.name}"`, properties: { handle: h, a_node: x.node_id, a_type: x.node_type, a_name: x.name, b_node: y.node_id, b_type: y.node_type, b_name: y.name, ...(rule ? { relationship: rule.type, relationship_from: rule.swap ? "b" : "a" } : {}) } });
      edges.push({ from_node: 1, to_node: id, edge_type: "Contains" });
    }
  }
  const links = nodes.length - 1;
  const typed = rule && links > 0 ? rule.type : null;
  const out = { typed_relationship: typed, graph_a: { id: a, kind: A.g.kind, subject: A.g.subject, handles: ha.m.size }, graph_b: { id: b, kind: B.g.kind, subject: B.g.subject, handles: hb.m.size }, links, skipped_handles: ha.skipped + hb.skipped,
    not_computed: ["geometric correspondence (a shared name is not proof the shapes match; compare bbox/volume with mesh_study/cad_study)", "fuzzy / translated names", "positional alignment between CAD and PCB coordinate frames"] };
  if (input.record !== false) {
    const rec = await recordGraph({ modality: "crosslink", kind: "crosslink", subject: `${A.g.subject}+${B.g.subject}`, nodes, edges, summary: [`CrossLink ${A.g.kind}(${a}) <-> ${B.g.kind}(${b}): ${links} exact-handle links.`] });
    out.recorded_container_id = rec.id;
    if (rec.id) { await addEdges(a, [edge(b, "RelatedTo")]); await addEdges(b, [edge(a, "RelatedTo")]); await addEdges(rec.id, [edge(a, "References"), edge(b, "References")]);
      if (typed) { const [f, t] = rule.swap ? [b, a] : [a, b]; await addEdges(f, [edge(t, typed)]); } }
  }
  return out;
}
