// Tests for download_check (fixtures built in a temp dir; nothing executed). Run: node tools/security-mcp/test_download_check.mjs
import assert from "node:assert/strict";
import fs from "node:fs"; import os from "node:os"; import path from "node:path"; import crypto from "node:crypto"; import { execFileSync } from "node:child_process";
import { downloadCheck, downloadAuditDir } from "./download_check.mjs";
const d = fs.mkdtempSync(path.join(os.tmpdir(), "dlchk-"));
let n = 0; const t = async (name, f) => { await f(); n++; console.log("ok -", name); };
const w = (name, buf) => { const p = path.join(d, name); fs.writeFileSync(p, buf); return p; };
const failed = (r) => r.failed ?? [];
await t("good csv + matching sha256 passes", async () => {
  const body = "a,b\n" + "1,2\n".repeat(50); const p = w("good.csv", body);
  const r = await downloadCheck({ path: p, expected_sha256: crypto.createHash("sha256").update(body).digest("hex") });
  assert.equal(r.verdict_pass, true, JSON.stringify(failed(r)));
});
await t("wrong checksum fails", async () => { const r = await downloadCheck({ path: path.join(d, "good.csv"), expected_sha256: "0".repeat(64) }); assert.ok(failed(r).includes("sha256_matches_published")); });
await t("ELF named .csv fails", async () => { const p = w("evil.csv", Buffer.concat([Buffer.from([0x7f, 0x45, 0x4c, 0x46]), Buffer.alloc(200)])); const r = await downloadCheck({ path: p }); assert.ok(failed(r).includes("not_executable_content")); assert.ok(failed(r).includes("type_matches_extension")); });
await t("14-byte 404 body is flagged, not passed silently", async () => { const p = w("tiny.csv", "404: Not Found"); const r = await downloadCheck({ path: p }); assert.ok(r.not_performed.includes("non_empty_and_not_error_page")); });
await t("script with shebang as .txt fails active content", async () => { const p = w("s.txt", "#!/bin/sh\nrm -rf x\n" + "x".repeat(100)); const r = await downloadCheck({ path: p }); assert.ok(failed(r).includes("no_active_content_markers")); });
await t("zip-slip archive fails path traversal", async () => {
  const py = `import zipfile,sys;z=zipfile.ZipFile(sys.argv[1],'w');z.writestr('../../evil.txt','x'*100);z.writestr('ok.txt','y'*100);z.close()`;
  const p = path.join(d, "slip.zip"); execFileSync("python3", ["-I", "-c", py, p]);
  const r = await downloadCheck({ path: p }); assert.ok(failed(r).includes("archive_no_path_traversal"), JSON.stringify(r.checks.map((c) => [c.check, c.pass])));
});
await t("clean zip passes archive checks and is not extracted", async () => {
  const py = `import zipfile,sys;z=zipfile.ZipFile(sys.argv[1],'w');z.writestr('data/a.csv','1,2\\n'*40);z.close()`;
  const p = path.join(d, "clean.zip"); execFileSync("python3", ["-I", "-c", py, p]);
  const r = await downloadCheck({ path: p }); assert.ok(!failed(r).some((c) => c.startsWith("archive_")), JSON.stringify(r.checks)); assert.ok(!fs.existsSync(path.join(d, "data")));
});
await t("http (non-https) url is refused", async () => { const r = await downloadCheck({ url: "http://example.invalid/x.csv" }); assert.equal(r.verdict_pass, false); });
await t("audit_dir walks and pages", async () => { const r = await downloadAuditDir({ dir: d, limit: 3 }); assert.equal(r.success, true); assert.ok(r.total_files >= 6); assert.equal(r.returned, 3); assert.equal(r.next_offset, 3); });
fs.rmSync(d, { recursive: true, force: true });
console.log(`${n} passed`);
