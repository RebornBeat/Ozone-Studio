// Ozone-Studio Roblox runtime MCP — the PLAYER (Cordial, open-source, GPL-3.0) and STUDIO (Vinegar, open-source, GPL-3.0) as tools on THIS device.
// (operator 2026-11-18: play Roblox with the daughter on this PC with open-source clients; fork both; Ozone-Studio gets the tool for both.)
//
// Scope (honest): this is LIFECYCLE + OBSERVATION of the clients on this device — detect, launch, read logs, report status. It is NOT a game-automation surface:
// Cordial's maintainers deliberately provide no script execution/hooking, and Roblox bans third-party-client accounts in waves. Studio-side authoring (insert/run Luau,
// instances, physics) already lives in tools/engine-bridge (Roblox connector + Studio plugin); this tool does not duplicate it, it makes the Studio/Player APPS available.
//
// Tools ({input:{…}}):
//   roblox_status        {}                → what is installed on this device (Cordial flatpak, Vinegar flatpak/binary, forks under ~/Projects/forks), versions, running now, per-device settings
//   roblox_player_launch {}                → start the player (fixed `flatpak run` argv). REFUSED unless device setting allow_launch is true (operator action)
//   roblox_studio_launch {}                → start Studio via Vinegar (fixed argv). Same gate.
//   roblox_player_logs   {lines?}          → tail of the newest Roblox Player log from Cordial's profile, secrets redacted (read-only)
//   roblox_stop          {which}           → stop the running Cordial/Vinegar app by its flatpak id (fixed `flatpak kill`)
//
// PER-DEVICE SETTINGS: <data_dir>/tool_settings/roblox-mcp.json  { allow_launch:false, player_app:"io.github.luohoa97.Cordial", studio_app:"org.vinegarhq.Vinegar", max_log_lines:200 }
// (edited by the host's operator-only /mcp/tools/settings route). Env: OZONE_ROBLOX_PORT (3284), OZONE_ZSEI_DATA_DIR.

import { createServer } from "node:http";
import { execFile, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guardOk } from "../shared/guard.mjs";

const PORT = Number(process.env.OZONE_ROBLOX_PORT ?? 3284);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const DATA = process.env.OZONE_ZSEI_DATA_DIR ?? path.join(HERE, "..", "..", "zsei_data");
const FORKS = process.env.OZONE_FORKS_DIR ?? path.join(os.homedir(), "Projects", "forks");
const TOOLS = ["roblox_status", "roblox_player_launch", "roblox_studio_launch", "roblox_player_logs", "roblox_stop"];
const DEFAULTS = { allow_launch: false, player_app: "io.github.luohoa97.Cordial", studio_app: "org.vinegarhq.Vinegar", max_log_lines: 200 };
const APP_ID = /^[A-Za-z0-9_.\-]{3,120}$/;

