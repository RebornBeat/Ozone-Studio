/**
 * GraphKit — the engine view's run feed: which runs exist, which one the operator is watching, and that run's real events.
 *
 *   useRuns()            GET /callgraph/runs  — every recorded run (walk trace), newest first, joined to its task by the host.
 *   useRunSelection()    the operator's choice: "global" (every run that is active now) or one run. The last choice persists in
 *                        localStorage (a convenience only; the view works without it).
 *   useRunEvents()       GET /callgraph/events — the selected run's stage events and finished model calls, followed from a cursor
 *                        (the host returns only newer rows; a row that shares a millisecond with the cursor is de-duplicated here).
 *                        Several runs at once stay independent: each trace has its own cursor and its own event list, and "global"
 *                        simply merges the traces that are active now — selecting one run scopes everything to that trace.
 *   useNodeTrail()       the live per-node construction events (WebSocket node_event) of the project, kept in arrival order so the
 *                        world can draw the traversal path. These frames carry no trace id (host-side limitation), so a run's trail is the
 *                        project's construction events inside the run's time window — DERIVED scoping, and the view says so.
 *
 * Nothing here invents data: an empty run list, a run with no events and a host that is down are all reported as what they are.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  fetchCallGraphEvents,
  fetchCallGraphMeta,
  fetchCallGraphRuns,
  type CallGraphMetaFeedEvent,
  type CallGraphRun,
  type CallGraphRunEvent,
} from "../ozoneClient";
import { setRunSelection, useEngineNav, type RunSelection } from "../engineNav";
import { getGraphEventClient, type NodeEventFrame } from "../graphEventClient";
import type { WorldLayout } from "./layout3d";

const DAY_MS = 24 * 60 * 60 * 1000;
/** A run counts as live while its task is running/queued/paused, or it produced an event this recently. */
const LIVE_WINDOW_MS = 90_000;

// The selection lives in the shared store (../engineNav) so the Meta pane and the engine select the SAME run: a run chosen in either is
// chosen in both. Re-exported here so the graphkit files keep one import site.
export type { RunSelection } from "../engineNav";

export function useRunSelection(): [RunSelection, (s: RunSelection) => void] {
  const nav = useEngineNav();
  return [nav.selection, setRunSelection];
}

export function isLiveRun(r: CallGraphRun, now = Date.now()): boolean {
  const st = (r.task_status ?? "").toLowerCase();
  if (st === "running" || st === "queued" || st === "paused" || st === "awaitingclarification") return true;
  if (st === "completed" || st === "failed" || st === "cancelled") return false;
  return now - r.last_ts_ms < LIVE_WINDOW_MS;
}

export interface RunsState {
  runs: CallGraphRun[];
  loading: boolean;
  error: string | null;
  allHistory: boolean;
  setAllHistory: (v: boolean) => void;
}

export function useRuns(pollMs = 3000): RunsState {
  const [runs, setRuns] = useState<CallGraphRun[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [allHistory, setAllHistory] = useState(false);
  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      try {
        const r = await fetchCallGraphRuns(allHistory ? 0 : Date.now() - DAY_MS);
        if (!cancelled && r && r.success) {
          setRuns(r.runs);
          setError(null);
        }
      } catch (e) {
        if (!cancelled) setError(String((e as Error)?.message ?? e));
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    load();
    const t = setInterval(load, pollMs);
    return () => {
      cancelled = true;
      clearInterval(t);
    };
  }, [allHistory, pollMs]);
  return { runs, loading, error, allHistory, setAllHistory };
}

interface TraceFeed {
  events: CallGraphRunEvent[];
  cursor: number;
  seen: Set<string>;
}

const keyOf = (e: CallGraphRunEvent): string =>
  e.kind === "stage" ? `s:${e.ts_ms}:${e.stage}:${e.stage_name}` : `c:${e.ts_ms}:${e.span_id ?? ""}:${e.call_site ?? ""}`;

export interface RunEvents {
  /** the events of the watched run(s), oldest first */
  events: CallGraphRunEvent[];
  /** the runs being watched (one when a run is selected; every live run in "global") */
  watched: CallGraphRun[];
  /** a selected run id that is not in the recorded runs (e.g. the log was rotated by an operator) */
  missing: boolean;
  /** a selected TASK whose run the host has not recorded yet (its first stage event is still to come) */
  waitingFor: number | null;
  error: string | null;
}

