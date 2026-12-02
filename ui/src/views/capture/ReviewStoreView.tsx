/**
 * E14 (2026-12-01) — the REVIEW STORE: what the pipelines caught for review instead of dropping.
 *  - Rejected candidates (GET /capture/rejected-candidates; text T2 / S9): a section / paragraph / sentence / embedded-modality candidate
 *    a validation rejected — what it proposed, the text it covered, the stage that rejected it, when. Live 2026-12-01: transcript lines
 *    rejected because their VOTES FAILED (rate limits) before T4, kept here to be judged again.
 *  - Unparsed replies (GET /capture/unparsed-replies; shared/llm_review.rs): model replies a modality pipeline could not read.
 * Read-only; nothing here is re-judged from the UI.
 */
import React, { useEffect, useState } from "react";
import { hostGet } from "../../ozoneClient";

type Row = Record<string, any>;
const box: React.CSSProperties = { border: "1px solid #2a3a4d", borderRadius: 8, padding: "6px 10px", marginBottom: 6, fontSize: 12 };
const muted: React.CSSProperties = { color: "#8fa7bf" };

function useRows(path: string): { rows: Row[] | null; total: number; err: string | null } {
  const [state, setState] = useState<{ rows: Row[] | null; total: number; err: string | null }>({ rows: null, total: 0, err: null });
  useEffect(() => {
    let cancelled = false;
    hostGet<{ rows?: Row[]; total?: number }>(path)
      .then((r) => !cancelled && setState({ rows: r.rows ?? [], total: r.total ?? 0, err: null }))
      .catch((e) => !cancelled && setState({ rows: null, total: 0, err: e instanceof Error ? e.message : String(e) }));
    return () => {
      cancelled = true;
    };
  }, [path]);
  return state;
}

/** E14 (2026-12-01): T1 stalls (kept, never killed) and T4 vote re-asks (never counted as no) — were log lines only. */
const StallsAndRetries: React.FC = () => {
  const [d, setD] = useState<{ stalls: Row[]; stalls_total: number; retries: Row[]; retries_total: number } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    hostGet<{ stalls: Row[]; stalls_total: number; retries: Row[]; retries_total: number }>("/capture/stalls-and-retries?limit=100")
      .then((r) => !cancelled && setD(r))
      .catch((e) => !cancelled && setErr(e instanceof Error ? e.message : String(e)));
    return () => {
      cancelled = true;
    };
  }, []);
  if (err) return <div style={{ color: "#f0b27a" }}>{err}</div>;
  if (!d) return <div style={muted}>loading…</div>;
  return (
    <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) minmax(0,1fr)", gap: 16, marginTop: 16 }}>
      <section style={{ minWidth: 0 }}>
        <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>Stalls — kept, never killed ({d.stalls_total})</h3>
        {d.stalls.length === 0 && <div style={muted}>No stall recorded.</div>}
        {d.stalls.map((r, i) => (
          <div key={i} style={box}>
            {String(r.ts ?? "").replace("T", " ").slice(0, 19)} · {r.kind}
            {r.pipeline_id != null ? ` · pipeline ${r.pipeline_id}` : ""} · {Math.round(Number(r.secs_elapsed ?? 0) / 60)} min without progress
          </div>
        ))}
      </section>
      <section style={{ minWidth: 0 }}>
        <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>Vote re-asks — never counted as no ({d.retries_total})</h3>
        {d.retries.length === 0 && <div style={muted}>No vote retry recorded.</div>}
        {d.retries.map((r, i) => (
          <div key={i} style={box}>
            {new Date(Number(r.ts_unix ?? 0) * 1000).toLocaleString()} · retry {r.attempt} after {Math.round(Number(r.wait_ms ?? 0) / 1000)} s
            {r.origin?.call_site ? ` · ${r.origin.call_site}` : ""}
          </div>
        ))}
      </section>
    </div>
  );
};

/** Every yes/no verdict (host + pipelines), rolled up per kind from judgment_samples.jsonl (2026-12-01): observed counts, never a confidence. */
const JudgmentRollup: React.FC = () => {
  const [d, setD] = useState<{ kinds: Record<string, { samples: number; yes: number; no: number; yes_rate: number; strengths: Record<string, number> }>; total: number; unreadable_lines: number; exists: boolean } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    hostGet<any>("/capture/judgment-rollup")
      .then((r) => !cancelled && setD(r))
      .catch((e) => !cancelled && setErr(e instanceof Error ? e.message : String(e)));
    return () => {
      cancelled = true;
    };
  }, []);
  if (err) return <div style={{ color: "#f0b27a" }}>{err}</div>;
  if (!d) return <div style={muted}>loading…</div>;
  const kinds = Object.entries(d.kinds ?? {});
  return (
    <section style={{ minWidth: 0, marginTop: 16 }}>
      <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>Judgments by kind ({d.total}{d.unreadable_lines ? `, ${d.unreadable_lines} unreadable lines` : ""})</h3>
      {!d.exists && <div style={muted}>No judgment sample file yet.</div>}
      {kinds.map(([k, v]) => (
        <div key={k} style={box}>
          <b>{k}</b> · {v.samples} verdicts · yes {v.yes} / no {v.no} ({(v.yes_rate * 100).toFixed(1)}% yes, observed) · strengths {Object.entries(v.strengths).map(([s, n]) => `${s}×${n}`).join(", ")}
        </div>
      ))}
    </section>
  );
};

