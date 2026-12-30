// farm-mcp (named browser-farm-mcp until 2026-12-30): where the farm's address and key come from. Pure loading logic, no network, importable by tests.
//
// WHY THIS FILE EXISTS (2026-12-30): the host's MCP supervisor starts a tool server on its first call, but it spawns it with ONLY the port, the data dir,
// OZONE_SUPERVISED and the internal token (src/mcp_supervisor.rs start_port). A farm-mcp started that way had no OZONE_FARM_URL and came up LOCKED. The
// same data dir already carries per-device tool settings for other servers (roblox-mcp reads <data_dir>/tool_settings/roblox-mcp.json), so this server now
// reads <data_dir>/tool_settings/farm-mcp.json (the legacy name browser-farm-mcp.json is still read when the new file is absent) when the environment gives no farm:
//
//     { "url": "http://127.0.0.1:8080", "api_key_file": "/home/<you>/.browser-farm/api_key",
//       "farms": { "scripts": { "url": "http://127.0.0.1:8090", "api_key_file": "<farm_scripts home>/api_key" } } }      <- optional: more farm environments, chosen per call with "server"
//
// Order of precedence: OZONE_FARM_SERVERS_FILE entries, then the environment (OZONE_FARM_URL + OZONE_FARM_API_KEY_FILE | OZONE_FARM_API_KEY), then the settings
// file for whatever the environment did not give. The settings file holds the key FILE'S PATH only: an inline "api_key" there is ignored on purpose (settings
// are shown in UIs and logs; a key must live in a file only its owner can read). The key itself is never returned, logged or echoed.
import fs from "node:fs";
import path from "node:path";

export function settingsPath(env = process.env) {
  const dir = env.OZONE_ZSEI_DATA_DIR;
  return dir ? path.join(dir, "tool_settings", "farm-mcp.json") : null;
}

/** The file's name before the 2026-12-30 rename. Read only when settingsPath() does not exist, so an operator who already wrote it loses nothing. */
export function legacySettingsPath(env = process.env) {
  const dir = env.OZONE_ZSEI_DATA_DIR;
  return dir ? path.join(dir, "tool_settings", "browser-farm-mcp.json") : null;
}

export function readSettings(env = process.env, warn = console.error) {
  let p = settingsPath(env);
  if (!p) return {};
  let raw;
  try { raw = fs.readFileSync(p, "utf8"); } catch {
    const old = legacySettingsPath(env);
    try { raw = fs.readFileSync(old, "utf8"); p = old; warn(`[farm-mcp] ${old} is this file under its old name (the server was renamed from browser-farm-mcp): rename it to farm-mcp.json`); } catch { return {}; }
  }
  try {
    const s = JSON.parse(raw);
    if (!s || typeof s !== "object" || Array.isArray(s)) return {};
    if ("api_key" in s) warn(`[farm-mcp] ${p}: an inline "api_key" is ignored; put the key in a file only you can read and set "api_key_file"`);
    return s;
  } catch (e) {
    warn(`[farm-mcp] ${p} is not valid JSON (${e.message}); ignoring it`);
    return {};
  }
}

export function expandHome(p, env = process.env) {
  const s = String(p ?? "");
  return s.startsWith("~/") && env.HOME ? path.join(env.HOME, s.slice(2)) : s;
}

export function readKeyFile(file) {
  if (!file) return "";
  try { return fs.readFileSync(file, "utf8").trim(); } catch { return ""; }
}

// The key file's mode is checked once, loudly and without blocking: older setups used any mode.
export function warnIfShared(file, warn = console.error) {
  try {
    const m = fs.statSync(file).mode;
    if (m & 0o077) warn(`[farm-mcp] ${file} can be read by other users: chmod 600 it`);
  } catch { /* unreadable files are reported by the empty key */ }
}

function farm(url, keyFile, inlineKey, env, warn) {
  const kf = keyFile ? expandHome(keyFile, env) : "";
  if (kf) warnIfShared(kf, warn);
  return { url: String(url ?? "").replace(/\/+$/, ""), key: kf ? readKeyFile(kf) : String(inlineKey ?? "").trim(), key_file: kf };
}

export function loadFarms(env = process.env, warn = console.error) {
  const farms = {};
  const file = env.OZONE_FARM_SERVERS_FILE;
  if (file) {
    try {
      for (const [name, v] of Object.entries(JSON.parse(fs.readFileSync(file, "utf8")))) farms[name] = farm(v.url, v.api_key_file, v.api_key, env, warn);
    } catch (e) { warn("[farm-mcp] servers file unreadable:", e.message); }
  }
  const st = readSettings(env, warn);
  // More than one farm ENVIRONMENT from the settings file (2026-12-30): {"farms": {"scripts": {"url": "http://127.0.0.1:8090", "api_key_file": "..."}}} next to the top-level default. A host-started server has
  // no environment variables, so this is the only way it can address a second environment (the local script environment, tools/farm-cc/farm_scripts.py). A name from OZONE_FARM_SERVERS_FILE wins.
  if (st.farms && typeof st.farms === "object" && !Array.isArray(st.farms)) {
    for (const [name, v] of Object.entries(st.farms)) {
      if (!/^[A-Za-z0-9._-]{1,40}$/.test(name) || name === "default") { warn(`[farm-mcp] settings farms: "${name}" is not a usable name (letters, digits . _ -, at most 40, not "default"); ignored`); continue; }
      if (!v || typeof v !== "object" || typeof v.url !== "string" || !v.url) { warn(`[farm-mcp] settings farms.${name} needs a "url"; ignored`); continue; }
      if ("api_key" in v) warn(`[farm-mcp] settings farms.${name}: an inline "api_key" is ignored; use "api_key_file"`);
      if (!(name in farms)) farms[name] = farm(v.url, typeof v.api_key_file === "string" ? v.api_key_file : "", undefined, env, warn);
    }
  }
  const url = env.OZONE_FARM_URL || (typeof st.url === "string" ? st.url : "");
  if (url) {
    const keyFile = env.OZONE_FARM_API_KEY_FILE || (typeof st.api_key_file === "string" ? st.api_key_file : "");
    farms.default = farm(url, keyFile, env.OZONE_FARM_API_KEY, env, warn);
  }
  return farms;
}

// After a 401: take the key file's CURRENT content (the farm may have been restarted with a new key). Returns the new key or "" when nothing changed.
export function refreshKey(f) {
  if (!f || !f.key_file) return "";
  const fresh = readKeyFile(f.key_file);
  if (fresh && fresh !== f.key) { f.key = fresh; return fresh; }
  return "";
}
