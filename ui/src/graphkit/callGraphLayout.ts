/**
 * GraphKit — call-graph scene layout + run lighting (pure functions: no React, no three.js, no fetching).
 *
 * The system's own call graphs (GET /callgraph/system: walk, loops, routes) become a region of the SAME 3D engine world:
 *   - each graph is a plane of columns (walk: stage → function → call site; loops: loop → call site; routes: route → guardrail),
 *     the planes stacked in depth; the barycentre ordering is the one the published explorer uses, so crossings stay low;
 *   - each MODALITY gets a SITE: a pad on a ring below the planes holding that modality's pipelines (from the host's pipeline registry),
 *     plus one pad for the general/consciousness pipelines, so a model call made by any pipeline lights a real node on a real pad.
 * Deterministic (same input → same scene). Nothing is invented: every node is a node of the generated call graph asset or an entry of the
 * host's own pipeline registry; every "lit" state below is derived from real run events (GET /callgraph/events) — a node that did not run is
 * simply not lit, and absence is not a verdict.
 */
import { MODALITY_COLOR } from "../graphRenderers/defaults";
import type { Modality } from "../graphViewTypes";
import type { CallGraphDoc, CallGraphNode, CallGraphRunEvent, PipelineRegistryEntry } from "../ozoneClient";

export type CGShape = "box" | "octa" | "sphere" | "ico";

export interface CGNode {
  index: number;
  /** `${graphKey}:${node.id}` — unique across graphs. */
  key: string;
  graphKey: string;
  kind: string;
  label: string;
  /** Position in the call-graph region's LOCAL space (the renderer places the region beside the project world). */
  pos: [number, number, number];
  radius: number;
  shape: CGShape;
  color: string;
  node: CallGraphNode;
  /** Sites only: the modality a pipeline node belongs to ("general" for core/general/consciousness pipelines). */
  modality: string | null;
  pipelineId: number | null;
}

export interface CGEdge {
  a: number;
  b: number;
  kind: string;
  via?: string[];
}

export interface CGPad {
  key: string;
  modality: string;
  label: string;
  center: [number, number, number];
  radius: number;
  color: string;
  /** Number of pipeline nodes on the pad. */
  count: number;
}

export interface CGScene {
  nodes: CGNode[];
  edges: CGEdge[];
  byKey: Map<string, number>;
  /** out[i] / inn[i] = edge indices leaving / entering node i */
  out: number[][];
  inn: number[][];
  pads: CGPad[];
  planes: { key: string; title: string; origin: [number, number, number]; width: number; height: number; nodes: number }[];
  center: [number, number, number];
  radius: number;
}

export const KIND_LABEL: Record<string, string> = {
  stage: "Stage",
  fn: "Function",
  call_site: "Model call",
  vote_site: "Vote call",
  loop: "Loop",
  route: "Route",
  guardrail: "Guardrail",
  pipeline: "Pipeline",
};

export const KIND_COLOR: Record<string, string> = {
  stage: "#6aa8d8",
  fn: "#4ec9a8",
  call_site: "#e0a15c",
  vote_site: "#d97ab8",
  loop: "#7f9cf5",
  route: "#8da2fb",
  guardrail: "#d9c35a",
  pipeline: "#8b949e",
};

const KIND_SHAPE: Record<string, CGShape> = {
  stage: "box",
  fn: "sphere",
  call_site: "octa",
  vote_site: "octa",
  loop: "box",
  route: "box",
  guardrail: "ico",
  pipeline: "sphere",
};

const COLS: Record<string, string[][]> = {
  walk: [["stage"], ["fn"], ["call_site", "vote_site"]],
  loops: [["loop"], ["call_site"]],
  routes: [["route"], ["guardrail"]],
};

const COL_GAP = 24;
const ROW_STEP = 2.4;
const PLANE_GAP = 34;

/** registry folder name → the graph modality key used everywhere else in the UI (anything not listed keeps its folder name, honestly). */
const FOLDER_MODALITY: Record<string, Modality> = {
  text: "text", code: "code", image: "image", audio: "audio", video: "video", math: "math", chemistry: "chemistry", dna: "dna",
  eeg: "eeg", "3d_engine": "3D", sound_reconstruction: "sound", biology: "biology", proteomics: "proteomics", haptic: "haptic",
  thermal: "thermal", depth_sensing: "depth", imu: "IMU", geospatial: "geospatial", electromagnetic: "electromagnetic", bci: "BCI",
  parametric_cad: "CAD", kinematics: "kinematics", control_systems: "control", network_topology: "network", radar: "radar",
  sonar: "sonar", hyperspectral: "hyperspectral",
};

