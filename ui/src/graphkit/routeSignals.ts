/**
 * routeSignals — real signals for the ROUTES plane (R# call routes, G# guardrails) of the engine call-graph view.
 *
 * The routes graph is static (docs/CALL_ROUTE_REGISTRY.md). Only some of it can be observed at run time, and only from data the host really
 * writes. This module lights a route / guardrail ONLY from:
 *   1. the append-only jurisdiction DECISION LOG (`GET /jurisdiction/decisions`): each row names the entry point that ran a gate
 *      (`orchestrate_intake`, `mcp-call`, `pipeline-execute`, ...), which evidences that entry's route and the gate that judged it;
 *   2. the CALL INDEX (finished model calls of a watched walk, `capture/call_spans.jsonl`): evidences the walk's model-call routes (R1/R2 — the index
 *      cannot tell them apart, so both are lit and the view says so) and guardrail G12 (the call index itself);
 *   3. META loop calls (the loops feed): evidence R3 (background loops) and G12.
 * Everything else has NO live signal here and is listed as such — it is never faked.
 */
import { useEffect, useMemo, useRef, useState } from "react";
import { fetchJurisdictionDecisions, type CallGraphMetaFeedEvent, type CallGraphRunEvent, type JurisdictionDecision } from "../ozoneClient";
import type { CGLit, CGScene } from "./callGraphLayout";

/** Entry-point label written in the decision log → the route(s) it evidences and the guardrail(s) that judged it (see CALL_ROUTE_REGISTRY). */
export const ENTRY_EVIDENCE: Record<string, { routes: string[]; guards: string[] }> = {
  orchestrate_intake: { routes: [], guards: ["G3"] },
  orchestrate_full_gate: { routes: [], guards: ["G3"] },
  "mcp-global": { routes: ["R7"], guards: ["G4"] },
  "pipeline-execute": { routes: ["R5"], guards: ["G4"] },
  "pipeline-execute-review": { routes: ["R5"], guards: ["G5"] },
  "mcp-call": { routes: ["R6"], guards: ["G5"] },
  p2p_serve: { routes: ["R32"], guards: [] },
  "policy-share": { routes: ["R32"], guards: [] },
};

/** Routes and guardrails some signal source above can ever light (everything else is "no live signal"). */
const OBSERVABLE_ROUTES = new Set(["R1", "R2", "R3", ...Object.values(ENTRY_EVIDENCE).flatMap((e) => e.routes)]);
const OBSERVABLE_GUARDS = new Set(["G12", ...Object.values(ENTRY_EVIDENCE).flatMap((e) => e.guards)]);

/** The decision log, followed from a cursor while `enabled`. Rows are as the host wrote them (hashes and rule vocabulary only). */
export function useDecisionSignals(enabled: boolean, pollMs = 5000): { decisions: JurisdictionDecision[]; error: string | null } {
  const feed = useRef<{ rows: JurisdictionDecision[]; cursor: number; seen: Set<string> }>({ rows: [], cursor: 0, seen: new Set() });
  const [version, setVersion] = useState(0);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const f = feed.current;
        const r = await fetchJurisdictionDecisions(Math.max(0, f.cursor - 1));
        if (cancelled || !r || !r.success) return;
        let changed = false;
        for (const d of r.decisions) {
          const k = `${d.at}:${d.entry_point}:${d.subject_hash}:${d.outcome}`;
          if (f.seen.has(k)) continue;
          f.seen.add(k);
          f.rows.push(d);
          if (d.at > f.cursor) f.cursor = d.at;
          changed = true;
        }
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
  const decisions = useMemo(() => feed.current.rows.slice(), [version]);
  return { decisions, error };
}

export interface RouteSignalNotes {
  /** route / guardrail ids (R5, G3...) that were lit from real data */
  evidenced: string[];
  /** route / guardrail ids this view has NO live signal for at all (static graph only) */
  noSignal: string[];
  /** decision-log entry labels seen that map to no route or guardrail here (counted, never dropped) */
  unmappedEntries: string[];
  /** true when R1 and R2 were lit together (the call index cannot tell them apart) */
  walkRoutesTogether: boolean;
}

/** `lit` with the route / guardrail nodes of the routes plane lit from real signals. A copy: `lit` itself is not modified. */
export function overlayRouteSignals(
  lit: CGLit,
  scene: CGScene,
  decisions: JurisdictionDecision[],
  runEvents: CallGraphRunEvent[],
  metaEvents: CallGraphMetaFeedEvent[],
): { lit: CGLit; notes: RouteSignalNotes } {
  const runs = Float64Array.from(lit.runs);
  const lastTs = Float64Array.from(lit.lastTs);
  const ids = new Map<string, number>(); // "R5" / "G3" -> node index
  for (const n of scene.nodes) {
    if (n.graphKey !== "routes") continue;
    const m = /^(route|guard):((?:R|G)\d+)$/.exec(n.node.id);
    if (m) ids.set(m[2], n.index);
  }
  const hit = new Map<string, number>();
  const bump = (id: string, ts: number) => {
    const i = ids.get(id);
    if (i === undefined) return;
    runs[i] += 1;
    if (ts > lastTs[i]) lastTs[i] = ts;
    hit.set(id, (hit.get(id) ?? 0) + 1);
  };
  const unmapped = new Set<string>();
  for (const d of decisions) {
    const ev = ENTRY_EVIDENCE[d.entry_point];
    if (!ev) {
      // outbound / agreement / requirement rows belong to the outbound gate, which has no node in this graph: counted, not placed
      unmapped.add(d.entry_point);
      continue;
    }
    for (const r of ev.routes) bump(r, d.at);
    for (const g of ev.guards) bump(g, d.at);
  }
  let walkCall = false;
  for (const e of runEvents) {
    if (e.kind !== "call") continue;
    walkCall = true;
    bump("R1", e.ts_ms);
    bump("R2", e.ts_ms);
    bump("G12", e.ts_ms);
  }
  for (const e of metaEvents) {
    if (e.kind !== "call") continue;
    bump("R3", e.ts_ms);
    bump("G12", e.ts_ms);
  }
  const noSignal: string[] = [];
  for (const id of ids.keys()) {
    if (id.startsWith("R") ? !OBSERVABLE_ROUTES.has(id) : !OBSERVABLE_GUARDS.has(id)) noSignal.push(id);
  }
  noSignal.sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
  return {
    lit: { ...lit, runs, lastTs },
    notes: { evidenced: [...hit.keys()], noSignal, unmappedEntries: [...unmapped], walkRoutesTogether: walkCall },
  };
}
