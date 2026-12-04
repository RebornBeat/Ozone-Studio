/**
 * J16 (2026-12-03) — GRAPH QUERY CONSOLE over POST /graph/query (src/graph_index.rs): the node-level analytic reader over modality graph files. The query is written as JSON
 * exactly as the route takes it; results are shown as returned (counts and aggregates cover every match; `rows` returns at most `row_limit` bindings, which you set).
 * Saved queries stay in this browser only (localStorage).
 */
import React, { useState } from "react";
import { hostPost } from "../../ozoneClient";

const KEY = "ozone.graphQueries";
const EXAMPLE = `{
  "graph_ids": [123],
  "select": "Function",
  "where": [],
  "steps": [{ "edge": "Calls" }],
  "group_by": [],
  "aggregate": [{ "op": "count" }],
  "rows": true,
  "row_limit": 20
}`;

type Result = { graphs: number; nodes_scanned: number; matches: number; groups: { key: unknown[]; aggregates: unknown }[]; rows: unknown[] };
const muted: React.CSSProperties = { color: "#8fa7bf" };
const mono: React.CSSProperties = { fontFamily: "monospace", fontSize: 11 };

function loadSaved(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, string>;
  } catch {
    return {};
  }
}

export const GraphQueryConsole: React.FC = () => {
  const [text, setText] = useState(EXAMPLE);
  const [name, setName] = useState("");
  const [saved, setSaved] = useState<Record<string, string>>(loadSaved);
  const [result, setResult] = useState<Result | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    setErr(null);
    setResult(null);
    let body: unknown;
    try {
      body = JSON.parse(text);
    } catch (e) {
      setErr(`the query is not valid JSON: ${e instanceof Error ? e.message : String(e)}`);
      return;
    }
    setBusy(true);
    try {
      const r = await hostPost<{ success: boolean; result?: Result; error?: string }>("/graph/query", body);
      if (!r.success || !r.result) setErr(r.error ?? "the host refused the query");
      else setResult(r.result);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const save = () => {
    if (!name.trim()) return;
    const next = { ...saved, [name.trim()]: text };
    setSaved(next);
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch (e) {
      setErr(`could not save in this browser: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  return (
    <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) minmax(0,1.4fr)", gap: 16, fontSize: 12 }}>
      <section style={{ minWidth: 0 }}>
        <div style={{ ...muted, marginBottom: 6 }}>Graph ids are the container ids of modality graphs. Needs an operator session.</div>
        <textarea value={text} onChange={(e) => setText(e.target.value)} rows={16} spellCheck={false} style={{ ...mono, width: "100%" }} />
        <div style={{ display: "flex", gap: 8, marginTop: 6, flexWrap: "wrap" }}>
          <button onClick={run} disabled={busy}>{busy ? "running…" : "Run"}</button>
          <input placeholder="name" value={name} onChange={(e) => setName(e.target.value)} />
          <button onClick={save}>Save</button>
        </div>
        <div style={{ marginTop: 8 }}>
          {Object.keys(saved).map((k) => (
            <button key={k} onClick={() => { setText(saved[k]); setName(k); }} style={{ marginRight: 6, fontSize: 11 }}>{k}</button>
          ))}
        </div>
      </section>
      <section style={{ minWidth: 0 }}>
        {err && <div style={{ color: "#f0b27a" }}>{err}</div>}
        {result && (
          <>
            <div style={muted}>{result.graphs} graphs · {result.nodes_scanned} nodes scanned · {result.matches} matches</div>
            {result.groups.map((g, i) => (
              <div key={i} style={{ ...mono, overflowWrap: "anywhere" }}>{JSON.stringify(g.key)} {JSON.stringify(g.aggregates)}</div>
            ))}
            {result.rows.length > 0 && <pre style={{ ...mono, overflow: "auto", maxHeight: 480 }}>{JSON.stringify(result.rows, null, 1)}</pre>}
          </>
        )}
      </section>
    </div>
  );
};

export default GraphQueryConsole;
