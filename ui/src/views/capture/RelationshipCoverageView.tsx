/**
 * J16 (2026-12-03) — RELATIONSHIP COVERAGE: for every modality, which declared edge types some code path constructs, which are derived by rule, and which are reserved with a
 * recorded reason. Data: `graphRenderers/emittedEdgeTypes.json`, generated from the pipelines by tools/relationship_audit/gen_ui_emitted_edges.py (a static scan: "constructed"
 * says code exists, NOT that any graph on this machine holds such an edge). Zero-edge graphs are not shown: that needs the recorded graphs.
 */
import React, { useState } from "react";
import emitted from "../../graphRenderers/emittedEdgeTypes.json";

type Info = { emitted: string[]; derived_by_rule?: string[]; never_emitted: string[]; reserved?: Record<string, string> };
const DATA = emitted as unknown as Record<string, Info>;
const muted: React.CSSProperties = { color: "#8fa7bf" };
const cell: React.CSSProperties = { padding: "3px 10px", borderBottom: "1px solid #22303f", textAlign: "right" };

export const RelationshipCoverageView: React.FC = () => {
  const [open, setOpen] = useState<string>("");
  const rows = Object.entries(DATA).sort(([a], [b]) => a.localeCompare(b));
  const info = open ? DATA[open] : undefined;
  return (
    <div style={{ fontSize: 12 }}>
      <div style={{ ...muted, marginBottom: 8 }}>Static scan of the pipeline code. "Constructed" means a code path builds the edge, not that a graph here contains one.</div>
      <div style={{ overflowX: "auto" }}>
        <table style={{ borderCollapse: "collapse" }}>
          <thead>
            <tr>
              {["modality", "constructed", "of which derived by rule", "reserved", "neither"].map((h) => (
                <th key={h} style={cell}>{h}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map(([m, v]) => {
              const reserved = v.reserved ?? {};
              const neither = v.never_emitted.filter((t) => !(t in reserved));
              return (
                <tr key={m} onClick={() => setOpen(open === m ? "" : m)} style={{ cursor: "pointer", opacity: open && open !== m ? 0.55 : 1 }}>
                  <td style={{ ...cell, textAlign: "left" }}>{m}</td>
                  <td style={cell}>{v.emitted.length}</td>
                  <td style={cell}>{v.derived_by_rule?.length ?? 0}</td>
                  <td style={cell}>{Object.keys(reserved).length}</td>
                  <td style={{ ...cell, color: neither.length ? "#f0b27a" : undefined }}>{neither.length}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {info && (
        <div style={{ marginTop: 12 }}>
          <h3 style={{ fontSize: 14, margin: "0 0 6px" }}>{open}</h3>
          <div style={{ marginBottom: 8, overflowWrap: "anywhere" }}>{info.emitted.join(", ") || "no constructed type"}</div>
          {Object.entries(info.reserved ?? {}).map(([t, why]) => (
            <div key={t} style={{ marginBottom: 3 }}>
              <strong>{t}</strong> <span style={muted}>reserved: {why}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

export default RelationshipCoverageView;
