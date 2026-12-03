// C3 — Code edge renderer.
//
// Real (construction-verified) CodeEdgeType variants, per the only
// `CodeGraphEdge` construction sites in assets/pipelines/modalities/code/main.rs
// (2660/2696 Contains, 2716 Extends, 2727 Implements, 2748 Calls, 2785 Imports):
// Contains, Imports, Extends, Implements, Calls. Extends/Implements/Calls are
// same-file resolution only (bare identifiers matched against this file's own
// class/function names) — nothing here implies cross-file resolution.
//
// UPDATED 2026-12-01: construction sites now exist for Exports (file → exported symbol), TypeOf (variable → type), DependsOn (file → external import: package,
// `dependency_kind`, `imported_items`), References (function → class / type named in a parameter / return type, `role`; external type nodes resolved cross-file),
// Tests (test function → the function it calls), FlowsTo (2026-12-03: name-level data flow inside a function). They are REAL. Still schema-only (no construction in the pipeline; the judged `JudgeRelations` results live in the
// semantic sidecar, not in the graph): RelatesTo, SimilarTo, AlternativeTo, Refactors — classified by declared semantics, isReal=false, "not real" style.
// Unknown strings get the same treatment.
import type { EdgeClass } from "../graphViewTypes";
import type { EdgeVisual, ModalityEdgeRenderer } from "./types";

const REAL_EDGE_CLASS: Record<string, EdgeClass> = {
  Contains: "structural",
  Imports: "dependency",
  Extends: "dependency",
  Implements: "dependency",
  Calls: "dependency",
  Exports: "structural",
  TypeOf: "dependency",
  DependsOn: "dependency",
  References: "dependency",
  Tests: "semantic",
  FlowsTo: "semantic",
};

// Declared-only variants, grouped as the CodeEdgeType enum comments group them.
const SCHEMA_ONLY_EDGE_CLASS: Record<string, EdgeClass> = {
  RelatesTo: "semantic",
  SimilarTo: "semantic",
  AlternativeTo: "semantic",
  Refactors: "semantic",
};

const REAL_VISUAL: Record<string, EdgeVisual> = {
  Contains: { stroke: "#3d4c63", strokeWidth: 1 },
  Imports: { stroke: "#4fd1c5", strokeWidth: 1.4, arrow: true },
  Extends: { stroke: "#c792ea", strokeWidth: 2, arrow: true },
  Implements: { stroke: "#f78fb3", strokeWidth: 1.8, arrow: true },
  Calls: { stroke: "#ff8a65", strokeWidth: 1.4, strokeDasharray: "6 3", arrow: true },
  Exports: { stroke: "#7fdbca", strokeWidth: 1.2, arrow: true },
  TypeOf: { stroke: "#82aaff", strokeWidth: 1.2, strokeDasharray: "2 2", arrow: true },
  DependsOn: { stroke: "#ffcb6b", strokeWidth: 1.6, strokeDasharray: "8 2", arrow: true },
  References: { stroke: "#89ddff", strokeWidth: 1.2, strokeDasharray: "4 2", arrow: true },
  Tests: { stroke: "#c3e88d", strokeWidth: 1.4, strokeDasharray: "1 3", arrow: true },
  // a data flow between a function's parameters / variables / return: thin pink, long-short dashes
  FlowsTo: { stroke: "#f07fb0", strokeWidth: 1.1, strokeDasharray: "10 2 2 2", arrow: true },
};

const NOT_REAL_VISUAL: EdgeVisual = {
  stroke: "#7a8699",
  strokeWidth: 1,
  strokeDasharray: "1.5 3",
  opacity: 0.4,
};

export const codeEdgeRenderer: ModalityEdgeRenderer = {
  modality: "code",
  classify: (raw) => {
    const real = REAL_EDGE_CLASS[raw.edge_type];
    if (real) return { edgeClass: real, isReal: true };
    return { edgeClass: SCHEMA_ONLY_EDGE_CLASS[raw.edge_type] ?? "semantic", isReal: false };
  },
  visual: (edge) => (edge.isReal ? REAL_VISUAL[edge.edgeType] ?? NOT_REAL_VISUAL : NOT_REAL_VISUAL),
};
