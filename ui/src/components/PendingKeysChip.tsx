/**
 * PendingKeysChip — status-bar chip: device keys waiting for the operator's approval (strict hosts do not enrol an unknown key on their own).
 * Renders nothing while none is pending (or when this session may not list keys). Click opens the Devices tab (#devices) where Approve / Reject live.
 */
import React, { useEffect, useState } from "react";
import { listDeviceKeys } from "../ozoneClient";
import { openDeepLink } from "../deepLinks";

export const PendingKeysChip: React.FC<{ pollMs?: number }> = ({ pollMs = 10000 }) => {
  const [pending, setPending] = useState(0);
  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      try {
        const r = await listDeviceKeys();
        if (!cancelled) setPending(r.success && r.keys ? r.keys.filter((k) => k.status === "pending").length : 0);
      } catch {
        if (!cancelled) setPending(0); // a host that cannot answer is shown by the connection indicator, not here
      }
    };
    void load();
    const t = window.setInterval(() => void load(), pollMs);
    return () => {
      cancelled = true;
      window.clearInterval(t);
    };
  }, [pollMs]);
  if (pending === 0) return null;
  return (
    <button
      type="button"
      onClick={() => openDeepLink("devices")}
      title="A device key asked for access and waits for your approval. Click to open Devices (#devices) and approve or reject it. Nothing is let in on its own."
      aria-label={`${pending} device key${pending === 1 ? "" : "s"} awaiting approval — open Devices`}
      style={{ color: "#d9b45f", fontSize: 11, background: "none", border: "none", padding: 0, cursor: "pointer", font: "inherit" }}
    >
      🔑 {pending} key{pending === 1 ? "" : "s"} awaiting approval
    </button>
  );
};

export default PendingKeysChip;
