// Container-runtime inspection for security-mcp (2026-11-19). READ-ONLY, no escalation, fixed argv, validated inputs. This was a dead stdio stub made by tool creation ("container-runtime-inspection":
// container-list, container-network-namespace, container-listening-ports); it is now implemented, general over whatever runtimes this machine has (docker, podman, nerdctl, crictl, lxc, flatpak,
// snap, systemd-nspawn) and honest about what an unprivileged user can and cannot see.
//   container_runtimes {}                    → which runtimes are installed + versions
//   container_list {}                        → running containers/sandboxes per runtime (docker/podman `ps`, `flatpak ps`) and installed snaps
//   container_network_namespace {pid}        → is that process in THIS machine's network namespace or an isolated one (/proc/<pid>/ns/net inode)
//   container_listening_ports {}             → `ss` listening sockets, each annotated with its process's network namespace; sockets inside isolated namespaces are NOT visible to ss without root (said in the result)
//   container_permissions {app}              → a Flatpak app's permissions + the user's overrides, with risk flags (host/home filesystem, system/session bus, device=all, talk-name org.freedesktop.Flatpak (sandbox escape), network, ipc...)
import { execFile } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const run = (cmd, args, timeout = 10000) => new Promise((res) => execFile(cmd, args, { timeout, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */, encoding: "utf8" }, (e, so, se) => res({ ok: !e, missing: e?.code === "ENOENT", stdout: so ?? "", stderr: String(se ?? "").trim() })));
const which = (cmd) => (process.env.PATH ?? "").split(":").map((d) => path.join(d, cmd)).find((p) => { try { fs.accessSync(p, fs.constants.X_OK); return fs.statSync(p).isFile(); } catch { return false; } }) ?? null;
const RUNTIMES = [["docker", ["--version"]], ["podman", ["--version"]], ["nerdctl", ["--version"]], ["crictl", ["--version"]], ["lxc", ["--version"]], ["flatpak", ["--version"]], ["snap", ["--version"]], ["systemd-nspawn", ["--version"]]];
const APP_ID = /^[A-Za-z0-9_.\-]{3,120}$/;

export async function runtimes() {
  const out = [];
  for (const [name, args] of RUNTIMES) {
    const p = which(name);
    if (!p) { out.push({ runtime: name, installed: false }); continue; }
    const v = await run(p, args, 6000);
    out.push({ runtime: name, installed: true, path: p, version: (v.stdout.split("\n")[0] || v.stderr.split("\n")[0] || "").trim() });
  }
  return out;
}

export async function list() {
  const res = { docker_like: [], flatpak: [], snap_installed: [], notes: [] };
  for (const rt of ["docker", "podman", "nerdctl"]) {
    if (!which(rt)) continue;
    const r = await run(rt, ["ps", "--format", "{{json .}}"]);
    if (!r.ok) { res.notes.push(`${rt} ps failed: ${r.stderr.slice(0, 120)} (is the daemon reachable for this user?)`); continue; }
    for (const l of r.stdout.split("\n").filter(Boolean)) { try { const j = JSON.parse(l); res.docker_like.push({ runtime: rt, id: j.ID ?? j.Id, image: j.Image, names: j.Names, status: j.Status, ports: j.Ports }); } catch { /* skip */ } }
  }
  if (which("flatpak")) {
    const r = await run("flatpak", ["ps", "--columns=instance,application,pid,child-pid,runtime"]);
    if (r.ok) for (const l of r.stdout.split("\n").filter(Boolean)) { const c = l.split("\t").map((x) => x.trim()); if (c.length >= 4) res.flatpak.push({ instance: c[0], application: c[1], pid: Number(c[2]) || null, child_pid: Number(c[3]) || null, runtime: c[4] ?? null }); }
    else res.notes.push(`flatpak ps failed: ${r.stderr.slice(0, 120)}`);
  }
  if (which("snap")) {
    const r = await run("snap", ["list"]);
    if (r.ok) res.snap_installed = r.stdout.split("\n").slice(1).filter(Boolean).map((l) => l.trim().split(/\s+/)[0]);
    res.notes.push("snap: installed snaps only (running state needs per-app inspection)");
  }
  return res;
}

function netns(pid) {
  try { return fs.readlinkSync(`/proc/${pid}/ns/net`); } catch (e) { return null; }
}

export function networkNamespace(pid) {
  if (!/^\d{1,7}$/.test(String(pid))) throw new Error("`pid` must be a process id");
  const mine = netns("self"), theirs = netns(pid);
  if (!mine) return { pid: Number(pid), namespace: null, relation: "unknown", note: "this server could not read its own namespace" };
  if (!theirs) return { pid: Number(pid), namespace: null, relation: "unreadable", note: "no such process, or its namespace link is not readable without privilege (another user's process / hardened proc)" };
  return { pid: Number(pid), namespace: theirs, host_namespace: mine, relation: theirs === mine ? "same-as-host" : "isolated", note: theirs === mine ? "shares this machine's network namespace: its sockets are visible in `ss`" : "its own network namespace: its sockets are NOT visible in this machine's `ss`" };
}

