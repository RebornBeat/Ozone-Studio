/**
 * ONE honest live feed for the walk animations (2026-12-15, EDITED, not compiled).
 *
 * Everything the animations show comes through this hook, from real frames on the host's `/ws` only:
 *   orchestration_stage · pipeline_progress · span_out (E1) · run_state (E3) · amt_growth (E5)
 * Nothing is invented: a count is the number of frames that really arrived, an absent field stays absent, and when the socket is not open the feed
 * says so (`socket`) and keeps the LAST real state frozen — it never loops an idle animation to look alive. A host that does not emit a signal
 * (older build) simply leaves that part of the feed empty, and the panels name it ("no live span-out feed").
 *
 * One subscription for the whole app view (a module-level store), so several panels share it and none starts its own socket or timer.
 */
import { useEffect, useSyncExternalStore } from "react";
import {
  AmtGrowthFrame,
  getGraphEventClient,
  GraphSocketState,
  OrchestrationStageFrame,
  PipelineLocationFrame,
  PipelineProgressFrame,
  RunStateFrame,
  SpanOutFrame,
} from "../graphEventClient";

export interface StepLight {
  taskId: number;
  stepIndex: number;
  pipeline: string;
  status: PipelineProgressFrame["status"];
}

export interface WalkFeed {
  socket: GraphSocketState;
  /** stage frames of the walk in view (reset when a new walk begins) */
  stages: OrchestrationStageFrame[];
  spanOuts: SpanOutFrame[];
  runStates: Record<number, RunStateFrame>;
  amtGrowth: AmtGrowthFrame[];
  steps: StepLight[];
  /** the latest file/object each running pipeline execution reported touching (E7), newest last */
  locations: PipelineLocationFrame[];
  /** which project/workspace a task belongs to, learned ONLY from frames that state both (span_out carries task_id + project_id + workspace_id) */
  taskScope: Record<number, { projectId: number | null; workspaceId: number | null }>;
  /** frames really received, by kind, since this page loaded — the "is this feed live" evidence */
  received: { stage: number; span_out: number; run_state: number; amt_growth: number; step: number };
}

const EMPTY: WalkFeed = {
  socket: "closed",
  stages: [],
  spanOuts: [],
  runStates: {},
  amtGrowth: [],
  steps: [],
  locations: [],
  taskScope: {},
  received: { stage: 0, span_out: 0, run_state: 0, amt_growth: 0, step: 0 },
};

let feed: WalkFeed = EMPTY;
const listeners = new Set<() => void>();
let wired = false;
let lastTrace: string | null | undefined;

function set(next: WalkFeed) {
  feed = next;
  for (const l of listeners) l();
}

function wire() {
  if (wired) return;
  wired = true;
  const c = getGraphEventClient();
  c.onStatusChange((s) => set({ ...feed, socket: s.state }));
  c.onOrchestrationStage((f) => {
    // a new walk begins when the trace changes (host with E2), else when stage 0/1 arrives again
    const newWalk =
      (f.trace_id != null && lastTrace != null && f.trace_id !== lastTrace) ||
      (f.trace_id == null && (f.stage === 0 || f.stage === 1) && feed.stages.some((s) => s.stage > f.stage));
    lastTrace = f.trace_id ?? lastTrace;
    set({
      ...feed,
      stages: [...(newWalk ? [] : feed.stages), f].slice(-120),
      spanOuts: newWalk ? [] : feed.spanOuts,
      received: { ...feed.received, stage: feed.received.stage + 1 },
    });
  });
  c.onPipelineProgress((f) => {
    if (f.task_id == null || f.step_index == null) return;
    const rest = feed.steps.filter((s) => !(s.taskId === f.task_id && s.stepIndex === f.step_index));
    set({
      ...feed,
      steps: [...rest, { taskId: f.task_id, stepIndex: f.step_index, pipeline: f.pipeline_name, status: f.status }].slice(-200),
      received: { ...feed.received, step: feed.received.step + 1 },
    });
  });
  c.onPipelineLocation((f) => {
    const rest = feed.locations.filter((l) => l.execution_id !== f.execution_id);
    set({ ...feed, locations: [...rest, f].slice(-20) });
  });
  c.onWalkSignal((f) => {
    if (f.action === "span_out") {
      const ts = f.task_id != null && (f.project_id != null || f.workspace_id != null)
        ? { ...feed.taskScope, [f.task_id]: { projectId: f.project_id ?? null, workspaceId: f.workspace_id ?? null } }
        : feed.taskScope;
      set({ ...feed, taskScope: ts, spanOuts: [...feed.spanOuts, f].slice(-40), received: { ...feed.received, span_out: feed.received.span_out + 1 } });
    } else if (f.action === "run_state") {
      set({ ...feed, runStates: { ...feed.runStates, [f.task_id]: f }, received: { ...feed.received, run_state: feed.received.run_state + 1 } });
    } else if (f.action === "amt_growth") {
      set({ ...feed, amtGrowth: [...feed.amtGrowth, f].slice(-60), received: { ...feed.received, amt_growth: feed.received.amt_growth + 1 } });
    }
  });
  c.connect();
}

