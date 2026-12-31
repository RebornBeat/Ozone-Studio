// Ozone-Studio Reverse-Engineering MCP — docs/REVERSE_ENGINEERING_GUIDE.md
// build order item 1: "RETarget container type + approval field (small,
// additive)". No new Rust types needed — ZSEI containers are already
// generic JSON; RETarget/hypothesis records use the existing Derived
// container type + a naming convention (matching how FileReference
// containers use "File: {path}" in metadata.name), the same pattern this
// session already used for the AMT's UnverifiedNode route.
//
// Real container schema confirmed live against this host (not guessed —
// every field name/shape below was verified via a real /zsei/query
// CreateContainer round-trip before this server was written; container
// 40503 is the real proof, "RETarget: test").
//
// Tools:
//   re_target_create {name, scope, [jurisdiction, jurisdiction_basis optional], approval_ref}
//     → a real RETarget container under /SharedContext (parent 8),
//       required before any probe on a target per the guide's own §6
//       guardrail: "RE probes never run on targets outside the declared
//       scope." This tool only records the declaration — it does not
//       itself run any probe, capture, or observation.
//   re_target_list {}
//     → real declared targets, read live from the graph (child_ids of
//       container 8, filtered to this tool's naming convention).
//   re_hypothesis_add {target_container_id, surface, claim, confidence?}
//     → a real UnverifiedNode-style graph candidate (guide §4 step 3),
//       parented under its target — "every hypothesis... becomes a graph
//       candidate, never silent tribal knowledge."
//
// HONEST SCOPE (guide §7 build order items 2-6 — NOT built here): wire-
// surface collector, visual-surface loop, probe runner, graduation path,
// mobile connector template. This tool is the declaration/approval layer
// only — it makes "declare + hypothesize" real; it does not yet capture
// any traffic, screen, or probe result. That's real, separate work.
//
// Env: OZONE_RE_PORT (default 3260), OZONE_HOST (default :50051).

import { createServer } from "node:http";
import http from "node:http";

const PORT = Number(process.env.OZONE_RE_PORT ?? 3260);
const OZONE_HOST = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
const SHARED_CONTEXT_ROOT_ID = 8;

function zseiQuery(query) {
  return new Promise((resolve, reject) => {
    const body = JSON.stringify({ query, session_token: "" });
    const url = new URL("/zsei/query", OZONE_HOST);
    const req = http.request(
      { hostname: url.hostname, port: url.port, path: url.pathname, method: "POST", headers: { "Content-Type": "application/json" }, timeout: 10000 },
      (res) => { let d = ""; res.on("data", (c) => (d += c)); res.on("end", () => { try { resolve(JSON.parse(d)); } catch (e) { reject(e); } }); },
    );
    req.on("error", reject);
    req.on("timeout", () => { req.destroy(); reject(new Error("zsei query timed out")); });
    req.write(body);
    req.end();
  });
}

// The exact real Container shape — every field confirmed live (container
// 40503) before this server existed. containerType/modality are the only
// two fields callers vary; everything else is honest, real-default state
// for a freshly-declared record (zero history, zero embedding, zero hash
// — this container has no content of its own to hash).
function buildContainer({ parentId, containerType, modality, name }) {
  const now = Math.floor(Date.now() / 1000);
  return {
    global_state: { container_id: 0, child_count: 0, version: 1, parent_id: parentId, child_ids: [] },
    local_state: {
      metadata: { container_type: containerType, modality, created_at: now, updated_at: now, provenance: "re-mcp", permissions: 0, owner_id: 0, name, materialized_path: null },
      context: { categories: [], methodologies: [], keywords: [], topics: [], relationships: [], learned_associations: [], embedding: null },
      storage: { db_shard_id: null, vector_index_ref: null, object_store_path: null, compression_type: "None" },
      hints: { access_frequency: 0, hotness_score: 0.0, last_accessed: now, centroid: null, ml_prediction_weight: 0.0 },
      integrity: { content_hash: new Array(32).fill(0), semantic_fingerprint: [], last_verified: 0, integrity_score: 1.0, version_history: [] },
      file_context: null, code_context: null, text_context: null, external_ref: null,
    },
  };
}

