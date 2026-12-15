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
  c.onWalkSignal((f) => {
    if (f.action === "span_out") {
      set({ ...feed, spanOuts: [...feed.spanOuts, f].slice(-40), received: { ...feed.received, span_out: feed.received.span_out + 1 } });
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

export function useWalkFeed(): WalkFeed {
  useEffect(() => {
    wire();
  }, []);
  return useSyncExternalStore(subscribe, () => feed, () => EMPTY);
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
