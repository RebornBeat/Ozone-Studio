// Graph writer — the shared way a tool turns a modality's RAW (or near-raw) data, traversed in chunks, into a real GRAPH the host fans out (operator doctrine 2026-11-18: every
// modality becomes nodes + typed relationships; flat summaries are not capture). It writes exactly what the pipelines write (src/orchestrator/graph_fanout.rs, span_out.rs):
//   <data_dir>/graphs/<modality>_<id>.json   { graph_id, modality, kind, subject, nodes:[{node_id,node_type,name,label,content,properties}], edges:[{edge_id,from_node,to_node,edge_type,weight,properties}], analysis:{entry_points,…} }
//   a `ModalityGraph` container (under /SharedContext) whose storage.object_store_path points at that file, with keywords + readable topics, so keyword search AND span-out reach it;
//   edges to the subject's own `File: …` container (References / ReferencedBy) and to other graphs of the same subject (RelatedTo, both ways).
// Edge types SHOULD be names the fan-out classifier already knows (Contains, PartOf, Precedes, Follows, AdjacentTo, ConnectedTo, DetectedAt, Mentions, Defines, BondedTo, CorrelatesWith …)
// so they land in the right class (Structure / Order / Spatial / Flow / Similarity); measured values go in `properties`; weight 1.0 means "present" (no invented scores).
import fs from "node:fs";
import path from "node:path";
import { internalTokenValue } from "./guard.mjs";
import { zq, getContainer, addEdges, edge } from "./study_record.mjs";

const HOST = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), "..", "..");
const MODALITY = { image: "Image", audio: "Audio", text: "Text", video: "Video", code: "Code" };
const MAX_NODES = 50000, MAX_EDGES = 200000;

export function dataDir() {
  if (process.env.OZONE_ZSEI_DATA_DIR) return process.env.OZONE_ZSEI_DATA_DIR;
  return [path.join(ROOT, "zsei_data"), path.join(ROOT, "target", "release", "zsei_data")].find((c) => fs.existsSync(c)) ?? path.join(ROOT, "zsei_data");
}

/** Validate + normalise a graph: unique ids, every edge endpoint exists, `name` set (the fan-out reads `name`), weights 1.0. Throws on structural errors. */
export function normaliseGraph({ nodes, edges }) {
  if (!Array.isArray(nodes) || !nodes.length) throw new Error("graph has no nodes");
  // (2026-11-27: the per-file node / edge limits no longer REJECT a graph — recordGraph SHARDS a larger one; see recordSharded)
  const ids = new Set();
  const ns = nodes.map((n, i) => {
    const node_id = Number(n.node_id ?? i + 1);
    if (ids.has(node_id)) throw new Error(`duplicate node_id ${node_id}`);
    ids.add(node_id);
    const name = String(n.name ?? n.label ?? `${n.node_type ?? "Node"}#${node_id}`);
    return { node_id, node_type: String(n.node_type ?? "Node"), name, label: name, content: String(n.content ?? ""), properties: n.properties ?? {}, ...(n.bounding_box ? { bounding_box: n.bounding_box } : {}) };
  });
  const es = (edges ?? []).map((e, i) => {
    const f = Number(e.from_node), t = Number(e.to_node);
    if (!ids.has(f) || !ids.has(t)) throw new Error(`edge ${i + 1} (${e.edge_type}) points at a missing node (${f} -> ${t})`);
    return { edge_id: Number(e.edge_id ?? i + 1), from_node: f, to_node: t, edge_type: String(e.edge_type ?? "RelatedTo"), weight: 1.0, properties: e.properties ?? {} };
  });
  return { nodes: ns, edges: es };
}

function containerBody(name, modality, parentId, keywords, topics) {
  const now = Math.floor(Date.now() / 1000);
  return {
    global_state: { container_id: 0, child_count: 0, version: 1, parent_id: parentId, child_ids: [] },
    local_state: {
      metadata: { container_type: "ModalityGraph", modality, created_at: now, updated_at: now, provenance: "graph_record", permissions: 0, owner_id: 0, name, materialized_path: null },
      context: { categories: [], methodologies: [], keywords, topics, relationships: [], learned_associations: [], embedding: null },
      storage: { db_shard_id: null, vector_index_ref: null, object_store_path: null, compression_type: "None" },
      hints: { access_frequency: 0, hotness_score: 0.0, last_accessed: now, centroid: null, ml_prediction_weight: 0.0 },
      integrity: { content_hash: new Array(32).fill(0), semantic_fingerprint: [], last_verified: 0, integrity_score: 1.0, version_history: [] },
      file_context: null, code_context: null, text_context: null, external_ref: null,
    },
  };
}

/**
 * @param {{modality:string, kind:string, subject:string, nodes:object[], edges:object[], entry_points?:number[], summary?:string[], analysis?:object, parent_id?:number, link_study_id?:number|null}} g
 * @returns {{id:number|null, file?:string, nodes?:number, edges?:number, linked?:object, reason?:string}}
 */