/** Judged code relations of one project (2026-12-01): confirmed SimilarTo / AlternativeTo / Refactors / RelatesTo pairs from graphs/code_semantic_<project>.json. Read-only. */
const CodeRelations: React.FC = () => {
  const [pid, setPid] = useState<string>("");
  const [d, setD] = useState<any | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (!pid.trim()) {
      setD(null);
      return;
    }
    let cancelled = false;
    hostGet<any>(`/capture/code-relations?project_id=${encodeURIComponent(pid.trim())}`)
      .then((r) => !cancelled && (setErr(r.success === false ? String(r.error ?? "failed") : null), setD(r)))
      .catch((e) => !cancelled && setErr(e instanceof Error ? e.message : String(e)));
    return () => {
      cancelled = true;
    };
  }, [pid]);
  const label = (idx: Record<string, any> | undefined, id: string) => {
    const f = idx?.[id];
    return f ? `${f.name} (${String(f.file).split("/").pop()}:${f.lines?.[0]}-${f.lines?.[1]})` : id;
  };
  return (
    <section style={{ minWidth: 0, marginTop: 16 }}>
      <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>Judged code relations</h3>
      <input value={pid} onChange={(e) => setPid(e.target.value)} placeholder="project id" style={{ fontSize: 12, marginBottom: 8 }} />
      {err && <div style={{ color: "#f0b27a" }}>{err}</div>}
      {d && d.exists === false && <div style={muted}>No judged relations for this project yet (run JudgeProjectRelations).</div>}
      {d?.relations &&
        Object.entries<any>(d.relations).map(([rel, v]) => (
          <div key={rel} style={box}>
            <b>{rel}</b> · {v.functions} functions · {v.verdicts} verdicts · {v.edges.length} edges · {v.piece_edges.length} piece edges
            {v.unreadable?.length ? ` · ${v.unreadable.length} unreadable` : ""}
            {v.deferred_oversize?.length ? ` · ${v.deferred_oversize.length} deferred` : ""}
            {v.edges.map((e: any, i: number) => (
              <div key={i} style={{ fontSize: 11 }}>
                {label(v.functions_index, e.a)} ↔ {label(v.functions_index, e.b)}
              </div>
            ))}
            {v.piece_edges.map((e: any, i: number) => (
              <div key={`p${i}`} style={{ fontSize: 11 }}>
                {label(v.functions_index, e.a)} [{e.a_lines?.join("-")}] ↔ {label(v.functions_index, e.b)} [{e.b_lines?.join("-")}]
              </div>
            ))}
          </div>
        ))}
    </section>
  );
};

export const ReviewStoreView: React.FC = () => {
  const [kind, setKind] = useState<string>("");
  const rejected = useRows(`/capture/rejected-candidates?limit=200${kind ? `&kind=${kind}` : ""}`);
  const unparsed = useRows(`/capture/unparsed-replies?limit=100`);
  return (
    <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) minmax(0,1fr)", gap: 16 }}>
      <section style={{ minWidth: 0 }}>
        <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>Rejected candidates ({rejected.total})</h3>
        <div style={{ marginBottom: 8, fontSize: 12 }}>
          {["", "paragraph", "section", "sentence", "embedded_modality"].map((k) => (
            <button key={k || "all"} onClick={() => setKind(k)} style={{ marginRight: 6, fontSize: 11, opacity: kind === k ? 1 : 0.6 }}>
              {k || "all"}
            </button>
          ))}
        </div>
        {rejected.err && <div style={{ color: "#f0b27a" }}>{rejected.err}</div>}
        {rejected.rows === null && !rejected.err && <div style={muted}>loading…</div>}
        {rejected.rows?.length === 0 && <div style={muted}>Nothing rejected has been recorded.</div>}
        {rejected.rows?.map((r, i) => (
          <div key={i} style={box}>
            <div style={muted}>
              {String(r.ts ?? "").replace("T", " ").slice(0, 19)} · {r.kind} · rejected by {r.rejected_by} · chunk {r.chunk_index}
            </div>
            <div style={{ overflowWrap: "anywhere", marginTop: 2 }}>{String(r.covered_text ?? "")}</div>
            {r.source_path && <div style={{ ...muted, fontSize: 11 }}>{r.source_path}</div>}
          </div>
        ))}
      </section>
      <section style={{ minWidth: 0 }}>
        <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>Unparsed model replies ({unparsed.total})</h3>
        {unparsed.err && <div style={{ color: "#f0b27a" }}>{unparsed.err}</div>}
        {unparsed.rows === null && !unparsed.err && <div style={muted}>loading…</div>}
        {unparsed.rows?.length === 0 && <div style={muted}>No unparsed reply recorded.</div>}
        {unparsed.rows?.map((r, i) => (
          <div key={i} style={box}>
            <div style={muted}>
              {String(r.ts ?? r.at ?? "")} · {r.crate ?? r.pipeline ?? ""} · {r.site ?? r.call_site ?? ""}
            </div>
            <div style={{ overflowWrap: "anywhere", marginTop: 2, fontFamily: "monospace", fontSize: 11 }}>{String(r.raw ?? r.reply ?? r.response ?? "").slice(0, 600)}</div>
          </div>
        ))}
      </section>
      <div style={{ gridColumn: "1 / -1" }}>
        <StallsAndRetries />
        <JudgmentRollup />
        <CodeRelations />
      </div>
    </div>
  );
};

export default ReviewStoreView;
