/**
 * Dispatch layer — the ONLY thing GraphView.tsx / graphViewData.ts call.
 * Per-modality logic lives in the six renderer files; forks never edit this.
 */
import type { GraphViewEdge, GraphViewNode, Modality, RawGraphEdge, RawGraphNode } from "../graphViewTypes";
import type {
  EdgeClassification,
  EdgeVisual,
  ModalityEdgeRenderer,
  ModalityNodeRenderer,
  NodeClassification,
  NodeVisual,
} from "./types";
import { MODALITY_COLOR, defaultEdgeClassification, defaultEdgeVisual, defaultNodeClassification, defaultNodeVisual } from "./defaults";
import emittedEdgeTypes from "./emittedEdgeTypes.json";
import { codeNodeRenderer } from "./codeNodes";
import { codeEdgeRenderer } from "./codeEdges";
import { mathNodeRenderer } from "./mathNodes";
import { mathEdgeRenderer } from "./mathEdges";
import { textNodeRenderer } from "./textNodes";
import { textEdgeRenderer } from "./textEdges";
import { imageNodeRenderer } from "./imageNodes";
import { imageEdgeRenderer } from "./imageEdges";
import { overlayForEdge, overlayForNode } from "./overlays";

// Only 4 modalities have a dedicated, hand-written renderer. The other 23
// (graphViewTypes.ts, added 2026-10-07) fall through to the generic default
// below — real data, generic presentation, never a crash. A dedicated
// renderer file is still the right place to add real per-modality logic
// later; this is not a substitute for that, only the safe absence of it.
const NODE_RENDERERS: Partial<Record<Modality, ModalityNodeRenderer>> = {
  code: codeNodeRenderer,
  math: mathNodeRenderer,
  text: textNodeRenderer,
  image: imageNodeRenderer,
};
const EDGE_RENDERERS: Partial<Record<Modality, ModalityEdgeRenderer>> = {
  code: codeEdgeRenderer,
  math: mathEdgeRenderer,
  text: textEdgeRenderer,
  image: imageEdgeRenderer,
};

// GENERIC EDGE RENDERER (2026-12-01): a modality without a dedicated renderer used to draw EVERY edge as real (Contains = structural, the rest semantic). It now reads
// `emittedEdgeTypes.json` (generated from the pipelines by tools/relationship_audit/gen_ui_emitted_edges.py — types some code path constructs, plus the derived-by-rule ones):
// a type in that list is real; a declared-but-never-constructed or unknown type is drawn as "not real" (dashed, dimmed). Contains stays structural. Each real type gets its
// own dash pattern + the modality hue (position in the sorted list), so types stay distinguishable without colour.
type EmittedTypes = { emitted: string[]; never_emitted: string[]; nodes_emitted?: string[]; nodes_never_emitted?: string[] };
const EMITTED: Record<string, EmittedTypes> = emittedEdgeTypes as Record<string, EmittedTypes>;
const DASHES: (string | undefined)[] = [undefined, "6 3", "2 2", "8 2 2 2", "1 3", "4 2", "10 3", "3 1 1 1"];
function genericEdgeRenderer(modality: Modality): ModalityEdgeRenderer | null {
  const info = EMITTED[modality];
  if (!info) return null;
  const real = new Set(info.emitted);
  return {
    modality,
    classify: (raw) => ({ edgeClass: raw.edge_type === "Contains" ? "structural" : "semantic", isReal: real.has(raw.edge_type) }),
    visual: (edge) => {
      if (!edge.isReal) return { stroke: "#7a8699", strokeWidth: 1, strokeDasharray: "1.5 3", opacity: 0.4 };
      if (edge.edgeType === "Contains") return { stroke: "#3d4c63", strokeWidth: 1 };
      const i = info.emitted.indexOf(edge.edgeType);
      return { stroke: MODALITY_COLOR[modality], strokeWidth: 1.4, strokeDasharray: DASHES[(i < 0 ? 0 : i) % DASHES.length], arrow: true };
    },
  };
}
// GENERIC NODE REALITY (2026-12-03): the same file lists which node types some code path of the pipeline constructs. A node of a declared-but-never-constructed or unknown type
// keeps the generic circle but is drawn dashed and dimmed; a modality without a node list is left as before.
function genericNodeIsReal(modality: Modality, nodeType: string): boolean {
  const made = EMITTED[modality]?.nodes_emitted;
  return !made || made.length === 0 || made.includes(nodeType);
}
function edgeRendererFor(modality: Modality): ModalityEdgeRenderer | undefined {
  return EDGE_RENDERERS[modality] ?? genericEdgeRenderer(modality) ?? undefined;
}

export function classifyNode(modality: Modality, raw: RawGraphNode): NodeClassification {
  return NODE_RENDERERS[modality]?.classify(raw) ?? { ...defaultNodeClassification(), isReal: genericNodeIsReal(modality, raw.node_type) };
}
export function classifyEdge(modality: Modality, raw: RawGraphEdge): EdgeClassification {
  return edgeRendererFor(modality)?.classify(raw) ?? defaultEdgeClassification(raw);
}
const HUB_FALLBACK: NodeVisual = { shape: "square", radius: 9, fill: "#9aa5b5", opacity: 0.6, strokeDasharray: "3 2" };

export function nodeVisual(node: GraphViewNode): NodeVisual {
  if (node.hub || node.modality === "container") {
    return overlayForNode(node)?.nodeVisual(node) ?? HUB_FALLBACK;
  }
  const dedicated = NODE_RENDERERS[node.modality]?.visual(node);
  if (dedicated) return dedicated;
  const base = defaultNodeVisual(node.modality);
  return genericNodeIsReal(node.modality, node.nodeType) ? base : { ...base, strokeDasharray: "3 2", stroke: "#7a8699", strokeWidth: 1, opacity: 0.5 };
}
/** Container-level edges (raw is a ContainerRelation) are drawn by the
 * overlay that owns their edgeClass (C8-C10); in-graph edges by the
 * per-modality renderer. */
export function edgeVisual(edge: GraphViewEdge, modality: Modality | "container" | null): EdgeVisual {
  const overlay = overlayForEdge(edge);
  if (overlay) return overlay.edgeVisual(edge);
  if (!modality || modality === "container") return defaultEdgeVisual();
  return edgeRendererFor(modality)?.visual(edge) ?? defaultEdgeVisual();
}
export { defaultEdgeClassification };
export { modalityFromObjectStorePath } from "./defaults";
