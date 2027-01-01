/**
 * Ozone host client — bridge-first, browser-direct fallback.
 *
 * Under Electron, window.ozone.* IPC bridges carry the calls. In a plain
 * browser (Firefox/Chrome running the capture plugin), we talk to the
 * Ozone host REST surface directly — the same endpoints the plugin uses.
 * CORS on the host is allow-origin-any, so cross-origin fetches from the
 * vite dev origin are accepted.
 *
 * Device session: paired devices hold a session token (localStorage) from
 * the QR pairing flow and send it as `Authorization: Bearer <hex>` on every
 * call. The host validates it through the same session store as Ed25519
 * logins.
 */

// WEB MODE (no Electron bridge, page served over http/https): talk to the
// SAME origin the page came from — the host itself, a reverse proxy, or
// ui-harness.mjs. Headless Chrome refuses cross-origin loopback fetches
// even when CORS permits them ("Failed to fetch", 2026-10-29), and a
// paired browser reaching the host through nginx (EU deploy) is same-origin
// by construction. window.OZONE_HOST_URL stays the explicit override for
// split deployments. Electron (file:// renderer) keeps the absolute default.
const WEB_MODE =
  typeof window !== "undefined" &&
  !("ozone" in window) &&
  /^https?:$/.test(window.location?.protocol ?? "");

export const OZONE_HOST: string =
  (typeof window !== "undefined" && (window as any).OZONE_HOST_URL) ||
  (WEB_MODE ? "" : "http://127.0.0.1:50051");

export interface AgentInfo {
  pipeline_id: number;
  name: string;
  execute_url: string;
  registered_at: number;
  call_count: number;
  roles?: string[];
}

export interface ActivityEvent {
  id: number;
  timestamp: number;
  kind: string;
  level: string;
  source: string;
  message: string;
  detail?: unknown;
  /** Only present for pipeline dispatch/completion events — real task id, never fabricated. */
  task_id?: number;
}

export interface DeviceInfo {
  device_id: number;
  device_name: string;
  device_type: string;
  registered_at: number;
  last_seen: number;
  online: boolean;
}

export interface McpToolInfo {
  name: string;
  transport: string;
  endpoint: string;
  capabilities: string[];
  server_version?: string | null;
  registered_at: number;
  /** An agent provider's self-declaration (model id, thinking effort, billing class, window it knows). DECLARED by the agent, never verified or
   * used for routing by the host. Absent for every other tool. */
  declared?: { model_id?: string; thinking_effort?: string; billing_class?: string; context_window_tokens?: number; notes?: string; source?: string; declared_by?: string; declared_at?: number } | null;
  /** Operator-controlled (2026-10-18, src/mcp.rs): persisted, default false
   * for every tool. Toggling this on ANY tool sharing the same (transport,
   * endpoint) flips the whole group — see `affected` on setMcpAutoStart's
   * result. */
  auto_start: boolean;
  /** Real, computed (not persisted) facts — null unless this specific tool
   * actually needs one. Only android-mcp has a device_requirement
   * ("android"); only gcal-mcp/zoom-mcp have a credential_requirement
   * ("google_oauth"/"zoom_oauth") — confirmed by reading each tool's own
   * source, never guessed. */
  device_requirement: string | null;
  credential_requirement: string | null;
  /** Live: whether the supervisor currently tracks a running child process
   * for this tool's port. Never fabricated — false means genuinely not
   * running, including "registered but nothing ever started it." */
  running: boolean;
}

function deviceToken(): string | null {
  try {
    return localStorage.getItem("ozone_session_token");
  } catch {
    return null;
  }
}

async function bridgeOrHttp<T>(bridgeFn: string, httpPath: string): Promise<T> {
  const oz = (window as any).ozone;
  if (oz?.[bridgeFn]) {
    return (await oz[bridgeFn]()) as T;
  }
  // Desktop fallback: main-process HTTP bridge (renderer on file:// is
  // blocked from fetching localhost directly by Chromium PNA).
  if (oz?.http?.get) {
    return (await oz.http.get(httpPath)) as T;
  }
  // Protected GET routes (strict hosts) need the device session as a header, exactly like postHttp.
  const token = deviceToken();
  const res = await fetch(`${OZONE_HOST}${httpPath}`, token ? { headers: { Authorization: `Bearer ${token}` } } : {});
  if (!res.ok) {
    throw new Error(`ozone host ${httpPath} → HTTP ${res.status}`);
  }
  return (await res.json()) as T;
}

/** Plain GET against the host through the same bridge-first path every other
 * client call uses (Electron: main-process HTTP bridge, because a file://
 * renderer cannot fetch localhost directly; browser: direct fetch). Exported
 * so components stop hand-rolling relative `fetch("/health")` calls that only
 * work when the page origin happens to be the host. */
export function hostGet<T = unknown>(httpPath: string): Promise<T> {
  return bridgeOrHttp<T>("", httpPath);
}

/** Plain JSON POST through the same bridge-first path (see hostGet). */
export function hostPost<T = unknown>(httpPath: string, body?: unknown): Promise<T> {
  return postHttp<T>(httpPath, body ?? {});
}

async function postHttp<T>(httpPath: string, body: unknown): Promise<T> {
  const oz = (window as any).ozone;
  if (oz?.http?.post) {
    return (await oz.http.post(httpPath, body)) as T;
  }
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
  };
  const token = deviceToken();
  if (token) headers["Authorization"] = `Bearer ${token}`;
  const res = await fetch(`${OZONE_HOST}${httpPath}`, {
    method: "POST",
    headers,
    body: JSON.stringify(body ?? {}),
  });
  if (!res.ok) {
    throw new Error(`ozone host ${httpPath} → HTTP ${res.status}`);
  }
  return (await res.json()) as T;
}

// ── Monitor + registry ────────────────────────────────────────────────────

export function fetchRemotePipelines(): Promise<{ pipelines: AgentInfo[] }> {
  return bridgeOrHttp("pipelinesRemote", "/pipelines/remote");
}

export function fetchMonitorSummary(): Promise<{
  agents: AgentInfo[];
  activity: ActivityEvent[];
}> {
  return bridgeOrHttp("monitorSummary", "/monitor/summary");
}

// ── Pairing (phone as authenticator) ──────────────────────────────────────

export function startPairing(deviceHint: string): Promise<{
  pairing_id: string;
  code: string;
  approve_url: string;
  qr_payload: string;
  expires_at: number;
}> {
  return postHttp("/pairing/start", { device_hint: deviceHint });
}

export function pairingStatus(pairingId: string): Promise<{
  status: "pending" | "approved" | "expired" | "unknown";
  session_token: string | null;
  device_id: number | null;
  expires_at: number | null;
}> {
  return bridgeOrHttp(
    "pairingStatus",
    `/pairing/status?pairing_id=${encodeURIComponent(pairingId)}`,
  );
}

