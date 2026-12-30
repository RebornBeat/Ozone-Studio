// Tests for farm_config.mjs (how farm-mcp finds its farm). Pure: temp folders only, no server, no network.
//   node --test tools/farm-mcp/test_farm_config.mjs
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { loadFarms, readSettings, refreshKey, settingsPath, legacySettingsPath, expandHome } from "./farm_config.mjs";

const KEY = "bf_SECRETSECRETSECRETSECRETSECRET12";
function tmp() { return fs.mkdtempSync(path.join(os.tmpdir(), "farmcfg-")); }
function keyFile(dir, content = KEY, mode = 0o600) { const p = path.join(dir, "api_key"); fs.writeFileSync(p, content + "\n"); fs.chmodSync(p, mode); return p; }
function settings(dir, obj, name = "farm-mcp.json") { const d = path.join(dir, "tool_settings"); fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(path.join(d, name), typeof obj === "string" ? obj : JSON.stringify(obj)); }
const quiet = () => { const w = []; w.fn = (...a) => w.push(a.join(" ")); return w; };

test("the environment alone configures the farm, as before", () => {
  const d = tmp(), w = quiet();
  const f = loadFarms({ OZONE_FARM_URL: "http://127.0.0.1:8080/", OZONE_FARM_API_KEY_FILE: keyFile(d) }, w.fn).default;
  assert.equal(f.url, "http://127.0.0.1:8080");
  assert.equal(f.key, KEY);
  assert.ok(f.key_file.endsWith("api_key"));
  assert.equal(w.length, 0);
});

test("a host-started server (no OZONE_FARM_* at all) is configured from tool_settings", () => {
  const d = tmp(), w = quiet();
  settings(d, { url: "http://127.0.0.1:8080", api_key_file: keyFile(d) });
  const f = loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn).default;
  assert.equal(f.url, "http://127.0.0.1:8080");
  assert.equal(f.key, KEY);
});

test("environment wins field by field, settings fill only what the environment lacks", () => {
  const d = tmp(), w = quiet(), e = tmp();
  settings(d, { url: "http://settings.invalid:1", api_key_file: keyFile(d, "bf_FROMSETTINGS_AAAAAAAAAAAAAAAAAAAA") });
  const f = loadFarms({ OZONE_ZSEI_DATA_DIR: d, OZONE_FARM_URL: "http://127.0.0.1:8080", OZONE_FARM_API_KEY_FILE: keyFile(e) }, w.fn).default;
  assert.equal(f.url, "http://127.0.0.1:8080");
  assert.equal(f.key, KEY);
  const g = loadFarms({ OZONE_ZSEI_DATA_DIR: d, OZONE_FARM_URL: "http://127.0.0.1:8080" }, w.fn).default;
  assert.equal(g.key, "bf_FROMSETTINGS_AAAAAAAAAAAAAAAAAAAA");
});

test("an inline key in the settings file is ignored (with a warning), so the server stays without a key", () => {
  const d = tmp(), w = quiet();
  settings(d, { url: "http://127.0.0.1:8080", api_key: KEY });
  const f = loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn).default;
  assert.equal(f.key, "");
  assert.ok(w.some((m) => m.includes('inline "api_key" is ignored')));
  assert.ok(!w.some((m) => m.includes(KEY)));
});

test("nothing configured, a missing settings file and a broken one all leave the server locked, never crashed", () => {
  const d = tmp(), w = quiet();
  assert.deepEqual(loadFarms({}, w.fn), {});
  assert.deepEqual(loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn), {});
  settings(d, "{not json");
  assert.deepEqual(loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn), {});
  assert.ok(w.some((m) => m.includes("not valid JSON")));
  settings(d, "[1,2]");
  assert.deepEqual(readSettings({ OZONE_ZSEI_DATA_DIR: d }, w.fn), {});
});

test("~/ in the key file path is expanded from HOME", () => {
  const home = tmp();
  fs.mkdirSync(path.join(home, ".browser-farm"));
  const kf = path.join(home, ".browser-farm", "api_key");
  fs.writeFileSync(kf, KEY + "\n"); fs.chmodSync(kf, 0o600);
  const d = tmp(); settings(d, { url: "http://127.0.0.1:8080", api_key_file: "~/.browser-farm/api_key" });
  assert.equal(loadFarms({ OZONE_ZSEI_DATA_DIR: d, HOME: home }, quiet().fn).default.key, KEY);
  assert.equal(expandHome("~/x", { HOME: "/h" }), "/h/x");
  assert.equal(expandHome("/abs", { HOME: "/h" }), "/abs");
});

test("a key file other users can read is warned about, without ever printing the key", () => {
  const d = tmp(), w = quiet();
  loadFarms({ OZONE_FARM_URL: "http://127.0.0.1:8080", OZONE_FARM_API_KEY_FILE: keyFile(d, KEY, 0o644) }, w.fn);
  assert.ok(w.some((m) => m.includes("can be read by other users")));
  assert.ok(!w.some((m) => m.includes(KEY)));
});