function reply(res, code, body) {
  res.writeHead(code, { "Content-Type": "application/json" });
  res.end(JSON.stringify(body));
}

import { guardOk, internalTokenValue } from "../shared/guard.mjs";
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return; // loopback guard (tools/shared/guard.mjs)
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) {
    reply(res, 404, { error: "POST /call only" });
    return;
  }
  const chunks = [];
  let size = 0;
  req.on("data", (c) => { size += c.length; if (size > (Number(process.env.OZONE_MCP_MAX_BODY_BYTES) || 512 * 1024 * 1024)) { if (!res.headersSent) { res.writeHead(413, { "Content-Type": "application/json", Connection: "close" }); res.end(JSON.stringify({ success: false, error: `request body is over the transport guard (OZONE_MCP_MAX_BODY_BYTES, default 512 MiB) — NOT processed (nothing was cut); this is a host-memory guard, not a model limit — chunk the call` }), () => req.destroy()); } } else chunks.push(c); });
  req.on("end", async () => {
    let tool = "";
    let input = {};
    try {
      const body = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
      tool = String(body?.tool ?? "");
      input = body?.input ?? {};
    } catch {
      reply(res, 400, { success: false, error: "invalid JSON body" });
      return;
    }
    try {
      if (tool === "re_target_create") {
        // 2026-12-31 (operator ruling): a jurisdiction tag is an OPTIONAL hook, never a requirement. The tool used to REFUSE a target with no
        // jurisdiction_basis; the jurisdiction gate reviews every call (RE probes included), and a tag, when given, only feeds it. name and scope stay required.
        if (!input.name || !input.scope) {
          reply(res, 200, { success: false, error: "name and scope are required (jurisdiction = scope codes and jurisdiction_basis = a legal basis in words are both optional; the gate reads them when given)" });
          return;
        }
        const label = `RETarget: ${input.name}`;
        const container = buildContainer({ parentId: SHARED_CONTEXT_ROOT_ID, containerType: "Derived", modality: "External", name: label });
        // Real declared fields land in context.topics (searchable, real —
        // not a side-channel; a future GetContainer read sees exactly
        // this) rather than inventing new typed struct fields.
        container.local_state.context.topics = [
          `scope:${input.scope}`,
          // `jurisdiction` = scope code(s) (do, us-ca, eu): each adds that scope's laws to the gate's review of every call naming this target. `jurisdiction_basis` = the
          // declared legal basis in words: shown to the reviewer as a declaration, never a scope (it used to be written as a jurisdiction: tag no code could read).
          ...[input.jurisdiction ?? []].flat().map((c) => String(c).trim().toLowerCase()).filter((c) => /^[a-z0-9_-]{1,64}$/.test(c)).map((c) => `jurisdiction:${c}`),
          ...(input.jurisdiction_basis ? [`jurisdiction_basis:${input.jurisdiction_basis}`] : []),
          `approval:${input.approval_ref ?? "(none recorded — operator approval pending)"}`,
          // R1 (EDITED 2026-11-25, uncompiled/untested): the PROFILE — per kind of target. No allowed_probes list => nothing is probe-able (the gate in re_probe_record refuses).
          `kind:${["software", "game", "mobile_app", "phone", "car", "tv", "device", "other"].includes(input.kind) ? input.kind : "other"}`,
          `openness:${["open", "closed", "partial"].includes(input.openness) ? input.openness : "closed"}`,
          `owner:${input.owner ?? "(undeclared)"}`,
          `purpose:${input.purpose ?? "(undeclared)"}`,
          ...(Array.isArray(input.surfaces) ? input.surfaces.map((x) => `surface_declared:${x}`) : []),
          ...(Array.isArray(input.allowed_probes) ? input.allowed_probes.map((x) => `probe_allowed:${x}`) : []),
        ];
        const result = await zseiQuery({ CreateContainer: { parent_id: SHARED_CONTEXT_ROOT_ID, container } });
        if (!result.success) { reply(res, 200, { success: false, error: result.error ?? "container creation failed" }); return; }
        reply(res, 200, { success: true, output: { target_container_id: result.result.ContainerID, name: input.name, scope: input.scope } });
      } else if (tool === "re_target_list") {
        const result = await zseiQuery({ GetContainer: { container_id: SHARED_CONTEXT_ROOT_ID } });
        if (!result.success) { reply(res, 200, { success: false, error: result.error ?? "read failed" }); return; }
        const childIds = result.result.Container.global_state.child_ids;
        const targets = [];
        for (const id of childIds) {
          const c = await zseiQuery({ GetContainer: { container_id: id } });
          const meta = c?.result?.Container?.local_state?.metadata;
          if (meta?.name?.startsWith("RETarget: ")) {
            targets.push({
              container_id: id,
              name: meta.name.replace("RETarget: ", ""),
              topics: c.result.Container.local_state.context.topics,
              created_at: meta.created_at,
            });
          }
        }
        reply(res, 200, { success: true, output: { targets, count: targets.length } });
      } else if (tool === "re_hypothesis_add") {
        if (!input.target_container_id || !input.surface || !input.claim) {
          reply(res, 200, { success: false, error: "target_container_id, surface, and claim are all required" });
          return;
        }
        const label = `REHypothesis[${input.surface}]: ${input.claim}`;
        const container = buildContainer({ parentId: input.target_container_id, containerType: "Derived", modality: "External", name: label });
        container.local_state.context.topics = [
          `surface:${input.surface}`,
          "status:unverified", // R5: no confidence field — a hypothesis is unverified until a finding says yes/no
        ];
        const result = await zseiQuery({ CreateContainer: { parent_id: input.target_container_id, container } });
        if (!result.success) { reply(res, 200, { success: false, error: result.error ?? "container creation failed" }); return; }
        reply(res, 200, { success: true, output: { hypothesis_container_id: result.result.ContainerID, surface: input.surface, claim: input.claim, status: "unverified" } });
      } else if (tool === "re_probe_record") {
        // R2 (EDITED 2026-11-25, uncompiled/untested): the GATE + LOG for a probe. It does NOT run the probe (the governed tool for that surface does); it refuses unless the target has a recorded approval, the surface is declared, and the probe is in the target's allowed_probes — then logs one container per probe.
        for (const k of ["target_container_id", "surface", "probe", "outcome"]) if (!input[k]) { reply(res, 200, { success: false, error: `${k} is required` }); return; }
        const t = await zseiQuery({ GetContainer: { container_id: input.target_container_id } }); const topics = t?.result?.Container?.local_state?.context?.topics ?? [];
        if (!t?.success || !topics.some((x) => x.startsWith("scope:"))) { reply(res, 200, { success: false, error: "target not found (not an RETarget)" }); return; }
        const approved = topics.find((x) => x.startsWith("approval:")) ?? ""; const why = [];
        if (!approved || approved.includes("(none recorded")) why.push("no approval recorded for this target");
        if (!topics.includes(`surface_declared:${input.surface}`)) why.push(`surface '${input.surface}' is not declared on the profile`);
        if (!topics.includes(`probe_allowed:${input.probe}`)) why.push(`probe '${input.probe}' is not in the profile's allowed_probes`);
        if (why.length) { reply(res, 200, { success: false, error: `probe REFUSED: ${why.join("; ")}` }); return; }
        const c = buildContainer({ parentId: input.target_container_id, containerType: "Derived", modality: "External", name: `REProbe[${input.surface}/${input.probe}]: ${input.outcome}` });
        c.local_state.context.topics = [`surface:${input.surface}`, `probe:${input.probe}`, `outcome:${input.outcome}`, ...(input.result_ref ? [`result_ref:${input.result_ref}`] : []), ...(input.hypothesis ? [`hypothesis:${input.hypothesis}`] : [])];
        const r = await zseiQuery({ CreateContainer: { parent_id: input.target_container_id, container: c } });
        if (!r.success) { reply(res, 200, { success: false, error: r.error ?? "probe log failed" }); return; }
        reply(res, 200, { success: true, output: { probe_container_id: r.result.ContainerID, logged: true } });
      } else if (tool === "re_finding_add") {
        // R3: yes/no only, cites the deciding probes. R7: `graduate_as` marks the finding for the tool-creation path (provenance discovered_via: reverse-engineering; citations = the probe trail).
        if (!input.target_container_id || !input.hypothesis || typeof input.verified !== "boolean" || !Array.isArray(input.probe_container_ids) || !input.probe_container_ids.length) { reply(res, 200, { success: false, error: "target_container_id, hypothesis, verified (true|false) and at least one probe_container_id are required — a finding cites its deciding probes; no confidence" }); return; }
        const c = buildContainer({ parentId: input.target_container_id, containerType: "Derived", modality: "External", name: `REFinding[${input.verified ? "yes" : "no"}]: ${input.hypothesis}` });
        c.local_state.context.topics = [`verified:${input.verified}`, `hypothesis:${input.hypothesis}`, ...input.probe_container_ids.map((x) => `probe_container:${x}`), ...(input.graduate_as && input.verified ? [`graduate_as:${input.graduate_as}`, "discovered_via:reverse-engineering"] : [])];
        c.local_state.context.relationships = input.probe_container_ids.map((x) => ({ target_id: Number(x), relation_type: "ValidatedBy", discovered_via: "ToolOutput", graph_hops: null }));
        const r = await zseiQuery({ CreateContainer: { parent_id: input.target_container_id, container: c } });
        if (!r.success) { reply(res, 200, { success: false, error: r.error ?? "finding failed" }); return; }
        // K19 (EDITED 2026-11-25, uncompiled/untested): graduation — a verified finding with `graduate_as` is handed to the host's capability-gap record (POST /capability/gap, internal token held by THIS tool server), which the tool-creation closure consumes.
        let graduation = null;
        if (input.verified && input.graduate_as) {
          try {
            const tok = internalTokenValue(); if (!tok) throw new Error("no internal token available");
            const g = await fetch(`${OZONE_HOST}/capability/gap`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify({ name: input.graduate_as, detail: input.hypothesis, target_container_id: input.target_container_id, finding_container_id: r.result.ContainerID, probe_container_ids: input.probe_container_ids }) });
            graduation = await g.json().catch(() => ({ success: false, error: `host answered ${g.status}` }));
          } catch (e) { graduation = { success: false, error: String(e?.message ?? e) }; }
        }
        reply(res, 200, { success: true, output: { finding_container_id: r.result.ContainerID, verified: input.verified, graduate_as: input.verified ? input.graduate_as ?? null : null, graduation } });
      } else if (tool === "re_profile_get") {
        // R4: the profile + counts read live from the children.
        const t = await zseiQuery({ GetContainer: { container_id: input.target_container_id } }); const C = t?.result?.Container;
        if (!C) { reply(res, 200, { success: false, error: "target not found" }); return; }
        const counts = { hypotheses: 0, probes: 0, findings_yes: 0, findings_no: 0 };
        for (const id of C.global_state.child_ids) { const n = (await zseiQuery({ GetContainer: { container_id: id } }))?.result?.Container?.local_state?.metadata?.name ?? ""; if (n.startsWith("REHypothesis")) counts.hypotheses++; else if (n.startsWith("REProbe")) counts.probes++; else if (n.startsWith("REFinding[yes]")) counts.findings_yes++; else if (n.startsWith("REFinding[no]")) counts.findings_no++; }
        reply(res, 200, { success: true, output: { target_container_id: input.target_container_id, topics: C.local_state.context.topics, counts } });
      } else {
        reply(res, 200, { success: false, error: `unknown re tool '${tool}' (re_target_create, re_target_list, re_hypothesis_add, re_probe_record, re_finding_add, re_profile_get)` });
      }
    } catch (e) {
      reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) });
    }
  });
});

server.on("error", (err) => {
  if (err.code === "EADDRINUSE") { console.error(`[re-mcp] :${PORT} in use — skipping`); return; }
  console.error("[re-mcp] server error:", err);
});

server.listen(PORT, "127.0.0.1", () => {
  console.error(`[re-mcp] /call on 127.0.0.1:${PORT} — re_target_create, re_target_list, re_hypothesis_add (declaration/approval layer only — no capture yet, see header)`);
});