export function modalityOfPipeline(e: Pick<PipelineRegistryEntry, "category" | "folder_name">): string {
  if (e.category !== "modalities") return "general";
  return FOLDER_MODALITY[e.folder_name] ?? e.folder_name;
}

function colorOfModality(m: string): string {
  return (MODALITY_COLOR as Record<string, string>)[m] ?? "#8b949e";
}

export function computeCallGraphScene(graphs: CallGraphDoc[], registry: PipelineRegistryEntry[]): CGScene {
  const nodes: CGNode[] = [];
  const edges: CGEdge[] = [];
  const byKey = new Map<string, number>();
  const planes: CGScene["planes"] = [];

  // ── graph planes ──
  graphs.forEach((g, gi) => {
    const spec = COLS[g.key] ?? [[...new Set(g.nodes.map((n) => n.kind))]];
    const cols: CallGraphNode[][] = spec.map(() => []);
    for (const n of g.nodes) {
      const c = spec.findIndex((s) => s.includes(n.kind));
      cols[c < 0 ? 0 : c].push(n);
    }
    cols[0].sort((a, b) => (a.order ?? 1e9) - (b.order ?? 1e9) || a.label.localeCompare(b.label, undefined, { numeric: true }));
    const rowOf = new Map<string, number>();
    cols[0].forEach((n, r) => rowOf.set(n.id, r));
    for (let c = 1; c < cols.length; c++) {
      const bary = new Map<string, number>();
      for (const n of cols[c]) {
        const nb = g.edges
          .filter((e) => (e.to === n.id && rowOf.has(e.from)) || (e.from === n.id && rowOf.has(e.to)))
          .map((e) => rowOf.get(e.from === n.id ? e.to : e.from) as number);
        bary.set(n.id, nb.length ? nb.reduce((a, b) => a + b, 0) / nb.length : 1e9);
      }
      cols[c].sort((a, b) => (bary.get(a.id) as number) - (bary.get(b.id) as number) || a.label.localeCompare(b.label));
      cols[c].forEach((n, r) => rowOf.set(n.id, r));
    }
    const rows = Math.max(1, ...cols.map((c) => c.length));
    const z = -gi * PLANE_GAP;
    const height = rows * ROW_STEP;
    const width = (cols.length - 1) * COL_GAP;
    planes.push({ key: g.key, title: g.title, origin: [0, 0, z], width, height, nodes: g.nodes.length });
    cols.forEach((col, c) => {
      col.forEach((n, r) => {
        const index = nodes.length;
        const key = `${g.key}:${n.id}`;
        byKey.set(key, index);
        nodes.push({
          index, key, graphKey: g.key, kind: n.kind, label: n.label,
          pos: [c * COL_GAP, height / 2 - r * ROW_STEP, z],
          radius: n.kind === "stage" || n.kind === "loop" || n.kind === "route" ? 0.95 : 0.8,
          shape: KIND_SHAPE[n.kind] ?? "sphere",
          color: KIND_COLOR[n.kind] ?? "#8b949e",
          node: n, modality: null, pipelineId: null,
        });
      });
    });
    for (const e of g.edges) {
      const a = byKey.get(`${g.key}:${e.from}`);
      const b = byKey.get(`${g.key}:${e.to}`);
      if (a !== undefined && b !== undefined) edges.push({ a, b, kind: e.kind, via: e.via });
    }
  });

  // ── modality sites: one pad per modality on a ring below the planes ──
  const byModality = new Map<string, PipelineRegistryEntry[]>();
  for (const e of registry) {
    const m = modalityOfPipeline(e);
    if (!byModality.has(m)) byModality.set(m, []);
    byModality.get(m)!.push(e);
  }
  const mods = [...byModality.keys()].sort((a, b) => (a === "general" ? 1 : b === "general" ? -1 : a.localeCompare(b)));
  const maxRows = Math.max(1, ...planes.map((p) => p.height / ROW_STEP));
  const ringR = Math.max(22, (mods.length * 15) / (2 * Math.PI));
  const widest = Math.max(COL_GAP, ...planes.map((p) => p.width));
  const ringCenter: [number, number, number] = [widest / 2, -(maxRows * ROW_STEP) / 2 - 26, -((graphs.length - 1) * PLANE_GAP) / 2];
  const pads: CGPad[] = [];
  mods.forEach((m, mi) => {
    const ang = (mi / Math.max(1, mods.length)) * Math.PI * 2;
    const center: [number, number, number] = [ringCenter[0] + Math.cos(ang) * ringR, ringCenter[1], ringCenter[2] + Math.sin(ang) * ringR];
    const list = (byModality.get(m) ?? []).slice().sort((a, b) => a.pipeline_id - b.pipeline_id);
    const color = m === "general" ? "#8b949e" : colorOfModality(m);
    const GOLDEN = Math.PI * (3 - Math.sqrt(5));
    list.forEach((p, k) => {
      const r = list.length === 1 ? 0 : 1.7 + 0.95 * Math.sqrt(k);
      const t = k * GOLDEN;
      const index = nodes.length;
      const key = `sites:pipeline:${p.pipeline_id}`;
      byKey.set(key, index);
      nodes.push({
        index, key, graphKey: "sites", kind: "pipeline", label: p.name,
        pos: [center[0] + Math.cos(t) * r, center[1] + 0.9, center[2] + Math.sin(t) * r],
        radius: 0.7, shape: "sphere", color,
        node: { id: `pipeline:${p.pipeline_id}`, kind: "pipeline", label: p.name, detail: p.description, where: `pipeline ${p.pipeline_id} · ${p.folder_name}` },
        modality: m, pipelineId: p.pipeline_id,
      });
    });
    pads.push({ key: `pad:${m}`, modality: m, label: m === "general" ? "general pipelines" : m, center, radius: Math.max(2.6, 1.7 + 0.95 * Math.sqrt(list.length) + 1), color, count: list.length });
  });

  const out: number[][] = nodes.map(() => []);
  const inn: number[][] = nodes.map(() => []);
  edges.forEach((e, i) => {
    out[e.a].push(i);
    inn[e.b].push(i);
  });

  // bounding sphere of the whole region (camera framing)
  let cx = 0, cy = 0, cz = 0;
  for (const n of nodes) { cx += n.pos[0]; cy += n.pos[1]; cz += n.pos[2]; }
  const k = Math.max(1, nodes.length);
  cx /= k; cy /= k; cz /= k;
  let radius = 8;
  for (const n of nodes) radius = Math.max(radius, Math.hypot(n.pos[0] - cx, n.pos[1] - cy, n.pos[2] - cz) + n.radius);
  return { nodes, edges, byKey, out, inn, pads, planes, center: [cx, cy, cz], radius };
}

