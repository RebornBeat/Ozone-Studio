#!/usr/bin/env node
// VERIFY the staged container manifest against the LIVE store. READ-ONLY, always (there is no apply mode).
// For every pair in pairs.json: duplicate and canonical exist and are Methodology containers, every expected citer is readable and actually names the
// duplicate, every cite_map condition exists exactly once in its canonical's CURRENT rules, and the canonical's body is readable. Exit code 2 on any failure.
//   node verify_manifest.mjs --pairs docs/evidence/container-coherence/pairs.json --data /opt/ozone-studio/zsei_data [--host http://127.0.0.1:50051]
import fs from "node:fs";
import path from "node:path";

const argv = process.argv.slice(2);
const opt = (n, d) => { const i = argv.indexOf("--" + n); return i >= 0 && argv[i + 1] && !argv[i + 1].startsWith("--") ? argv[i + 1] : d; };
const PAIRS = opt("pairs", "");
const DATA = opt("data", process.env.OZONE_DATA ?? "");
const HOST = opt("host", process.env.OZONE_HOST ?? "http://127.0.0.1:50051");
const TOKEN = process.env.OZONE_SESSION_TOKEN ?? "";
if (!PAIRS || !DATA) { console.error("--pairs and --data are required"); process.exit(64); }
const norm = (s) => String(s).replace(/\s+/g, " ").trim().toLowerCase();
const get = async (id) => {
  const r = await fetch(HOST + "/zsei/query", { method: "POST", headers: { "content-type": "application/json", ...(TOKEN ? { authorization: `Bearer ${TOKEN}` } : {}) }, body: JSON.stringify({ query: { GetContainer: { container_id: id } }, session_token: TOKEN }) });
  try { return (await r.json())?.result?.Container ?? null; } catch { return null; }
};
const body = (c) => { const p = c?.local_state?.storage?.object_store_path; if (!p) return null; for (const b of [DATA, path.dirname(DATA)]) { const f = path.join(b, p); if (fs.existsSync(f)) { try { return JSON.parse(fs.readFileSync(f, "utf8")); } catch { return null; } } } return null; };
let bad = 0;
const fail = (m) => { bad++; console.log("  FAIL " + m); };
for (const p of JSON.parse(fs.readFileSync(PAIRS, "utf8"))) {
  console.log(`pair ${p.dup} -> ${p.canon}`);
  const d = await get(p.dup), c = await get(p.canon);
  if (!d) { console.log("  duplicate already gone (nothing to do)"); continue; }
  if (!c) { fail(`canonical ${p.canon} missing`); continue; }
  for (const [id, x] of [[p.dup, d], [p.canon, c]]) if (x.local_state?.metadata?.container_type !== "Methodology") fail(`${id} is not a Methodology`);
  const re = new RegExp(`(?<![\\d.])${p.dup}(?![\\d.])`);
  for (const id of p.citers ?? []) {
    const x = await get(id);
    if (!x) { fail(`citer ${id} unreadable`); continue; }
    const bp = body(x);
    if (!re.test(JSON.stringify(x.local_state) + (bp ? JSON.stringify(bp) : ""))) fail(`citer ${id} does not name ${p.dup} any more (manifest stale: re-export and rebuild)`);
  }
  for (const [k, e] of Object.entries(p.cite_map ?? {})) {
    const t = e.canon && e.canon !== p.canon ? await get(e.canon) : c;
    const rules = (body(t)?.decision_rules ?? []).map((r) => norm(typeof r === "string" ? r : r.condition ?? r.text ?? ""));
    const n = rules.filter((r) => r === norm(e.condition)).length;
    if (n !== 1) fail(`cite_map r${k}: ${n} rule(s) with the condition "${e.condition.slice(0, 70)}" in ${e.canon ?? p.canon} (need exactly 1 — apply the merge/fix updates first)`);
  }
  if (!bad) console.log("  ok");
}
console.log(bad ? `\n${bad} failure(s): do NOT run repoint_and_delete` : "\nmanifest consistent with the live store");
process.exit(bad ? 2 : 0);
