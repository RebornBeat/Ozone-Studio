// Security-MCP: packages / supply chain + security logs (written 2026-11-26 from docs/SECURITY_MCP_PACKAGES_AND_LOGS_CAPTURE_2026-11-26.md;
// EDITED, not run). READ-ONLY like the rest of this server: it lists, reads and compares; it never installs, upgrades, removes, escalates
// (no sudo) or contacts a network service. Every source that cannot be read is REPORTED with the reason (never a silent zero / empty list).
// No scores, no confidence: every check is yes/no with its evidence.
//   package_inventory {root?}            pip (every venv under tools/ + user site), npm lockfiles, Cargo.lock files, dpkg, flatpak
//   lockfile_audit {root?}               per lockfile / requirements file: pinned? hashes / integrity present? git / url / path sources?
//   upgrade_diff {before, after}         two saved package_inventory JSON files → added / removed / changed (downgrades flagged)
//   advisory_check {inventory, osv_dir}  exact matches of installed versions against a LOCAL OSV snapshot (fetched via download_check);
//                                        version RANGES are counted and named as not evaluated (no range engine yet) — never guessed
//   package_connections {}               live sockets (ss -tunap) → process exe → owning package (dpkg -S / venv / node_modules path)
//   auth_events {boot?}                  sshd / sudo / su / polkit / login / authentication-failure lines from the journal
//   package_events {}                    dpkg.log + apt history.log (pip / npm keep no system history — stated)
//   kernel_events {after_cursor?}        kernel journal since a cursor (poll, returns the new cursor); continuous watching = the
//                                        operator calling this on a schedule (opt-in; no background daemon here)
//   audit_log {}                         auditd / AppArmor denials when readable as this user
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFile } from "node:child_process";

const run = (cmd, args, timeout = 30000) => new Promise((r) => execFile(cmd, args, { timeout, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */ }, (e, so, se) => r({ ok: !e, code: e?.code ?? 0, stdout: so ?? "", stderr: (se ?? "").trim() })));
const rd = (p) => { try { return fs.readFileSync(p, "utf8"); } catch { return null; } };
const REPO = process.env.OZONE_REPO_ROOT || path.resolve(path.dirname(new URL(import.meta.url).pathname), "..", "..");

function walk(dir, pred, out = [], depth = 0, maxDepth = 6) {
  let ents; try { ents = fs.readdirSync(dir, { withFileTypes: true }); } catch { return out; }
  for (const e of ents) {
    if (e.name === "node_modules" || e.name === "target" || e.name === ".git") { if (pred(path.join(dir, e.name), e)) out.push(path.join(dir, e.name)); continue; }
    const p = path.join(dir, e.name);
    if (pred(p, e)) out.push(p);
    if (e.isDirectory() && depth < maxDepth && !e.name.startsWith(".")) walk(p, pred, out, depth + 1, maxDepth);
  }
  return out;
}

function parseCargoLock(text) {
  const pk = []; let cur = null;
  for (const line of text.split("\n")) {
    if (line.trim() === "[[package]]") { if (cur) pk.push(cur); cur = {}; continue; }
    const m = line.match(/^(name|version|source|checksum)\s*=\s*"(.*)"/); if (cur && m) cur[m[1]] = m[2];
  }
  if (cur) pk.push(cur);
  return pk;
}