export function listDevices(): Promise<{ devices: DeviceInfo[] }> {
  return bridgeOrHttp("devices", "/devices");
}

// ── Device keys (strict hosts: an unknown key is PENDING until the operator approves it) ──────────────────────────────────────────────
export interface DeviceKey {
  public_key_hex: string; status: "approved" | "pending" | "revoked" | string; name: string; operator: boolean;
  first_seen: number; decided_at: number; decided_by: string; origin: string;
}
export function listDeviceKeys() {
  return hostGet<{ success: boolean; error?: string; keys?: DeviceKey[] }>("/devices/keys");
}
export function decideDeviceKey(key: string, approve: boolean, opts: { name?: string; operator?: boolean; by?: string } = {}) {
  return hostPost<{ success: boolean; error?: string; key?: DeviceKey }>("/devices/keys/decide", { key, approve, name: opts.name, operator: !!opts.operator, by: opts.by ?? "operator" });
}

// ── MCP tools ─────────────────────────────────────────────────────────────

export function fetchMcpTools(): Promise<{ tools: McpToolInfo[] }> {
  return bridgeOrHttp("mcpTools", "/mcp/tools");
}

/** Toggle auto_start for the (transport, endpoint) GROUP `name` belongs to
 * (real route, src/grpc/mod.rs's mcp_set_autostart) — only flips the
 * persisted flag; the supervisor's own 30s loop does the actual starting,
 * honoring each tool's real device/credential requirement. `affected`
 * lists every tool name the toggle actually touched (may be more than
 * one — e.g. the 67-tool `bridges` fleet shares one process). */
export function setMcpAutoStart(
  name: string,
  enabled: boolean,
): Promise<{ success: boolean; enabled?: boolean; affected?: string[]; error?: string }> {
  return postHttp(`/mcp/tools/${encodeURIComponent(name)}/autostart`, { enabled });
}

/** Start `name`'s backing process right now, bypassing the auto_start
 * gate — still honors the same real device/credential check server-side,
 * so this can't route around an honestly-unmet requirement. The `error`
 * string on failure is the real reason (device/credential not met, script
 * missing, spawn failed) — never generalized. */
export function startMcpTool(
  name: string,
): Promise<{ success: boolean; started?: boolean; error?: string }> {
  return postHttp(`/mcp/tools/${encodeURIComponent(name)}/start`, {});
}

/** Stop `name`'s backing process. `stopped:false` honestly means nothing
 * was tracked as running for it. */
export function stopMcpTool(
  name: string,
): Promise<{ success: boolean; stopped?: boolean; error?: string }> {
  return postHttp(`/mcp/tools/${encodeURIComponent(name)}/stop`, {});
}

/** Generic dispatch to any registered MCP tool (POST /mcp/call, real route,
 * src/grpc/mod.rs:3437 — meters + jurisdiction-gates + forwards to the
 * tool's registered HTTP endpoint). `success:false` with a "tool
 * unreachable: ..." error is the honest, expected result when a registered
 * tool's backing process isn't currently running — never faked. */
export function callMcpTool<T = unknown>(
  tool: string,
  input: unknown,
): Promise<{ success: boolean; output?: T; error?: string }> {
  return postHttp("/mcp/call", { tool, agent: "ui", input, context: null, session_token: "" });
}

// ── Pipeline registry (the host's loaded pipelines) ──────────────────────

export interface PipelineRegistryEntry {
  pipeline_id: number;
  name: string;
  folder_name: string;
  category: string;
  has_ui: boolean;
  is_tab: boolean;
  description?: string;
}

export function fetchPipelineRegistry(): Promise<{
  success: boolean;
  registry: PipelineRegistryEntry[] | null;
}> {
  return postHttp("/pipeline/registry", {});
}

// ── ZSEI queries (generic graph read surface) ────────────────────────────
//
// Bridge-first: window.ozone.zsei.query (preload.js → IPC "zsei:query" →
// main.js POSTs {query, session_token:""} to /zsei/query). Browser-direct
// fallback posts the identical body shape straight to the host, matching
// main.js's own request exactly so both paths hit the same handler the
// same way.
//
// ENVELOPE UNWRAP (fixed 2026-09-27, found live by four independent forks):
// the host replies to POST /zsei/query with {"success":bool,"result":...,
// "error":...} — and BOTH the Electron bridge (main.js resolves the parsed
// body verbatim) and the browser fallback returned that envelope as-is.
// Every consumer reading `.Container`/`.Containers`/`.Content` at the top
// level silently saw undefined (empty project pickers, "container not
// found"). Unwrapped centrally here: throw on success===false, return
// body.result otherwise. Loaders written defensively (C8/C9/C10 tolerate
// both shapes) keep working; shallow readers start working.

function unwrapZseiEnvelope<T>(body: unknown): T {
  if (
    body !== null &&
    typeof body === "object" &&
    "success" in (body as Record<string, unknown>) &&
    "result" in (body as Record<string, unknown>)
  ) {
    const env = body as { success: unknown; result: unknown; error: unknown };
    if (env.success === false) {
      throw new Error(
        typeof env.error === "string" && env.error
          ? env.error
          : "zsei query failed (host returned success:false)",
      );
    }
    return env.result as T;
  }
  return body as T;
}

export async function zseiQuery<T = unknown>(query: Record<string, unknown>): Promise<T> {
  const oz = (window as any).ozone;
  if (oz?.zsei?.query) {
    return unwrapZseiEnvelope<T>(await oz.zsei.query(query));
  }
  const body = await postHttp<unknown>("/zsei/query", { query, session_token: "" });
  return unwrapZseiEnvelope<T>(body);
}

// ── Universal Order (docs/UNIVERSAL_ORDER_GUIDE.md) ───────────────────────

export type OrderItemKind =
  | "todo" | "meeting" | "followup" | "note" | "code" | "milestone" | "external";
export type OrderState = "live" | "paused" | "queued" | "interrupted" | "done" | "other";

export interface OrderItem {
  task_id: number;
  name: string;
  status: string;
  kind: OrderItemKind;
  due_at: number | null;
  remind_at: number | null;
  meeting_url: string | null;
  note_body: string | null;
  progress: number;
  steps_done: number;
  steps_total: number;
  assignee: string | null;
  source: string | null;
  workspace_id: number | null;
  project_id: number | null;
  created_at: number;
  /** Failure-pause (host never continues past a failed step): error text and flag. */
  error?: string | null;
  paused_for_failure?: boolean;
}

/** An item the system is waiting on (docs/REVIEW_E2E_STATE_2026-11-01.md §10).
 * Shape ASSUMED from the review doc; every field except the task fields is
 * optional so an older/partial host answer still renders honestly.
 * resolver "meta" = consciousness/meta re-judges it itself (no human);
 * resolver "human" = a jurisdiction confirmation only the operator resolves. */