export function useRunEvents(sel: RunSelection, runs: CallGraphRun[], pollMs = 1500): RunEvents {
  const feeds = useRef<Map<string, TraceFeed>>(new Map());
  const [version, setVersion] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const watched = useMemo(() => {
    const now = Date.now();
    if (sel.mode === "run") return runs.filter((r) => r.trace_id === sel.traceId);
    if (sel.mode === "task") return runs.filter((r) => r.task_id === sel.taskId);
    return runs.filter((r) => isLiveRun(r, now));
  }, [sel, runs]);
  const watchedKey = watched.map((r) => r.trace_id).join(",");
  const missing = sel.mode === "run" && runs.length > 0 && watched.length === 0;
  // A task chosen from the Meta pane the moment it starts has no run row until its first stage event is recorded: that is WAITING, not missing.
  const waitingFor = sel.mode === "task" && watched.length === 0 ? sel.taskId : null;

  useEffect(() => {
    let cancelled = false;
    const traces = watchedKey ? watchedKey.split(",") : [];
    // Keep feeds for the traces still watched (a switch back to a run keeps what was already read); others stay cached, untouched.
    const poll = async () => {
      let changed = false;
      for (const trace of traces) {
        let feed = feeds.current.get(trace);
        if (!feed) {
          feed = { events: [], cursor: 0, seen: new Set() };
          feeds.current.set(trace, feed);
        }
        try {
          const r = await fetchCallGraphEvents({ traceId: trace }, Math.max(0, feed.cursor - 1));
          if (cancelled) return;
          if (r && r.success) {
            for (const ev of r.events) {
              const k = keyOf(ev);
              if (feed.seen.has(k)) continue;
              feed.seen.add(k);
              feed.events.push(ev);
              changed = true;
            }
            if (r.next > feed.cursor) feed.cursor = r.next;
            setError(null);
          }
        } catch (e) {
          if (!cancelled) setError(String((e as Error)?.message ?? e));
        }
      }
      if (changed && !cancelled) setVersion((v) => v + 1);
    };
    poll();
    const t = setInterval(poll, pollMs);
    return () => {
      cancelled = true;
      clearInterval(t);
    };
  }, [watchedKey, pollMs]);

  const events = useMemo(() => {
    const out: CallGraphRunEvent[] = [];
    for (const r of watched) {
      const f = feeds.current.get(r.trace_id);
      if (f) out.push(...f.events);
    }
    out.sort((a, b) => a.ts_ms - b.ts_ms);
    return out;
    // `version` is the change signal for the mutable feed map
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [watched, version]);

  return { events, watched, missing, waitingFor, error };
}

export interface TrailEvent {
  ts: number;
  projectId: number | null;
  /** composite world id of the node: `${modality}:${graph_id}:${node_id}` (the same format the 3D world indexes by) */
  nodeId: string;
  /** composite id of the other end when the event connects two nodes */
  relatedId: string | null;
  operation: string;
  nodeType: string;
  modality: string;
  /** the walk's trace id carried by the event (null = the producer sent none; such events are scoped by the run's time window) */
  traceId: string | null;
}

export function useNodeTrail(projectId: number | null): TrailEvent[] {
  const [trail, setTrail] = useState<TrailEvent[]>([]);
  const pending = useRef<TrailEvent[]>([]);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    setTrail([]);
    const client = getGraphEventClient();
    const off = client.onNodeEvent((f: NodeEventFrame) => {
      if (projectId !== null && f.project_id !== projectId) return;
      pending.current.push({
        ts: typeof f.timestamp === "number" && f.timestamp > 1e12 ? f.timestamp : Date.now(),
        projectId: f.project_id,
        nodeId: `${f.modality}:${f.graph_id}:${f.node_id}`,
        relatedId: f.related_node_id != null ? `${f.modality}:${f.graph_id}:${f.related_node_id}` : null,
        operation: f.operation,
        nodeType: f.node_type,
        modality: f.modality,
        traceId: typeof f.trace_id === "string" && f.trace_id !== "" ? f.trace_id : null,
      });
      if (timer.current) return;
      // batched like the provider's pulses: producers can fire hundreds of events per graph
      timer.current = setTimeout(() => {
        timer.current = null;
        const flush = pending.current;
        pending.current = [];
        setTrail((t) => [...t, ...flush]);
      }, 250);
    });
    return () => {
      off();
      if (timer.current) clearTimeout(timer.current);
      timer.current = null;
      pending.current = [];
    };
  }, [projectId]);
  return trail;
}

