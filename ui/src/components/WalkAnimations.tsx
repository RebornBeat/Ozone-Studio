/**
 * WALK ANIMATIONS (2026-12-15, EDITED, not compiled) — docs/UI_ANIMATION_DESIGN_2026-11-03.md §4-§7, from ONE honest feed (hooks/useWalkFeed.ts).
 *   FanoutLens     — the span-out wave of a step (E1): seeds → hops → budget gauge → frontier → tray. A REPLAY of the real result, labelled so.
 *   StepWave       — the blueprint chain lit from pipeline_progress, frozen amber on a run_state pause (E3), blue ripple when awaiting.
 *   BlueprintForge — gather → tools → AMT → blueprint, each phase from its real stage frame; the finale only on stage 6 success.
 *   AmtGrowth      — amt_growth frames (E5): which AMT container deepened, why, and when. No node ids are drawn because the host sends none.
 * Rules kept: no invented numbers or order, nothing loops to look alive, a missing feed is named, reduced motion shows the final state at once.
 */
import React, { useMemo, useState } from "react";
import { SpanOutFrame, SpanOutItem } from "../graphEventClient";
import { usePrefersReducedMotion, useWalkFeed, WalkFeed, WalkScope } from "../hooks/useWalkFeed";

const HOP_MS = 350; // visual speed of one hop in the replay — a display choice, labelled; the ORDER and scores are the host's

function NoFeed({ what }: { what: string }) {
  return <div className="walk-nofeed">{what}</div>;
}

// ───────────────────────── Fan-out Lens ─────────────────────────
export function FanoutLens({ feed }: { feed: WalkFeed }) {
  const reduced = usePrefersReducedMotion();
  const [pick, setPick] = useState<number | null>(null);
  const [replayKey, setReplayKey] = useState(0);
  const frames = feed.spanOuts;
  if (frames.length === 0) {
    return (
      <NoFeed
        what={
          feed.socket === "open"
            ? "no live span-out feed yet — no step has packed context since this page loaded (or the host build does not emit span_out)"
            : `offline (${feed.socket}) — no span-out to show`
        }
      />
    );
  }
  const f: SpanOutFrame = frames[pick != null && pick < frames.length ? pick : frames.length - 1];
  const maxHops = f.items.reduce((m, i) => Math.max(m, i.hops), 0);
  const pct = f.budget > 0 ? Math.min(100, (f.tokens / f.budget) * 100) : 0;
  const entries = Array.from(new Set(f.items.flatMap((i) => i.fanout?.entries ?? [])));
  return (
    <div className="walk-fanout" aria-label="Fan-out lens">
      <div className="walk-row">
        <strong>
          {f.trigger === "step" && f.step_index != null
            ? `Fan-out of step ${f.step_index}`
            : f.trigger === "amt_reexpansion"
              ? `Fan-out of AMT ${f.amt_container_id ?? ""} re-expansion`
              : f.trigger === "i_loop"
                ? "Fan-out of an I-Loop reflection"
                : "Fan-out of the methodology gather"}
        </strong>
        <span className="walk-tag">replay of the host's span-out · {f.trigger}</span>
        <select value={pick ?? frames.length - 1} onChange={(e) => setPick(Number(e.target.value))} aria-label="span-out frame">
          {frames.map((x, i) => (
            <option key={i} value={i}>
              {x.trigger === "step" && x.step_index != null ? `step ${x.step_index}` : x.trigger} · {x.items.length} items
            </option>
          ))}
        </select>
        {!reduced && (
          <button className="walk-btn" onClick={() => setReplayKey((k) => k + 1)}>
            replay
          </button>
        )}
      </div>
      <div className="walk-gauge" role="img" aria-label={`context budget ${f.tokens} of ${f.budget} tokens`}>
        <div className="walk-gauge-fill" style={{ width: `${pct}%` }} />
        <span>
          {f.tokens} / {f.budget} tokens · {f.fetched} fetched
        </span>
      </div>
      {entries.length > 0 && (
        <div className="walk-row">
          <span className="walk-tag">entries</span>
          {entries.slice(0, 12).map((e) => (
            <span key={e} className="walk-chip walk-entry">
              {e}
            </span>
          ))}
        </div>
      )}
      <ol className={`walk-tray walk-trig-${f.trigger}`} role="list" key={replayKey}>
        {f.items.map((it: SpanOutItem, idx) => (
          <li
            key={`${it.id}-${idx}`}
            tabIndex={0}
            className={`walk-item ${it.hops === 0 ? "walk-seed" : ""} ${reduced ? "walk-static" : ""}`}
            style={{ animationDelay: reduced ? undefined : `${it.hops * HOP_MS + idx * 12}ms`, opacity: 0.35 + 0.65 * Math.max(0, Math.min(1, it.score)) }}
            aria-label={`${it.name}, ${it.container_type}, reached ${it.via}`}
          >
            <span className="walk-hop">{it.hops}</span>
            <span className="walk-name">{it.name}</span>
            <span className="walk-type">{it.container_type}</span>
            <span className="walk-via">{it.via}</span>
            <span className="walk-score">{it.score.toFixed(2)} · {it.tokens}t</span>
            {it.fanout && it.fanout.sequence_head.length > 0 && <span className="walk-seq">{it.fanout.sequence_head.slice(0, 6).join(" → ")}</span>}
          </li>
        ))}
      </ol>
      <div className="walk-row">
        {f.budget_filled || f.fetch_cap_hit ? (
          <span className="walk-frontier">
            stopped at the frontier: {f.frontier_left} more reachable, not packed{f.fetch_cap_hit ? " (fetch cap hit)" : ""}
          </span>
        ) : (
          <span className="walk-tag">span-out finished inside the budget · {maxHops} hop(s) deep</span>
        )}
      </div>
    </div>
  );
}