function subscribe(l: () => void) {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
}

/** The project/workspace a panel is scoped to. Stage and span_out frames carry project_id/workspace_id and are filtered by it; step and run_state
 * frames are filtered by a task scope learned from span_out frames, and shown when the task's scope was never stated; amt_growth and location frames
 * carry no project id and are shown for every project (the panels say so). null/undefined = global view. */
export interface WalkScope {
  projectId?: number | null;
  workspaceId?: number | null;
}

function inScope(p: number | null | undefined, w: number | null | undefined, scope?: WalkScope): boolean {
  if (!scope || (scope.projectId == null && scope.workspaceId == null)) return true;
  // a frame from the global chat (both null) is visible everywhere, same rule as graphEventVisibleTo's global scope
  if (p == null && w == null) return true;
  return (scope.projectId != null && p === scope.projectId) || (scope.workspaceId != null && w === scope.workspaceId);
}

const scoped = new WeakMap<WalkFeed, Map<string, WalkFeed>>();

export function useWalkFeed(scope?: WalkScope): WalkFeed {
  useEffect(() => {
    wire();
  }, []);
  const snap = useSyncExternalStore(subscribe, () => feed, () => EMPTY);
  if (!scope || (scope.projectId == null && scope.workspaceId == null)) return snap;
  // memoised per (snapshot, scope) so the returned object is stable between renders
  const key = `${scope.projectId ?? ""}:${scope.workspaceId ?? ""}`;
  let m = scoped.get(snap);
  if (!m) scoped.set(snap, (m = new Map()));
  let out = m.get(key);
  if (!out) {
    out = {
      ...snap,
      stages: snap.stages.filter((s) => inScope(s.project_id, s.workspace_id, scope)),
      spanOuts: snap.spanOuts.filter((s) => inScope(s.project_id, s.workspace_id, scope)),
      // a task whose scope was learned is filtered by it; a task whose scope was never stated stays visible (stated in the panel)
      steps: snap.steps.filter((s) => { const t = snap.taskScope[s.taskId]; return !t || inScope(t.projectId, t.workspaceId, scope); }),
      runStates: Object.fromEntries(Object.entries(snap.runStates).filter(([id]) => { const t = snap.taskScope[Number(id)]; return !t || inScope(t.projectId, t.workspaceId, scope); })),
    };
    m.set(key, out);
  }
  return out;
}

/** true when the OS asks for reduced motion — the panels then show the final state at once (no travelling pulses) */
export function usePrefersReducedMotion(): boolean {
  const q = typeof window !== "undefined" && window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;
  return useSyncExternalStore(
    (l) => {
      q?.addEventListener("change", l);
      return () => q?.removeEventListener("change", l);
    },
    () => !!q?.matches,
    () => false,
  );
}
