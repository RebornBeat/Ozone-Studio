// Security-MCP hardware & host-health tools (written 2026-11-25 from the live findings: USB ports never attaching, OOM crashes of the session). READ-ONLY, like the rest of this server: reads /sys, /proc and runs lsusb/journalctl/ps; no write, no sudo, no mutation path.
// Every unreadable source is REPORTED as unreadable with the reason (never a silent zero). Tools: usb_ports, usb_events, crash_forensics, memory_pressure, build_guard.
import fs from "node:fs";
import { execFile } from "node:child_process";
const run = (cmd, args, timeout = 15000) => new Promise((r) => execFile(cmd, args, { timeout, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */ }, (e, so, se) => r({ ok: !e, stdout: so ?? "", stderr: (se ?? "").trim() })));
const rd = (p) => { try { return fs.readFileSync(p, "utf8").trim(); } catch { return null; } };
const ls = (p) => { try { return fs.readdirSync(p); } catch { return []; } };
const USB = "/sys/bus/usb/devices";

function usbPorts() {
  const ports = [], controllers = [];
  for (const u of ls(USB).filter((x) => /^usb\d+$/.test(x))) {
    controllers.push({ bus: u, product: rd(`${USB}/${u}/product`), max_ports: Number(rd(`${USB}/${u}/maxchild`)), authorized_default: rd(`${USB}/${u}/authorized_default`), power_control: rd(`${USB}/${u}/power/control`), runtime_status: rd(`${USB}/${u}/power/runtime_status`) });
    const hub = ls(`${USB}/${u}`).find((x) => x.endsWith("-0:1.0"));
    for (const p of ls(`${USB}/${u}/${hub}`).filter((x) => /-port\d+$/.test(x))) {
      const d = `${USB}/${u}/${hub}/${p}`; const dev = ls(d).find((x) => /^\d+-\d+/.test(x)) ?? null;
      ports.push({ port: p, connect_type: rd(`${d}/connect_type`), state: rd(`${d}/state`), disabled: rd(`${d}/disable`), over_current_count: Number(rd(`${d}/over_current_count`)), device: dev, product: dev ? rd(`${USB}/${dev}/product`) : null });
    }
  }
  const hot = ports.filter((p) => p.connect_type === "hotplug");
  return { controllers, ports, summary: { hotplug_ports: hot.length, hotplug_attached: hot.filter((p) => p.state !== "not attached").length, over_current_total: ports.reduce((a, p) => a + (p.over_current_count || 0), 0) },
    reading: "connect_type=hotplug are the user-facing ports; 'not attached' on all of them while a cable is plugged in means NO connect was detected at the controller (cable without data lines, dead/blocked port, or the far device not presenting) — not a software/driver or adb problem. over_current>0 would mean the port power was cut by a fault." };
}
async function usbEvents(input) {
  const boot = input.boot === "previous" ? ["-b", "-1"] : ["-b"];
  const r = await run("journalctl", ["-k", ...boot, "--no-pager", "-o", "short-iso"]); if (!r.ok) return { unreadable: r.stderr.slice(0, 200) };
  const lines = r.stdout.split("\n"); const pat = /usb \d+-[\d.]+|xhci|xHC|usbcore|typec|ucsi|over-current|Disabling/i;
  const hits = lines.filter((l) => pat.test(l));
  const count = (re) => hits.filter((l) => re.test(l)).length;
  const lsusb = await run("lsusb", []);
  return { boot: input.boot === "previous" ? "previous" : "current", counts: { new_device: count(/new (full|high|low|super)[- ]speed USB device/i), disconnect: count(/USB disconnect/i), xhc_error_in_resume: count(/xHC error in resume/i), port_disabled: count(/Disabling/i), not_accepting_address: count(/not accepting address/i), unable_to_enumerate: count(/unable to enumerate/i), over_current: count(/over-current/i) }, recent: hits.slice(-Number(input.limit ?? 20)), lsusb: lsusb.ok ? lsusb.stdout.trim().split("\n") : { unreadable: lsusb.stderr } };
}
async function crashForensics(input) {
  const boots = await run("journalctl", ["--list-boots", "--no-pager"]); const idx = Number(input.boot ?? -1);
  const j = await run("journalctl", ["-b", String(idx), "--no-pager", "-o", "short-iso"], 30000); if (!j.ok) return { boots: boots.stdout.trim().split("\n").slice(-4), unreadable: j.stderr.slice(0, 200) };
  const L = j.stdout.split("\n"); const pick = (re, n = 8) => L.filter((l) => re.test(l)).slice(-n).map((l) => l.slice(0, 240));
  const oom = pick(/Out of memory|oom-kill|oom_reaper|Killed process|invoked oom-killer/i), pressure = pick(/under memory pressure/i, 4), mce = pick(/mce:|hardware error|machine check/i), thermal = pick(/thermal|throttl/i, 4), panic = pick(/kernel panic|BUG:|Oops|segfault/i, 6);
  const last = L.filter((l) => l.trim()).slice(-3).map((l) => l.slice(0, 200)); const clean = L.some((l) => /systemd-shutdown\[1\]: Syncing filesystems/.test(l));
  const verdict = oom.length ? "memory exhaustion (OOM kill) is the most likely cause" : mce.length ? "hardware error reported" : panic.length ? "kernel fault logged" : clean ? "boot ended through a normal shutdown path (a user/oomd-driven session kill still possible: see pressure)" : "no clean shutdown logged — power loss, hard reset or hang";
  return { boot: idx, boots: boots.stdout.trim().split("\n").slice(-4), verdict, oom, memory_pressure_notices: pressure, mce, thermal, faults: panic, clean_shutdown_logged: clean, last_lines: last };
}
async function memoryPressure() {
  const mi = Object.fromEntries((rd("/proc/meminfo") ?? "").split("\n").filter(Boolean).map((l) => { const [k, v] = l.split(":"); return [k, Number(v.trim().split(" ")[0]) / 1024]; }));
  const psi = rd("/proc/pressure/memory"); const ps = await run("ps", ["-eo", "pid,rss,comm,args", "--sort=-rss"]);
  const top = ps.ok ? ps.stdout.trim().split("\n").slice(1, 9).map((l) => { const m = l.trim().match(/^(\d+)\s+(\d+)\s+(\S+)\s+(.*)$/); return m ? { pid: Number(m[1]), rss_mb: Math.round(Number(m[2]) / 1024), comm: m[3], args: m[4].slice(0, 90) } : null; }).filter(Boolean) : { unreadable: ps.stderr };
  return { total_mb: Math.round(mi.MemTotal), available_mb: Math.round(mi.MemAvailable), swap_total_mb: Math.round(mi.SwapTotal), swap_free_mb: Math.round(mi.SwapFree), psi_memory: psi, top_rss: top };
}
async function buildGuard(input) {
  const m = await memoryPressure(); const need = Number(input.need_mb ?? 4096); const some = Number((m.psi_memory ?? "").match(/some avg10=([\d.]+)/)?.[1] ?? 0);
  const ok = m.available_mb >= need && some < 5; return { ok, available_mb: m.available_mb, needed_mb: need, psi_some_avg10: some, advice: ok ? "enough free memory for a build of the stated size" : `do NOT build now: ${m.available_mb < need ? `only ${m.available_mb} MB available, ${need} MB needed` : "memory pressure already high"} — close the browser / stop heavy processes, build with -j1 (a -j3 host check on this 7.6 GB machine triggered the 2026-11-25 OOM session kill)` };
}
/** K20 (EDITED 2026-11-25, uncompiled/untested): which of the host's tool servers are UP, and each registry row's `auto_start` opt-in. The host's `McpTool::auto_start` is a per-tool OPERATOR opt-in ("never pre-decided by a registration call") — this tool only REPORTS; it never flips it. To opt a tool in: POST /mcp/tools/<name>/autostart {"enabled": true} (the operator, from an operator session). Rows come from GET /mcp/tools with the internal token this tool server holds. */
import net from "node:net";
import { internalTokenValue } from "../shared/guard.mjs";
const tcp = (port) => new Promise((r) => { const s = net.connect({ host: "127.0.0.1", port, timeout: 800 }); s.on("connect", () => { s.destroy(); r(true); }); s.on("error", () => r(false)); s.on("timeout", () => { s.destroy(); r(false); }); });
async function toolServers() {
  const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051"; const tok = internalTokenValue(); let rows = null, rowsErr = null;
  try { const res = await fetch(`${host}/mcp/tools`, { headers: tok ? { "x-oz-internal": tok } : {} }); const j = await res.json(); rows = Array.isArray(j) ? j : (j.tools ?? j.rows ?? null); if (!rows) rowsErr = "unrecognised /mcp/tools shape"; } catch (e) { rowsErr = String(e?.message ?? e); }
  const known = { "re-mcp": 3260, "android-mcp": 3277, "browser-mcp": 3280, "browser-farm-mcp": 3281, "document-mcp": 3282, "ears-mcp": 3283, "graph-mcp": 3289, "security-mcp": 3240, "dna-mcp": 3271, "chemistry-mcp": 3272, "proteomics-mcp": 3273, "geospatial-mcp": 3274, "mesh-mcp": 3276, "cad-mcp": 3286, "ee-mcp": 3285, "craft-mcp": 3288 };
  const out = [];
  for (const [name, port] of Object.entries(known)) { const row = rows?.find((r) => r.name === name || String(r.endpoint ?? "").includes(`:${port}`)); out.push({ name, port, up: await tcp(port), registered: !!row, auto_start: row ? !!row.auto_start : null }); }
  return { servers: out, down: out.filter((s) => !s.up).map((s) => s.name), down_and_not_autostart: out.filter((s) => !s.up && s.auto_start === false).map((s) => s.name), registry_rows_error: rowsErr, note: "auto_start is the operator's per-tool opt-in; this report never changes it" };
}
export const HW_TOOLS = ["usb_ports", "usb_events", "crash_forensics", "memory_pressure", "build_guard", "tool_servers"];
export async function handle(tool, input) {
  if (tool === "usb_ports") return usbPorts(); if (tool === "usb_events") return usbEvents(input); if (tool === "crash_forensics") return crashForensics(input);
  if (tool === "memory_pressure") return memoryPressure(); if (tool === "build_guard") return buildGuard(input); if (tool === "tool_servers") return toolServers(); throw new Error(`unknown hardware tool ${tool}`);
}
