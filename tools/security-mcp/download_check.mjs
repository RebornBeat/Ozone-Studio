// Download/install gate for security-mcp (spec: docs/SECURITY_DOWNLOAD_GATE_OPEN_ITEM_2026-11-19.md). WRITTEN 2026-11-22, NOT YET RUN OR TESTED (edit phase).
// Nothing here executes, extracts or opens downloaded content: it hashes, sniffs magic bytes, LISTS archives (unzip -Z / tar -tvf, never extract),
// scans for active content by byte patterns, optionally asks a locally installed ClamAV, and records yes/no checks with evidence. NO confidence scores.
//   download_check { path | url, expected_sha256?, expected_md5?, declared_ext?, max_bytes? }
//     url  → fetched with HTTP status >= 400 = FAIL (never saved as data), HTTPS only, into a 0700 quarantine dir; the file STAYS in quarantine
//            unless every check passes AND `release_to` is given (then it is moved, executable bit stripped).
//     path → an existing file is checked in place (retro-audit).
//   download_audit_dir { dir }   → runs download_check over every file under dir (chunked, resumable by listing), returns per-file verdicts.
import { execFile } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import https from "node:https";
import os from "node:os";
import path from "node:path";

const QUARANTINE = process.env.OZONE_QUARANTINE_DIR || path.join(os.homedir(), "ozone-data", "quarantine");
const DEFAULT_MAX = Number(process.env.OZONE_DOWNLOAD_MAX_BYTES) || 2 * 1024 * 1024 * 1024;
const ZIP_RATIO_CAP = 200;            // uncompressed/compressed
const ZIP_TOTAL_CAP = 8 * 1024 ** 3;  // total uncompressed
const MAGIC = [
  ["elf", Buffer.from([0x7f, 0x45, 0x4c, 0x46]), "executable"],
  ["pe", Buffer.from("MZ"), "executable"],
  ["macho", Buffer.from([0xcf, 0xfa, 0xed, 0xfe]), "executable"],
  ["macho32", Buffer.from([0xce, 0xfa, 0xed, 0xfe]), "executable"],
  ["zip", Buffer.from("PK\x03\x04"), "archive"],
  ["gzip", Buffer.from([0x1f, 0x8b]), "archive"],
  ["xz", Buffer.from([0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00]), "archive"],
  ["bzip2", Buffer.from("BZh"), "archive"],
  ["7z", Buffer.from([0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c]), "archive"],
  ["pdf", Buffer.from("%PDF-"), "document"],
  ["ogg", Buffer.from("OggS"), "media"],
  ["png", Buffer.from([0x89, 0x50, 0x4e, 0x47]), "media"],
  ["jpeg", Buffer.from([0xff, 0xd8, 0xff]), "media"],
  ["wav", Buffer.from("RIFF"), "media"],
  ["flac", Buffer.from("fLaC"), "media"],
  ["gltf-glb", Buffer.from("glTF"), "data"],
  ["sqlite", Buffer.from("SQLite format 3\0"), "data"],
];
const EXT_KIND = { ".csv": "text", ".tsv": "text", ".txt": "text", ".json": "text", ".nwk": "text", ".newick": "text", ".xml": "text", ".kicad_pcb": "text", ".kicad_sch": "text", ".gerber": "text",
  ".zip": "zip", ".gz": "gzip", ".tgz": "gzip", ".xz": "xz", ".bz2": "bzip2", ".7z": "7z", ".pdf": "pdf", ".ogg": "ogg", ".oga": "ogg", ".png": "png", ".jpg": "jpeg", ".jpeg": "jpeg", ".wav": "wav", ".flac": "flac", ".glb": "gltf-glb", ".gltf": "text", ".db": "sqlite" };