export interface AwaitingOrderItem extends Partial<Omit<OrderItem, "kind">> {
  task_id: number;
  await_id?: string;
  kind?: string; // consciousness_gate | meta_gate | jurisdiction_confirm
  resolver?: "meta" | "human" | string;
  attempts?: number;
  next_try_ts?: number | null; // unix ms or secs, see formatTs
  last_error?: string | null;
  unjudged_chunks?: number[];
  judged?: Record<string, string>;
  review_id?: string | null;
}

export type GlobalOrder = Record<OrderState, OrderItem[]> & {
  counts: Record<string, number>;
  /** Present once the host serves the 'awaiting' group (fork 4). */
  awaiting?: AwaitingOrderItem[];
};

export function fetchGlobalOrder(params?: {
  workspaceId?: number;
  projectId?: number;
}): Promise<GlobalOrder> {
  const q = new URLSearchParams();
  if (params?.workspaceId != null) q.set("workspace_id", String(params.workspaceId));
  if (params?.projectId != null) q.set("project_id", String(params.projectId));
  const qs = q.toString();
  return bridgeOrHttp("globalOrder", `/order/global${qs ? `?${qs}` : ""}`);
}

/** Universal Order Stage 4 quick-capture — creates a personal item (no
 * assignee) through the same real /task/create path agent-coordination
 * tasks use (CoordinationTaskRequest widened additively for this). */
export function createOrderItem(item: {
  name: string;
  kind?: OrderItemKind;
  dueAt?: number;
  remindAt?: number;
  noteBody?: string;
  meetingUrl?: string;
  workspaceId?: number;
  projectId?: number;
}): Promise<{ success: boolean; task_id?: number; error?: string }> {
  return postHttp("/task/create", {
    prompt: item.name,
    session_token: "",
    created_by: "ui",
    kind: item.kind,
    due_at: item.dueAt,
    remind_at: item.remindAt,
    note_body: item.noteBody,
    meeting_url: item.meetingUrl,
    workspace_id: item.workspaceId,
    project_id: item.projectId,
  });
}

// ── Personal Assistant feed (docs/PERSONAL_ASSISTANT_GUIDE.md §4.2) ────────

export interface AssistantFinding {
  /** overdue | due-soon | meeting-soon | check-up-due | stalled |
   * paused-too-long | slippage-cascade */
  class: string;
  /** 3 = act now, 2 = today, 1 = worth knowing. */
  severity: 1 | 2 | 3;
  title: string;
  detail: string;
  task_id: number;
  project_id: number | null;
  workspace_id: number | null;
  due_at: number | null;
}

export interface AssistantFeed {
  scope: string;
  generated_at: number;
  counts: Record<string, number>;
  findings: AssistantFinding[];
}

/** Derived read — findings are computed from the task order at request time
 * by the same free local filter the consciousness check-up loop uses (one
 * canonical implementation server-side). No store, no LLM cost on this
 * route. Scope: "global" (default) | "ws:<id>" | "proj:<id>". */
export function fetchAssistantFeed(scope?: string): Promise<AssistantFeed> {
  const qs = scope ? `?scope=${encodeURIComponent(scope)}` : "";
  return bridgeOrHttp("assistantFeed", `/assistant/feed${qs}`);
}


// ── Awaiting items, pending reviews, consciousness state (2026-11-01) ──────
// Backend shapes below are ASSUMED from docs/REVIEW_E2E_STATE_2026-11-01.md
// §10/§17 and are all tolerant: a missing route rejects, callers degrade to
// honest absence. Nothing here is invented client-side.

/** The awaiting group of GET /order/global (empty array when the host does
 * not serve it yet). */
export async function fetchAwaiting(): Promise<AwaitingOrderItem[]> {
  const order = await fetchGlobalOrder();
  return Array.isArray(order.awaiting) ? order.awaiting : [];
}

/** POST /task/resume {task_id} — ask the host to re-enter the walk for an
 * awaiting task (meta drain does this itself; this is the manual door). */
export function resumeTask(taskId: number): Promise<{ success?: boolean; error?: string }> {
  return postHttp("/task/resume", { task_id: taskId, session_token: "" });
}

/** POST /task/resume_run {task_id} — resume a FAILURE-PAUSED task from exactly the step it
 * stopped at (the host never continues past a failed step; completed steps are restored,
 * not re-run). Answers immediately; follow status through the task record. */
export function resumeRun(taskId: number): Promise<{ success?: boolean; resumed?: boolean; from_step?: number; error?: string }> {
  return postHttp("/task/resume_run", { task_id: taskId });
}

/** POST /task/pause_info {task_id} — is the task failure-paused, at which step, with what
 * error, and is it resumable (checkpoint present)? */
export interface PauseInfo {
  task_id: number;
  found: boolean;
  paused_for_failure: boolean;
  paused_at_step: number | null;
  error: string | null;
  status: string | null;
  resumable: boolean;
  checkpoint: boolean;
}
export function fetchPauseInfo(taskId: number): Promise<PauseInfo> {
  return postHttp("/task/pause_info", { task_id: taskId });
}

/** Parse a failure-pause notice ("PAUSED: task N paused at step K: …" from /orchestrate, or
 * the task record's "paused at step K: …" error). null when it is not one. */
export function parsePause(text: unknown, taskIdHint?: number | null): { taskId: number | null; step: number; error: string } | null {
  const t = String(text ?? "");
  const m = t.match(/(?:PAUSED:\s*task\s*(\d+)\s*)?paused at step\s*(\d+)\s*:\s*([\s\S]*)/i);
  if (!m) return null;
  const taskId = m[1] ? Number(m[1]) : (taskIdHint ?? null);
  return { taskId, step: Number(m[2]), error: m[3].replace(/\s*It was not continued[\s\S]*$/, "").trim() };
}

export interface PendingReviewRow {
  review_id?: string;
  id?: string;
  ts?: string;
  decision?: string;
  review_kind?: string;
  resolver?: string;
  model_used?: string;
  task_summary_preview?: string;
  reasoning_preview?: string;
  raw_response_preview?: string;
}

/** GET /consciousness/reviews/pending. */
export function fetchPendingReviews(): Promise<{ count?: number; rows?: PendingReviewRow[] }> {
  return hostGet("/consciousness/reviews/pending");
}

/** POST /consciousness/reviews/resolve — the operator's disposition of a
 * human-actionable review (jurisdiction confirmations, assistant proposals). */
export function resolveReview(
  reviewId: string,
  decision: "Proceed" | "Decline",
  note?: string,
): Promise<{ success?: boolean; error?: string; [k: string]: unknown }> {
  return postHttp("/consciousness/reviews/resolve", {
    review_id: reviewId,
    decision,
    note,
    session_token: "",
  });
}

