/**
 * PairingPanel — multi-device onboarding, the phone as authenticator.
 * QR flow + the host's device registry, on the shared design system.
 */
import React, { useCallback, useEffect, useRef, useState } from "react";
import QRCode from "qrcode";
import {
  DeviceInfo,
  DeviceKey,
  decideDeviceKey,
  listDeviceKeys,
  listDevices,
  pairingStatus,
  startPairing,
} from "../ozoneClient";

type Phase = "idle" | "waiting" | "approved" | "error";

export const PairingPanel: React.FC = () => {
  const [phase, setPhase] = useState<Phase>("idle");
  const [code, setCode] = useState("");
  const [qrDataUrl, setQrDataUrl] = useState("");
  const [approveUrl, setApproveUrl] = useState("");
  const [expiresAt, setExpiresAt] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [keys, setKeys] = useState<DeviceKey[]>([]);
  const [keyNote, setKeyNote] = useState("");
  const pairingIdRef = useRef<string>("");
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null);

  const refreshDevices = useCallback(async () => {
    try {
      const out = await listDevices();
      setDevices(out.devices ?? []);
    } catch {
      setDevices([]);
    }
  }, []);

  const refreshKeys = useCallback(async () => {
    try {
      const out = await listDeviceKeys();
      if (out?.success === false) {
        setKeyNote(out.error ?? "Device keys are visible to the operator key only.");
        setKeys([]);
      } else {
        setKeyNote("");
        setKeys(out.keys ?? []);
      }
    } catch (e: any) {
      setKeyNote(e?.message ?? "Could not load device keys");
    }
  }, []);

  const decideKey = async (k: DeviceKey, approve: boolean, operator = false) => {
    setKeyNote("");
    try {
      const out = await decideDeviceKey(k.public_key_hex, approve, { operator });
      if (out?.success === false) throw new Error(out.error ?? "Could not record the decision");
      await refreshKeys();
    } catch (e: any) {
      setKeyNote(e?.message ?? "Could not record the decision");
    }
  };

  useEffect(() => {
    refreshKeys();
    refreshDevices();
    return () => {
      if (pollRef.current) clearInterval(pollRef.current);
    };
  }, [refreshDevices]);

  const beginPairing = async () => {
    setError("");
    try {
      const session = await startPairing("Desktop / Web UI");
      pairingIdRef.current = session.pairing_id;
      setCode(session.code);
      setApproveUrl(session.approve_url);
      setExpiresAt(session.expires_at);
      // QR generation failure must be LOUD: a missing QR with no message
      // looks like a hung panel (this used to swallow the error into an
      // empty data-URL and proceed silently).
      let url = "";
      try {
        url = await QRCode.toDataURL(session.approve_url, {
          width: 220,
          margin: 1,
          color: { dark: "#0b0e14", light: "#ffffff" },
        });
      } catch (qrErr: any) {
        setPhase("error");
        setError(
          `QR generation failed: ${qrErr?.message ?? "unknown QRCode error"} — approve manually at ${session.approve_url}`,
        );
        return;
      }
      setQrDataUrl(url);
      setPhase("waiting");

      if (pollRef.current) clearInterval(pollRef.current);
      pollRef.current = setInterval(async () => {
        try {
          const st = await pairingStatus(pairingIdRef.current);
          if (st.status === "approved" && st.session_token) {
            clearInterval(pollRef.current!);
            try {
              localStorage.setItem("ozone_session_token", st.session_token);
              localStorage.setItem("ozone_device_id", String(st.device_id ?? ""));
            } catch {
              /* storage unavailable — token still valid for this tab */
            }
            setPhase("approved");
            refreshDevices();
          } else if (st.status === "expired" || st.status === "unknown") {
            clearInterval(pollRef.current!);
            setPhase("error");
            setError("Pairing window expired — start again.");
          }
        } catch {
          /* transient — keep polling */
        }
      }, 1500);
    } catch (e: any) {
      setPhase("error");
      setError(e?.message ?? "Failed to start pairing");
    }
  };

  return (
    <div className="opanel">
      <div className="opanel-head">
        <span className="odot ok" />
        <span className="opanel-title">Devices</span>
      </div>
      <p className="opanel-sub">
        Every device paired to this host, plus the pairing flow itself: your
        phone is the authenticator — scan, approve, and this device holds a
        real session, same store as key-based logins, nothing typed anywhere.
      </p>

      {phase === "idle" && (
        <button className="obtn primary" onClick={beginPairing}>
          Pair this device
        </button>
      )}

      {phase === "waiting" && (
        <div
          style={{
            display: "flex",
            gap: 24,
            alignItems: "center",
            flexWrap: "wrap",
          }}
        >
          <div
            style={{
              background: "#fff",
              padding: 10,
              borderRadius: 12,
              lineHeight: 0,
            }}
          >
            {qrDataUrl && (
              <img src={qrDataUrl} alt="Pairing QR" width={196} height={196} />
            )}
          </div>
          <div>
            <div style={{ color: "var(--color-text-muted)", fontSize: 13, marginBottom: 6 }}>
              Scan with your phone, then approve on it.
            </div>
            <div
              style={{
                fontFamily: "ui-monospace, monospace",
                fontSize: 28,
                letterSpacing: 6,
                color: "#6ec3ff",
                marginBottom: 8,
              }}
            >
              {code}
            </div>
            <div style={{ color: "#66748a", fontSize: 12, marginBottom: 8 }}>
              {expiresAt
                ? `Valid until ${new Date(expiresAt * 1000).toLocaleTimeString()}`
                : ""}{" "}
              · waiting for approval…
            </div>
            {/* Camera can't scan? Open the link on the phone directly. */}
            <div style={{ fontSize: 12 }}>
              <span style={{ color: "var(--color-text-muted)" }}>No camera? Open on your phone: </span>
              <a
                href={approveUrl}
                target="_blank"
                rel="noreferrer"
                style={{ color: "#6ec3ff", wordBreak: "break-all" }}
              >
                {approveUrl}
              </a>
            </div>
          </div>
        </div>
      )}

      {phase === "approved" && (
        <div style={{ color: "#4ade80", fontSize: 14 }}>
          ✓ Device paired — session active on this host.{" "}
          <button
            className="obtn subtle"
            onClick={() => {
              setPhase("idle");
              refreshDevices();
            }}
          >
            Pair another
          </button>
        </div>
      )}

      {phase === "error" && (
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <span style={{ color: "#f87171", fontSize: 13 }}>{error}</span>
          <button className="obtn subtle" onClick={() => setPhase("idle")}>
            Back
          </button>
        </div>
      )}

      <h4
        style={{
          margin: "20px 0 8px",
          color: "#aebdce",
          fontSize: 12,
          textTransform: "uppercase",
          letterSpacing: 0.7,
        }}
      >
        Paired Devices ({devices.length})
      </h4>
      {devices.length === 0 ? (
        <div className="oempty">
          No devices yet — pair this one, or scan from the phone to anchor the
          registry.
        </div>
      ) : (
        <table className="otable">
          <thead>
            <tr>
              <th>ID</th>
              <th>Name</th>
              <th>Type</th>
              <th>Last seen</th>
            </tr>
          </thead>
          <tbody>
            {devices.map((d) => (
              <tr key={d.device_id}>
                <td className="omono">{d.device_id}</td>
                <td style={{ color: "#e8eef6" }}>{d.device_name}</td>
                <td>
                  <span className="ochip cat">{d.device_type}</span>
                </td>
                <td style={{ opacity: 0.75 }}>
                  {new Date(d.last_seen * 1000).toLocaleString()}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <h4 style={{ margin: "18px 0 6px" }}>Device keys ({keys.length})</h4>
      <p style={{ opacity: 0.75, fontSize: 12.5, margin: "0 0 8px" }}>
        On a strict host an unknown device key does not get in on its own: it is listed here as pending, and no session is issued until you approve it.
        The first key a strict host ever sees becomes the operator key — check that it is yours.
      </p>
      {keyNote && <div className="oempty">{keyNote}</div>}
      {keys
        .filter((k) => k.status === "approved" && (k.origin ?? "").startsWith("trust-on-first-use") && k.decided_by === "host")
        .map((k) => (
          <div key={`tofu-${k.public_key_hex}`} role="alert" style={{ border: "1px solid #a35a2a", borderRadius: 8, padding: "8px 10px", margin: "0 0 10px", background: "#1b1410" }}>
            <strong>Check this key is yours.</strong> This host had no approved key, so the first key that signed in ({k.public_key_hex.slice(0, 16)}…)
            was let in as the operator key without asking. If it is not yours, revoke it and set <span className="omono">OZONE_APPROVED_KEYS</span> to your own key.{" "}
            <button className="obtn" onClick={() => decideKey(k, true, true)}>This is my key</button>
          </div>
        ))}
      {keys.length === 0 && !keyNote ? (
        <div className="oempty">No device keys recorded yet.</div>
      ) : (
        <table className="otable">
          <thead>
            <tr><th>Key</th><th>Status</th><th>Name</th><th>First seen</th><th></th></tr>
          </thead>
          <tbody>
            {keys.map((k) => (
              <tr key={k.public_key_hex}>
                <td className="omono">{k.public_key_hex.slice(0, 16)}…</td>
                <td>
                  <span className="ochip cat">{k.status}{k.operator ? " · operator" : ""}</span>
                </td>
                <td>{k.name || ""}</td>
                <td style={{ opacity: 0.75 }}>{k.first_seen ? new Date(k.first_seen * 1000).toLocaleString() : ""}</td>
                <td>
                  {k.status !== "approved" && (
                    <button className="obtn" onClick={() => decideKey(k, true)}>Approve</button>
                  )}{" "}
                  {k.status !== "approved" && (
                    <button className="obtn" onClick={() => decideKey(k, true, true)}>Approve as operator</button>
                  )}{" "}
                  {k.status !== "revoked" && (
                    <button className="obtn" onClick={() => decideKey(k, false)}>Revoke</button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
};

export default PairingPanel;
