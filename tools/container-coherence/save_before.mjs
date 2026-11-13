#!/usr/bin/env node
// SAVE THE BEFORE-COPIES the repoint+delete run needs (layout identical to docs/evidence/methodology-duplicate-delete/before):
//   container_<id>.json  = {"result":{"Container":...}} for every duplicate, canonical, citer and cite_map target of every pair in --pairs
//   bodies/<basename>    = the body file under the data dir that the container's storage.object_store_path names
//   history_<id>.json    = GetVersionHistory
// READ-ONLY toward the store (GetContainer / GetVersionHistory through the loopback API + file reads). DRY RUN BY DEFAULT: lists what it would save;
// `--write` writes the files into --out. Fail closed: an unreadable container, a missing body, or an existing output file stops it (never overwritten).
//   node save_before.mjs --data /opt/ozone-studio/zsei_data --pairs docs/evidence/container-coherence/pairs.json --out docs/evidence/container-coherence/before [--write] [--host http://127.0.0.1:50051]
// The session token, if the host demands one, is read from OZONE_SESSION_TOKEN and never printed.
import fs from "node:fs";
import path from "node:path";

const argv = process.argv.slice(2);
const opt = (n, d) => { const i = argv.indexOf("--" + n); return i >= 0 && argv[i + 1] && !argv[i + 1].startsWith("--") ? argv[i + 1] : d; };
const WRITE = argv.includes("--write");
const DATA = opt("data", process.env.OZONE_DATA ?? "");
const PAIRS = opt("pairs", "");
const OUT = opt("out", "");
const HOST = opt("host", process.env.OZONE_HOST ?? "http://127.0.0.1:50051");
const TOKEN = process.env.OZONE_SESSION_TOKEN ?? "";
const die = (m) => { console.error("STOP: " + m); process.exit(2); };
if (!DATA || !PAIRS || !OUT) die("--data, --pairs and --out are required");
if (!fs.existsSync(path.join(DATA, "local"))) die(`${DATA}/local not found — run this ON the host that owns the data dir`);

async function q(query) {
  const r = await fetch(HOST + "/zsei/query", { method: "POST", headers: { "content-type": "application/json", ...(TOKEN ? { authorization: `Bearer ${TOKEN}` } : {}) }, body: JSON.stringify({ query, session_token: TOKEN }) });
  const text = await r.text(); let json = null; try { json = JSON.parse(text); } catch { /* keep text */ }
  return { status: r.status, json, text };
}
const pairs = JSON.parse(fs.readFileSync(PAIRS, "utf8"));
const ids = new Set();
for (const p of pairs) {
  ids.add(p.dup); ids.add(p.canon); (p.citers ?? []).forEach((c) => ids.add(c));
  for (const e of Object.values(p.cite_map ?? {})) if (e.canon) ids.add(e.canon);
}
console.log(`${WRITE ? "WRITE" : "DRY RUN"}: ${ids.size} containers: ${[...ids].sort((a, b) => a - b).join(", ")}`);
if (WRITE) fs.mkdirSync(path.join(OUT, "bodies"), { recursive: true });
for (const id of [...ids].sort((a, b) => a - b)) {
  const r = await q({ GetContainer: { container_id: id } });
  const c = r.json?.result?.Container;
  if (!c) die(`container ${id} unreadable (${r.status})`);
  const op = c.local_state?.storage?.object_store_path;
  let bodySrc = null;
  if (op) for (const base of [DATA, path.dirname(DATA), process.cwd()]) { const f = path.join(base, op); if (fs.existsSync(f)) { bodySrc = f; break; } }
  if (op && !bodySrc) die(`container ${id}: body ${op} not found under ${DATA}`);
  const files = [path.join(OUT, `container_${id}.json`), path.join(OUT, `history_${id}.json`), ...(bodySrc ? [path.join(OUT, "bodies", path.basename(bodySrc))] : [])];
  for (const f of files) if (fs.existsSync(f)) die(`${f} already exists — never overwritten (choose a new --out)`);
  console.log(`  ${id} "${c.local_state?.metadata?.name}" ${c.local_state?.metadata?.container_type}${bodySrc ? " + body " + path.basename(bodySrc) : ""}`);
  if (!WRITE) continue;
  fs.writeFileSync(files[0], JSON.stringify({ result: { Container: c } }, null, 1));
  fs.writeFileSync(files[1], (await q({ GetVersionHistory: { container_id: id } })).text);
  if (bodySrc) fs.copyFileSync(bodySrc, files[2]);
}
console.log(WRITE ? `saved to ${OUT}` : "dry run: nothing written. Re-run with --write.");
