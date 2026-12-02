// Image edge renderer.
//
// Real (construction-verified) ImageEdgeType variants, per the only
// `ImageGraphEdge` construction sites in assets/pipelines/modalities/image/
// main.rs (`build_image_graph`, ~1405-1649): Contains (every Object/Region/
// Text/Face/Color node gets one from the root Image node), and the pairwise
// spatial set computed between Object nodes only — Overlaps (bounding-box
// intersection, weight = real IoU), else exactly one of LeftOf/RightOf/
// Above/Below (nearest-axis relative position, weight fixed at 1.0). This is
// also what YOLO detection expands (`yolo_graph`, tools/visual-mcp) — a real
// detected-object pair's bounding boxes feed this exact same spatial logic,
// e.g. the verified `person Above person` / `Overlaps` edges on container
// 40277.
//
// UPDATED 2026-12-01 (relationship audit: image emits Above, AdjacentTo, Below, ContainedBy, Contains, LeftOf, Overlaps, PartOf, RelatesTo, RightOf): ContainedBy,
// AdjacentTo, PartOf and RelatesTo are now constructed → REAL. Still no construction site (isReal=false, classified by declared semantics): SimilarTo, DescribedBy,
// Describes, ImplementedBy, Represents.
import type { EdgeClass } from "../graphViewTypes";
import type { EdgeVisual, ModalityEdgeRenderer } from "./types";

const REAL_EDGE_CLASS: Record<string, EdgeClass> = {
  Contains: "structural",
  Overlaps: "semantic",
  LeftOf: "semantic",
  RightOf: "semantic",
  Above: "semantic",
  Below: "semantic",
  ContainedBy: "structural",
  AdjacentTo: "semantic",
  RelatesTo: "semantic",
  PartOf: "structural",
};

const SCHEMA_ONLY_EDGE_CLASS: Record<string, EdgeClass> = {
  SimilarTo: "semantic",
  DescribedBy: "cross-modal",
  Describes: "cross-modal",
  ImplementedBy: "cross-modal",
  Represents: "cross-modal",
};

const REAL_VISUAL: Record<string, EdgeVisual> = {
  Contains: { stroke: "#3d4c63", strokeWidth: 1 },
  Overlaps: { stroke: "#e585d8", strokeWidth: 1.8 },
  LeftOf: { stroke: "#e5a5d8", strokeWidth: 1, strokeDasharray: "4 2", arrow: true },
  RightOf: { stroke: "#e5a5d8", strokeWidth: 1, strokeDasharray: "4 2", arrow: true },
  Above: { stroke: "#e5a5d8", strokeWidth: 1, strokeDasharray: "4 2", arrow: true },
  Below: { stroke: "#e5a5d8", strokeWidth: 1, strokeDasharray: "4 2", arrow: true },
  ContainedBy: { stroke: "#3d4c63", strokeWidth: 1, strokeDasharray: "2 2", arrow: true },
  AdjacentTo: { stroke: "#e5c0e0", strokeWidth: 1.2, strokeDasharray: "1 3" },
  PartOf: { stroke: "#9a6aa0", strokeWidth: 1.2, arrow: true },
  RelatesTo: { stroke: "#c9a0c4", strokeWidth: 1, strokeDasharray: "6 3" },
};

const NOT_REAL_VISUAL: EdgeVisual = {
  stroke: "#7a8699",
  strokeWidth: 1,
  strokeDasharray: "1.5 3",
  opacity: 0.4,
};

export const imageEdgeRenderer: ModalityEdgeRenderer = {
  modality: "image",
  classify: (raw) => {
    const real = REAL_EDGE_CLASS[raw.edge_type];
    if (real) return { edgeClass: real, isReal: true };
    return { edgeClass: SCHEMA_ONLY_EDGE_CLASS[raw.edge_type] ?? "semantic", isReal: false };
  },
  visual: (edge) => (edge.isReal ? REAL_VISUAL[edge.edgeType] ?? NOT_REAL_VISUAL : NOT_REAL_VISUAL),
};