export interface ConsciousnessStateInfo {
  enabled?: boolean;
  emotion?: { primary_emotion?: string; valence?: number; arousal?: number; dominance?: number } | null;
  i_loop?: { running?: boolean; last_reflection_ts?: number | null; interval_secs?: number | null } | null;
  [k: string]: unknown;
}

/** GET /consciousness/state — real store-backed values only. */
export function fetchConsciousnessState(): Promise<ConsciousnessStateInfo> {
  return hostGet("/consciousness/state");
}

/** GET /network/paired-peers → count (0 when the route is gated/absent). */
export async function fetchPairedPeerCount(): Promise<number> {
  const r: any = await hostGet("/network/paired-peers");
  return Array.isArray(r?.paired_peers) ? r.paired_peers.length : 0;
}

// ── Marketplace (GET /marketplace/overview) ──────────────────────────────────────────────

export interface MarketplaceToolRequirement { kind: string; name: string; purpose?: string | null; optional?: boolean }
export interface MarketplaceRule {
  index: number;
  condition: string;
  action: string;
  priority: number;
  requires: MarketplaceToolRequirement[];
  /** "declared" = the methodology itself binds tools to this rule; "none" = nothing declared (inferred_tools are keyword guesses). */
  binding: "declared" | "none";
  /** keyword-overlap guesses (PROVIDER ids) for a rule that declares none — never presented as a binding */
  inferred_providers: string[];
}
export interface MarketplaceMethodology {
  id: number | null;
  name: string;
  file: string;
  source: "runtime" | "created";
  categories: string[];
  rule_count: number;
  rules_with_declared_tools: number;
  rules: MarketplaceRule[];
}
export interface MarketplaceBlueprint {
  id: number | null;
  name: string;
  step_count: number;
  pipelines: number[];
  methodology_ids: number[];
  declares_tool_calls: boolean;
}
export interface MarketplaceProvider {
  /** the MCP server id (supervisor port table dir), e.g. `threed-mcp` — the unit installed / trusted / started / shared */
  provider: string;
  endpoints: string[];
  endpoint: string;
  tools: string[];
  tool_count: number;
  running: boolean;
  auto_start: boolean;
  device_requirement: string | null;
  credential_requirement: string | null;
  capabilities: string[];
  source: "local";
  installed_from: string | null;
}
export interface MarketplaceWanted {
  kind: string;
  name: string;
  /** missing | methodology_drafted | not_needed | wanted — the overview returns only the `wanted` ones; GET /capability/gaps returns every status */
  status: string;
  count: number;
  first_seen: number;
  last_seen: number;
  details: { source: string; detail: string; at: number }[];
  /** the gap's history (what the walk decided / which lifecycle event happened): status or event name, the reason, who, when */
  resolutions?: { status: string; reason?: string; by?: string; at?: number }[];
}
export interface MarketplaceProviderHealth { calls: number; failures: number; degraded: boolean; last_error: string | null }
export interface MarketplaceBindingProposal { methodology_id: number; provider?: string; tool: string; successes: number; status: string; example_step: string; last_seen: number }

export interface MarketplacePeerOffer {
  offer_key: string;
  from_peer: string;
  item_type: string;
  name: string;
  body_hash: string;
  keywords: string[];
  announced_at?: number;
  received_at?: number;
  /** have = same name + same content already here · conflict = same name, different content (kept as a separate version, never overwritten) · same_name = a TOOL with this name is already registered (name only, no hash) · new */
  local_status: "have" | "conflict" | "same_name" | "new" | "not_checked";
  decision: "pending" | "download" | "ignore" | "not_needed";
  note: string;
  /** outcome of an approved download: imported / have / staged / approval_only / failed / rejected (null = not started or in flight) */
  import: null | { status: string; detail?: string; local_name?: string; local_id?: number; path?: string; at?: number };
  /** the gate's ADVISORY recommendation (zero-shot, judged from the manifest alone) — the operator's decision is what acts; null = not reviewed yet */
  review: null | { recommendation: "download" | "ignore" | "review"; reason?: string; by?: string; rounds?: string[]; strength?: number; at?: number };
  /** true while an approved download has been requested and its chunks have not all arrived */
  downloading: boolean;
  /** ADVISORY: this tool / pipeline offer matches a wanted capability gap (the gap's name) — it never approves anything */
  matches_wanted?: string | null;
}

export interface MarketplaceOverview {
  success: boolean;
  generated_at: number;
  tools: { count: number; providers: MarketplaceProvider[] };
  /** required-but-unavailable capabilities (methodology binding / blueprint / simulation) — to be built or downloaded after review */
  wanted: MarketplaceWanted[];
  provider_health: Record<string, MarketplaceProviderHealth>;
  binding_proposals: MarketplaceBindingProposal[];
  peers: { paired: string[]; catalog_exchange: string; note: string };
  /** offers published by connected peers (manifests only) — gated here; nothing is downloaded until the operator approves */
  peer_offers?: MarketplacePeerOffer[];
  /** live state of the marketplace exchange — real values only */
  exchange?: {
    /** kept for older readers: the publish side is on */
    publishing_enabled: boolean;
    /** the publish switch (`marketplace_publish`, or the deprecated `auto_broadcast_sync` alias) is effectively on */
    publish_enabled?: boolean;
    /** the accept-offers switch (`marketplace_accept_offers`, or the alias) is effectively on */
    accept_offers_enabled?: boolean;
    /** what is set in the config for each switch (the effective value above also counts the alias) */
    marketplace_publish?: boolean;
    marketplace_accept_offers?: boolean;
    auto_broadcast_sync_alias?: boolean;
    p2p_enabled: boolean;
    connected_peers: number;
    refused_inbound: number;
  };
  peer_offers_pending?: number;
  /** what THIS instance publishes to the marketplace (manifests only; blueprints are never published) */
  published?: { item_type: string; name: string; body_hash?: string; keywords?: string[]; announced_at?: number }[];
  methodologies: MarketplaceMethodology[];
  blueprints: MarketplaceBlueprint[];
  policy: { auto_broadcast_sync: boolean; marketplace_publish?: boolean; marketplace_accept_offers?: boolean; downloads_require_review: boolean; executables_require_human_approval: boolean; installed_from_peer: unknown[] };
}

export function fetchMarketplaceOverview(): Promise<MarketplaceOverview> {
  return hostGet<MarketplaceOverview>("/marketplace/overview");
}

/** Record the operator's decision on a peer offer. `download` approves it (methodologies are fetched + imported, jurisdiction files are staged — never
 *  activated — and tools / pipelines stay approval-only); `ignore` dismisses it. */