async function packageInventory(input) {
  const root = input.root || REPO; const unreadable = []; const pkgs = [];
  // pip: every venv python under root + the user's site
  // venv interpreters: <dir>/.venv/bin/python3 or <dir>/venv/bin/python3 for every directory (no descent into site-packages)
  const pythons = walk(root, (p, e) => e.isDirectory?.() && !p.includes("node_modules")).concat([root])
    .flatMap((d) => [path.join(d, ".venv", "bin", "python3"), path.join(d, "venv", "bin", "python3")]).filter((p) => fs.existsSync(p));
  for (const py of [...new Set(pythons)].concat(["python3"])) {
    const r = await run(py, ["-m", "pip", "list", "--format=json", ...(py === "python3" ? ["--user"] : [])]);
    if (!r.ok) { unreadable.push({ source: `pip (${py})`, reason: r.stderr.slice(0, 200) || `exit ${r.code}` }); continue; }
    try { for (const x of JSON.parse(r.stdout)) pkgs.push({ ecosystem: "PyPI", name: x.name, version: x.version, source: py === "python3" ? "pip --user" : path.relative(root, py) }); }
    catch (e) { unreadable.push({ source: `pip (${py})`, reason: `unparseable output: ${e.message}` }); }
  }
  // npm lockfiles
  for (const lf of walk(root, (p, e) => e.isFile?.() && path.basename(p) === "package-lock.json" && !p.includes("node_modules"))) {
    try { const j = JSON.parse(rd(lf)); for (const [k, v] of Object.entries(j.packages || {})) { if (!k) continue; pkgs.push({ ecosystem: "npm", name: v.name || k.replace(/^.*node_modules\//, ""), version: v.version, source: path.relative(root, lf), resolved: v.resolved ?? null, integrity: v.integrity ?? null }); } }
    catch (e) { unreadable.push({ source: lf, reason: e.message }); }
  }
  // Cargo.lock files
  for (const lf of walk(root, (p, e) => e.isFile?.() && path.basename(p) === "Cargo.lock")) {
    const t = rd(lf); if (t == null) { unreadable.push({ source: lf, reason: "unreadable" }); continue; }
    for (const p of parseCargoLock(t)) pkgs.push({ ecosystem: "crates.io", name: p.name, version: p.version, source: path.relative(root, lf), registry: p.source ?? null, checksum: p.checksum ?? null });
  }
  // dpkg
  const d = await run("dpkg-query", ["-W", "-f=${Package}\t${Version}\n"]);
  if (d.ok) for (const l of d.stdout.split("\n").filter(Boolean)) { const [n, v] = l.split("\t"); pkgs.push({ ecosystem: "Debian", name: n, version: v, source: "dpkg" }); }
  else unreadable.push({ source: "dpkg-query", reason: d.stderr.slice(0, 200) || `exit ${d.code}` });
  // flatpak
  const f = await run("flatpak", ["list", "--columns=application,version,origin"]);
  if (f.ok) for (const l of f.stdout.split("\n").filter(Boolean)) { const [n, v, o] = l.split("\t"); pkgs.push({ ecosystem: "flatpak", name: n, version: v || null, source: `flatpak:${o}` }); }
  else unreadable.push({ source: "flatpak", reason: f.stderr.slice(0, 200) || `exit ${f.code}` });
  const by = {}; for (const p of pkgs) by[p.ecosystem] = (by[p.ecosystem] || 0) + 1;
  return { root, taken_at: new Date().toISOString(), packages: pkgs, counts: by, unreadable };
}

async function lockfileAudit(input) {
  const root = input.root || REPO; const files = [];
  for (const lf of walk(root, (p, e) => e.isFile?.() && path.basename(p) === "package-lock.json" && !p.includes("node_modules"))) {
    try {
      const j = JSON.parse(rd(lf)); const ents = Object.entries(j.packages || {}).filter(([k]) => k);
      const noIntegrity = ents.filter(([, v]) => !v.link && !v.integrity).map(([k]) => k);
      const nonRegistry = ents.filter(([, v]) => v.resolved && !/^https:\/\/registry\.npmjs\.org\//.test(v.resolved)).map(([k, v]) => ({ k, resolved: v.resolved }));
      const install = ents.filter(([, v]) => v.hasInstallScript).map(([k]) => k);
      files.push({ file: path.relative(root, lf), kind: "npm", entries: ents.length, all_have_integrity: noIntegrity.length === 0, missing_integrity: noIntegrity, non_registry_sources: nonRegistry, install_scripts: install });
    } catch (e) { files.push({ file: lf, kind: "npm", unreadable: e.message }); }
  }
  for (const lf of walk(root, (p, e) => e.isFile?.() && path.basename(p) === "Cargo.lock")) {
    const pk = parseCargoLock(rd(lf) || "");
    const git = pk.filter((p) => (p.source || "").startsWith("git+")); const local = pk.filter((p) => !p.source);
    files.push({ file: path.relative(root, lf), kind: "cargo", entries: pk.length, registry_entries_have_checksum: pk.filter((p) => (p.source || "").startsWith("registry+")).every((p) => p.checksum), git_sources: git.map((p) => `${p.name} ${p.source}`), path_or_workspace: local.map((p) => p.name) });
  }
  for (const rf of walk(root, (p, e) => e.isFile?.() && /^requirements.*\.txt$/.test(path.basename(p)))) {
    const lines = (rd(rf) || "").split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("#") && !l.startsWith("-"));
    const unpinned = lines.filter((l) => !/==/.test(l)); const noHash = lines.filter((l) => !/--hash=/.test(l));
    files.push({ file: path.relative(root, rf), kind: "pip-requirements", entries: lines.length, all_pinned: unpinned.length === 0, unpinned, all_hashed: noHash.length === 0, without_hash: noHash.length });
  }
  const venvsWithoutLock = walk(root, (p, e) => e.isDirectory?.() && path.basename(p) === ".venv").filter((v) => !fs.existsSync(path.join(path.dirname(v), "requirements.txt")) && !fs.existsSync(path.join(path.dirname(v), "requirements.lock")));
  return { root, files, venvs_without_requirements_file: venvsWithoutLock.map((v) => path.relative(root, v)) };
}

function upgradeDiff(input) {
  const load = (p) => { const t = rd(p); if (t == null) throw new Error(`cannot read ${p}`); return JSON.parse(t).packages || []; };
  const a = load(input.before), b = load(input.after);
  const key = (p) => `${p.ecosystem}|${p.name}|${p.source}`;
  const A = new Map(a.map((p) => [key(p), p])), B = new Map(b.map((p) => [key(p), p]));
  const cmp = (x, y) => { const s = (v) => String(v ?? "").split(/[.+-]/).map((t) => (/^\d+$/.test(t) ? Number(t) : t)); const X = s(x), Y = s(y);
    for (let i = 0; i < Math.max(X.length, Y.length); i++) { if (X[i] === Y[i]) continue; if (X[i] === undefined) return -1; if (Y[i] === undefined) return 1; if (typeof X[i] === "number" && typeof Y[i] === "number") return X[i] < Y[i] ? -1 : 1; return String(X[i]) < String(Y[i]) ? -1 : 1; } return 0; };
  const added = [...B.keys()].filter((k) => !A.has(k)).map((k) => B.get(k));
  const removed = [...A.keys()].filter((k) => !B.has(k)).map((k) => A.get(k));
  const changed = [...A.keys()].filter((k) => B.has(k) && A.get(k).version !== B.get(k).version).map((k) => ({ ...B.get(k), from: A.get(k).version, to: B.get(k).version, downgrade: cmp(B.get(k).version, A.get(k).version) < 0 }));
  return { before: input.before, after: input.after, added, removed, changed, downgrades: changed.filter((c) => c.downgrade), basis: "identity = ecosystem + name + source; version order = numeric-aware segment comparison (stated, not a full semver / PEP 440 engine)" };
}

function advisoryCheck(input) {
  const inv = JSON.parse(rd(input.inventory) ?? "null"); if (!inv) throw new Error(`cannot read inventory ${input.inventory}`);
  const dir = input.osv_dir; if (!dir || !fs.existsSync(dir)) return { matched: [], note: `no local OSV snapshot at '${dir ?? "(not given)"}': fetch the OSV / RustSec / PyPA export through download_check first (nothing is queried online with the inventory)` };
  const idx = new Map(); for (const p of inv.packages || []) { const k = `${p.ecosystem}|${String(p.name).toLowerCase()}`; (idx.get(k) || idx.set(k, []).get(k)).push(p); }
  const matched = []; let files = 0, rangesNotEvaluated = 0;
  for (const f of walk(dir, (p, e) => e.isFile?.() && p.endsWith(".json"), [], 0, 4)) {
    files++; let v; try { v = JSON.parse(rd(f)); } catch { continue; }
    for (const af of v.affected || []) {
      const k = `${af.package?.ecosystem}|${String(af.package?.name ?? "").toLowerCase()}`; const have = idx.get(k); if (!have) continue;
      const versions = new Set(af.versions || []); if ((af.ranges || []).length) rangesNotEvaluated++;
      for (const p of have) if (versions.has(p.version)) matched.push({ id: v.id, package: p.name, version: p.version, ecosystem: p.ecosystem, source: p.source, summary: v.summary ?? null });
    }
  }
  return { matched, advisories_read: files, advisories_with_ranges_not_evaluated: rangesNotEvaluated, basis: "exact match of the installed version in the advisory's explicit `versions` list; version RANGES are not evaluated yet (counted, never guessed)" };
}

async function packageConnections() {
  const r = await run("ss", ["-tunapH"]); if (!r.ok) return { unreadable: r.stderr.slice(0, 200) };
  const rows = [];
  for (const line of r.stdout.split("\n").filter(Boolean)) {
    const pid = line.match(/pid=(\d+)/)?.[1]; const c = line.trim().split(/\s+/);
    const row = { proto: c[0], state: c[1], local: c[4], peer: c[5], pid: pid ? Number(pid) : null, exe: null, owner: null };
    if (pid) {
      try { row.exe = fs.readlinkSync(`/proc/${pid}/exe`); } catch (e) { row.owner = { unreadable: e.code }; }
      if (row.exe) {
        const venv = row.exe.match(/(.*\/(?:\.venv|venv))\//); const nm = row.exe.match(/node_modules\/((?:@[^/]+\/)?[^/]+)/);
        if (venv) row.owner = { kind: "python venv", venv: venv[1] };
        else if (nm) row.owner = { kind: "npm", package: nm[1] };
        else { const d = await run("dpkg", ["-S", row.exe]); row.owner = d.ok ? { kind: "dpkg", package: d.stdout.split(":")[0].trim() } : { kind: "unowned / not dpkg", exe: row.exe }; }
      }
    } else row.owner = { unreadable: "no pid (another user's socket: ss shows pids only for this user's processes without root)" };
    rows.push(row);
  }
  return { connections: rows };
}

async function journal(args) { const r = await run("journalctl", [...args, "--no-pager", "-o", "short-iso"], 60000); return r.ok ? { lines: r.stdout.split("\n").filter(Boolean) } : { unreadable: r.stderr.slice(0, 300) || `exit ${r.code}` }; }

async function authEvents(input) {
  const boot = input.boot === "previous" ? ["-b", "-1"] : ["-b"];
  const out = {};
  for (const comm of ["sshd", "sudo", "su", "polkitd", "login", "systemd-logind"]) out[comm] = await journal([...boot, `_COMM=${comm}`]);
  const all = await journal([...boot, "-g", "authentication failure|Failed password|Invalid user|FAILED SU|incorrect password"]);
  return { by_source: out, failures: all, note: "read with this user's journal permissions; a source shown as unreadable needs group adm / systemd-journal (no escalation is attempted)" };
}

function packageEvents() {
  const read = (p) => { const t = rd(p); return t == null ? { file: p, unreadable: "not readable as this user (or absent)" } : { file: p, lines: t.split("\n").filter((l) => /\b(install|upgrade|remove|purge)\b|^Start-Date|^Commandline|^Install|^Upgrade|^Remove/.test(l)) }; };
  return { dpkg: read("/var/log/dpkg.log"), apt: read("/var/log/apt/history.log"), note: "pip and npm keep no system-wide install history: their changes are visible through upgrade_diff between two package_inventory snapshots" };
}

async function kernelEvents(input) {
  const args = ["-k", "--show-cursor"]; if (input.after_cursor) args.push(`--after-cursor=${input.after_cursor}`); else args.push("-b");
  const r = await journal(args); if (r.unreadable) return r;
  const cur = r.lines.filter((l) => l.startsWith("-- cursor:")).pop()?.replace("-- cursor:", "").trim() ?? input.after_cursor ?? null;
  const lines = r.lines.filter((l) => !l.startsWith("-- cursor:"));
  const cls = (re) => lines.filter((l) => re.test(l));
  return { lines, cursor: cur, classes: { oom: cls(/Out of memory|oom-kill|Killed process/i), segfault: cls(/segfault|general protection/i), usb: cls(/\busb\b|xhci/i), apparmor_denied: cls(/apparmor="DENIED"/), audit: cls(/\baudit\b/), module_load: cls(/loading out-of-tree|module verification|taints kernel/i) }, note: "poll with the returned cursor; continuous watching = calling this on a schedule (operator opt-in)" };
}

async function auditLog() {
  const f = rd("/var/log/audit/audit.log");
  const j = await journal(["-b", "_TRANSPORT=audit"]);
  return { auditd_file: f == null ? { unreadable: "/var/log/audit/audit.log not readable as this user (or auditd absent)" } : { lines: f.split("\n").filter(Boolean).length, denials: f.split("\n").filter((l) => /denied|AVC|apparmor="DENIED"/.test(l)) }, journal_audit: j };
}

export const PKG_TOOLS = ["package_inventory", "lockfile_audit", "upgrade_diff", "advisory_check", "package_connections", "auth_events", "package_events", "kernel_events", "audit_log"];
export async function handle(tool, input = {}) {
  switch (tool) {
    case "package_inventory": return packageInventory(input);
    case "lockfile_audit": return lockfileAudit(input);
    case "upgrade_diff": return upgradeDiff(input);
    case "advisory_check": return advisoryCheck(input);
    case "package_connections": return packageConnections();
    case "auth_events": return authEvents(input);
    case "package_events": return packageEvents();
    case "kernel_events": return kernelEvents(input);
    case "audit_log": return auditLog();
    default: throw new Error(`unknown package/log tool ${tool}`);
  }
}