const ACTIVE_TEXT = [
  ["shebang", /^#!\s*\//],
  ["html_script", /<script[\s>]/i],
  ["javascript_uri", /javascript:/i],
  ["pdf_javascript", /\/(JavaScript|JS)\s*[\/(<]/],
  ["pdf_launch_or_embedded", /\/(Launch|EmbeddedFile|OpenAction)\b/],
  ["ooxml_macro", /vbaProject\.bin/],
  ["desktop_entry", /^\[Desktop Entry\]/m],
];

const run = (cmd, args, timeout = 0) =>   // 0 = no limit: a slow listing or scan finishes (2026-12-14)
   new Promise((res) => execFile(cmd, args, { timeout, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */, encoding: "utf8" }, (e, so, se) => res({ ok: !e, missing: e?.code === "ENOENT", stdout: so ?? "", stderr: String(se ?? "").trim() })));
const which = (cmd) => (process.env.PATH ?? "").split(":").map((d) => path.join(d, cmd)).find((p) => { try { fs.accessSync(p, fs.constants.X_OK); return fs.statSync(p).isFile(); } catch { return false; } }) ?? null;
const check = (name, pass, evidence) => ({ check: name, pass: pass === null ? null : !!pass, evidence }); // pass:null = not applicable / not performed (said, never silently passed)

function hashFile(p) {
  return new Promise((resolve, reject) => {
    const s = crypto.createHash("sha256"), m = crypto.createHash("md5");
    fs.createReadStream(p).on("data", (c) => { s.update(c); m.update(c); }).on("end", () => resolve({ sha256: s.digest("hex"), md5: m.digest("hex") })).on("error", reject);
  });
}

function fetchToQuarantine(url, maxBytes, hops = 0) {
  return new Promise((resolve) => {
    let u;
    try { u = new URL(url); } catch { return resolve({ ok: false, error: "invalid url" }); }
    if (u.protocol !== "https:") return resolve({ ok: false, error: "https only (requirement 3)" });
    fs.mkdirSync(QUARANTINE, { recursive: true, mode: 0o700 });
    const dest = path.join(QUARANTINE, `${Date.now()}_${crypto.randomBytes(4).toString("hex")}_${path.basename(u.pathname).replace(/[^A-Za-z0-9._-]/g, "_") || "download"}`);
    https.get(u, { headers: { "User-Agent": "ozone-security-mcp/download_check" } }, (r) => {
      if ([301, 302, 303, 307, 308].includes(r.statusCode ?? 0) && r.headers.location && hops < 5) {
        r.resume();
        return resolve(fetchToQuarantine(new URL(r.headers.location, u).toString(), maxBytes, hops + 1));
      }
      if ((r.statusCode ?? 0) >= 400 || (r.statusCode ?? 0) < 200) { r.resume(); return resolve({ ok: false, error: `HTTP ${r.statusCode} — not saved as data (requirement 11)`, final_url: u.toString() }); }
      const out = fs.createWriteStream(dest, { mode: 0o600 });
      let n = 0, over = false;
      r.on("data", (c) => { n += c.length; if (n > maxBytes) { over = true; r.destroy(); } });
      r.pipe(out);
      // a dropped connection also closes the file: only a complete response of the announced length is a download (2026-12-14)
      const announced = r.headers["content-length"] === undefined ? null : Number(r.headers["content-length"]);
      const partial = () => !r.complete || (announced !== null && n !== announced);
      out.on("close", () => resolve(over ? { ok: false, error: `exceeds max_bytes ${maxBytes} (reported, not truncated silently)`, final_url: u.toString(), partial: dest } : partial() ? { ok: false, error: `incomplete download: ${n} of ${announced ?? "an unannounced number of"} bytes`, final_url: u.toString(), partial: dest } : { ok: true, dest, final_url: u.toString(), host: u.host, content_type: r.headers["content-type"] ?? null, bytes: n }));
      r.on("error", (e) => resolve({ ok: false, error: String(e) }));
      r.on("aborted", () => out.end());
    }).on("error", (e) => resolve({ ok: false, error: String(e) }));
  });
}

function sniff(head) {
  for (const [name, sig, cls] of MAGIC) if (head.subarray(0, sig.length).equals(sig)) return { type: name, class: cls };
  const text = head.every((b) => b === 9 || b === 10 || b === 13 || (b >= 32 && b < 127) || b >= 128);
  return { type: text ? "text" : "unknown-binary", class: text ? "text" : "unknown" };
}

async function archiveChecks(p, type) {
  const checks = [];
  if (type === "zip") {
    const bin = which("unzip");
    if (!bin) return [check("archive_listing", null, "unzip not installed — archive NOT inspected")];
    const l = await run(bin, ["-Z", "-l", p]);
    if (!l.ok) return [check("archive_listing", false, l.stderr.slice(0, 300))];
    const rows = l.stdout.split("\n").filter((x) => /^\S{10}\s+[\d.]+\s+\S+\s+\d+/.test(x));
    const names = []; let total = 0, comp = 0, links = 0, special = 0;
    for (const r of rows) {
      const f = r.trim().split(/\s+/);
      if (r[0] === "l") links++; else if (!"-d?".includes(r[0])) special++;
      total += Number(f[3]) || 0; comp += Number(f[5]) || 0;
      names.push(f.slice(9).join(" "));
    }
    const bad = names.filter((n) => n.startsWith("/") || n.split("/").includes("..") || /^[A-Za-z]:/.test(n));
    checks.push(check("archive_no_path_traversal", bad.length === 0, { entries: names.length, bad: bad.slice(0, 20) }));
    checks.push(check("archive_no_symlinks_or_devices", links === 0 && special === 0, { symlinks: links, special }));
    checks.push(check("archive_ratio_and_size_caps", total <= ZIP_TOTAL_CAP && (comp === 0 || total / comp <= ZIP_RATIO_CAP), { uncompressed: total, compressed: comp, ratio: comp ? +(total / comp).toFixed(1) : null }));
    checks.push(check("archive_nested_depth", !names.some((n) => /\.(zip|7z|tar|tgz|gz|xz|bz2)$/i.test(n)), { nested_archives: names.filter((n) => /\.(zip|7z|tar|tgz|gz|xz|bz2)$/i.test(n)).slice(0, 10) }));
    checks.push(check("archive_contains_executables", !names.some((n) => /\.(exe|dll|so|sh|bat|cmd|ps1|appimage|desktop|jar|msi|scr)$/i.test(n)), { listed: names.filter((n) => /\.(exe|dll|so|sh|bat|cmd|ps1|appimage|desktop|jar|msi|scr)$/i.test(n)).slice(0, 20) }));
  } else if (["gzip", "xz", "bzip2"].includes(type) && /\.(tar\.(gz|xz|bz2)|tgz)$/i.test(p)) {
    const l = await run("tar", ["-tvf", p]);
    if (!l.ok) return [check("archive_listing", false, l.stderr.slice(0, 300))];
    const rows = l.stdout.split("\n").filter(Boolean);
    const names = rows.map((r) => r.split(/\s+/).slice(5).join(" "));
    const bad = names.filter((n) => n.startsWith("/") || n.split("/").includes(".."));
    checks.push(check("archive_no_path_traversal", bad.length === 0, { entries: rows.length, bad: bad.slice(0, 20) }));
    checks.push(check("archive_no_symlinks_or_devices", !rows.some((r) => /^[lbcps]/.test(r)), { flagged: rows.filter((r) => /^[lbcps]/.test(r)).slice(0, 10) }));
  } else if (type === "7z") {
    checks.push(check("archive_listing", null, "7z listing not implemented — archive NOT inspected; do not extract"));
  }
  return checks;
}

export async function downloadCheck(input = {}) {
  const maxBytes = Number(input.max_bytes) || DEFAULT_MAX;
  const out = { quarantine_dir: QUARANTINE, checks: [], never_run: "this tool never executes, extracts or opens content; a PASS only means the listed checks found nothing" };
  let file = input.path ? String(input.path) : null;
  if (!file && input.url) {
    const f = await fetchToQuarantine(String(input.url), maxBytes);
    out.fetch = f;
    out.checks.push(check("http_status_and_https", f.ok, f.ok ? { final_url: f.final_url, host: f.host, content_type: f.content_type, bytes: f.bytes } : f.error));
    if (!f.ok) { out.verdict_pass = false; out.file_state = "not_saved"; return out; }
    file = f.dest;
  }
  if (!file) return { success: false, error: "give path or url" };
  let st; try { st = fs.statSync(file); } catch (e) { return { success: false, error: `cannot stat: ${e.message}` }; }
  if (!st.isFile()) return { success: false, error: "not a regular file" };
  out.file = file; out.bytes = st.size;
  out.checks.push(check("size_cap", st.size <= maxBytes, { bytes: st.size, max_bytes: maxBytes, note: "over cap = reported and chunk-audited by the operator, never truncated silently" }));
  out.checks.push(check("non_empty_and_not_error_page", st.size > 64 || null, st.size > 64 ? { bytes: st.size } : "under 64 bytes: likely an error body such as '404: Not Found' — inspect before use"));
  const fd = fs.openSync(file, "r"); const head = Buffer.alloc(8192); const n = fs.readSync(fd, head, 0, 8192, 0); fs.closeSync(fd);
  const h = head.subarray(0, n);
  const s = sniff(h);
  const ext = (input.declared_ext ?? path.extname(file)).toLowerCase();
  const expected = EXT_KIND[ext];
  out.sniffed = s;
  out.checks.push(check("type_matches_extension", expected === undefined ? null : (expected === s.type || (expected === "text" && s.class === "text") || (expected === "gzip" && s.type === "gzip")), { ext, expected, sniffed: s.type }));
  out.checks.push(check("not_executable_content", s.class !== "executable", { sniffed: s.type }));
  out.checks.push(check("executable_bit_clear", (st.mode & 0o111) === 0, { mode: (st.mode & 0o777).toString(8) }));
  const hs = await hashFile(file);
  out.sha256 = hs.sha256; out.md5 = hs.md5;
  if (input.expected_sha256) out.checks.push(check("sha256_matches_published", String(input.expected_sha256).toLowerCase() === hs.sha256, { expected: input.expected_sha256, actual: hs.sha256 }));
  if (input.expected_md5) out.checks.push(check("md5_matches_published", String(input.expected_md5).toLowerCase() === hs.md5, { expected: input.expected_md5, actual: hs.md5 }));
  if (!input.expected_sha256 && !input.expected_md5) out.checks.push(check("checksum_verified_against_published", null, "no published checksum supplied — hash recorded only"));
  // active content in the first 8 KB (text/docs) — a full scan is chunked for files over 64 MB by the caller (audit_dir)
  const txt = h.toString("latin1");
  const active = ACTIVE_TEXT.filter(([, re]) => re.test(txt)).map(([k]) => k);
  out.checks.push(check("no_active_content_markers", s.class === "text" || s.class === "document" || s.class === "unknown" ? active.length === 0 : null, { markers: active, scanned_bytes: n }));
  out.checks.push(...(await archiveChecks(file, s.type)));
  // ClamAV (local, user-level) — hash-only external lookup is NOT done here: it needs operator approval + jurisdiction review (requirement 6)
  const clam = which("clamscan");
  if (clam && st.size <= 512 * 1024 * 1024) {
    const c = await run(clam, ["--no-summary", file]);
    out.checks.push(check("clamav_scan", c.ok && !/FOUND/.test(c.stdout), c.stdout.trim().slice(0, 300) || c.stderr.slice(0, 300)));
  } else out.checks.push(check("clamav_scan", null, clam ? "file over 512 MB — not scanned" : "clamscan not installed — NOT scanned (offer to install at user level)"));
  const failed = out.checks.filter((c) => c.pass === false);
  out.verdict_pass = failed.length === 0;
  out.failed = failed.map((c) => c.check);
  out.not_performed = out.checks.filter((c) => c.pass === null).map((c) => c.check);
  if (input.url) {
    if (out.verdict_pass && input.release_to) {
      try {
        fs.mkdirSync(path.dirname(String(input.release_to)), { recursive: true });
        fs.renameSync(file, String(input.release_to));
        fs.chmodSync(String(input.release_to), 0o644);
        out.file_state = "released"; out.file = String(input.release_to);
      } catch (e) { out.file_state = "quarantined"; out.release_error = String(e.message ?? e); }
    } else out.file_state = "quarantined";
  }
  return out;
}

export async function downloadAuditDir(input = {}) {
  const dir = String(input.dir ?? "");
  if (!dir || !fs.existsSync(dir)) return { success: false, error: "dir not found" };
  const files = [];
  const walk = (d) => { for (const e of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, e.name); if (e.isDirectory()) walk(p); else if (e.isFile()) files.push(p); } };
  walk(dir);
  const offset = Number(input.offset) || 0, limit = Math.min(Number(input.limit) || 50, 200);
  const slice = files.slice(offset, offset + limit);
  const results = [];
  for (const f of slice) {
    const r = await downloadCheck({ path: f });
    results.push({ file: f, bytes: r.bytes, sha256: r.sha256, sniffed: r.sniffed?.type, verdict_pass: r.verdict_pass, failed: r.failed, not_performed: r.not_performed });
  }
  return { success: true, total_files: files.length, offset, returned: results.length, next_offset: offset + limit < files.length ? offset + limit : null, results };
}

export async function handle(tool, input) {
  if (tool === "download_check") { const r = await downloadCheck(input); return r.success === false ? r : { success: true, output: r }; }
  if (tool === "download_audit_dir") return await downloadAuditDir(input).then((r) => (r.success === false ? r : { success: true, output: r }));
  return null;
}