// ───────────────────────── Step wave ─────────────────────────
export function StepWave({ feed }: { feed: WalkFeed }) {
  const tasks = useMemo(() => {
    const m = new Map<number, typeof feed.steps>();
    for (const s of feed.steps) m.set(s.taskId, [...(m.get(s.taskId) ?? []), s]);
    return Array.from(m.entries());
  }, [feed.steps]);
  if (tasks.length === 0) {
    return <NoFeed what={feed.socket === "open" ? "no step has reported since this page loaded" : `offline (${feed.socket})`} />;
  }
  return (
    <div className="walk-steps">
      {tasks.map(([taskId, steps]) => {
        const rs = feed.runStates[taskId];
        const state = rs?.state;
        return (
          <div key={taskId} className="walk-chain" aria-label={`task ${taskId} steps`}>
            <span className="walk-tag">task {taskId}</span>
            {[...steps]
              .sort((a, b) => a.stepIndex - b.stepIndex)
              .map((s, i, arr) => {
                const held = state === "paused" && rs?.step_index === s.stepIndex;
                const awaiting = state === "awaiting" && s.status === "Running";
                const loc = feed.locations.slice(-1)[0];
                return (
                  <React.Fragment key={s.stepIndex}>
                    {i > 0 && <span className={`walk-link ${arr[i - 1].status === "Completed" ? "done" : "ahead"}`} />}
                    <span
                      className={`walk-step st-${s.status.toLowerCase()} ${held ? "paused" : ""} ${awaiting ? "awaiting" : ""}`}
                      title={`${s.pipeline} — ${held ? `paused: ${rs?.error ?? ""}` : s.status}${s.status === "Running" && loc ? ` — touching ${loc.file_path} (${loc.operation})` : ""}`}
                    >
                      {s.stepIndex}
                    </span>
                  </React.Fragment>
                );
              })}
            {state === "paused" && <span className="walk-pause-note">paused at step {rs?.step_index}: {rs?.error}</span>}
            {state === "awaiting" && (
              <span className={`walk-await-note ${rs?.resolver === "human" ? "human" : ""}`}>
                {rs?.resolver === "human" ? "waiting on you (jurisdiction confirmation)" : rs?.resolver === "meta" ? "waiting on meta (a gate judging)" : "awaiting a gate (held, not failed)"}
              </span>
            )}
            {state === "completed" && <span className="walk-done-note">run completed</span>}
            {state === "failed" && <span className="walk-fail-note">run failed: {rs?.error}</span>}
          </div>
        );
      })}
    </div>
  );
}

// ───────────────────────── Blueprint forge ─────────────────────────
interface ForgePhase {
  key: string;
  label: string;
  detail: string | null; // null = that phase's frame has not arrived (honest gap)
}