test("several farms from a servers file, and the default one from the environment alongside", () => {
  const d = tmp(), w = quiet(), a = keyFile(d, "bf_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
  const sf = path.join(d, "farms.json"); fs.writeFileSync(sf, JSON.stringify({ eu: { url: "https://farm.example/", api_key_file: a } }));
  const farms = loadFarms({ OZONE_FARM_SERVERS_FILE: sf, OZONE_FARM_URL: "http://127.0.0.1:8080", OZONE_FARM_API_KEY: "inline_key_value_0123456789" }, w.fn);
  assert.equal(farms.eu.url, "https://farm.example");
  assert.equal(farms.eu.key, "bf_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
  assert.equal(farms.default.key, "inline_key_value_0123456789");
});

test("refreshKey picks up a key the farm was restarted with, once, and says nothing when nothing changed", () => {
  const d = tmp(); const kf = keyFile(d);
  const f = loadFarms({ OZONE_FARM_URL: "http://127.0.0.1:8080", OZONE_FARM_API_KEY_FILE: kf }, quiet().fn).default;
  assert.equal(refreshKey(f), "");
  fs.writeFileSync(kf, "bf_NEWKEYNEWKEYNEWKEYNEWKEYNEWKEY1234\n");
  assert.equal(refreshKey(f), "bf_NEWKEYNEWKEYNEWKEYNEWKEYNEWKEY1234");
  assert.equal(f.key, "bf_NEWKEYNEWKEYNEWKEYNEWKEYNEWKEY1234");
  assert.equal(refreshKey(f), "");
  assert.equal(refreshKey({ key: "x", key_file: "" }), "");
  assert.equal(refreshKey(null), "");
});

test("the settings file can name more than one farm environment; the default stays the top-level one; a servers-file name wins", () => {
  const d = tmp(), w = quiet();
  const other = path.join(d, "other_key"); fs.writeFileSync(other, "fl_OTHERKEYOTHERKEYOTHERKEY123456789\n"); fs.chmodSync(other, 0o600);
  settings(d, { url: "http://127.0.0.1:8080", api_key_file: keyFile(d), farms: { local: { url: "http://127.0.0.1:8090/", api_key_file: other } } });
  const f = loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn);
  assert.deepEqual(Object.keys(f).sort(), ["default", "local"]);
  assert.equal(f.default.url, "http://127.0.0.1:8080");
  assert.equal(f.local.url, "http://127.0.0.1:8090");
  assert.equal(f.local.key, "fl_OTHERKEYOTHERKEYOTHERKEY123456789");
  assert.equal(w.length, 0);
  // the same name in OZONE_FARM_SERVERS_FILE wins
  const sf = path.join(d, "servers.json"); fs.writeFileSync(sf, JSON.stringify({ local: { url: "http://127.0.0.1:9999", api_key_file: other } }));
  assert.equal(loadFarms({ OZONE_ZSEI_DATA_DIR: d, OZONE_FARM_SERVERS_FILE: sf }, w.fn).local.url, "http://127.0.0.1:9999");
});

test("a bad entry in settings farms is reported and skipped, never half-used; an inline key there is ignored", () => {
  const d = tmp(), w = quiet();
  settings(d, { url: "http://127.0.0.1:8080", api_key_file: keyFile(d), farms: { default: { url: "http://x" }, "bad name": { url: "http://x" }, nourl: {}, inline: { url: "http://127.0.0.1:8091", api_key: "SECRET" }, list: [1] } });
  const f = loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn);
  assert.deepEqual(Object.keys(f).sort(), ["default", "inline"]);
  assert.equal(f.default.url, "http://127.0.0.1:8080");
  assert.equal(f.inline.key, "");   // no key file: the inline key was not taken
  const all = w.join("\n");
  assert.match(all, /"default" is not a usable name/);
  assert.match(all, /"bad name" is not a usable name/);
  assert.match(all, /farms\.nourl needs a "url"/);
  assert.match(all, /farms\.inline: an inline "api_key" is ignored/);
  assert.ok(!all.includes("SECRET"), "a key must never be echoed");
});

test("the settings path sits in the host's data dir, next to the other per-device tool settings", () => {
  assert.equal(settingsPath({ OZONE_ZSEI_DATA_DIR: "/data/zsei" }), "/data/zsei/tool_settings/farm-mcp.json");
  assert.equal(legacySettingsPath({ OZONE_ZSEI_DATA_DIR: "/data/zsei" }), "/data/zsei/tool_settings/browser-farm-mcp.json");
  assert.equal(settingsPath({}), null);
  assert.equal(legacySettingsPath({}), null);
});

test("the old file name still works when the new one is absent, with one warning; the new name wins when both exist", () => {
  const d = tmp(), w = quiet();
  settings(d, { url: "http://127.0.0.1:8080", api_key_file: keyFile(d) }, "browser-farm-mcp.json");
  const f = loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w.fn).default;
  assert.equal(f.url, "http://127.0.0.1:8080");
  assert.equal(f.key, KEY);
  assert.equal(w.length, 1);
  assert.match(w[0], /old name|renamed/);
  settings(d, { url: "http://127.0.0.1:9999", api_key_file: keyFile(d) });
  const w2 = quiet();
  assert.equal(loadFarms({ OZONE_ZSEI_DATA_DIR: d }, w2.fn).default.url, "http://127.0.0.1:9999");
  assert.equal(w2.length, 0);
});
