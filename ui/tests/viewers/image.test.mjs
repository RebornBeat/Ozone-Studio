// Image viewer analysis (browser) vs the Rust image pipeline's ArtStudy on the SAME files. Needs: harness built + served (see tests/viewers/shoot.mjs), chromium, target/pipelines/release/image.
// usage: node tests/viewers/image.test.mjs <baseUrl> <dataDir> <file…>
import { execFileSync } from "node:child_process";
import path from "node:path";
import fs from "node:fs";
import { withPage } from "./cdp.mjs";
const [base, dataDir, ...files] = process.argv.slice(2);
const ROOT = path.resolve(import.meta.dirname, "..", "..", "..");
const BIN = path.join(ROOT, "target", "pipelines", "release", "image");
let failed = 0;
for (const f of files) {
  const abs = fs.realpathSync(path.join(dataDir, f));
  const rust = JSON.parse(execFileSync(BIN, { input: JSON.stringify({ action: { type: "ArtStudy", image_data: { FilePath: abs } } }), encoding: "utf8", maxBuffer: 1 << 28 })).result;
  const b = await withPage(async (page) => {
    await page.goto(`${base}/viewer-harness.html?file=${encodeURIComponent("data/" + f)}`);
    await page.waitTitle(/harness: (READY|ERROR|TIMEOUT)/);
    return JSON.parse(await page.eval("JSON.stringify(window.__imageStudy)"));
  });
  const rg = rust.tile_grid.classes; let same = 0; for (let i = 0; i < rg.length; i++) if (rg[i] === b.grid[i]) same++;
  const zr = rust.zones.length, zb = b.zones;
  const lightOk = rust.light.side === b.side, tempOk = rust.colour_temperature.relationship === b.temperature, keyOk = rust.value.key === b.key;
  const lossless = /\.png$/i.test(f);
  const ok = lossless ? (same === rg.length && zr === zb && lightOk && tempOk && keyOk) : same / rg.length > 0.97;
  if (!ok) failed++;
  console.log(`${ok ? "ok" : "FAIL"} - ${f}: tile grid ${same}/${rg.length} equal (${(100 * same / rg.length).toFixed(1)}%) | zones rust ${zr} vs viewer ${zb} | key ${keyOk ? "=" : rust.value.key + " vs " + b.key} | light side ${lightOk ? "=" : rust.light.side + " vs " + b.side} | temperature ${tempOk ? "=" : rust.colour_temperature.relationship + " vs " + b.temperature} | viewer analysis ${b.ms.toFixed(0)} ms${lossless ? "" : " (JPEG: decoders differ slightly; >97% tile agreement required)"}`);
}
process.exit(failed ? 1 : 0);
