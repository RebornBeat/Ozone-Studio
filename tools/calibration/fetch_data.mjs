// Fetch each row through the download gate (no time limit; a failed or incomplete fetch is retried twice, then reported by name).
// usage: node tools/calibration/fetch_data.mjs <list.json>
import { downloadCheck } from "../security-mcp/download_check.mjs";
import fs from "node:fs";
const rows = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
let got = 0; const failed = [];
for (const [i, row] of rows.entries()) {
  if (fs.existsSync(row.to)) { got++; continue; }
  const free = fs.statfsSync(process.env.HOME); 
  if (free.bavail * free.bsize < 3.5e9) { failed.push([row.to, "stopped: under 3.5 GB free, kept for the host build"]); continue; }
  let why = "";
  for (let attempt = 0; attempt < 3; attempt++) {
    const r = await downloadCheck({ url: row.url, release_to: row.to, expected_sha256: row.expected_sha256, expected_md5: row.expected_md5, max_bytes: 4 * 1024 ** 3 });
    if (r.file_state === "released") { why = ""; got++; break; }
    why = JSON.stringify((r.checks || []).filter((c) => c.pass === false)).slice(0, 300);
    if (!/incomplete|ECONN|ETIMEDOUT|socket|HTTP 5|HTTP 429/.test(why)) break;
    await new Promise((s) => setTimeout(s, 30000));
  }
  if (why) failed.push([row.to, why]);
  if (i % 50 === 0) console.log(`${i + 1}/${rows.length} got ${got} failed ${failed.length}`);
}
console.log(`done: got ${got} of ${rows.length}; failed ${failed.length}`);
for (const [to, why] of failed) console.log(to.split("/ozone-data/")[1], why);