/** Everything reachable from `start` following edges forward (`down`) or backward (`up`); `start` itself excluded. */
export function reachable(scene: CGScene, start: number, dir: "down" | "up"): Set<number> {
  const seen = new Set<number>([start]);
  const q = [start];
  while (q.length) {
    const x = q.shift() as number;
    for (const ei of dir === "down" ? scene.out[x] : scene.inn[x]) {
      const t = dir === "down" ? scene.edges[ei].b : scene.edges[ei].a;
      if (!seen.has(t)) {
        seen.add(t);
        q.push(t);
      }
    }
  }
  seen.delete(start);
  return seen;
}

// ───────────────────────────── lighting from real run events ─────────────────────────────

export interface CGLit {
  /** per node: number of finished calls / stage events attributed to it (0 = nothing observed; NOT a verdict) */
  runs: Float64Array;
  failed: Float64Array;
  /** per node: number of calls IN FLIGHT right now (a start marker with no finished row yet; interrupted ones excluded) */
  running: Float64Array;
  /** per node: ts_ms of its newest attributed event (0 = none) */
  lastTs: Float64Array;
  /** stage events that no stage node of the walk graph matches by name — reported, never dropped */
  unmappedStages: string[];
  /** finished calls with no call-site label whose pipeline is on no pad (reported, never dropped) */
  unmappedCalls: number;
}

const norm = (s: string): string => s.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");

/** Does an event's human stage name ("Jurisdiction Gate") name this graph stage (`stage_jurisdiction_gate`)? Name-based, like the extractor. */
export function stageMatches(stageName: string, label: string): boolean {
  const a = norm(stageName);
  const b = norm(label).replace(/^stage_/, "");
  return a.length > 0 && (a === b || a === norm(label));
}

