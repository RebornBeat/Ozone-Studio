// Headless verification: load files into the harness (npm run build:harness first), wait for the viewer to report READY, screenshot, print the viewer's own report.
// usage: node ui/tests/viewers/shoot.mjs <baseUrl> <outDir> <file1> [file2 …]     (the harness page is <baseUrl>/viewer-harness.html?file=<fileN>)
import fs from "node:fs";
import path from "node:path";
import { withPage } from "./cdp.mjs";
const [base, outDir, ...files] = process.argv.slice(2);
fs.mkdirSync(outDir, { recursive: true });
for (const f of files) {
  await withPage(async (page) => {
    const t0 = Date.now();
    await page.goto(`${base}/viewer-harness.html?file=${encodeURIComponent(f)}`);
    const title = await page.waitTitle(/harness: (READY|ERROR|TIMEOUT)/);
    await new Promise((r) => setTimeout(r, 800));
    const out = path.join(outDir, path.basename(f) + ".png");
    await page.shot(out);
    console.log(path.basename(f), "| wall", Date.now() - t0, "ms |", title.slice(0, 400), "| js heap MB", (await page.heapMB()).toFixed(1));
  });
}