export function BlueprintForge({ feed }: { feed: WalkFeed }) {
  const reduced = usePrefersReducedMotion();
  const find = (pred: (s: WalkFeed["stages"][number]) => boolean) => feed.stages.filter(pred).slice(-1)[0];
  const gather = find((s) => s.stage === 3);
  const tools = find((s) => /applicable tool/i.test(s.summary));
  const amt = find((s) => s.stage === 5 && /Branches:\s*\d+/.test(s.summary));
  const bp = find((s) => s.stage === 6);
  const phases: ForgePhase[] = [
    { key: "gather", label: "Gather", detail: gather ? gather.summary : null },
    { key: "tools", label: "Tools & MCPs", detail: tools ? tools.summary : null },
    { key: "amt", label: "AMT", detail: amt ? amt.summary : null },
    { key: "blueprint", label: "Blueprint", detail: bp ? bp.summary : null },
  ];
  if (!feed.stages.length) {
    return <NoFeed what={feed.socket === "open" ? "no walk has started since this page loaded" : `offline (${feed.socket})`} />;
  }
  const created = bp?.success ? bp.summary.match(/Created new blueprint with (\d+) steps(?: \(missing:\s*(\d+)\))?/) : null;
  const reused = bp?.success ? bp.summary.match(/Using existing blueprint (\S+)(?: \(match:\s*([\d.]+)%\))?/) : null;
  const n = created ? Number(created[1]) : 0;
  const missing = created?.[2] ? Number(created[2]) : 0;
  return (
    <div className="walk-forge">
      <div className="walk-forge-phases">
        {phases.map((p) => (
          <div key={p.key} className={`walk-phase ${p.detail ? "on" : "off"}`}>
            <strong>{p.label}</strong>
            <span>{p.detail ?? (p.key === "tools" ? "tools: not reported" : "not reported")}</span>
          </div>
        ))}
      </div>
      {bp && !bp.success && <div className="walk-forge-fail">blueprint failed: {bp.summary}</div>}
      {created && (
        <div className={`walk-forge-chain ${reduced ? "walk-static" : "walk-forge-lock"}`} aria-label={`blueprint ready, ${n} steps`}>
          {Array.from({ length: n }, (_, i) => (
            <span key={i} className="walk-forge-node" style={{ animationDelay: reduced ? undefined : `${i * 90}ms` }}>
              {i + 1}
            </span>
          ))}
          {Array.from({ length: missing }, (_, i) => (
            <span key={`m${i}`} className="walk-forge-node hollow" title="missing capability">
              ?
            </span>
          ))}
          <strong className="walk-forge-ready">Blueprint ready — {n} steps</strong>
        </div>
      )}
      {reused && (
        <div className="walk-forge-chain walk-static">
          <strong className="walk-forge-ready">
            Using existing blueprint {reused[1]}
            {reused[2] ? ` (match ${reused[2]}%)` : ""}
          </strong>
        </div>
      )}
    </div>
  );
}

// ───────────────────────── Jurisdiction gate arch ─────────────────────────
// The arch at the head of the chain from the REAL gate stages (0 Jurisdiction Gate, 14 Jurisdiction Full Gate): green = passed, amber = passed with
// warnings, held = a confirmation is pending (a person resolves it), red = refused. Read from the stage summary text the host already writes
// ("matched=…, warnings=…, confirmations_reviewed=…"); a part that is not in the summary is not drawn.
export function GateArch({ feed }: { feed: WalkFeed }) {
  const gates = feed.stages.filter((s) => s.stage === 0 || s.stage === 14);
  const rs = Object.values(feed.runStates).filter((r) => r.state === "awaiting" && r.resolver === "human");
  if (gates.length === 0 && rs.length === 0) return null;
  return (
    <div className="walk-arches">
      {gates.map((g, i) => {
        const w = g.summary.match(/warnings=(\d+)/);
        const m = g.summary.match(/matched=(\d+)/);
        const warn = w ? Number(w[1]) > 0 : false;
        const cls = !g.success ? "refused" : warn ? "warn" : "pass";
        return (
          <span key={i} className={`walk-arch ${cls}`} title={g.summary}>
            <span className="walk-arch-top" />
            {g.stage === 0 ? "gate" : "full gate"}: {!g.success ? "refused" : warn ? `${w![1]} warning(s)` : "passed"}
            {m ? ` · ${m[1]} rule(s) matched` : ""}
          </span>
        );
      })}
      {rs.map((r) => (
        <span key={r.task_id} className="walk-arch held" title={r.await_id}>
          <span className="walk-arch-top" />
          held — waiting on you (task {r.task_id})
        </span>
      ))}
    </div>
  );
}

// ───────────────────────── AMT growth ─────────────────────────
// A living tree per AMT container, from real frames only: a "built" frame gives every node (id, parent, depth); each "branch_added" frame adds one
// twig under its real parent and grows in over 600 ms; a container-level "deepened" frame (no node ids) pulses the card and is listed with its trigger.
interface TreeNode {
  id: number;
  parent: number | null;
  depth: number;
  fresh: boolean;
}