export async function recordGraph(g) {
  try {
    const { nodes, edges } = normaliseGraph(g);
    if (nodes.length > MAX_NODES || edges.length > MAX_EDGES) return await recordSharded(g, nodes, edges);
    const subject = String(g.subject ?? "").split("/").pop().slice(0, 120) || "unnamed";
    const name = `Graph[${g.kind}]: ${subject}`;
    const types = [...new Set(nodes.map((n) => n.node_type))];
    // 2026-11-27: keywords from EVERY node (was the first 400 nodes, cut to 80 keywords: later nodes were unreachable by keyword search); the
    // host's keyword gate (shape rules on write) still applies
    const words = new Set([g.kind, subject.toLowerCase(), ...subject.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 2), g.modality, "graph", ...types.map((t) => t.toLowerCase()), ...nodes.flatMap((n) => n.name.toLowerCase().split(/[^a-z0-9.\-]+/).filter((w) => w.length > 3))]);
    const keywords = [...words];
    const topics = [...(g.summary ?? []).map((x) => String(x).slice(0, 300)).slice(0, 10), `graph:${g.kind}`, `subject:${subject}`, `modality:${g.modality}`, `nodes:${nodes.length}`, `edges:${edges.length}`, `node_types:${types.join(",").slice(0, 300)}`];
    const parent = g.parent_id ?? 8;
    const created = await zq({ CreateContainer: { parent_id: parent, container: containerBody(name, MODALITY[g.modality] ?? "Structured", parent, keywords, topics) } });
    const id = created?.result?.ContainerID ?? null;
    if (!id) return { id: null, reason: created?.error ?? "CreateContainer returned no ContainerID" };
    const rel = `graphs/${g.modality}_${id}.json`;
    const abs = path.join(dataDir(), rel);
    fs.mkdirSync(path.dirname(abs), { recursive: true });
    // entry points: explicit when the extractor gave them, else the ROOTS of the structure edges — a node is NOT a root when something Contains it (inbound Contains) or when it is the
    // child of a PartOf edge (PartOf points child -> parent; found 2026-11-18 when every peptide of a protein graph was reported as an entry)
    const entry = g.entry_points ?? (() => { const inb = new Set([...edges.filter((e) => e.edge_type === "Contains").map((e) => e.to_node), ...edges.filter((e) => e.edge_type === "PartOf").map((e) => e.from_node)]); return nodes.filter((n) => !inb.has(n.node_id)).map((n) => n.node_id).slice(0, 8); })();
    fs.writeFileSync(abs, JSON.stringify({ graph_id: id, modality: g.modality, kind: g.kind, subject, nodes, edges, analysis: { entry_points: entry, subject, kind: g.kind, ...(g.analysis ?? {}) } }));
    const upd = await zq({ UpdateContainer: { container_id: id, updates: { storage: { db_shard_id: null, vector_index_ref: null, object_store_path: rel, compression_type: "None" } } } });
    const linked = { subject_files: [], sibling_graphs: [], study: null };
    // subject's own File container + other graphs of the same subject
    const found = await zq({ SearchContainersByKeywords: { keywords: [subject.toLowerCase()] } });
    for (const cid of found?.result?.Containers ?? []) {
      if (cid === id) continue;
      const c = await getContainer(cid);
      const nm = c?.local_state?.metadata?.name ?? "";
      if (nm.startsWith("File: ") && nm.toLowerCase().endsWith(subject.toLowerCase())) {
        if (await addEdges(id, [edge(cid, "References")])) { await addEdges(cid, [edge(id, "ReferencedBy")]); linked.subject_files.push(cid); }
      } else if (nm.startsWith("Graph[") && (c?.local_state?.context?.topics ?? []).includes(`subject:${subject}`)) {
        if (await addEdges(id, [edge(cid, "RelatedTo")])) { await addEdges(cid, [edge(id, "RelatedTo")]); linked.sibling_graphs.push(cid); }
      }
    }
    if (g.link_study_id) { // the study container that summarised the same data
      if (await addEdges(g.link_study_id, [edge(id, "References")])) { await addEdges(id, [edge(g.link_study_id, "ReferencedBy")]); linked.study = g.link_study_id; }
    }
    return { id, file: rel, nodes: nodes.length, edges: edges.length, linked, persisted_pointer: upd?.success === true };
  } catch (e) {
    return { id: null, reason: String(e?.message ?? e).slice(0, 240) };
  }
}

export async function deleteGraph(id) {
  const c = await getContainer(id);
  const rel = c?.local_state?.storage?.object_store_path;
  await zq({ DeleteContainer: { container_id: id } });
  if (rel) { try { fs.unlinkSync(path.join(dataDir(), rel)); } catch { /* gone */ } }
}