export function decidePeerOffer(offerKey: string, decision: "download" | "ignore" | "pending"): Promise<{ success: boolean; note?: string; error?: string }> {
  return hostPost("/marketplace/offers/decide", { offer_key: offerKey, decision });
}

// ── Work-order tree (GET /order/work/:task_id) ─────────────────────────────────────────────
// The universal checklist derived at read time from task records (src/task/mod.rs `work_order`): a `wo_*` task is complete exactly when all of its
// checklist items are done and all its children are complete; completed is FINAL; a rerun is a NEW task that points at the old one (`rerun_of`).

export interface WorkOrderItem {
  key: string;
  text: string;
  done: boolean;
  /** present once the item is done — the real event that completed it */
  evidence?: string;
  by?: string;
  completed_at?: number;
  ref?: string;
}

export interface WorkOrderNode {
  task_id: number;
  /** "wo_branch" | "wo_step" | "wo_capability" | "wo_graph" for work-order tasks; the walk's own task has its own kind (e.g. "todo"/"task") */
  kind: string;
  key?: string | null;
  title?: unknown;
  status: string;
  /** derived by the host: all items done and every child complete — the ONLY source of "complete" */
  complete: boolean;
  created_at?: number;
  completed_at?: number | null;
  rerun_of?: number | null;
  checklist: WorkOrderItem[];
  items_done: number;
  items_total: number;
  children: WorkOrderNode[];
}

export interface WorkOrderResponse { success: boolean; work_order?: WorkOrderNode; error?: string }

export function fetchWorkOrder(taskId: number): Promise<WorkOrderResponse> {
  return hostGet<WorkOrderResponse>(`/order/work/${taskId}`);
}

// ── System call graphs (GET /callgraph/system, GET /callgraph/live) ───────────────────────────────────────────────────────
// The system's own call graphs (orchestration walk, background loops, call routes) from the generated asset, each with its graph container
// id; and the executed calls / stage events of ONE walk's trace. Edges are present or absent, calls ran or did not — nothing is scored.
export interface CallGraphNode {
  id: string;
  kind: string;
  label: string;
  file?: string;
  line?: number;
  order?: number;
  in_registry?: boolean;
  attached?: boolean;
  fn?: string | null;
  entry?: string;
  status?: string;
  where?: string;
  detail?: string;
}
export interface CallGraphEdge { from: string; to: string; kind: string; via?: string[] }
export interface CallGraphDoc { key: string; title: string; nodes: CallGraphNode[]; edges: CallGraphEdge[]; container_id: number | null }
export interface CallGraphSystemResponse {
  success: boolean;
  available: boolean;
  note?: string;
  generator?: string;
  inputs_sha256?: string;
  notes?: string[];
  graphs: CallGraphDoc[];
}
export interface CallGraphSiteRun { runs: number; failed: number; last_latency_ms: number | null }
export interface CallGraphStageEvent { ts_ms?: number; stage?: number; stage_name?: string; success?: boolean; duration_ms?: number; summary?: string }
export interface CallGraphLiveResponse {
  success: boolean;
  trace_id: string | null;
  calls: Array<{ ts?: string; call_site?: string | null; pipeline_id?: number; success?: boolean; latency_ms?: number; span_id?: string }>;
  stages: CallGraphStageEvent[];
  by_call_site: Record<string, CallGraphSiteRun>;
  unlabelled_calls: number;
  note?: string;
}

export function fetchCallGraphSystem(): Promise<CallGraphSystemResponse> {
  return hostGet<CallGraphSystemResponse>("/callgraph/system");
}

/** `{taskId}` → that task's walk; `{traceId}` → that trace; `{latest:true}` → the most recent walk. */
export function fetchCallGraphLive(by: { taskId?: number; traceId?: string; latest?: boolean }): Promise<CallGraphLiveResponse> {
  const q = by.traceId ? `trace_id=${encodeURIComponent(by.traceId)}` : by.taskId !== undefined ? `task_id=${by.taskId}` : by.latest ? "latest=1" : "";
  return hostGet<CallGraphLiveResponse>(`/callgraph/live${q ? `?${q}` : ""}`);
}

// ── Runs and run events (GET /callgraph/runs, GET /callgraph/events) — the engine view's task selector and its traversal feed ─────────────
// A RUN is one walk trace. `runs` lists every recorded run (newest first; `since_ms` narrows to runs active since that time, omit = all), each
// joined to its task when a task carries the trace. `events` returns one run's stage events and finished model calls after a cursor.
export interface CallGraphRun {
  trace_id: string;
  first_ts_ms: number;
  last_ts_ms: number;
  stages: number;
  failed: number;
  last_stage: number | null;
  last_stage_name: string | null;
  project_id: number | null;
  workspace_id: number | null;
  task_id: number | null;
  task_status?: string;
  progress?: number;
  created_at?: number;
  completed_at?: number | null;
}
export interface CallGraphRunsResponse { success: boolean; runs: CallGraphRun[] }
export type CallGraphRunEvent =
  | { kind: "stage"; ts_ms: number; stage: number | null; stage_name: string | null; success: boolean | null; duration_ms: number | null; summary: string | null }
  | {
      kind: "call";
      ts_ms: number;
      started_ms: number;
      call_site: string | null;
      pipeline_id: number | null;
      span_kind: string | null;
      success: boolean | null;
      latency_ms: number | null;
      span_id: string | null;
      parent_span: string | null;
      error: string | null;
    }
  // A call that STARTED and has no finished row yet (GET /callgraph/events, from capture/call_starts.jsonl). `interrupted` = the process that
  // started it is gone, so it can never finish. Replaced by the finished `call` row with the same `span_id` when that arrives.
  | { kind: "call_running"; ts_ms: number; call_site: string | null; pipeline_id: number | null; span_id: string | null; parent_span: string | null; running: boolean; interrupted: boolean };
export interface CallGraphEventsResponse { success: boolean; trace_id: string | null; events: CallGraphRunEvent[]; next: number; note?: string }

export function fetchCallGraphRuns(sinceMs?: number): Promise<CallGraphRunsResponse> {
  return hostGet<CallGraphRunsResponse>(`/callgraph/runs${sinceMs ? `?since_ms=${Math.floor(sinceMs)}` : ""}`);
}

export function fetchCallGraphEvents(by: { taskId?: number; traceId?: string }, afterMs = 0): Promise<CallGraphEventsResponse> {
  const id = by.traceId ? `trace_id=${encodeURIComponent(by.traceId)}` : by.taskId !== undefined ? `task_id=${by.taskId}` : "";
  return hostGet<CallGraphEventsResponse>(`/callgraph/events?${id}${id ? "&" : ""}after_ms=${Math.floor(afterMs)}`);
}

