/**
 * VaultChip — the Ozone Vault's lock state in the status bar, with the operator's unlock (vault design item (d), 2026-12-01).
 *
 * The host hands provider keys (e.g. OPENROUTER_API_KEY) to its pipelines only while the vault is unlocked. Unlock lives in the host's
 * memory and ends on idle expiry or restart (operator decision: never across restarts), so after every host start the operator unlocks
 * here. Operator session only: a non-operator device sees the host's refusal, not a control.
 *
 * The passphrase is held in component state only while typed, sent once, and cleared whatever the outcome. It is never stored, logged
 * or put in a URL.
 */
import React, { useCallback, useEffect, useState } from "react";
import { fetchVaultStatus, vaultLock, vaultUnlock, VaultStatus } from "../ozoneClient";

const btn: React.CSSProperties = { padding: "1px 8px", borderRadius: 6, border: "1px solid #3a5470", background: "#162434", color: "#d7e4f3", cursor: "pointer", fontSize: 11 };
const field: React.CSSProperties = { background: "#0c141c", border: "1px solid #2a3a4d", borderRadius: 6, color: "#d7e4f3", padding: "1px 6px", fontSize: 11, width: 170 };

export const VaultChip: React.FC<{ pollMs?: number }> = ({ pollMs = 15000 }) => {
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [open, setOpen] = useState(false);
  const [pass, setPass] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setStatus(await fetchVaultStatus());
    } catch {
      setStatus(null); // a host that cannot answer is shown by the connection indicator, not here
    }
  }, []);

  useEffect(() => {
    void load();
    const t = window.setInterval(() => void load(), pollMs);
    return () => window.clearInterval(t);
  }, [load, pollMs]);

  if (!status) return null;
  if (!status.success) {
    // The host refused: this device's session is not an operator session (or the route is absent on an older host).
    return <span title={status.error ?? "vault unavailable"} style={{ color: "#8fa7bf", fontSize: 11 }}>vault: operator only</span>;
  }
  if (!status.exists) {
    return <span title="No vault on this host yet. Create one at the terminal: ozone-studio vault init" style={{ color: "#8fa7bf", fontSize: 11 }}>vault: none</span>;
  }

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const p = pass;
    setPass("");
    if (!p) return;
    setBusy(true);
    try {
      const r = await vaultUnlock(p);
      setMsg(r.success ? null : r.error ?? "unlock failed");
      if (r.success) setOpen(false);
    } catch (err) {
      setMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
      void load();
    }
  };

  const lock = async () => {
    setBusy(true);
    try {
      const r = await vaultLock();
      setMsg(r.success ? null : r.error ?? "lock failed");
    } catch (err) {
      setMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
      void load();
    }
  };

  if (status.unlocked) {
    return (
      <span style={{ display: "inline-flex", gap: 6, alignItems: "center", fontSize: 11 }}>
        <span title="Unlocked in the host's memory: pipelines receive provider keys through single-use leases. Ends on idle expiry or host restart." style={{ color: "#7fd1a8" }}>
          vault unlocked
        </span>
        <button type="button" style={btn} disabled={busy} onClick={() => void lock()}>Lock</button>
        {msg && <span style={{ color: "#f0b27a" }}>{msg}</span>}
      </span>
    );
  }

  return (
    <span style={{ display: "inline-flex", gap: 6, alignItems: "center", fontSize: 11 }}>
      <button
        type="button"
        onClick={() => { setOpen((o) => !o); setMsg(null); }}
        title="The vault is locked: pipelines get no provider keys (e.g. OPENROUTER_API_KEY) until you unlock it. Unlock ends on idle expiry or host restart."
        aria-expanded={open}
        style={{ color: "#d9b45f", fontSize: 11, background: "none", border: "none", padding: 0, cursor: "pointer", font: "inherit" }}
      >
        vault locked
      </button>
      {open && (
        <form onSubmit={(e) => void submit(e)} style={{ display: "inline-flex", gap: 6, alignItems: "center" }}>
          <input
            type="password"
            autoComplete="off"
            spellCheck={false}
            aria-label="Vault master passphrase"
            placeholder="master passphrase"
            value={pass}
            onChange={(e) => setPass(e.target.value)}
            style={field}
            disabled={busy}
            autoFocus
          />
          <button type="submit" style={btn} disabled={busy || pass.length === 0}>{busy ? "…" : "Unlock"}</button>
        </form>
      )}
      {msg && <span style={{ color: "#f0b27a" }}>{msg}</span>}
    </span>
  );
};

export default VaultChip;