/** SHARDED RECORDING (2026-11-27; capless: a graph over the per-file limits used to FAIL to record). Nodes are ordered breadth-first from the
 *  entry points (any edge direction, so related nodes stay together; unreached nodes follow in their order) and packed GREEDILY into shards
 *  that stay within MAX_NODES nodes AND MAX_EDGES internal edges. Each shard is recorded as its own graph container (a child of one parent
 *  container); the parent's graph file lists the shards and holds EVERY cross-shard edge as {from_shard, from_node, to_shard, to_node,
 *  edge_type, properties} — nothing is dropped. Span-out reaches the shards through the parent's structural children; graph_index reads each
 *  shard file. Returns the parent id plus the shard ids. */
async function recordSharded(g, nodes, edges) {
  const adj = new Map(nodes.map((n) => [n.node_id, []]));
  for (const e of edges) { adj.get(e.from_node).push(e.to_node); adj.get(e.to_node).push(e.from_node); }
  const order = [], seen = new Set();
  const starts = [...(g.entry_points ?? []).map(Number).filter((x) => adj.has(x)), ...nodes.map((n) => n.node_id)];
  for (const s0 of starts) {
    if (seen.has(s0)) continue; seen.add(s0); const q = [s0];
    for (let qi = 0; qi < q.length; qi++) { const u = q[qi]; order.push(u); for (const v of adj.get(u)) if (!seen.has(v)) { seen.add(v); q.push(v); } }
  }
  const shardOf = new Map(); const shards = []; let cur = [], curEdges = 0;
  for (const u of order) {
    const internal = adj.get(u).filter((v) => shardOf.get(v) === shards.length).length;   // edges to nodes already in the current shard
    if (cur.length && (cur.length + 1 > MAX_NODES || curEdges + internal > MAX_EDGES)) { shards.push(cur); cur = []; curEdges = 0; }
    shardOf.set(u, shards.length); cur.push(u); curEdges += adj.get(u).filter((v) => shardOf.get(v) === shards.length && v !== u).length;
  }
  if (cur.length) shards.push(cur);
  const byId = new Map(nodes.map((n) => [n.node_id, n]));
  const subject = String(g.subject ?? "").split("/").pop().slice(0, 120) || "unnamed";
  const parent = await recordGraph({ ...g, subject: `${subject} (sharded: ${shards.length} parts)`, nodes: [{ node_id: 1, node_type: "ShardedGraph", name: `${g.kind}: ${subject}`,
    content: `${nodes.length} nodes / ${edges.length} edges in ${shards.length} shards`, properties: { nodes: nodes.length, edges: edges.length, shards: shards.length } }], edges: [], entry_points: [1] });
  if (!parent.id) return { id: null, reason: `sharded parent not recorded: ${parent.reason}` };
  const shardIds = [], cross = [];
  for (let k = 0; k < shards.length; k++) {
    const set = new Set(shards[k]);
    const sub = { ...g, subject: `${subject} [shard ${k + 1}/${shards.length}]`, parent_id: parent.id, nodes: shards[k].map((id) => byId.get(id)),
      edges: edges.filter((e) => set.has(e.from_node) && set.has(e.to_node)), entry_points: (g.entry_points ?? []).map(Number).filter((x) => set.has(x)) };
    const r = await recordGraph(sub);
    if (!r.id) return { id: parent.id, reason: `shard ${k + 1} not recorded: ${r.reason}`, shards: shardIds };
    shardIds.push(r.id);
  }
  for (const e of edges) { const a = shardOf.get(e.from_node), b = shardOf.get(e.to_node); if (a !== b) cross.push({ from_shard: shardIds[a], from_node: e.from_node, to_shard: shardIds[b], to_node: e.to_node, edge_type: e.edge_type, properties: e.properties }); }
  // shards that share at least one cross-shard edge are linked at CONTAINER level (both ways), so span-out — which walks container
  // relationships — crosses from one shard to its neighbours; the node-level edges themselves are in the parent's file
  const pairs = new Set(cross.map((c) => `${c.from_shard}|${c.to_shard}`));
  const done = new Set();
  for (const pr of pairs) { const [a, b] = pr.split("|").map(Number); const k = a < b ? `${a}|${b}` : `${b}|${a}`; if (a !== b && !done.has(k)) { done.add(k); await addEdges(a, [edge(b, "RelatedTo")]); await addEdges(b, [edge(a, "RelatedTo")]); } }
  const abs = path.join(dataDir(), parent.file);
  const pj = JSON.parse(fs.readFileSync(abs, "utf8")); pj.analysis = { ...(pj.analysis ?? {}), shards: shardIds, cross_shard_edges: cross, sharding: "breadth-first from entry points; greedy packing within the per-file node / edge limits" };
  fs.writeFileSync(abs, JSON.stringify(pj));
  return { id: parent.id, file: parent.file, sharded: true, shards: shardIds, cross_shard_edges: cross.length, nodes: nodes.length, edges: edges.length };
}