function treeOf(list: WalkFeed["amtGrowth"]): TreeNode[] {
  const nodes = new Map<number, TreeNode>();
  for (const g of list) {
    if (g.change === "built" && g.nodes) {
      for (const n of g.nodes) nodes.set(n.id, { ...n, fresh: false });
    } else if (g.change === "branch_added" && g.node_id != null) {
      nodes.set(g.node_id, { id: g.node_id, parent: g.parent_node_id ?? null, depth: g.depth ?? 0, fresh: true });
    }
  }
  return Array.from(nodes.values());
}

function AmtTree({ nodes }: { nodes: TreeNode[] }) {
  const byDepth = new Map<number, TreeNode[]>();
  for (const n of nodes) byDepth.set(n.depth, [...(byDepth.get(n.depth) ?? []), n]);
  const maxDepth = Math.max(...Array.from(byDepth.keys()));
  const widest = Math.max(...Array.from(byDepth.values()).map((a) => a.length));
  const W = Math.max(160, widest * 18 + 20);
  const H = (maxDepth + 1) * 26 + 12;
  const pos = new Map<number, { x: number; y: number }>();
  for (const [d, arr] of byDepth) arr.forEach((n, i) => pos.set(n.id, { x: ((i + 1) * W) / (arr.length + 1), y: 12 + d * 26 }));
  return (
    <svg width={W} height={H} className="walk-tree" role="img" aria-label={`AMT tree, ${nodes.length} nodes`}>
      {nodes.map((n) => {
        const a = n.parent != null ? pos.get(n.parent) : undefined;
        const b = pos.get(n.id);
        return a && b ? <line key={`l${n.id}`} x1={a.x} y1={a.y} x2={b.x} y2={b.y} className={n.fresh ? "walk-twig fresh" : "walk-twig"} /> : null;
      })}
      {nodes.map((n) => {
        const p = pos.get(n.id)!;
        return <circle key={n.id} cx={p.x} cy={p.y} r={n.fresh ? 5 : 3.5} className={n.fresh ? "walk-bud fresh" : "walk-bud"} />;
      })}
    </svg>
  );
}

export function AmtGrowth({ feed }: { feed: WalkFeed }) {
  const by = useMemo(() => {
    const m = new Map<number, typeof feed.amtGrowth>();
    for (const g of feed.amtGrowth) m.set(g.amt_container_id, [...(m.get(g.amt_container_id) ?? []), g]);
    return Array.from(m.entries());
  }, [feed.amtGrowth]);
  if (by.length === 0) {
    return <NoFeed what={feed.socket === "open" ? "no AMT growth since this page loaded (no tree built and no branch deepened)" : `offline (${feed.socket})`} />;
  }
  return (
    <div className="walk-amt">
      {by.map(([id, list]) => {
        const nodes = treeOf(list);
        const recent = list.filter((g) => g.change === "deepened").slice(-6);
        return (
          <div key={id} className="walk-amt-card">
            <strong>AMT {id}</strong>
            <span className="walk-tag">
              {nodes.length > 0 ? `${nodes.length} nodes` : "no node ids reported"} · {list.filter((g) => g.change === "deepened").length} deepening(s)
            </span>
            {nodes.length > 0 && <AmtTree nodes={nodes} />}
            <ul>
              {recent.map((g, i) => (
                <li key={i} className={i === recent.length - 1 ? "walk-amt-new" : ""}>
                  {g.change}
                  {g.route ? ` · ${g.route}` : ""}
                  {g.trigger_detail ? ` — ${g.trigger_detail}` : ""}
                </li>
              ))}
            </ul>
          </div>
        );
      })}
    </div>
  );
}

// ───────────────────────── the panel ─────────────────────────
export default function WalkAnimations({ scope }: { scope?: WalkScope }) {
  const feed = useWalkFeed(scope);
  const r = feed.received;
  return (
    <details className="walk-panel">
      <summary>
        Walk animations <span className="walk-tag">socket {feed.socket} · frames: {r.stage} stage, {r.step} step, {r.span_out} span-out, {r.run_state} run-state, {r.amt_growth} amt-growth</span>
      </summary>
      <GateArch feed={feed} />
      <h4>Blueprint</h4>
      <BlueprintForge feed={feed} />
      <h4>Steps</h4>
      <div className="walk-tag">tasks are matched to this project only once a span-out frame has named their project; until then they are shown, and AMT and location frames carry no project id at all</div>
      <StepWave feed={feed} />
      <h4>Fan-out</h4>
      <FanoutLens feed={feed} />
      <h4>AMT growth</h4>
      <AmtGrowth feed={feed} />
    </details>
  );
}