export function computeLit(scene: CGScene, events: CallGraphRunEvent[]): CGLit {
  const n = scene.nodes.length;
  const runs = new Float64Array(n);
  const failed = new Float64Array(n);
  const running = new Float64Array(n);
  const lastTs = new Float64Array(n);
  const unmappedStages: string[] = [];
  let unmappedCalls = 0;
  const bump = (i: number, ts: number, bad: boolean) => {
    runs[i] += 1;
    if (bad) failed[i] += 1;
    if (ts > lastTs[i]) lastTs[i] = ts;
  };
  const stageNodes = scene.nodes.filter((x) => x.kind === "stage");
  const siteByLabel = new Map<string, number>();
  for (const x of scene.nodes) if (x.kind === "call_site" || x.kind === "vote_site") siteByLabel.set(x.label, x.index);
  const padNode = new Map<number, number>();
  for (const x of scene.nodes) if (x.pipelineId !== null) padNode.set(x.pipelineId, x.index);

  // A running marker is replaced by its finished call (same span_id): only unfinished, non-interrupted starts count as in flight.
  const finishedSpans = new Set<string>();
  for (const ev of events) if (ev.kind === "call" && ev.span_id) finishedSpans.add(ev.span_id);

  for (const ev of events) {
    if (ev.kind === "call_running") {
      if (!ev.running || ev.interrupted || (ev.span_id && finishedSpans.has(ev.span_id))) continue;
      const si = ev.call_site && siteByLabel.has(ev.call_site) ? (siteByLabel.get(ev.call_site) as number) : null;
      const pi = ev.pipeline_id !== null && padNode.has(ev.pipeline_id) ? (padNode.get(ev.pipeline_id) as number) : null;
      if (si !== null) running[si] += 1;
      if (pi !== null) running[pi] += 1;
      continue;
    }
    if (ev.kind === "stage") {
      const hit = stageNodes.find((s) => ev.stage_name !== null && stageMatches(ev.stage_name, s.label));
      if (hit) bump(hit.index, ev.ts_ms, ev.success === false);
      else if (ev.stage_name && !unmappedStages.includes(ev.stage_name)) unmappedStages.push(ev.stage_name);
    } else {
      const bad = ev.success === false;
      let attributed = false;
      if (ev.call_site && siteByLabel.has(ev.call_site)) {
        bump(siteByLabel.get(ev.call_site) as number, ev.ts_ms, bad);
        attributed = true;
      }
      if (ev.pipeline_id !== null && padNode.has(ev.pipeline_id)) {
        bump(padNode.get(ev.pipeline_id) as number, ev.ts_ms, bad);
        attributed = true;
      }
      if (!attributed) unmappedCalls += 1;
    }
  }
  // Derived upward (a function ran if one of its call sites ran; a stage if one of its functions did; a loop if one of its sites did).
  const pushUp = (kinds: string[]) => {
    for (const e of scene.edges) {
      if (!kinds.includes(e.kind)) continue;
      const from = e.a, to = e.b;
      if (runs[to] > 0) {
        runs[from] = Math.max(runs[from], 1);
        failed[from] = Math.max(failed[from], failed[to] > 0 ? 1 : 0);
        if (lastTs[to] > lastTs[from]) lastTs[from] = lastTs[to];
      }
    }
  };
  pushUp(["calls_model", "calls_vote"]); // function / loop ← its call sites
  pushUp(["reaches"]); // stage ← the functions it reaches
  // In-flight is derived upward the same way (a function is running while one of its call sites is; a stage while one of its functions is).
  const pushUpRunning = (kinds: string[]) => {
    for (const e of scene.edges) if (kinds.includes(e.kind) && running[e.b] > 0) running[e.a] = Math.max(running[e.a], 1);
  };
  pushUpRunning(["calls_model", "calls_vote"]);
  pushUpRunning(["reaches"]);
  return { runs, failed, running, lastTs, unmappedStages, unmappedCalls };
}

/** The traversal of a run through the call-graph scene: the nodes its events attribute to, in time order, consecutive repeats collapsed. */
export function traversalPath(scene: CGScene, events: CallGraphRunEvent[]): number[] {
  const stageNodes = scene.nodes.filter((x) => x.kind === "stage");
  const siteByLabel = new Map<string, number>();
  for (const x of scene.nodes) if (x.kind === "call_site" || x.kind === "vote_site") siteByLabel.set(x.label, x.index);
  const padNode = new Map<number, number>();
  for (const x of scene.nodes) if (x.pipelineId !== null) padNode.set(x.pipelineId, x.index);
  const path: number[] = [];
  const push = (i: number | undefined) => {
    if (i !== undefined && path[path.length - 1] !== i) path.push(i);
  };
  for (const ev of [...events].sort((a, b) => a.ts_ms - b.ts_ms)) {
    if (ev.kind === "call_running") continue; // the finished call of the same span carries the traversal
    if (ev.kind === "stage") {
      push(stageNodes.find((s) => ev.stage_name !== null && stageMatches(ev.stage_name, s.label))?.index);
    } else {
      push(ev.call_site ? siteByLabel.get(ev.call_site) : undefined);
      push(ev.pipeline_id !== null ? padNode.get(ev.pipeline_id) : undefined);
    }
  }
  return path;
}
