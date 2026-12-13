/**
 * PendingReviewModal — the ONLY place a human decides a gate: reviews the
 * host marks human-actionable (jurisdiction RequireConfirmation). Consciousness
 * /meta gates are never shown here as a decision; they await meta.
 * Resolving calls /consciousness/reviews/resolve, which resumes the walk.
 */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { fetchPendingReviews, resolveReview, type PendingReviewRow } from "../ozoneClient";

const isHuman = (r: PendingReviewRow) =>
  r.resolver === "human" || (r.review_kind ?? "").toLowerCase().includes("jurisdiction") ||
  (r.decision ?? "").toLowerCase().includes("confirm");

export const PendingReviewModal: React.FC = () => {
  const [rows, setRows] = useState<PendingReviewRow[]>([]);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const seen = useRef<Set<string>>(new Set());

  const refresh = useCallback(async () => {
    try {
      const r = await fetchPendingReviews();
      const human = (r.rows ?? []).filter(isHuman);
      setRows(human);
      const fresh = human.some((x) => {
        const id = x.review_id ?? x.id ?? "";
        if (seen.current.has(id)) return false;
        seen.current.add(id);
        return true;
      });
      if (fresh) setOpen(true);
    } catch {
      /* route gated/absent: stay silent, no invented state */
    }
  }, []);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 10000);
    const onOpen = () => setOpen(true);
    window.addEventListener("ozone:open-pending-reviews", onOpen);
    return () => { clearInterval(t); window.removeEventListener("ozone:open-pending-reviews", onOpen); };
  }, [refresh]);

  const resolve = async (r: PendingReviewRow, decision: "Proceed" | "Decline") => {
    const id = r.review_id ?? r.id;
    if (!id) return;
    setBusy(id); setErr(null);
    try {
      const res = await resolveReview(id, decision);
      if (res?.error) setErr(String(res.error));
      await refresh();
    } catch (e: any) {
      setErr(e?.message ?? String(e));
    } finally { setBusy(null); }
  };

  if (!open || rows.length === 0) return null;
  return (
    <div style={{ position: "fixed", inset: 0, background: "rgba(0,0,0,.55)", zIndex: 9999, display: "flex", alignItems: "center", justifyContent: "center" }}>
      <div className="ocard" style={{ width: 640, maxWidth: "92vw", maxHeight: "82vh", overflow: "auto" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, marginBottom: 10 }}>
          <h4 style={{ margin: 0 }}>Confirmation required ({rows.length})</h4>
          <button className="obtn subtle" onClick={() => setOpen(false)}>Later</button>
        </div>
        {err && <div role="alert" style={{ color: "#ff8a8a", marginBottom: 8 }}>{err}</div>}
        {rows.map((r) => {
          const id = r.review_id ?? r.id ?? "";
          const when = r.ts ? new Date(r.ts) : null;
          // the gate could not judge every part: the person is asked because the judgement failed, not because it said no
          const unjudged = /produced a valid judgment/.test(r.reasoning_preview ?? "");
          return (
            <div key={id} style={{ borderTop: "1px solid #223046", padding: "12px 0" }}>
              <div style={{ display: "flex", justifyContent: "space-between", gap: 8, opacity: 0.7, fontSize: 12 }}>
                <span>{r.review_kind ?? "review"}</span>
                <span>{when && !Number.isNaN(when.getTime()) ? when.toLocaleString() : r.ts}</span>
              </div>
              <div style={{ margin: "6px 0", lineHeight: 1.45 }}>{r.task_summary_preview ?? "(no summary recorded)"}</div>
              {r.reasoning_preview && (
                <div style={{ color: unjudged ? "#ffcf6e" : undefined, opacity: unjudged ? 1 : 0.8, fontSize: 12 }}>
                  {unjudged ? "Not judged automatically: " : ""}{r.reasoning_preview}
                </div>
              )}
              <div style={{ marginTop: 10, display: "flex", gap: 8, justifyContent: "flex-end" }}>
                <button className="obtn" disabled={busy === id} onClick={() => resolve(r, "Decline")}>Decline</button>
                <button className="obtn primary" disabled={busy === id} onClick={() => resolve(r, "Proceed")}>Proceed</button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};

export default PendingReviewModal;
