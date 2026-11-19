// Study outputs -> the graph (operator 2026-11-18: search/span-out must reach what the modalities and tools measure). One shared helper for visual-mcp (art_study), cad-mcp
// (cad_study, mesh_study) and ee-mcp (ee_*): every study becomes a `Derived` container under /SharedContext (parent 8) with
//   name      "Study[<kind>]: <subject>"          (subject = file BASENAME only — no directory paths in the graph)
//   topics    readable sentences (what was measured, in words) + `study:<kind>`, `subject:<name>`, `modality:<m>`, and one `metrics:{…}` line (compact JSON, <= 2000 chars)
//   keywords  kind / subject / modality / the words of the summary (lower-case, <= 40)
// so `search_ranked` (graph search with keyword on top) and span-out reach it like any other container. Recording is ON by default and can be disabled per call (`record:false`).
// Returns the container id or null (a failed record never fails the study; the reason is returned).
import { internalTokenValue } from "./guard.mjs";

const HOST = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
const SHARED_CONTEXT_ROOT_ID = 8;
const MODALITY = { image: "Image", audio: "Audio", text: "Text", "3d": "Structured", cad: "Structured", electronics: "Structured" };
const seen = new Set();

function container(name, modality, topics, keywords) {
  const now = Math.floor(Date.now() / 1000);
  return {
    global_state: { container_id: 0, child_count: 0, version: 1, parent_id: SHARED_CONTEXT_ROOT_ID, child_ids: [] },
    local_state: {
      metadata: { container_type: "Derived", modality, created_at: now, updated_at: now, provenance: "study", permissions: 0, owner_id: 0, name, materialized_path: null },
      context: { categories: [], methodologies: [], keywords, topics, relationships: [], learned_associations: [], embedding: null },
      storage: { db_shard_id: null, vector_index_ref: null, object_store_path: null, compression_type: "None" },
      hints: { access_frequency: 0, hotness_score: 0.0, last_accessed: now, centroid: null, ml_prediction_weight: 0.0 },
      integrity: { content_hash: new Array(32).fill(0), semantic_fingerprint: [], last_verified: 0, integrity_score: 1.0, version_history: [] },
      file_context: null, code_context: null, text_context: null, external_ref: null,
    },
  };
}


async function zq(query) {
  const tok = internalTokenValue();
  const res = await fetch(`${HOST}/zsei/query`, { method: "POST", headers: { "content-type": "application/json", ...(tok ? { "x-oz-internal": tok } : {}) }, body: JSON.stringify({ query, session_token: "" }), signal: AbortSignal.timeout(15000) });
  return res.json().catch(() => ({}));
}
async function getContainer(id) { const j = await zq({ GetContainer: { container_id: id } }); return j?.result?.Container ?? null; }
/** append edges to a container's context.relationships (existing edges kept; duplicates skipped) */
async function addEdges(id, edges) {
  const c = await getContainer(id);
  const ctx = c?.local_state?.context;
  if (!ctx || !Array.isArray(ctx.relationships)) return false;
  const have = new Set(ctx.relationships.map((r) => `${r.target_id}|${r.relation_type}`));
  const fresh = edges.filter((e) => !have.has(`${e.target_id}|${e.relation_type}`));
  if (!fresh.length) return true;
  ctx.relationships.push(...fresh);
  const j = await zq({ UpdateContainer: { container_id: id, updates: { context: ctx } } });
  return j?.success === true;
}
export { zq, getContainer, addEdges };
const edge = (target, kind) => ({ target_id: target, relation_type: kind, discovered_via: "ToolOutput", graph_hops: null });

/** Link a freshly recorded study to (1) the subject's own FileReference container, when the file is already in the graph ("File: <path>" ending in the basename), and
 *  (2) earlier studies of the same subject. Edges: study -References-> file, file -ReferencedBy-> study, study <-RelatedTo-> sibling study. Returns what was linked. */
async function linkStudy(id, subject) {
  const linked = { subject_files: [], sibling_studies: [] };
  const base = subject.toLowerCase();
  const found = await zq({ SearchContainersByKeywords: { keywords: [base], limit: 40 } });
  for (const cid of found?.result?.Containers ?? []) {
    if (cid === id) continue;
    const c = await getContainer(cid);
    const name = c?.local_state?.metadata?.name ?? "";
    if (name.startsWith("File: ") && name.toLowerCase().endsWith(base)) {
      if (await addEdges(id, [edge(cid, "References")])) { await addEdges(cid, [edge(id, "ReferencedBy")]); linked.subject_files.push(cid); }
    } else if (name.startsWith("Study[") && (c?.local_state?.context?.topics ?? []).includes(`subject:${subject}`)) {
      if (await addEdges(id, [edge(cid, "RelatedTo")])) { await addEdges(cid, [edge(id, "RelatedTo")]); linked.sibling_studies.push(cid); }
    }
  }
  return linked;
}