// ── META (background loop) calls (GET /callgraph/meta) — the loops plane of the engine view ────────────────────────────────────────────────
// Finished model calls of the background loops (amt_loop, assistant, i_loop, keyword_settle, meta_loop), each tagged with its loop, after a cursor.
export interface CallGraphMetaEvent {
  kind: "call";
  ts_ms: number;
  started_ms: number;
  call_site: string;
  loop: string;
  pipeline_id: number | null;
  span_kind: string | null;
  success: boolean | null;
  latency_ms: number | null;
  span_id: string | null;
  parent_span: string | null;
  error: string | null;
  trace_id: string | null;
}
/** A META call still in flight (START marker without a finished row); `interrupted` when the process that started it is gone. */
export interface CallGraphMetaRunning {
  kind: "call_running";
  ts_ms: number;
  call_site: string;
  loop: string | null;
  pipeline_id: number | null;
  span_id: string | null;
  parent_span: string | null;
  running: boolean;
  interrupted: boolean;
}
export type CallGraphMetaFeedEvent = CallGraphMetaEvent | CallGraphMetaRunning;
export interface CallGraphMetaResponse { success: boolean; loops: string[]; events: CallGraphMetaFeedEvent[]; next: number }
export function fetchCallGraphMeta(afterMs = 0): Promise<CallGraphMetaResponse> {
  return hostGet<CallGraphMetaResponse>(`/callgraph/meta?after_ms=${Math.floor(afterMs)}`);
}

// ── Graphs the host created by itself for linked files (GET /callgraph/files) ───────────────────────────
// One row per linked file: the content hash it processed, the modality, the ModalityGraph container, its entries (explicit entry points for code,
// otherwise the roots) and the state of the `wo_graph` task that did the work. Rows are as stored — nothing is scored.
export interface FileGraphRow {
  file_reference_id: number | null;
  path: string;
  project_id: number;
  hash: string;
  modality: string;
  pipeline_id: number;
  status: string; // complete | graph_created | failed_read | failed_analyze | failed_create_graph | failed_extract | awaiting_extractor | malformed | file_missing (not_accepted: retired 2026-11-26)
  trigger: string; // file-linked | file-changed | workspace-load
  at: number;
  task_id?: number;
  task_status?: string;
  graph_id?: number;
  /** the pipeline's native (structural) graph exists — file link builds it first */
  structural_done?: boolean;
  /** who built the structural graph: the link worker or the walk (when the walk reached the file first) */
  created_by?: "link" | "walk";
  /** append-only: what walks added on top (e.g. the prompt-relative file role); never part of the structural graph */
  semantic_layers?: { kind: string; by: string; at: number; detail?: { role?: string; reasoning?: string; trace_id?: string | null; task_id?: number | null } }[];
  previous_task_id?: number;
  nodes?: number;
  edges?: number;
  entries?: string[];
  error?: string;
  note?: string;
}
export interface EntryConcept { modality: string; explicit_entry_points: boolean; entry: string }
export interface FileGraphsResponse { success: boolean; enabled: boolean; count: number; files: FileGraphRow[]; entry_concepts: EntryConcept[] }

export function fetchFileGraphs(projectId?: number | null): Promise<FileGraphsResponse> {
  return hostGet<FileGraphsResponse>(`/callgraph/files${projectId ? `?project_id=${projectId}` : ""}`);
}

// ── Capability gaps (GET /capability/gaps) ──────────────────────────────────────────────────
// EVERY row of capability_gaps.json (the marketplace overview lists only the `wanted` ones).
export interface CapabilityGapsResponse {
  success: boolean;
  count: number;
  by_status: Record<string, number>;
  gaps: MarketplaceWanted[];
}

export function fetchCapabilityGaps(): Promise<CapabilityGapsResponse> {
  return hostGet<CapabilityGapsResponse>("/capability/gaps");
}

// ── Methodology refinement (GET /methodology/refinement) ────────────────────────────────────
// What the rule gate recorded (rules judged clearly NOT applicable, applicable rules no step cites) and what the refinement action did.
// Evidence and outcomes only — nothing here is scored.
export interface RefinementReport {
  methodologies_with_inapplicable_rules?: { methodology_id: number; methodology: string; walks_flagged: number; rules_not_applicable: Record<string, number> }[];
  uncovered_rule_refs?: Record<string, number>;
  note?: string;
}

export interface RefinementRetirement {
  status: "retired" | "skipped" | "refused" | string;
  reason?: string;
  removed?: unknown;
  previous_body_path?: string | null;
  new_version?: unknown;
}

export interface RefinementAction {
  ts_ms?: number;
  /** "split" = a focused methodology was created for the rule · "declined" = the vote was not unanimous, the rule stays */
  kind: "split" | "declined" | string;
  methodology_id: number;
  methodology?: string;
  rule?: string;
  rule_text?: string;
  evidence_count?: number;
  original_body_path?: string | null;
  strength?: number;
  reason?: string;
  new_methodology_id?: number | null;
  new_name?: string;
  original_rule_retirement?: RefinementRetirement;
}

export interface MethodologyRefinementResponse {
  success: boolean;
  report: RefinementReport;
  actions: RefinementAction[];
  /** number of lines recorded in methodology_refinement_candidates.jsonl */
  candidates: number;
}

export function fetchMethodologyRefinement(): Promise<MethodologyRefinementResponse> {
  return hostGet<MethodologyRefinementResponse>("/methodology/refinement");
}