export async function listeningPorts() {
  const r = await run("ss", ["-tulnp"]);
  if (!r.ok && !r.stdout) return { error: r.stderr || "ss failed" };
  const rows = [], seen = new Map();
  for (const line of r.stdout.split("\n").slice(1).filter((l) => l.trim())) {
    const cols = line.trim().split(/\s+/);
    if (cols.length < 5) continue;
    const proc = cols.slice(6).join(" ");
    const pids = [...proc.matchAll(/pid=(\d+)/g)].map((m) => Number(m[1]));
    let rel = "unattributed";
    if (pids.length) { const p = pids[0]; if (!seen.has(p)) seen.set(p, networkNamespace(p).relation); rel = seen.get(p); }
    rows.push({ proto: cols[0], state: cols[1], local: cols[4], peer: cols[5] ?? null, process: proc || null, namespace: rel });
  }
  return { listening: rows, count: rows.length, note: "ss only lists sockets in THIS network namespace; sockets inside containers/sandboxes with their own namespace are invisible here without root (nsenter) — use container_list + container_permissions to see what they may do", process_attribution: rows.some((x) => x.process) ? "available for own-user sockets" : "unavailable without root" };
}

const RISKS = [
  [/^filesystems?=.*\b(host|host-os)\b/m, "filesystem: whole host (or host OS) visible to the app"],
  [/^filesystems?=.*\bhome\b/m, "filesystem: entire home directory"],
  [/^filesystems?=.*\bhost-etc\b/m, "filesystem: host /etc"],
  [/^filesystems?=.*~\/\.var\/app\/(?!io\.github\.luohoa97)/m, "filesystem: ANOTHER app's private data (~/.var/app/<other app>) — reads that app's files"],
  [/^filesystems?=.*xdg-run\/(app\/|discord-ipc|wivrn)/m, "filesystem: another app's runtime socket (xdg-run/app/…, discord-ipc, wivrn)"],
  [/^filesystems?=.*(\/var\/lib\/flatpak\/app\/|xdg-data\/flatpak\/app\/)/m, "filesystem: another flatpak app's installed files"],
  [/^sockets?=.*\bsystem-bus\b/m, "socket: system D-Bus"],
  [/^sockets?=.*\bsession-bus\b/m, "socket: full session D-Bus (can talk to any session service)"],
  [/^sockets?=.*\b(ssh-auth|gpg-agent|pcsc|cups)\b/m, "socket: ssh/gpg agent, smart-card or print access"],
  [/^devices?=.*\ball\b/m, "device=all: every device node (cameras, GPU, input, disks…)"],
  [/^devices?=.*\bshm\b/m, "device=shm"],
  [/^shared=.*\bnetwork\b/m, "shared: network (internet / LAN access)"],
  [/^shared=.*\bipc\b/m, "shared: ipc (host IPC namespace)"],
  [/org\.freedesktop\.Flatpak/m, "talk-name org.freedesktop.Flatpak: can launch unsandboxed commands (sandbox escape)"],
  [/org\.freedesktop\.secrets/m, "talk-name: Secret Service API (stored secrets)"],
  [/^features?=.*\b(devel|multiarch|bluetooth|canbus)\b/m, "features: devel/multiarch/bluetooth/canbus"],
];
export function riskFlags(text) { return RISKS.filter(([re]) => re.test(text)).map(([, label]) => label); }

export async function permissions(app) {
  if (!APP_ID.test(String(app ?? ""))) throw new Error("`app` must be a flatpak application id");
  if (!which("flatpak")) return { error: "flatpak is not installed" };
  // user installs need --user (found on the operator's Cordial: the unscoped command said "not installed"); try user, then system
  let info = await run("flatpak", ["info", "--user", "--show-permissions", app]);
  let scope = "user";
  if (!info.ok) { info = await run("flatpak", ["info", "--system", "--show-permissions", app]); scope = "system"; }
  if (!info.ok) return { app, error: `not installed (user or system) or no permissions shown: ${info.stderr.slice(0, 160)}` };
  const ov = await run("flatpak", ["override", "--user", "--show", app]);
  const effective = `${info.stdout}\n${ov.ok ? ov.stdout : ""}`;
  return { app, install_scope: scope, manifest_permissions: info.stdout.trim(), user_overrides: ov.ok ? ov.stdout.trim() : "(none or unreadable)", risk_flags: riskFlags(effective), note: "flags are computed from the manifest permissions plus the user's overrides; a flag means 'worth a deliberate decision', not 'malicious'" };
}

export const TOOLS = ["container_runtimes", "container_list", "container_network_namespace", "container_listening_ports", "container_permissions"];

export async function handle(tool, input) {
  switch (tool) {
    case "container_runtimes": return { success: true, output: { runtimes: await runtimes() } };
    case "container_list": return { success: true, output: await list() };
    case "container_network_namespace": return { success: true, output: networkNamespace(input.pid) };
    case "container_listening_ports": { const o = await listeningPorts(); return o.error ? { success: false, error: o.error } : { success: true, output: o }; }
    case "container_permissions": { const o = await permissions(input.app); return o.error ? { success: false, error: o.error } : { success: true, output: o }; }
    default: return null;
  }
}
