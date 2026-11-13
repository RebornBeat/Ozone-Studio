/**
 * Ozone-Studio Monitor — browser plugin service worker (Manifest V3).
 *
 * The browser is the first EXTERNAL observer agent: it registers with
 * Ozone-Studio over loopback HTTP, heartbeats so the dispatch table stays
 * live, and pushes browsing activity into the monitor hub. This is the
 * browser-side seed of the movement graph — Hearth's observer transport
 * will layer capture semantics on top of this registration/activity
 * contract later.
 *
 * Config (chrome.storage.sync):
 *   ozoneUrl   — Ozone-Studio base URL (default http://127.0.0.1:50051)
 *   agentName  — agent name (default "browser-plugin")
 *   enabled    — whether activity push is on
 */

const DEFAULTS = {
  ozoneUrl: "http://127.0.0.1:50051",
  agentName: "browser-plugin",
  enabled: true,
};

let registrationTimer = null;

async function getConfig() {
  const stored = await chrome.storage.sync.get(DEFAULTS);
  return { ...DEFAULTS, ...stored };
}

function agentId() {
  // Stable per-install agent id so the host registry can track re-connects.
  return chrome.runtime.id;
}

// ── credential: a PAIRED device session (strict hosts, 2026-11-12) ────────────────────────────────────
// /pipelines/register and POST /monitor/activity are session-protected on a strict host. The plugin has no device key, so it uses the host's own
// pairing flow: POST /pairing/start returns a pairing id; the operator approves it OUT OF BAND (the code is shown on the HOST console / file and
// typed on the host's /pair/<id> page — the plugin never sees the code); /pairing/status then releases the session token to this plugin, which keeps
// it in chrome.storage.local (never sync) and sends it as `Authorization: Bearer`. A 401 clears it and starts a new pairing.
const SESSION_KEY = "ozoneSession";
const PAIRING_KEY = "ozonePairing";

async function storedSession() {
  const o = await chrome.storage.local.get(SESSION_KEY);
  const s = o[SESSION_KEY];
  if (s && s.token && (!s.expires_at || s.expires_at * 1000 > Date.now())) return s.token;
  return null;
}

async function startPairing() {
  const cfg = await getConfig();
  const resp = await fetch(`${cfg.ozoneUrl}/pairing/start`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ device_hint: `Browser plugin (${cfg.agentName})` }),
  });
  if (!resp.ok) throw new Error(`/pairing/start -> HTTP ${resp.status}`);
  const j = await resp.json();
  await chrome.storage.local.set({ [PAIRING_KEY]: { pairing_id: j.pairing_id, approve_url: j.approve_url, expires_at: j.expires_at, started: Date.now() } });
  return j;
}

/** Poll an existing pairing once; returns the session token when the operator approved it. */
async function pollPairing() {
  const cfg = await getConfig();
  const o = await chrome.storage.local.get(PAIRING_KEY);
  const p = o[PAIRING_KEY];
  if (!p) return null;
  const resp = await fetch(`${cfg.ozoneUrl}/pairing/status?pairing_id=${encodeURIComponent(p.pairing_id)}`);
  if (!resp.ok) return null;
  const j = await resp.json();
  if (j.status === "approved" && j.session_token) {
    await chrome.storage.local.set({ [SESSION_KEY]: { token: j.session_token, expires_at: j.expires_at ?? null } });
    await chrome.storage.local.remove(PAIRING_KEY);
    return j.session_token;
  }
  if (j.status === "expired" || j.status === "unknown") await chrome.storage.local.remove(PAIRING_KEY);
  return null;
}

/** A session if there is one; otherwise make sure a pairing is open (never auto-approved) and return null. */
async function ensureSession() {
  const have = await storedSession();
  if (have) return have;
  const polled = await pollPairing();
  if (polled) return polled;
  const o = await chrome.storage.local.get(PAIRING_KEY);
  if (!o[PAIRING_KEY]) await startPairing();
  return null;
}

// Per-pipeline SCOPED credential (src/pipeline_creds.rs): the host returns it ONCE at first registration; stored in chrome.storage.local
// (never sync) and presented as `x-oz-pipeline` on later /pipelines/register heartbeats, which then need no session.
const PIPELINE_CRED_KEY = "ozonePipelineCred";
async function storedPipelineCred() {
  const o = await chrome.storage.local.get(PIPELINE_CRED_KEY);
  return o[PIPELINE_CRED_KEY] || "";
}