// ── Jurisdiction policy surface (GET/POST /jurisdiction/*) ───────────────────────────────────
// The instance's OWN jurisdiction policy (versioned, durable), per-requirement agreements, held outbound transfers, the append-only decision log
// (hashes + rule vocabulary only), and the erasure path. Hardening is the operator's per-instance policy, not a fixed rule.
export interface JurisdictionRequirementStatus {
  key: string; title: string; text: string; source: string; version: number;
  accepted_current: boolean; accepted_version: number | null; stale: boolean; by: string | null; at: number | null;
  /** Which jurisdiction DECLARED this requirement ("" = this instance's own policy). */
  jurisdiction?: string;
  /** When the text and its sources were last checked against the published source (ISO date); empty = not re-checked since drafted. */
  reviewed?: string;
  /** agreement (accept) | action (mark done) | block (cannot be lifted) | warn (notice, logged once). */
  enforcement?: "agreement" | "action" | "block" | "warn" | string;
  applies?: { outbound?: boolean | null; personal_data?: boolean | null; regions?: string[]; actions?: string[]; destinations?: string[] };
}
export interface JurisdictionPolicy {
  disclaimer?: string; version: number; updated_at: number; updated_by: string; origin: string;
  enabled: boolean; hosting_region: string; residency_note: string;
  providers: { endpoint_contains: string; region: string; note?: string }[];
  default_region_unlisted_endpoint: string;
  allow_personal_data_regions: string[];
  on_personal_data_outbound: string; unknown_jurisdiction: string; conflict_resolution: string;
  require_agreements_before_outbound: boolean;
  /** Jurisdictions that apply beyond the instance region because of who it serves or exchanges with (e.g. ["eu"] for an EU peer). */
  nexus_jurisdictions?: string[];
  requirements: { key: string; title: string; text: string; source?: string; version: number }[];
  detection: { deterministic: boolean; kinds: string[]; vote: boolean; vote_model: string; vote_model_region: string };
  erasure: { enabled: boolean; keep_before_copy: boolean; retention_days: number | null; covers: string[] };
  p2p: { publish_kinds: string[]; recall_notice: boolean; share_policy_as_offer: boolean };
  exempt_pipelines: number[];
  /** Sidecar tools that reach an external destination (null = shipped rows). */
  tool_egress?: { tool_prefix: string; destination: string; note?: string }[] | null;
  /** What happens when personal-data shapes are bound for an agent on its own terms (agent:claude-code, agent:zcode, agent:*): allow_logged | await_operator | block. */
  agent_own_terms_on_personal_data?: string;
}
export interface JurisdictionHold { await_id: string; kind: string; status: string; subject: string; reason: string; created_at_ms: number }
export interface JurisdictionPolicyResponse {
  success: boolean; fingerprint: string; policy: JurisdictionPolicy;
  agreements: JurisdictionRequirementStatus[]; unaccepted: string[]; holds: JurisdictionHold[];
  /** Every effective requirement still awaiting the operator (any jurisdiction; agreement or action). */
  unaccepted_all?: string[];
  /** Jurisdictions whose requirements apply to this instance (global, its region, what those extend). */
  applicable_jurisdictions?: string[];
  /** G12: the region this instance knows (configured or hardware-detected); null/empty = unknown, only Global rules apply. */
  instance_region?: string | null; region_known?: boolean; jurisdiction_enabled?: boolean;
}
export interface JurisdictionDecision {
  at: number; entry_point: string; subject_hash: string; region: string | null; region_known: boolean;
  policy_version: number; policy_fp: string; rules_fp: string; outcome: string; matched: string[]; detail: string;
}
export interface ErasurePlanResponse {
  success: boolean; error?: string;
  plan?: {
    needle_hash: string; total_matches: number; files: { path: string; matches: number; kind: string }[]; not_covered: string[];
    /** History store versions (files + containers) containing the needle; apply tombstones them and frees unreferenced chunks. */
    history?: { scope: string; id: string; version: number; matches: number }[];
    history_binary_versions?: number; history_unreadable?: string[];
    older_than_days?: number | null;
    /** Set by apply: [versions tombstoned, chunk objects removed, bytes freed]. */
    applied_history?: [number, number, number] | null;
  };
}

/** Opt-in usage limits (none established by default). A reached limit HOLDS the call (AWAITING_OPERATOR) until the window rolls. */
export interface UsageLimit { per_hour?: number | null; per_day?: number | null }
export interface UsageClassLimits { default?: UsageLimit | null; keys: Record<string, UsageLimit> }
export interface UsageLimitsConfig { version?: number; updated_at?: number; updated_by?: string; mcp: UsageClassLimits; non_mcp: UsageClassLimits }
export interface UsageLimitsState {
  success: boolean; error?: string;
  state: {
    limits: UsageLimitsConfig; any_established: boolean;
    rules: { class: "mcp" | "non_mcp"; rule: string; per_hour: number | null; per_day: number | null; used_hour: number; used_day: number; held: boolean }[];
  };
}
export function fetchUsageLimits(): Promise<UsageLimitsState> {
  return hostGet<UsageLimitsState>("/usage/limits");
}
export function saveUsageLimits(limits: UsageLimitsConfig, by = "operator") {
  return hostPost<{ success: boolean; error?: string }>("/usage/limits", { limits, by });
}
export function fetchJurisdictionPolicy(): Promise<JurisdictionPolicyResponse> {
  return hostGet<JurisdictionPolicyResponse>("/jurisdiction/policy");
}
export function saveJurisdictionPolicy(policy: JurisdictionPolicy, by = "operator") {
  return hostPost<{ success: boolean; error?: string; version?: number }>("/jurisdiction/policy", { policy, by });
}
export function setJurisdictionAgreement(key: string, accepted: boolean, by = "operator") {
  return hostPost<{ success: boolean; error?: string }>("/jurisdiction/agree", { key, accepted, by });
}
export function fetchJurisdictionDecisions(since = 0) {
  return hostGet<{ success: boolean; count: number; decisions: JurisdictionDecision[] }>(`/jurisdiction/decisions?since=${since}`);
}
/** One source (a rule's citation or a declared requirement) the meta loop wants (re-)checked. `how` = the walk prompt that captures it as text. */
export interface LegalReviewItem {
  scope: string; kind: "rule_source" | "requirement" | string; key: string; source: string; topics: string[]; reasons: string[];
  last_checked_day: string | null; how: string;
}
export interface LegalReviewQueue {
  success: boolean; enabled: boolean; generated_at_ms: number; interval_days: number; scopes: string[];
  total_sources: number; queued: number; items: LegalReviewItem[]; note?: string;
}
/** GET /jurisdiction/review_queue — the instance's laws / U.N. sources / requirements that need a (re-)check, and why. Read-only. */
export function fetchLegalReviewQueue() {
  return hostGet<LegalReviewQueue>("/jurisdiction/review_queue");
}
export function decideOutboundTransfer(scope: "content" | "region", key: string, approve: boolean, awaitId?: string, by = "operator") {
  return hostPost<{ success: boolean; error?: string }>("/jurisdiction/outbound/approve", { scope, key, approve, await_id: awaitId, by });
}
/** What applies to the person asking: the instance's region, the jurisdictions they stated, the scopes in force for them. */
export function fetchMyJurisdictions() {
  return hostGet<{ success: boolean; known_person: boolean; instance_region: string | null; stated: string[]; in_force: { scope: string; has_rules: boolean }[] }>("/jurisdiction/me");
}
/** State one's own jurisdictions: added to the instance's, never replacing them. An empty list takes them away again. */
export function stateMyJurisdictions(jurisdictions: string[]) {
  return hostPost<{ success: boolean; error?: string; stated?: string[] }>("/jurisdiction/me", { jurisdictions });
}
/** Close a law-change proposal: `applied` = the operator updated the rule file; false = dismissed. Edits no law itself. */
export function decideLawChange(awaitId: string, applied: boolean, by = "operator") {
  return hostPost<{ success: boolean; error?: string }>("/jurisdiction/law_change", { await_id: awaitId, applied, by });
}
/** `olderThanDays` = the operator-triggered retention filter (never automatic): only items older than N days are listed / erased. */
export function planErasure(needle: string, olderThanDays?: number) {
  return hostPost<ErasurePlanResponse>("/jurisdiction/erasure/plan", { needle, older_than_days: olderThanDays });
}
export function applyErasure(needle: string, confirm: string, by = "operator", olderThanDays?: number) {
  return hostPost<ErasurePlanResponse>("/jurisdiction/erasure/apply", { needle, confirm, by, older_than_days: olderThanDays });
}
export function adoptStagedJurisdictionPolicy(path: string, by = "operator") {
  return hostPost<{ success: boolean; error?: string; version?: number }>("/jurisdiction/policy/adopt", { path, by });
}
export function exportJurisdictionPolicy() {
  return hostGet<{ success: boolean; content: unknown }>("/jurisdiction/policy/export");
}
export interface JurisdictionMergeDiff {
  preview: boolean; changed: boolean; from_version: number; to_version?: number; note?: string;
  added: { providers: { endpoint_contains: string; region: string; note?: string }[]; tool_egress: { tool_prefix: string; destination: string; note?: string }[]; requirements: { key: string; title: string; version: number }[] };
}
/** EXPLICIT operator action: add the shipped default providers / tool_egress / requirements rows a saved policy predates. `preview` (default) writes nothing. */
export function mergeJurisdictionDefaults(preview = true, by = "operator") {
  return hostPost<{ success: boolean; error?: string; merge?: JurisdictionMergeDiff }>("/jurisdiction/policy/merge_defaults", { preview, by });
}

