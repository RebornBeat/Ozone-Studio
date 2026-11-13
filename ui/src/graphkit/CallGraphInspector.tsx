/**
 * CallGraphInspector — the docked, keyboard-accessible companion of the call-graph region of the 3D world.
 *
 * Parity with the published explorer: a selected node shows its kind, file:line (with Copy), where it applies / its detail, what it LEADS TO and
 * what it is REACHED FROM as clickable links (walk the graph without touching the 3D view), the transitive counts, and a Back trail. Beyond the
 * explorer it shows what the watched run did at that node (calls ran ×N, failed ×M, last seen) and a chronological list of the run's events —
 * the accessible fallback for the animation. Nothing is scored; "not observed" is not a verdict.
 */
import React, { useMemo, useState } from "react";
import { reachable, KIND_LABEL, type CGLit, type CGScene } from "./callGraphLayout";
import type { CallGraphRun, CallGraphRunEvent } from "../ozoneClient";

export const CallGraphInspector: React.FC<{
  scene: CGScene;
  lit: CGLit;
  events: CallGraphRunEvent[];
  watched: CallGraphRun[];
  selected: number | null;
  trail: number[];
  onSelect: (i: number | null) => void;
  onBack: () => void;
  onPad?: (modality: string) => void;
}> = ({ scene, lit, events, watched, selected, trail, onSelect, onBack, onPad }) => {
  const [copied, setCopied] = useState(false);
  // the event list is rendered in chunks (newest first window) so a long run never builds a huge DOM; every event stays reachable
  const [shown, setShown] = useState(200);
  const node = selected !== null ? scene.nodes[selected] : null;
  const counts = useMemo(
    () => (selected === null ? null : { down: reachable(scene, selected, "down").size, up: reachable(scene, selected, "up").size }),
    [scene, selected],
  );

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1200);
    } catch {
      /* clipboard refused — the text stays selectable on screen */
    }
  };

  const link = (i: number, kind: string, key: string) => (
    <button key={key} className="gnw-btn gnw-cg-link" onClick={() => onSelect(i)}>
      <span className="gnw-sr-label">{scene.nodes[i].label}</span>
      <span className="gnw-muted">{kind}</span>
    </button>
  );

  return (
    <div className="gnw-cg">
      <div className="gnw-cg-head">
        <b>System call graph</b>
        <span className="gnw-muted">
          {scene.nodes.filter((n) => n.pipelineId === null).length} nodes · {scene.edges.length} edges · {scene.pads.length} modality sites
        </span>
        <button className="gnw-btn" disabled={trail.length < 2} onClick={onBack}>Back</button>
        <button className="gnw-btn" disabled={selected === null} onClick={() => onSelect(null)}>Clear</button>
      </div>

      {node ? (
        <div className="gnw-cg-node">
          <div className="gnw-muted">{KIND_LABEL[node.kind] ?? node.kind}{node.modality ? ` · ${node.modality}` : ""}</div>
          <h3>{node.label}</h3>
          {node.node.file && (
            <div className="gnw-cg-loc">
              <code>{node.node.file}{node.node.line ? `:${node.node.line}` : ""}</code>
              <button className="gnw-btn" onClick={() => copy(`${node.node.file}${node.node.line ? `:${node.node.line}` : ""}`)}>{copied ? "Copied" : "Copy"}</button>
            </div>
          )}
          {node.node.where && <div>Applies at: {node.node.where}</div>}
          {node.node.detail && <div>{node.node.detail}</div>}
          {node.node.in_registry !== undefined && <div>{node.node.in_registry ? "Listed in the zero-shot call registry." : "Not listed in the zero-shot call registry."}</div>}
          {node.modality && node.modality !== "general" && onPad && (
            <button className="gnw-btn" onClick={() => onPad(node.modality as string)}>Show this modality's graph in the project world</button>
          )}
          <div className="gnw-cg-run">
            {lit.runs[node.index] > 0 ? (
              <>
                observed in the watched run: <b>×{lit.runs[node.index]}</b>
                {lit.failed[node.index] > 0 ? <> · <b className="gnw-hud-warn">failed ×{lit.failed[node.index]}</b></> : null}
                {lit.lastTs[node.index] > 0 ? <> · last {new Date(lit.lastTs[node.index]).toLocaleTimeString()}</> : null}
              </>
            ) : (
              <span className="gnw-muted">not observed in the watched run (absence is not a verdict)</span>
            )}
          </div>
          <h4>Leads to ({scene.out[node.index].length})</h4>
          <div className="gnw-cg-links">
            {scene.out[node.index].length === 0 ? <span className="gnw-muted">nothing in this graph</span> : scene.out[node.index].map((ei) => link(scene.edges[ei].b, scene.edges[ei].kind + (scene.edges[ei].via ? ` via ${scene.edges[ei].via!.join(" → ")}` : ""), `o${ei}`))}
          </div>
          <h4>Reached from ({scene.inn[node.index].length})</h4>
          <div className="gnw-cg-links">
            {scene.inn[node.index].length === 0 ? <span className="gnw-muted">nothing in this graph</span> : scene.inn[node.index].map((ei) => link(scene.edges[ei].a, scene.edges[ei].kind, `i${ei}`))}
          </div>
          {counts && <div className="gnw-muted">Transitively {counts.down} downstream (teal) and {counts.up} upstream (amber) are lit in the world.</div>}
        </div>
      ) : (
        <div className="gnw-muted">Pick a node in the world (or the list below) to see where it lives in the code and what it leads to.</div>
      )}

      <h4>Watched run{watched.length === 1 ? "" : "s"}</h4>
      {watched.length === 0 ? (
        <div className="gnw-muted">No run is being watched — the static graph is shown. Start a prompt or pick a recorded run in the selector.</div>
      ) : (
        <>
          <div className="gnw-muted">
            {watched.map((r) => `${r.task_id !== null ? `task #${r.task_id}` : `trace ${r.trace_id.slice(0, 8)}`}${r.task_status ? ` (${r.task_status})` : ""}`).join(" · ")}
          </div>
          {lit.unmappedStages.length > 0 && (
            <div className="gnw-hud-warn">{lit.unmappedStages.length} stage name{lit.unmappedStages.length === 1 ? "" : "s"} not matched to a graph stage by name: {lit.unmappedStages.join(", ")}</div>
          )}
          {lit.unmappedCalls > 0 && <div className="gnw-muted">{lit.unmappedCalls} finished call{lit.unmappedCalls === 1 ? "" : "s"} carry no call-site label and no known pipeline (counted here, not placed in the world)</div>}
          {events.length > shown && (
            <button className="gnw-btn" onClick={() => setShown((n) => n + 200)}>Show 200 earlier ({events.length - shown} more)</button>
          )}
          <ol className="gnw-cg-events">
            {events.slice(-shown).map((e, i) => (
              <li key={`${e.ts_ms}:${i}`} className={e.success === false ? "gnw-hud-warn" : undefined}>
                <span className="gnw-muted">{new Date(e.ts_ms).toLocaleTimeString()}</span>{" "}
                {e.kind === "stage"
                  ? <>stage <b>{e.stage_name ?? e.stage}</b>{e.duration_ms ? ` · ${e.duration_ms} ms` : ""}{e.summary ? ` — ${e.summary}` : ""}</>
                  : <>call <b>{e.call_site ?? `pipeline ${e.pipeline_id ?? "?"}`}</b>{e.latency_ms !== null ? ` · ${e.latency_ms} ms` : ""}{e.success === false ? ` · failed${e.error ? `: ${e.error}` : ""}` : ""}</>}
              </li>
            ))}
          </ol>
        </>
      )}
    </div>
  );
};

export default CallGraphInspector;
