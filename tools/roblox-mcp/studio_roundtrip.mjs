// REAL Roblox Studio <-> engine-bridge round trip check (replaces the earlier SIMULATED-plugin proof).
// Prerequisites (the operator does these in Studio, run through Vinegar): the plugin tools/engine-bridge/runtime/roblox-studio-plugin/GamedevAllInOne.server.lua is installed in
// Studio's local Plugins folder, Game Settings > Security > Allow HTTP Requests = ON, and Studio's one-time "plugin wants to talk to 127.0.0.1" prompt is accepted.
// What this does: starts the Luau bridge (127.0.0.1:3002) from tools/engine-bridge/dist, waits for the REAL plugin to handshake (up to --wait seconds, default 600), then dispatches
// create_workspace_part and reports the dispatch status the plugin returned. Prints plain JSON; exit code 0 only when a real plugin answered "ok".
//   node tools/roblox-mcp/studio_roundtrip.mjs [--wait 600]
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
const HERE = path.dirname(fileURLToPath(import.meta.url));
const bridge = await import(pathToFileURL(path.join(HERE, "..", "engine-bridge", "dist", "connectors", "luau", "bridge.js")).href);
const wi = process.argv.indexOf("--wait");
const waitS = wi >= 0 ? Number(process.argv[wi + 1]) : 600;
await bridge.startLuauRuntimeBridge();
console.error(`[roundtrip] bridge up: ${JSON.stringify(bridge.getLuauRuntimeBridgeConnectionInfo())} — waiting up to ${waitS}s for the Studio plugin handshake`);
const t0 = Date.now();
let status;
while ((Date.now() - t0) / 1000 < waitS) {
  status = bridge.getLuauRuntimeBridgeStatus();
  if (status?.alive || status?.connected || status?.handshake) break;
  await new Promise((r) => setTimeout(r, 2000));
}
console.error(`[roundtrip] bridge status: ${JSON.stringify(status)}`);
const name = `OzoneRoundTrip_${Date.now().toString(36)}`;
const dispatch = await bridge.dispatchLuauCreateWorkspacePart({ name, anchored: true, position: { x: 0, y: 5, z: 0 }, size: { x: 4, y: 1, z: 2 } }, 20000);
const ok = dispatch?.status === "ok";
console.log(JSON.stringify({ real_plugin_answered: ok, part_name: name, dispatch, note: ok ? "look in Studio's Workspace for the part" : "no real plugin answer — see status" }, null, 2));
await bridge.stopLuauRuntimeBridge();
process.exit(ok ? 0 : 1);
