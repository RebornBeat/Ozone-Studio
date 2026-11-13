/**
 * UsageLimitsPanel — OPT-IN usage limits (GET/POST /usage/limits). None is established by default: an empty configuration means unlimited and
 * nothing is counted. Two classes with separate keys: MCP tools/servers and non-MCP providers/models. When a limit YOU set is reached, the
 * call is HELD (the walk pauses and retries) until the window rolls or you raise/remove the limit — it is never dropped, never moved to
 * another provider, and nothing is ever created automatically.
 */
import React, { useCallback, useEffect, useState } from "react";
import { UsageLimit, UsageLimitsConfig, UsageLimitsState, fetchUsageLimits, saveUsageLimits } from "../ozoneClient";

type Row = { key: string; per_hour: string; per_day: string };
type ClassForm = { def_hour: string; def_day: string; rows: Row[] };

const toNum = (v: string): number | null => {
  const t = v.trim();
  if (t === "") return null;
  const n = Math.floor(Number(t));
  return Number.isFinite(n) && n >= 0 ? n : null;
};
const fromClass = (c: { default?: UsageLimit | null; keys: Record<string, UsageLimit> } | undefined): ClassForm => ({
  def_hour: c?.default?.per_hour != null ? String(c.default.per_hour) : "",
  def_day: c?.default?.per_day != null ? String(c.default.per_day) : "",
  rows: Object.entries(c?.keys ?? {}).map(([key, l]) => ({ key, per_hour: l.per_hour != null ? String(l.per_hour) : "", per_day: l.per_day != null ? String(l.per_day) : "" })),
});
const toClass = (f: ClassForm) => {
  const def = { per_hour: toNum(f.def_hour), per_day: toNum(f.def_day) };
  const keys: Record<string, UsageLimit> = {};
  for (const r of f.rows) {
    const k = r.key.trim();
    const l = { per_hour: toNum(r.per_hour), per_day: toNum(r.per_day) };
    if (k && (l.per_hour != null || l.per_day != null)) keys[k] = l;
  }
  return { default: def.per_hour != null || def.per_day != null ? def : null, keys };
};

const ClassEditor: React.FC<{ title: string; hint: string; value: ClassForm; onChange: (v: ClassForm) => void }> = ({ title, hint, value, onChange }) => (
  <div className="ocard">
    <h4>{title}</h4>
    <p style={{ color: "var(--color-text-muted)", fontSize: 12, margin: "0 0 8px" }}>{hint}</p>
    <div className="ofield">
      <label>Default for this class (empty = no limit)</label>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <input id={`${title}-def-h`} className="oinput" style={{ width: 120 }} placeholder="per hour" value={value.def_hour} onChange={(e) => onChange({ ...value, def_hour: e.target.value })} />
        <input id={`${title}-def-d`} className="oinput" style={{ width: 120 }} placeholder="per day" value={value.def_day} onChange={(e) => onChange({ ...value, def_day: e.target.value })} />
      </div>
    </div>
    <div className="ofield">
      <label>Per key (exact name, or a prefix ending in *)</label>
      {value.rows.map((r, i) => (
        <div key={i} style={{ display: "flex", gap: 8, flexWrap: "wrap", marginBottom: 4 }}>
          <input className="oinput" style={{ flex: "1 1 180px", minWidth: 0 }} placeholder="key" value={r.key} onChange={(e) => onChange({ ...value, rows: value.rows.map((x, j) => (j === i ? { ...x, key: e.target.value } : x)) })} />
          <input className="oinput" style={{ width: 100 }} placeholder="per hour" value={r.per_hour} onChange={(e) => onChange({ ...value, rows: value.rows.map((x, j) => (j === i ? { ...x, per_hour: e.target.value } : x)) })} />
          <input className="oinput" style={{ width: 100 }} placeholder="per day" value={r.per_day} onChange={(e) => onChange({ ...value, rows: value.rows.map((x, j) => (j === i ? { ...x, per_day: e.target.value } : x)) })} />
          <button className="obtn" onClick={() => onChange({ ...value, rows: value.rows.filter((_, j) => j !== i) })} aria-label="Remove this limit">Remove</button>
        </div>
      ))}
      <button className="obtn" onClick={() => onChange({ ...value, rows: [...value.rows, { key: "", per_hour: "", per_day: "" }] })}>Add a limit</button>
    </div>
  </div>
);