function settings() {
  try { return { ...DEFAULTS, ...JSON.parse(fs.readFileSync(path.join(DATA, "tool_settings", "roblox-mcp.json"), "utf8")) }; } catch { return { ...DEFAULTS }; }
}
function run(cmd, args, timeout = 15000) {
  return new Promise((resolve) => execFile(cmd, args, { timeout, encoding: "utf8", maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */ }, (err, stdout, stderr) =>
    resolve(err ? { ok: false, missing: err.code === "ENOENT", error: String(stderr || err.message).trim().slice(0, 300), stdout: stdout ?? "" } : { ok: true, stdout })));
}
function appId(s, key) {
  const id = String(s[key] ?? "");
  if (!APP_ID.test(id)) throw new Error(`settings.${key} is not a valid flatpak application id`);
  return id;
}
async function flatpakInfo(id) {
  for (const scope of ["--user", "--system"]) {
    const r = await run("flatpak", ["info", scope, id]);
    if (r.ok) {
      const ver = /Version:\s*(.+)/.exec(r.stdout)?.[1]?.trim() ?? null;
      return { installed: true, scope: scope.slice(2), version: ver };
    }
    if (r.missing) return { installed: false, reason: "flatpak is not installed" };
  }
  return { installed: false };
}
async function running(id) {
  const r = await run("flatpak", ["ps", "--columns=application"]);
  return r.ok && r.stdout.split("\n").some((l) => l.trim() === id);
}
function forkInfo(name) {
  const dir = path.join(FORKS, name);
  if (!fs.existsSync(path.join(dir, ".git"))) return { present: false };
  return { present: true, dir };
}
function redact(text) {
  return text
    .replace(/(\.ROBLOSECURITY=)[^\s;"']+/gi, "$1[redacted]")
    .replace(/(bearer\s+)[A-Za-z0-9._\-]{16,}/gi, "$1[redacted]")
    .replace(/([?&](?:token|authtoken|ticket|key)=)[^&\s"']+/gi, "$1[redacted]")
    .replace(/\b[A-Fa-f0-9]{40,}\b/g, "[redacted-hex]");
}
function newestLog(playerApp) {
  const base = path.join(os.homedir(), ".var", "app", playerApp, "data");
  const hits = [];
  const walk = (d, depth) => {
    if (depth > 8) return;
    let ents; try { ents = fs.readdirSync(d, { withFileTypes: true }); } catch { return; }
    for (const e of ents) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p, depth + 1);
      else if (/Player.*\.log$/i.test(e.name)) hits.push({ p, t: fs.statSync(p).mtimeMs });
    }
  };
  walk(base, 0);
  return hits.sort((a, b) => b.t - a.t)[0]?.p ?? null;
}
function launch(id) {
  const child = spawn("flatpak", ["run", id], { detached: true, stdio: "ignore" });
  child.on("error", () => {});
  child.unref();
}
function needLaunchConsent(s) {
  if (s.allow_launch !== true) throw new Error("launching Roblox clients is OFF for this device (tool setting `allow_launch`) — the operator enables it in the tool's settings");
}

async function handle(tool, input) {
  const s = settings();
  switch (tool) {
    case "roblox_status": {
      const player = appId(s, "player_app"), studio = appId(s, "studio_app");
      return { success: true, output: {
        settings: s,
        player: { app: player, ...(await flatpakInfo(player)), running: await running(player), fork: forkInfo("cordial"), license: "GPL-3.0-or-later (Cordial)" },
        studio: { app: studio, ...(await flatpakInfo(studio)), running: await running(studio), fork: forkInfo("vinegar"), license: "GPL-3.0 (Vinegar)" },
        note: "Roblox bans accounts of third-party-client users in waves; use an account you can lose. Studio authoring tools live in tools/engine-bridge.",
      } };
    }
    case "roblox_player_launch": { needLaunchConsent(s); const id = appId(s, "player_app"); if (await running(id)) return { success: true, output: { already_running: true } }; launch(id); return { success: true, output: { launched: id } }; }
    case "roblox_studio_launch": { needLaunchConsent(s); const id = appId(s, "studio_app"); if (await running(id)) return { success: true, output: { already_running: true } }; launch(id); return { success: true, output: { launched: id } }; }
    case "roblox_player_logs": {
      const f = newestLog(appId(s, "player_app"));
      if (!f) return { success: false, error: "no Roblox Player log found for this device's player app" };
      const n = Math.max(1, Math.min(Number(input.lines ?? 80), Number(s.max_log_lines ?? 200)));
      const lines = fs.readFileSync(f, "utf8").split("\n");
      return { success: true, output: { file: path.basename(f), total_lines: lines.length, tail: redact(lines.slice(-n).join("\n")) } };
    }
    case "roblox_stop": {
      const which = String(input.which ?? "");
      if (!["player", "studio"].includes(which)) throw new Error("`which` must be 'player' or 'studio'");
      const id = appId(s, which === "player" ? "player_app" : "studio_app");
      const r = await run("flatpak", ["kill", id]);
      return r.ok ? { success: true, output: { stopped: id } } : { success: false, error: r.error || "could not stop (not running?)" };
    }
    default: return { success: false, error: `unknown roblox tool '${tool}' (${TOOLS.join(", ")})` };
  }
}

function reply(res, code, body) { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); }
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return;
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("roblox_status", {}).then((o) => reply(res, 200, o)).catch((e) => reply(res, 200, { success: false, error: String(e.message ?? e) })); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 1024 * 1024) { if (!res.headersSent) reply(res, 413, { success: false, error: "body too large" }); req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});
server.on("error", (err) => { if (err.code === "EADDRINUSE") { console.error(`[roblox-mcp] :${PORT} in use — skipping`); return; } console.error("[roblox-mcp] server error:", err); });
server.listen(PORT, "127.0.0.1", () => console.error(`[roblox-mcp] /call on 127.0.0.1:${PORT} — ${TOOLS.join(", ")} (allow_launch: ${settings().allow_launch})`));
