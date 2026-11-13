/**
 * TaskSelector — pick which run's traversal the engine view shows: "Global" (every run that is live now) or one run.
 * Runs come from the host (GET /callgraph/runs): newest first, each with its task id, task status and the newest stage seen. Several runs can be
 * live at once; selecting one scopes the animation, the call-graph lighting and the traversal trail to that run's trace. The choice persists.
 * Accessible: a native <select> (keyboard/screen-reader friendly), no hover-only information.
 */
import React from "react";
import type { CallGraphRun } from "../ozoneClient";
import { isLiveRun, type RunSelection } from "./runTrace";

function label(r: CallGraphRun): string {
  const when = new Date(r.last_ts_ms).toLocaleTimeString();
  const live = isLiveRun(r);
  const task = r.task_id !== null ? `task #${r.task_id}` : `trace ${r.trace_id.slice(0, 8)}`;
  const st = r.task_status ? ` · ${r.task_status}` : "";
  const stage = r.last_stage_name ? ` · ${r.last_stage_name}` : "";
  return `${live ? "● " : ""}${task}${st}${stage} · ${when}${r.failed ? ` · ${r.failed} failed stage${r.failed === 1 ? "" : "s"}` : ""}`;
}

export const TaskSelector: React.FC<{
  runs: CallGraphRun[];
  selection: RunSelection;
  onSelect: (s: RunSelection) => void;
  loading: boolean;
  error: string | null;
  allHistory: boolean;
  onAllHistory: (v: boolean) => void;
  missing: boolean;
}> = ({ runs, selection, onSelect, loading, error, allHistory, onAllHistory, missing }) => {
  const liveCount = runs.filter((r) => isLiveRun(r)).length;
  const value = selection.mode === "global" ? "__global__" : selection.traceId;
  const known = selection.mode === "global" || runs.some((r) => r.trace_id === selection.traceId);
  return (
    <div className="gnw-run-select" role="group" aria-label="Run to visualise">
      <label className="gnw-muted" htmlFor="gnw-run-select">Run</label>
      <select
        id="gnw-run-select"
        value={value}
        onChange={(e) => onSelect(e.target.value === "__global__" ? { mode: "global" } : { mode: "run", traceId: e.target.value })}
      >
        <option value="__global__">Global — every live run{liveCount ? ` (${liveCount} now)` : ""}</option>
        {!known && selection.mode === "run" && <option value={selection.traceId}>{`trace ${selection.traceId.slice(0, 8)} (not in the loaded list)`}</option>}
        {runs.map((r) => (
          <option key={r.trace_id} value={r.trace_id}>{label(r)}</option>
        ))}
      </select>
      <label className="gnw-muted gnw-run-all" title="Include runs older than 24 hours">
        <input type="checkbox" checked={allHistory} onChange={(e) => onAllHistory(e.target.checked)} /> all history
      </label>
      {loading && runs.length === 0 && <span className="gnw-muted">loading runs…</span>}
      {!loading && runs.length === 0 && !error && <span className="gnw-muted">no runs recorded {allHistory ? "yet" : "in the last 24 hours"}</span>}
      {error && <span className="gnw-hud-warn">runs unavailable: {error}</span>}
      {missing && <span className="gnw-hud-warn">the selected run is not in the host's record</span>}
    </div>
  );
};

export default TaskSelector;