async function apiPost(path, body) {
  const cfg = await getConfig();
  const pipelineCred = path.startsWith("/pipelines/register") ? await storedPipelineCred() : "";
  const call = async (token) => fetch(`${cfg.ozoneUrl}${path}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", ...(token ? { Authorization: `Bearer ${token}` } : {}), ...(pipelineCred ? { "x-oz-pipeline": pipelineCred } : {}) },
    body: JSON.stringify(body),
  });
  // A heartbeat that already has its scoped pipeline credential needs no session at all.
  if (pipelineCred) {
    try { const r0 = await call(null); if (r0.ok) return r0.json(); } catch (_) { /* fall through to the session path */ }
  }
  let token = await ensureSession();
  let resp = await call(token);
  if (resp.status === 401) {
    // expired / revoked session: forget it and open a new pairing (the operator approves it again)
    await chrome.storage.local.remove(SESSION_KEY);
    token = await ensureSession();
    resp = await call(token);
  }
  if (!resp.ok) throw new Error(`${path} -> HTTP ${resp.status}${resp.status === 401 ? " (waiting for the operator to approve this browser: see the plugin popup)" : ""}`);
  return resp.json();
}

async function register() {
  const cfg = await getConfig();
  if (!cfg.enabled) return;
  const reg = await apiPost("/pipelines/register", {
    pipeline_id: 9001, // observer-agent range (host treats as custom)
    name: cfg.agentName,
    execute_url: `${cfg.ozoneUrl}/noop`, // observer has no execute endpoint
  });
  if (reg && typeof reg.credential === "string" && reg.credential) {
    await chrome.storage.local.set({ [PIPELINE_CRED_KEY]: reg.credential });
  }
  await pushActivity("agent", `${cfg.agentName} registered (id 9001)`);
}

async function pushActivity(kind, message, detail) {
  const cfg = await getConfig();
  if (!cfg.enabled) return;
  try {
    await apiPost("/monitor/activity", {
      kind,
      level: "info",
      source: cfg.agentName,
      message,
      detail,
    });
  } catch (e) {
    // Monitoring must never break browsing — swallow and continue.
    console.debug("ozone-monitor: push failed", e.message);
  }
}

async function pushNavigation(tab) {
  const cfg = await getConfig();
  if (!cfg.enabled) return;
  await pushActivity("external", `Navigated: ${tab.url}`, {
    tabId: tab.id,
    url: tab.url,
    title: tab.title,
    ts: Date.now(),
  });
}

// ── lifecycle ─────────────────────────────────────────────────────────────

chrome.runtime.onInstalled.addListener(async () => {
  await register();
  // Heartbeat: re-announce so the host registry stays current across
  // service-worker suspensions.
  if (registrationTimer) clearInterval(registrationTimer);
  registrationTimer = setInterval(register, 30_000);
});

chrome.runtime.onStartup.addListener(async () => {
  await register();
  if (registrationTimer) clearInterval(registrationTimer);
  registrationTimer = setInterval(register, 30_000);
});

// Activity: page navigations (the observable skeleton of browsing).
chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  if (changeInfo.status === "complete" && tab.url?.startsWith("http")) {
    pushNavigation(tab).catch(() => {});
  }
});

// Message API for the popup (status + manual push).
chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    if (msg.type === "getStatus") {
      const cfg = await getConfig();
      sendResponse({ config: cfg, registered: true });
    } else if (msg.type === "pushTest") {
      await pushActivity("external", "Test activity from browser plugin");
      sendResponse({ ok: true });
    } else if (msg.type === "getPairing") {
      const session = await storedSession();
      const o = await chrome.storage.local.get(PAIRING_KEY);
      sendResponse({ paired: !!session, pairing: o[PAIRING_KEY] ?? null });
    } else if (msg.type === "startPairing") {
      await chrome.storage.local.remove(SESSION_KEY);
      await chrome.storage.local.remove(PAIRING_KEY);
      const j = await startPairing();
      sendResponse({ ok: true, approve_url: j.approve_url, pairing_id: j.pairing_id });
    } else if (msg.type === "reregister") {
      await register();
      sendResponse({ ok: true });
    } else {
      sendResponse({ ok: false });
    }
  })();
  return true; // async sendResponse
});
