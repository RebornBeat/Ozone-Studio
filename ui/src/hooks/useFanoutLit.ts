/**
 * PER-ENGINE FAN-OUT CHOREOGRAPHY (2026-12-15, EDITED, not compiled) — design §4.2. The latest REAL span-out frame carries, per modality graph it fanned
 * out, the ENTRY labels and the head of the flow/order SEQUENCE (host: graph_fanout digest). An engine asks `useFanoutLit("code")` and marks those
 * labels: entries first, then the sequence in the host's order (the call chain of code, the feature chain of CAD, the scene order of 3D, the link chain of
 * kinematics). Order comes from the frame only; the delay per step is a display choice. Nothing is lit when no frame has arrived or the frame fanned
 * out nothing for this modality — an engine then looks exactly as before.
 */
import { CSSProperties, useMemo } from "react";
import { useWalkFeed, usePrefersReducedMotion } from "./useWalkFeed";

const STEP_MS = 350;

export interface FanoutLit {
  /** label → 0 for an entry, 1.. for its place in the sequence */
  order: Map<string, number>;
  /** which step/trigger produced it, for the engine's caption; null = nothing lit */
  source: string | null;
}

export function useFanoutLit(modality: string): FanoutLit {
  const feed = useWalkFeed();
  return useMemo(() => {
    const order = new Map<string, number>();
    const want = modality.toLowerCase();
    for (let i = feed.spanOuts.length - 1; i >= 0; i--) {
      const f = feed.spanOuts[i];
      const hits = f.items.filter((it) => it.fanout && it.fanout.modality.toLowerCase() === want);
      if (hits.length === 0) continue;
      for (const it of hits) {
        for (const e of it.fanout!.entries) if (!order.has(e)) order.set(e, 0);
        it.fanout!.sequence_head.forEach((l, k) => {
          if (!order.has(l)) order.set(l, k + 1);
        });
      }
      return { order, source: f.trigger === "step" && f.step_index != null ? `step ${f.step_index}` : f.trigger };
    }
    return { order, source: null };
  }, [feed.spanOuts, modality]);
}

/** inline style + class for one label; returns {} when the label is not in the wave */
export function useLitProps(lit: FanoutLit): (label: string) => { className?: string; style?: CSSProperties; title?: string } {
  const reduced = usePrefersReducedMotion();
  return (label: string) => {
    const k = lit.order.get(label);
    if (k === undefined) return {};
    return {
      className: `fanout-lit ${k === 0 ? "fanout-entry" : ""} ${reduced ? "walk-static" : ""}`,
      style: reduced ? undefined : { animationDelay: `${k * STEP_MS}ms` },
      title: k === 0 ? `entry of the ${lit.source} fan-out` : `#${k} in the ${lit.source} fan-out sequence`,
    };
  };
}
