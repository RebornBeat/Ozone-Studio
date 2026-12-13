// The meta chain and the per-workspace chains (2026-12-13). The global walk chain is edited by the card above this one.
// An empty chain means NO fallback. A workspace with no entry here follows the global chain.
import React, { useState } from "react";

export interface Chain {
  order?: string[];
  free_only?: boolean;
}

interface Model {
  identifier: string;
  name?: string;
}

function ChainRows({ chain, models, onChange }: { chain: Chain; models: Model[]; onChange: (c: Chain) => void }) {
  const order = chain.order ?? [];
  const set = (next: string[]) => onChange({ ...chain, order: next });
  const move = (i: number, delta: number) => {
    const j = i + delta;
    if (j < 0 || j >= order.length) return;
    const next = [...order];
    [next[i], next[j]] = [next[j], next[i]];
    set(next);
  };
  return (
    <>
      {order.length === 0 ? (
        <div className="oempty">Empty: no fallback.</div>
      ) : (
        <table className="otable">
          <tbody>
            {order.map((id, i) => (
              <tr key={id}>
                <td className="omono">{i + 1}</td>
                <td className="omono">{id}</td>
                <td>
                  <button className="obtn" onClick={() => move(i, -1)} disabled={i === 0}>↑</button>{" "}
                  <button className="obtn" onClick={() => move(i, 1)} disabled={i === order.length - 1}>↓</button>{" "}
                  <button className="obtn" onClick={() => set(order.filter((x) => x !== id))}>✕</button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <div className="ofield" style={{ marginTop: 8 }}>
        <label>Add to the chain</label>
        <select className="oinput" value="" onChange={(e) => e.target.value && set([...order, e.target.value])}>
          <option value="">Choose a registered model…</option>
          {models
            .filter((m) => !order.includes(m.identifier))
            .map((m) => (
              <option key={m.identifier} value={m.identifier}>
                {m.name} ({m.identifier})
              </option>
            ))}
        </select>
      </div>
      <label className="otoggle" style={{ marginTop: 6 }}>
        <input type="checkbox" checked={chain.free_only ?? false} onChange={(e) => onChange({ ...chain, free_only: e.target.checked })} />
        <span>Free models only</span>
      </label>
    </>
  );
}

export default function ModelChainEditor(props: {
  models: Model[];
  meta: Chain;
  onMeta: (c: Chain) => void;
  globalChain: Chain;
  /** workspace id → its own chain; null = remove the entry on save */
  workspaces: Record<string, Chain | null>;
  onWorkspaces: (w: Record<string, Chain | null>) => void;
}) {
  const [newId, setNewId] = useState("");
  const hint = { color: "var(--color-text-muted)", fontSize: 12, margin: "0 0 8px" } as const;
  const own = Object.entries(props.workspaces).filter((e): e is [string, Chain] => e[1] !== null);
  return (
    <>
      <div className="ocard">
        <h4>🔗 Background (meta) chain</h4>
        <p style={hint}>Used by background loops. Empty: they use the configured base model only. Press Save to apply.</p>
        <ChainRows chain={props.meta} models={props.models} onChange={props.onMeta} />
      </div>
      <div className="ocard">
        <h4>🔗 Workspace chains</h4>
        <p style={hint}>A workspace listed here follows its own order instead of the global one. An empty order means no fallback there.</p>
        {own.map(([id, chain]) => (
          <div key={id} style={{ marginBottom: 12 }}>
            <strong>Workspace {id}</strong>{" "}
            <button className="obtn" onClick={() => props.onWorkspaces({ ...props.workspaces, [id]: null })}>
              Follow global
            </button>
            <ChainRows chain={chain} models={props.models} onChange={(c) => props.onWorkspaces({ ...props.workspaces, [id]: c })} />
          </div>
        ))}
        <div className="ofield">
          <label>Workspace id</label>
          <input className="oinput" value={newId} onChange={(e) => setNewId(e.target.value.replace(/\D/g, ""))} />
        </div>
        <button
          className="obtn"
          disabled={!newId || !!props.workspaces[newId]}
          onClick={() => {
            props.onWorkspaces({ ...props.workspaces, [newId]: { order: [...(props.globalChain.order ?? [])], free_only: props.globalChain.free_only ?? false } });
            setNewId("");
          }}
        >
          Give this workspace its own chain
        </button>
      </div>
    </>
  );
}
