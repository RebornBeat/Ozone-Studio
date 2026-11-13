/**
 * engineNav — the ONE shared selection between the Meta pane and the engine view (operator 2026-11-13: "a run selected in either is selected in
 * both"; the Meta pane stays visible beside the engine, never replaced).
 *
 * Module-level store (same useSyncExternalStore pattern as enginesPanelTab.ts / filesPanelTab.ts), so the Meta pane (MetaPortion,
 * TranscriptEntryMeta) and the engine (graphkit/GraphNativeWorkspace, TaskSelector) read and write the same state without a shared parent:
 *   selection   which run(s) the engine watches: "global" (every live run), one run (trace id) or one task (resolved to its run once the
 *               host has recorded the run's first stage event — a just-started prompt has no trace row yet and is shown as waiting);
 *   callLayer   the call-graph layer (the system's walk / loops / routes + modality sites) is on;
 *   loopFilter  one background loop viewed alone on the loops plane (e.g. "i_loop"), or null;
 *   focus       a camera request ("region" or "loops") the workspace consumes once per key.
 * Persistence is a per-viewer convenience only (localStorage, wrapped); the app works without it.
 */
import { useSyncExternalStore } from "react";
import { navigateTo } from "./navigation";

export type RunSelection =
  | { mode: "global" }
  | { mode: "run"; traceId: string }
  | { mode: "task"; taskId: number };

export interface EngineFocus { key: number; target: "region" | "loops" }
export interface EngineNavState {
  selection: RunSelection;
  callLayer: boolean;
  loopFilter: string | null;
  focus: EngineFocus | null;
}

const SEL_KEY = "ozone-engine-run-selection-v1";
const LAYER_KEY = "ozone-gnw-calllayer";

function loadSelection(): RunSelection {
  try {
    const raw = localStorage.getItem(SEL_KEY);
    if (raw) {
      const p = JSON.parse(raw);
      if (p && p.mode === "run" && typeof p.traceId === "string" && p.traceId) return { mode: "run", traceId: p.traceId };
      if (p && p.mode === "task" && typeof p.taskId === "number") return { mode: "task", taskId: p.taskId };
    }
  } catch {
    /* storage unavailable — the choice just does not persist */
  }
  return { mode: "global" };
}
function loadLayer(): boolean {
  try {
    return localStorage.getItem(LAYER_KEY) === "1";
  } catch {
    return false;
  }
}

let state: EngineNavState = { selection: loadSelection(), callLayer: loadLayer(), loopFilter: null, focus: null };
let focusKey = 0;
const listeners = new Set<() => void>();

function set(patch: Partial<EngineNavState>): void {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

export function getEngineNav(): EngineNavState {
  return state;
}

export function useEngineNav(): EngineNavState {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => state,
  );
}

export function setRunSelection(selection: RunSelection): void {
  set({ selection });
  try {
    localStorage.setItem(SEL_KEY, JSON.stringify(selection));
  } catch {
    /* ignore */
  }
}

export function setCallLayer(callLayer: boolean): void {
  set({ callLayer });
  try {
    localStorage.setItem(LAYER_KEY, callLayer ? "1" : "0");
  } catch {
    /* ignore */
  }
}

export function setLoopFilter(loopFilter: string | null): void {
  set({ loopFilter });
}

function requestFocus(target: EngineFocus["target"]): void {
  focusKey += 1;
  set({ focus: { key: focusKey, target } });
}

/** Bring the engine section up beside the Meta pane. The Meta pane is NOT touched (it lives outside the tab area). */
function showEngine(): void {
  navigateTo({ kind: "tab", tabId: "engines" });
}

/** Meta pane → engine on one run: by task id (what a transcript entry carries) or by trace id. Call graphs on, camera to the region. */
export function openEngineOnRun(by: { taskId: number } | { traceId: string }): void {
  setRunSelection("taskId" in by ? { mode: "task", taskId: by.taskId } : { mode: "run", traceId: by.traceId });
  setCallLayer(true);
  setLoopFilter(null);
  requestFocus("region");
  showEngine();
}

/** Meta pane header → engine on the run(s) started from the Meta prompt input: one run selects it; several (or none known) = Global. */
export function openEngineOnMetaRuns(taskIds: number[]): void {
  const uniq = [...new Set(taskIds)];
  setRunSelection(uniq.length === 1 ? { mode: "task", taskId: uniq[0] } : { mode: "global" });
  setCallLayer(true);
  setLoopFilter(null);
  requestFocus("region");
  showEngine();
}

/** I-Loop status → engine on the loops plane, filtered to one loop (e.g. "i_loop"). */
export function openEngineOnLoop(loop: string): void {
  setCallLayer(true);
  setLoopFilter(loop);
  requestFocus("loops");
  showEngine();
}