export const UsageLimitsPanel: React.FC = () => {
  const [data, setData] = useState<UsageLimitsState | null>(null);
  const [mcp, setMcp] = useState<ClassForm>({ def_hour: "", def_day: "", rows: [] });
  const [nonMcp, setNonMcp] = useState<ClassForm>({ def_hour: "", def_day: "", rows: [] });
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = useCallback(async (resetForm: boolean) => {
    try {
      const r = await fetchUsageLimits();
      setData(r);
      if (resetForm) {
        setMcp(fromClass(r.state.limits.mcp));
        setNonMcp(fromClass(r.state.limits.non_mcp));
      }
      setErr(null);
    } catch (e: any) {
      setErr(String(e?.message ?? e));
    }
  }, []);
  useEffect(() => {
    load(true);
    const t = setInterval(() => load(false), 15000);
    return () => clearInterval(t);
  }, [load]);

  const save = async () => {
    const cfg: UsageLimitsConfig = { mcp: toClass(mcp), non_mcp: toClass(nonMcp) };
    const r = await saveUsageLimits(cfg);
    setMsg(r.success ? "Saved. Held calls re-check now." : `Failed: ${r.error}`);
    load(true);
  };
  const clearAll = async () => {
    const r = await saveUsageLimits({ mcp: { default: null, keys: {} }, non_mcp: { default: null, keys: {} } });
    setMsg(r.success ? "All limits removed (unlimited)." : `Failed: ${r.error}`);
    load(true);
  };

  return (
    <div className="ocards">
      <div className="ocard">
        <h4>Usage limits (optional)</h4>
        <p style={{ color: "var(--color-text-muted)", fontSize: 12, margin: 0 }}>
          None is set by default: nothing is counted and nothing is limited. If you set one and it is reached, the call is held and retried
          until the window rolls or you change the limit. It is never dropped and never moved to another provider.
          {data && !data.state.any_established ? " No limit is established right now." : ""}
        </p>
        {err && <p style={{ color: "var(--color-danger, #e66)" }}>{err}</p>}
      </div>
      <ClassEditor title="MCP tools and servers" hint="Keys: a tool name, a prefix like geo_*, agent:<name>, or server:<endpoint>." value={mcp} onChange={setMcp} />
      <ClassEditor title="Providers and models (non-MCP)" hint="Keys: a model name, an endpoint host, a provider such as cli:codex, or a prefix ending in *." value={nonMcp} onChange={setNonMcp} />
      {data && data.state.rules.length > 0 && (
        <div className="ocard">
          <h4>Current use</h4>
          {data.state.rules.map((r) => (
            <div key={`${r.class}:${r.rule}`} style={{ fontSize: 12.5, marginBottom: 4 }}>
              <strong>{r.class === "mcp" ? "MCP" : "Provider"}</strong> · {r.rule}: {r.used_hour}{r.per_hour != null ? ` / ${r.per_hour}` : ""} this hour · {r.used_day}{r.per_day != null ? ` / ${r.per_day}` : ""} today
              {r.held ? " · HELD (limit reached)" : ""}
            </div>
          ))}
        </div>
      )}
      <div className="osave-row">
        <button className="obtn primary" onClick={save}>Save limits</button>
        <button className="obtn" onClick={clearAll}>Remove all limits</button>
        {msg && <span className="osaved">{msg}</span>}
      </div>
    </div>
  );
};

export default UsageLimitsPanel;