/**
 * The node trail of the selected run(s) (global = everything seen this session). An event that carries a trace id is scoped EXACTLY by it
 * (it belongs to a watched run or it does not). Only an event with no trace id (an older pipeline binary, or a call outside a walk) falls back
 * to the DERIVED scoping by the run's time window; `trailDerivedCount` says how many of a scoped trail were scoped that way.
 */
export function trailForRuns(trail: TrailEvent[], watched: CallGraphRun[], global: boolean): TrailEvent[] {
  if (global) return trail;
  if (watched.length === 0) return [];
  const now = Date.now();
  const traces = new Set(watched.map((r) => r.trace_id));
  return trail.filter((t) =>
    t.traceId !== null
      ? traces.has(t.traceId)
      : watched.some((r) => t.ts >= r.first_ts_ms - 2000 && t.ts <= (isLiveRun(r, now) ? now + 1000 : r.last_ts_ms + 120_000)),
  );
}

/** How many events of a scoped trail carry no trace id (scoped by time window only). */
export function trailDerivedCount(trail: TrailEvent[]): number {
  return trail.filter((t) => t.traceId === null).length;
}

/** The trail as indices into the drawn world, in arrival order, consecutive repeats collapsed; `unresolved` = events whose node is not in the drawn layout (reported by the caller, not dropped). */
export function trailIndices(layout: WorldLayout, trail: TrailEvent[]): { path: number[]; unresolved: number } {
  const path: number[] = [];
  let unresolved = 0;
  const push = (i: number | undefined) => {
    if (i === undefined) {
      unresolved += 1;
      return;
    }
    if (path[path.length - 1] !== i) path.push(i);
  };
  for (const ev of trail) {
    push(layout.byId.get(ev.nodeId));
    if (ev.relatedId) push(layout.byId.get(ev.relatedId));
  }
  return { path, unresolved };
}


/**
 * META (background-loop) calls: GET /callgraph/meta followed from a cursor. Meta calls are not part of any task's walk trace, so they are
 * their own feed, tagged by loop. Only polled while `enabled` (the call-graph layer is on). Returns every event in time order.
 */
export function useMetaEvents(enabled: boolean, pollMs = 3000): { events: CallGraphMetaFeedEvent[]; loops: string[]; error: string | null } {
  const feed = useRef<{ events: CallGraphMetaFeedEvent[]; cursor: number; seen: Set<string> }>({ events: [], cursor: 0, seen: new Set() });
  const [version, setVersion] = useState(0);
  const [loops, setLoops] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const f = feed.current;
        const r = await fetchCallGraphMeta(Math.max(0, f.cursor - 1));
        if (cancelled || !r || !r.success) return;
        let changed = false;
        for (const ev of r.events) {
          // a running marker and its later finished row are different events (the layout counts a span as in flight only while unfinished)
          const k = `${ev.kind}:${ev.ts_ms}:${ev.span_id ?? ""}:${ev.call_site}`;
          if (f.seen.has(k)) continue;
          f.seen.add(k);
          f.events.push(ev);
          changed = true;
        }
        if (r.next > f.cursor) f.cursor = r.next;
        setLoops((prev) => (prev.length === r.loops.length && prev.every((x, i) => x === r.loops[i]) ? prev : r.loops));
        setError(null);
        if (changed) setVersion((v) => v + 1);
      } catch (e) {
        if (!cancelled) setError(String((e as Error)?.message ?? e));
      }
    };
    poll();
    const t = setInterval(poll, pollMs);
    return () => {
      cancelled = true;
      clearInterval(t);
    };
  }, [enabled, pollMs]);
  // `version` is the change signal for the mutable feed
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const events = useMemo(() => feed.current.events.slice(), [version]);
  return { events, loops, error };
}