/** @param {{modality:string, kind:string, subject:string, summary:string[], metrics?:object}} s */
export async function recordStudy(s) {
  try {
    const subject = String(s.subject ?? "").split("/").pop().slice(0, 120) || "unnamed";
    const name = `Study[${s.kind}]: ${subject}`;
    const metrics = JSON.stringify(s.metrics ?? {});
    const dedupe = `${name}|${metrics.length}|${metrics.slice(0, 200)}`;
    if (seen.has(dedupe)) return { id: null, reason: "identical study already recorded this session" };
    // NOTHING IS CUT (operator doctrine: chunk, never truncate): every summary sentence is kept whole, and the metrics JSON is split into numbered pieces
    // `metrics[i/n]:<piece>` of at most 1800 characters so a large study can be REBUILT from the graph (see readMetrics). Found by the UI-viewers fork: the first version cut
    // sentences at 300 characters, kept 12, and cut the metrics at 2000 characters.
    const sentences = (s.summary ?? []).map((x) => String(x)).filter(Boolean);
    const pieces = metrics.match(/[\s\S]{1,1800}/g) ?? ["{}"];
    const topics = [...sentences, `study:${s.kind}`, `subject:${subject}`, `modality:${s.modality}`, ...pieces.map((p, i) => `metrics[${i + 1}/${pieces.length}]:${p}`)];
    const words = new Set([s.kind, subject.toLowerCase(), ...subject.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 2), s.modality, "study", ...sentences.join(" ").toLowerCase().split(/[^a-z0-9.\-]+/).filter((w) => w.length > 3)]);
    const keywords = [...words].slice(0, 40);
    const tok = internalTokenValue();
    const res = await fetch(`${HOST}/zsei/query`, {
      method: "POST", headers: { "content-type": "application/json", ...(tok ? { "x-oz-internal": tok } : {}) },
      body: JSON.stringify({ query: { CreateContainer: { parent_id: SHARED_CONTEXT_ROOT_ID, container: container(name, MODALITY[s.modality] ?? "External", topics, keywords) } }, session_token: "" }),
      signal: AbortSignal.timeout(15000),
    });
    const j = await res.json().catch(() => ({}));
    const id = j?.result?.ContainerID ?? null;
    if (id) seen.add(dedupe);
    if (!id) return { id: null, reason: j?.error ?? `host answered ${res.status} without a container id` };
    const linked = await linkStudy(id, subject).catch((e) => ({ error: String(e?.message ?? e).slice(0, 120) }));
    return { id, linked };
  } catch (e) {
    return { id: null, reason: String(e?.message ?? e).slice(0, 200) };
  }
}

/** Rebuild a study's metrics object from its container's topics (the numbered `metrics[i/n]:` pieces written by recordStudy). Returns null when pieces are missing. */
export function readMetrics(topics) {
  const parts = new Map(); let total = 0;
  for (const t of topics ?? []) { const m = /^metrics\[(\d+)\/(\d+)\]:([\s\S]*)$/.exec(String(t)); if (m) { parts.set(Number(m[1]), m[3]); total = Number(m[2]); } }
  if (!total || parts.size !== total) return null;
  let text = ""; for (let i = 1; i <= total; i++) text += parts.get(i);
  try { return JSON.parse(text); } catch { return null; }
}

const pct = (x) => `${Math.round(x * 100)}%`;
/** readable summaries (what was measured, in words) */
export const summaries = {
  art(o) {
    const v = o.value, e = o.edges, l = o.lines, t = o.colour_temperature, g = o.light;
    return [
      `Value structure: ${v.key} picture (mean ${v.mean.toFixed(2)}, tonal range ${v.range.toFixed(2)}); notan dark share ${pct(v.notan_dark_share)}.`,
      `Edges: ${pct(e.hard_share)} hard, ${pct(e.medium_share)} medium, ${pct(e.soft_share)} soft; edge density ${pct(e.edge_density)}.`,
      `Lines: ${pct(l.horizontal_share)} horizontal, ${pct(l.vertical_share)} vertical, ${pct(l.diagonal_share)} diagonal.`,
      `Colour temperature: ${t.relationship}.`,
      `Light: ${g.side}${g.from_angle_deg == null ? " (diffuse)" : ""}.`,
    ];
  },
  mesh(o) {
    return [
      `Mesh ${o.name}: ${o.faces} faces (${pct(o.quad_share)} quads, ${pct(o.tri_share)} triangles, ${o.ngon_count} n-gons), ${o.vertices} vertices.`,
      `Topology: ${o.closed ? "watertight" : "open"}, ${o.oriented ? "consistent" : "inconsistent"} winding, ${o.boundary_edges} boundary edges, ${o.nonmanifold_edges} non-manifold edges, pole share ${pct(o.pole_share)}.`,
      `Symmetry x/y/z: ${o.symmetry.map((x) => x.toFixed(2)).join(" / ")}; edge-length variation ${o.edge_length_cv.toFixed(2)}; dimensions ${o.dimensions.map((x) => x.toFixed(2)).join(" x ")}.`,
    ];
  },
  cad(o) {
    const out = [];
    for (const s of o.sketches ?? []) out.push(`Sketch ${s.name}: ${s.fully_constrained ? "fully constrained" : "NOT fully constrained"} (${s.constraints.geometric} geometric, ${s.constraints.dimensional} dimensional constraints).`);
    for (const s of o.solids ?? []) out.push(`Solid ${s.name}: volume ${s.volume} mm3, ${s.faces} faces (${s.face_types.planar} planar, ${s.face_types.cylindrical} cylindrical), ${s.valid ? "valid" : "invalid"}, bbox ${s.bbox.join(" x ")}.`);
    return out;
  },
  pcb(o) {
    const d = o.decoupling_100n;
    return [
      `PCB ${o.file}: ${o.copper_layers} copper layers, ${o.footprints} footprints, ${o.tracks} tracks, ${o.vias} vias; ${o.has_ground_plane ? "has" : "no"} ground plane.`,
      `Corners: ${o.corners.right_angle} right-angle, ${o.corners.forty_five} at 45 degrees. 100 nF decoupling caps: ${d.count} (${d.within_3mm} within 3 mm, ${d.farther_than_10mm} farther than 10 mm).`,
    ];
  },
  rules(kind, o) {
    return [`${kind}: ${o.violations} violations${o.unconnected_items != null ? `, ${o.unconnected_items} unconnected items` : ""}.`, ...Object.entries(o.by_type ?? {}).slice(0, 6).map(([k, n]) => `${n} x ${k}`)];
  },
};

export { edge };