// ── Native history store (src/history; routes /history/*) ────────────────────────────────────────────────────────────────────────────
export interface HistoryRow {
  v: number;
  ts: number;
  reason: string;
  path?: string | null;
  size: number;
  hash: string;
  chunks: string[];
}
export interface HistoryItem {
  scope: "file" | "container" | string;
  id: string;
  versions: number;
  last_ts: number;
  last_reason: string;
  size: number;
  path: string | null;
}
export interface HistoryHunk {
  header: string;
  lines: string[];
}
export interface HistoryDiff {
  binary: boolean;
  coarse?: boolean;
  hunks?: HistoryHunk[];
  chunks_from?: number;
  chunks_to?: number;
  chunks_shared?: number;
  chunks_added?: number;
  chunks_removed?: number;
  note?: string;
  from?: { v: number; ts: number; size: number; reason: string };
  to?: { v: number; ts: number; size: number; reason: string };
}
export function fetchHistoryStatus(scope?: "file" | "container") {
  return hostPost<{ success: boolean; error?: string; items: HistoryItem[] }>("/history/status", { scope: scope ?? null });
}
export function fetchHistoryList(scope: string, id: string | number) {
  return hostPost<{ success: boolean; error?: string; versions: HistoryRow[] }>("/history/list", { scope, id: String(id) });
}
export function fetchHistoryDiff(scope: string, id: string | number, from?: number, to?: number) {
  return hostPost<{ success: boolean; error?: string; diff: HistoryDiff }>("/history/diff", { scope, id: String(id), from: from ?? null, to: to ?? null });
}
export function fetchHistoryContent(scope: string, id: string | number, version: number, offset?: number, length?: number) {
  return hostPost<{ success: boolean; error?: string; total: number; offset: number; returned: number; content: string }>("/history/read", {
    scope,
    id: String(id),
    version,
    offset: offset ?? null,
    length: length ?? null,
  });
}
/** Operator action: put a recorded version back. The host records the CURRENT state first (reason pre-restore), so a restore is reversible. */
export function restoreHistoryVersion(scope: string, id: string | number, version: number, by = "operator") {
  return hostPost<{ success: boolean; error?: string; restored?: string }>("/history/restore", { scope, id: String(id), version, confirm: "RESTORE", by });
}

// ── Held outbound calls (jurisdiction gate; GET /jurisdiction/held) ───────────────────────────────────────────────────────────────────
export interface HeldCall {
  await_id: string;
  kind: string;
  subject: string;
  reason: string;
  task_id?: string | null;
  created_at_ms: number;
  age_ms: number;
  attempts: number;
  next_attempt_at_ms: number;
  backoff_secs: number;
}
export interface HeldCallsResponse {
  success: boolean;
  error?: string;
  now_ms: number;
  held: HeldCall[];
  unaccepted_requirements: string[];
  held_decisions: Array<Record<string, unknown>>;
  note?: string;
}
export function fetchHeldCalls(since?: number) {
  return hostGet<HeldCallsResponse>(`/jurisdiction/held${since ? `?since=${since}` : ""}`);
}

// ── Walk steps waiting on an agent (GET /agent/open) ──────────────────────────────────────────────────────────────────────────────────
export interface OpenAgentRequest {
  id: string;
  tool: string;
  target: string;
  caller: string;
  trace_id: string;
  at: number;
  age_secs: number;
  context?: { task_id?: number | string | null; step_index?: number | null; [k: string]: unknown } | null;
  input?: unknown;
}
export function fetchOpenAgentRequests() {
  return hostGet<{ success: boolean; requests: OpenAgentRequest[] }>("/agent/open");
}

// ── Ozone Vault (design item (d), 2026-12-01) ─────────────────────────────────────────────────────────────────────────────────────
// Operator SESSION only (the host refuses its internal token on /vault/). The passphrase goes in the request body once and is never
// stored or logged by the UI (the Electron bridge withholds /vault/ bodies from its log). Unlock is in-memory on the host and expires
// when idle or on restart, by design (operator 2026-12-01: no unlock across restarts).
export interface VaultStatus {
  success: boolean;
  exists?: boolean;
  unlocked?: boolean;
  max_lease_secs?: number;
  kinds?: string[];
  error?: string;
}

export function fetchVaultStatus(): Promise<VaultStatus> {
  return hostGet<VaultStatus>("/vault/status");
}

export function vaultUnlock(passphrase: string): Promise<{ success: boolean; error?: string }> {
  return hostPost("/vault/unlock", { passphrase });
}

export function vaultLock(): Promise<{ success: boolean; error?: string }> {
  return hostPost("/vault/lock", {});
}

// ── Privacy indicator (E8 / T8 / S13, 2026-12-01) ──────────────────────────────────────────────────────────────────────────────────────
// Where model calls actually went, from the host's own destination classifier (no content). "local only" only while every recent call
// stayed on this device; otherwise the off-device destinations.
export interface PrivacyDestination { region?: string; label: string; kind: string; count: number; last_ms: number }
export interface PrivacySummary {
  state: "no_calls_yet" | "no_recent_calls" | "local_only" | "off_device";
  local_only: boolean | null;
  window_secs: number;
  off_device: PrivacyDestination[];
  local: PrivacyDestination[];
}
export function fetchPrivacyStatus(): Promise<{ success: boolean; privacy?: PrivacySummary; error?: string }> {
  return hostGet("/privacy/status");
}
