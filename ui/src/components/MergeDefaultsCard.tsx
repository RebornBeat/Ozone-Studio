/**
 * MergeDefaultsCard — "Merge new shipped defaults" for the jurisdiction policy (POST /jurisdiction/policy/merge_defaults).
 *
 * A saved policy predates later shipped rows (new vendor/CLI providers, sidecar egress rows, new requirements). Nothing merges on its own:
 * the operator previews the diff (nothing is written), then applies it as ONE versioned policy row. Existing rows are never overwritten.
 */
import React, { useState } from "react";
import { JurisdictionMergeDiff, mergeJurisdictionDefaults } from "../ozoneClient";

const card: React.CSSProperties = { border: "1px solid #2a3a4d", borderRadius: 8, padding: 12, background: "#101923" };
const btn: React.CSSProperties = { padding: "3px 10px", borderRadius: 6, border: "1px solid #3a5470", background: "#162434", color: "#d7e4f3", cursor: "pointer", fontSize: 12.5, marginRight: 8 };

export const MergeDefaultsCard: React.FC<{ onDone?: () => void }> = ({ onDone }) => {
  const [diff, setDiff] = useState<JurisdictionMergeDiff | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const preview = async () => {
    setBusy(true);
    try {
      const r = await mergeJurisdictionDefaults(true);
      if (r.success && r.merge?.added) { setDiff(r.merge); setMsg(r.merge.changed ? null : "Nothing to merge: this policy already has every shipped row."); }
      else setMsg(`Preview failed: ${r.error ?? "unknown error"}`);
    } catch (e: any) { setMsg(`Preview failed: ${String(e?.message ?? e)}`); }
    setBusy(false);
  };
  const apply = async () => {
    setBusy(true);
    try {
      const r = await mergeJurisdictionDefaults(false);
      if (r.success && r.merge) { setMsg(r.merge.changed ? `Merged into policy version ${r.merge.to_version}` : "Nothing to merge."); setDiff(null); onDone?.(); }
      else setMsg(`Not merged: ${r.error ?? "unknown error"}`);
    } catch (e: any) { setMsg(`Not merged: ${String(e?.message ?? e)}`); }
    setBusy(false);
  };

  return (
    <div style={card}>
      <div className="omono" style={{ fontWeight: 600, marginBottom: 6 }}>Merge new shipped defaults</div>
      <div style={{ fontSize: 12.5, color: "#c9d6e6", marginBottom: 8 }}>
        Adds only the shipped provider, sidecar-egress and requirement rows this saved policy does not have. Your own rows are never changed.
        A new requirement stays unaccepted until you accept it.
      </div>
      <button style={btn} disabled={busy} onClick={preview}>Preview changes</button>
      {diff && diff.changed && <button style={btn} disabled={busy} onClick={apply}>Merge into policy</button>}
      {msg && <div style={{ marginTop: 8, color: "#9fd4b4", fontSize: 12.5 }}>{msg}</div>}
      {diff && diff.changed && (
        <div style={{ marginTop: 8, fontSize: 12.5, color: "#c9d6e6" }}>
          {diff.added.providers.length > 0 && (<div><strong>Providers to add ({diff.added.providers.length})</strong>{diff.added.providers.map((p) => (<div key={p.endpoint_contains} className="omono">{p.endpoint_contains} → {p.region}</div>))}</div>)}
          {diff.added.tool_egress.length > 0 && (<div><strong>Sidecar egress rows ({diff.added.tool_egress.length})</strong>{diff.added.tool_egress.map((t) => (<div key={t.tool_prefix} className="omono">{t.tool_prefix}* → {t.destination}</div>))}</div>)}
          {diff.added.requirements.length > 0 && (<div><strong>Requirements to add ({diff.added.requirements.length})</strong>{diff.added.requirements.map((r) => (<div key={r.key}>{r.title} <span className="omono">v{r.version}</span></div>))}</div>)}
        </div>
      )}
    </div>
  );
};

export default MergeDefaultsCard;
