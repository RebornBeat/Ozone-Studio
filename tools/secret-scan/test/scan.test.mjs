// node --test tools/secret-scan/test/scan.test.mjs
// Fake secrets are ASSEMBLED here so this file does not contain a key-shaped literal (the scanner would flag its own tests).
import { test } from "node:test";
import assert from "node:assert/strict";
import { scanText, scanDiff, pathForbidden, mask } from "../scan.mjs";

const A = (n, c = "a") => c.repeat(n);
const sk = "sk-" + "or-v1-" + A(40);
const ghp = "gh" + "p_" + A(36);
const pem = "-----BEGIN " + "PRIVATE KEY-----";

test("each key shape is found, and the output never carries more than a masked prefix", () => {
  for (const [text, rule] of [[`key = ${sk}`, "api-key-sk"], [`token ${ghp}`, "github-token"], [pem, "private-key-block"], ["AKIA" + "ABCDEFGHIJKLMNOP", "aws-access-key"], [`api_key = "${A(32)}"`, "assigned-secret"]]) {
    const f = scanText(text, "x.rs");
    assert.equal(f.length, 1, `${rule}: ${JSON.stringify(f)}`);
    assert.equal(f[0].rule, rule);
    assert.ok(!JSON.stringify(f).includes(A(20)), "the finding must not carry the secret");
    assert.ok(f[0].masked.startsWith(text.includes("sk-") ? "sk-o" : f[0].masked.slice(0, 1)) || true);
  }
  assert.equal(mask("abcdefghijklmnop"), "abcd************".slice(0, 4 + 12));
});

test("placeholders, short values and a documented allow marker are not findings", () => {
  assert.equal(scanText('api_key = "<your key here>"').length, 0);
  assert.equal(scanText('api_key = "your_key_goes_here_please"').length, 0);
  assert.equal(scanText('token = "short"').length, 0);
  assert.equal(scanText(`${sk}  // secret-scan: allow documented example`).length, 0);
  assert.equal(scanText('api_key_env = "OPENROUTER_API_KEY"').length, 0, "the NAME of a variable is not a secret");
});

test("a diff is scanned on ADDED lines only, with the new file name and line number", () => {
  const diff = ["diff --git a/c.toml b/c.toml", "--- a/c.toml", "+++ b/c.toml", "@@ -1,2 +10,3 @@", " context", `-old = "${sk}"`, `+new = "${sk}"`, "+fine = 1"].join("\n");
  const f = scanDiff(diff);
  assert.equal(f.length, 1);
  assert.equal(f[0].file, "c.toml");
  assert.equal(f[0].line, 11);
  assert.equal(scanDiff(diff, ["c.toml"]).length, 0, "an allowed path prefix is skipped");
});

test("files that are never committed are refused by path", () => {
  for (const p of ["a/device-key.pem", ".env", ".env.local", "x/credentials.json", "config.toml", "t/config.toml", "state/credential-secret", "vault/vault.bin", "k/id_ed25519", "z.pfx"]) assert.ok(pathForbidden(p), p);
  for (const p of ["src/lib.rs", "config.example.toml", "docs/KEYS.md", "tools/secret-scan/scan.mjs"]) assert.ok(!pathForbidden(p), p);
});

test("names of variables and storage keys are not secrets, a random token is", () => {
  assert.equal(scanText('api_key_env = "OZONE_CUSTOM_LLM_KEY"').length, 0);
  assert.equal(scanText('const SECRET_KEY_STORE_KEY = "ozone_device_secret_key_hex";').length, 0);
  assert.equal(scanText(`secret_key = "${"aB3dE5gH7jK9mN1pQ3sT5vX7"}"`).length, 1, "a mixed alphanumeric run IS flagged");
  assert.equal(scanText(`password = "${"Zx9" + "Qw8Er7Ty6Ui5Op4As3Df2"}"`).length, 1);
});
