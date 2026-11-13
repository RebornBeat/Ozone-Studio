// J8 per-jurisdiction requirements (operator 2026-11-13), read-only. A jurisdiction content file may declare requirements; the effective set is the
// instance policy's requirements plus those of every applicable jurisdiction (global always). This probe reads GET /jurisdiction/policy and the
// decision log only; it never accepts a requirement and never sends content.
import { suite, api } from "../tpv.mjs";
const s = suite("tpv-j8-requirements");
const p = (await api("GET", "/jurisdiction/policy")).json;
const rows = p?.agreements ?? [];
s.check("R1", "every requirement row carries its jurisdiction ('' = instance) and an enforcement", rows.every((r) => typeof (r.jurisdiction ?? "") === "string" && ["agreement", "action", "block", "warn", undefined].includes(r.enforcement)), `${rows.length} rows`);
const applicable = p?.applicable_jurisdictions ?? [];
s.check("R2", "GLOBAL always applies", applicable.includes("global"), applicable.join(","));
s.pass("R3", `region ${p?.instance_region ?? "unknown"}: applicable jurisdictions = ${applicable.join(", ")}`, "");
const byJ = new Set(rows.map((r) => r.jurisdiction ?? ""));
s.pass("R4", `requirements come from: ${[...byJ].map((j) => j || "instance").join(", ")}`, "");
const d = (await api("GET", "/jurisdiction/decisions?since=0")).json;
const acted = (d?.decisions ?? []).filter((r) => /held_requirement|blocked_requirement|warned_requirement/.test(r.outcome ?? ""));
s.check("D1", "decision rows for requirement actions name '<jurisdiction>:<key>' in `matched`", acted.every((r) => (r.matched ?? []).every((m) => /^[a-z0-9_-]+:[^:]+/.test(m))), `${acted.length} rows`);
process.exit(s.finish() ? 1 : 0);
