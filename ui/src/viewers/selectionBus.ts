/**
 * Viewer ⇄ graph selection bus. ONE tiny external store: a viewer (or any graph panel) publishes what is selected as typed ids; every viewer subscribes and highlights
 * the matching geometry; a viewer that the user clicks in publishes back. `source` lets a publisher ignore its own echo.
 *   kind  = "vertex" | "face" | "edge" | "zone" | "node" | "net" | "component" | "time"      ids = indices in the viewer's own data (vertex ids, polygon ids, …) or graph node ids
 * Not wired into the existing graph panels (they own their own selection); they can call setViewerSelection / useViewerSelection.
 */
import { useSyncExternalStore } from "react";

export interface ViewerSelection {
  source: string;
  kind: string;
  /** numeric ids (vertex / polygon / node ids) */
  ids: number[];
  /** string keys: component references ("U1"), net names ("GND"), part names — the cross-modality handle between a schematic, a board and the graph */
  keys?: string[];
  label?: string;
}
let current: ViewerSelection | null = null;
const listeners = new Set<() => void>();

export function setViewerSelection(s: ViewerSelection | null): void {
  current = s;
  listeners.forEach((l) => l());
}
export function getViewerSelection(): ViewerSelection | null {
  return current;
}
export function useViewerSelection(): ViewerSelection | null {
  return useSyncExternalStore(
    (cb) => { listeners.add(cb); return () => listeners.delete(cb); },
    () => current,
  );
}
