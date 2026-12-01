/**
 * PrivacyChip — the PRIVACY indicator (E8 / T8 / S13, operator 2026-12-01: "local only is the privacy indicator … one for p2p and another
 * for privacy"). Separate from the P2P connection chip. It shows "Local only" ONLY while every model call in the host's recent window stayed
 * on this device (BitNet / llama-cli / a loopback keep-warm server / a custom endpoint declared local); otherwise it names the off-device
 * destinations (OpenRouter and other remote APIs, an agent as model such as claude-code, a non-loopback keep-warm server). Source:
 * GET /privacy/status (the host's own destination classifier; no content). No calls yet is shown as such — never as "local".
 */
import React, { useEffect, useState } from "react";
import { fetchPrivacyStatus, PrivacySummary } from "../ozoneClient";

export const PrivacyChip: React.FC<{ pollMs?: number }> = ({ pollMs = 15000 }) => {
  const [p, setP] = useState<PrivacySummary | null>(null);
  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      try {
        const r = await fetchPrivacyStatus();
        if (!cancelled && r.success && r.privacy) setP(r.privacy);
      } catch {
        /* a host that cannot answer is shown by the connection indicator */
      }
    };
    void load();
    const t = window.setInterval(() => void load(), pollMs);
    return () => {
      cancelled = true;
      window.clearInterval(t);
    };
  }, [pollMs]);
  if (!p) return null;
  const mins = Math.round(p.window_secs / 60);
  if (p.state === "no_calls_yet" || p.state === "no_recent_calls") {
    return (
      <span style={{ color: "#8fa7bf", fontSize: 11 }} title={`No model calls in the last ${mins} min — nothing to report on privacy yet (not the same as local only).`}>
        ◌ no model calls
      </span>
    );
  }
  if (p.state === "local_only") {
    const what = p.local.map((d) => `${d.label} (${d.count})`).join(", ");
    return (
      <span style={{ color: "#7fd1a8", fontSize: 11 }} title={`Every model call in the last ${mins} min stayed on this device: ${what}`}>
        ● Local only
      </span>
    );
  }
  const names = Array.from(new Set(p.off_device.map((d) => d.label))).slice(0, 3).join(", ");
  const detail = p.off_device
    .map((d) => `${d.label} → ${d.region} (${d.kind}, ${d.count} call${d.count === 1 ? "" : "s"}, last ${new Date(d.last_ms).toLocaleTimeString()})`)
    .join("\n");
  return (
    <span style={{ color: "#f0b27a", fontSize: 11 }} title={`Model calls in the last ${mins} min LEFT this device:\n${detail}`}>
      ◐ Off-device: {names}
      {p.off_device.length > 3 ? " …" : ""}
    </span>
  );
};

export default PrivacyChip;
