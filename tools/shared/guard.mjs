// Shared loopback guard for every Ozone MCP server (2026-11-02 audit).
//
// WHY: each MCP binds 127.0.0.1 and trusted the host's /mcp/call for the session
// gate, jurisdiction gate and usage ledger. Anything that could reach the port
// directly (another local process, a browser-origin request to localhost) skipped
// all of that. The host now sends its internal token (`x-oz-internal`, the same
// file-permission-boundary token the session gate accepts) on every tool call;
// this guard rejects calls without it.
//
// WHEN ENFORCED: OZONE_MCP_REQUIRE_INTERNAL=1, or automatically on strict-session
// hosts (OZONE_REQUIRE_SESSION=1). Otherwise a no-op, so a dev box with an older
// host binary keeps working. Enforcement is "fail closed": if enforcement is on and
// no token can be found, calls are refused with 503 (never silently allowed).
//
// Token lookup (first hit wins): OZONE_INTERNAL_TOKEN, OZONE_INTERNAL_TOKEN_FILE,
// $OZONE_DATA_DIR/.internal_token, <repo>/target/release/zsei_data/.internal_token,
// <repo>/zsei_data/.internal_token.

import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
let cachedToken = null;

function internalToken() {
  if (cachedToken) return cachedToken;
  if (process.env.OZONE_INTERNAL_TOKEN) return (cachedToken = process.env.OZONE_INTERNAL_TOKEN);
  const files = [
    process.env.OZONE_INTERNAL_TOKEN_FILE,
    process.env.OZONE_DATA_DIR && path.join(process.env.OZONE_DATA_DIR, ".internal_token"),
    path.join(repo, "target", "release", "zsei_data", ".internal_token"),
    path.join(repo, "zsei_data", ".internal_token"),
  ].filter(Boolean);
  // An explicit env path wins. Among the DEFAULT locations the NEWEST file wins: a stale copy left in a build dir (found live 2026-11-17: an Oct 28
  // target/release/zsei_data token shadowed the running host's) must never beat the live one.
  const explicit = files.slice(0, (process.env.OZONE_INTERNAL_TOKEN_FILE ? 1 : 0) + (process.env.OZONE_DATA_DIR ? 1 : 0));
  const defaults = files.slice(explicit.length).map((f) => { try { return { f, t: fs.statSync(f).mtimeMs }; } catch { return null; } }).filter(Boolean).sort((a, b) => b.t - a.t).map((x) => x.f);
  for (const f of [...explicit, ...defaults]) {
    try {
      const v = fs.readFileSync(f, "utf8").trim();
      if (v) return (cachedToken = v);
    } catch { /* next */ }
  }
  return "";
}

/** The host's internal token (same lookup the guard uses), or "" when none is available. For tool -> host calls on strict hosts. */
export function internalTokenValue() {
  return internalToken();
}

/** Headers for a tool -> host call: JSON content type plus `x-oz-internal` when a token exists. Never logs or returns the token elsewhere. */
export function internalHeaders(extra = {}) {
  const h = { "content-type": "application/json", ...extra };
  const t = internalToken();
  if (t) h["x-oz-internal"] = t;
  return h;
}

export function guardRequired() {
  // EDIT #95 (security-MCP review 2026-11-15): DEFAULT ON, like every other switch. It used to be opt-in (an MCP started without
  // OZONE_REQUIRE_SESSION in its environment accepted ANY local caller, even on a strict host). An instance that really runs a tool
  // standalone, with no host, turns it off explicitly with OZONE_MCP_REQUIRE_INTERNAL=0.
  const v = String(process.env.OZONE_MCP_REQUIRE_INTERNAL ?? "").trim().toLowerCase();
  if (v === "0" || v === "off" || v === "false" || v === "no") return false;
  return true;
}

/** Loopback Host header (`127.0.0.1[:port]`, `localhost[:port]`, `[::1][:port]`): refuses DNS-rebinding names. */
function hostHeaderIsLoopback(h) {
  return /^(127\.0\.0\.1|localhost|\[::1\])(:\d{1,5})?$/i.test(String(h ?? "").trim());
}

/** true = proceed. false = a refusal has already been written to `res`. */
export function guardOk(req, res) {
  if (!guardRequired()) return true;
  // EDIT #95: a browser always sends `Origin` on a cross-origin request, and a DNS-rebinding page arrives with a non-loopback `Host`.
  // The host's own calls (reqwest / node fetch) send neither an Origin nor a foreign Host. Refuse both BEFORE any token comparison.
  if (req.headers["origin"] !== undefined || !hostHeaderIsLoopback(req.headers["host"])) {
    res.writeHead(403, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ success: false, error: "this MCP does not accept browser-originated or non-loopback-Host requests" }));
    return false;
  }
  const need = internalToken();
  if (!need) {
    res.writeHead(503, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ success: false, error: "MCP loopback guard is on but no internal token is available (set OZONE_INTERNAL_TOKEN or OZONE_DATA_DIR)" }));
    return false;
  }
  const got = String(req.headers["x-oz-internal"] ?? "");
  const a = Buffer.from(got);
  const b = Buffer.from(need);
  if (a.length === b.length && crypto.timingSafeEqual(a, b)) return true;
  res.writeHead(401, { "Content-Type": "application/json" });
  res.end(JSON.stringify({ success: false, error: "this MCP only accepts calls routed through the Ozone host (/mcp/call): missing or invalid x-oz-internal" }));
  return false;
}
