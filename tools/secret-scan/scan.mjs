#!/usr/bin/env node
/**
 * secret-scan — stops keys, tokens and private keys from being committed (2026-12-12, operator order).
 *
 *   node tools/secret-scan/scan.mjs --staged            what `git commit` is about to record (the pre-commit hook runs this)
 *   node tools/secret-scan/scan.mjs --range A..B        the additions of every commit in a range
 *   node tools/secret-scan/scan.mjs --tree              every tracked file as it is now
 *
 * Exit 0 = clean, 1 = something found, 2 = usage. NEVER prints a secret: a finding shows the file, the line number, the rule and the first
 * four characters of the match masked, nothing more. A line that carries `secret-scan: allow` (with a reason) is skipped, for a documented
 * placeholder; a path in `.secret-scan-allow` (one glob-free path prefix per line) is skipped as a whole.
 *
 * It reads ADDED lines only (a diff), so an old secret already in history is not re-reported by --staged; use --tree for the current files and
 * --range for history. Removing a secret that is already pushed needs rotating it: this tool cannot undo a publication.
 */
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// The PEM header is assembled so this file does not contain the literal header.
const PEM = "-----BEGIN " + "(?:RSA |EC |DSA |OPENSSH |ENCRYPTED )?PRIVATE KEY-----";

export const RULES = [
  { id: "api-key-sk", re: /\bsk-(?:or-v1-|ant-|proj-)?[A-Za-z0-9_-]{24,}/ },
  { id: "github-token", re: /\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})/ },
  { id: "aws-access-key", re: /\bAKIA[0-9A-Z]{16}\b/ },
  { id: "slack-token", re: /\bxox[baprs]-[A-Za-z0-9-]{20,}/ },
  { id: "google-api-key", re: /\bAIza[0-9A-Za-z_-]{35}\b/ },
  { id: "private-key-block", re: new RegExp(PEM) },
  { id: "jwt", re: /\beyJ[A-Za-z0-9_-]{15,}\.eyJ[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{10,}/ },
  // key = "long opaque value" in code or config; placeholders are excluded below
  { id: "assigned-secret", re: /\b(?:api[_-]?key|secret|token|passw(?:or)?d|credential)[A-Za-z0-9_-]*\s*[:=]\s*["'][A-Za-z0-9_\-./+=]{20,}["']/i },
];

/** Paths that must never be committed whatever their content. */
export const FORBIDDEN_PATHS = [
  /(^|\/)\.env(\.|$)/, /\.pem$/, /\.p12$/, /\.pfx$/, /(^|\/)id_(rsa|ed25519|ecdsa)$/,
  /(^|\/)credentials(\.\w+)?\.json$/, /(^|\/)credential-secret$/, /(^|\/)device-key[^/]*$/, /(^|\/)config\.toml$/,
  /(^|\/)vault\.bin$/, /(^|\/)\.internal_token$/,
];

const PLACEHOLDER = /(<[^>]*>|\.\.\.|your[_-]?|example|placeholder|redacted|changeme|xxxx|dummy|fake|test[_-]?key|\$\{|\{\{)/i;

/** First four characters then stars: enough to find the line, not enough to use it. */
export const mask = (s) => `${String(s).slice(0, 4)}${"*".repeat(Math.max(4, Math.min(12, String(s).length - 4)))}`;

/** Scan text; returns findings {rule, line, masked}. `file` only decides allow rules. */
export function scanText(text, file = "") {
  const out = [];
  const lines = String(text).split("\n");
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.includes("secret-scan: allow")) continue;
    for (const r of RULES) {
      const m = r.re.exec(line);
      if (!m) continue;
      if (r.id === "assigned-secret") {
        const name = /^[A-Za-z0-9_-]+/.exec(m[0])?.[0] ?? "";
        const value = /["']([^"']*)["']/.exec(m[0])?.[1] ?? "";
        if (PLACEHOLDER.test(m[0])) continue;
        if (/_(env|file|path|name|id|url|endpoint|label|var)$/i.test(name)) continue;       // api_key_env = "SOME_VARIABLE_NAME": a name, not a key
        if (/^[A-Za-z]+(?:[_.-][A-Za-z]+)+$/.test(value)) continue;                         // words joined by _ . - : an identifier, not a random token
      }
      out.push({ rule: r.id, file, line: i + 1, masked: mask(m[0].replace(/^[^"']*["']/, "")) });
      break;
    }
  }
  return out;
}

export function pathForbidden(p) { return FORBIDDEN_PATHS.some((re) => re.test(p)); }

function allowPrefixes(root) {
  try { return fs.readFileSync(path.join(root, ".secret-scan-allow"), "utf8").split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("#")); } catch { return []; }
}

const git = (args, root, opts = {}) => execFileSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 29, ...opts });

/** Findings in a unified diff: ADDED lines only, with the new file name and new line numbers. */
export function scanDiff(diff, allow = []) {
  const out = []; let file = "", ln = 0, skip = false;
  for (const raw of String(diff).split("\n")) {
    if (raw.startsWith("+++ ")) { file = raw.slice(4).replace(/^b\//, ""); skip = file === "/dev/null" || allow.some((p) => file.startsWith(p)); continue; }
    if (raw.startsWith("@@")) { const m = /\+(\d+)/.exec(raw); ln = m ? Number(m[1]) - 1 : 0; continue; }
    if (raw.startsWith("+") && !raw.startsWith("+++")) { ln++; if (skip) continue; for (const f of scanText(raw.slice(1), file)) out.push({ ...f, line: ln }); }
    else if (!raw.startsWith("-")) ln++;
  }
  return out;
}

function report(findings, forbidden) {
  for (const p of forbidden) console.error(`FORBIDDEN PATH  ${p}  (a file of this kind is never committed: keys, credentials, vault, configs with keys)`);
  for (const f of findings) console.error(`SECRET?  ${f.file}:${f.line}  rule=${f.rule}  value=${f.masked}`);
  if (findings.length || forbidden.length) {
    console.error(`\nsecret-scan: ${findings.length} possible secret(s), ${forbidden.length} forbidden path(s). Nothing was printed beyond a masked prefix.`);
    console.error("Remove it (keep real keys in the Ozone vault, an ignored file or the environment), or mark a documented placeholder with `secret-scan: allow <reason>`.");
    console.error("If it was ever pushed, REMOVING it is not enough: rotate it.");
  }
}

function main() {
  const argv = process.argv.slice(2);
  const root = git(["rev-parse", "--show-toplevel"], process.cwd()).trim();
  const allow = allowPrefixes(root);
  let findings = [], forbidden = [];
  if (argv[0] === "--staged") {
    const names = git(["diff", "--cached", "--name-only", "--diff-filter=ACMR"], root).split("\n").filter(Boolean);
    forbidden = names.filter((n) => pathForbidden(n) && !allow.some((p) => n.startsWith(p)));
    findings = scanDiff(git(["diff", "--cached", "-U0", "--no-color", "--diff-filter=ACMR"], root), allow);
  } else if (argv[0] === "--range" && argv[1]) {
    const names = git(["diff", "--name-only", "--diff-filter=ACMR", argv[1]], root).split("\n").filter(Boolean);
    forbidden = names.filter((n) => pathForbidden(n) && !allow.some((p) => n.startsWith(p)));
    findings = scanDiff(git(["log", "-p", "-U0", "--no-color", "--format=", argv[1]], root), allow);
  } else if (argv[0] === "--tree") {
    for (const f of git(["ls-files"], root).split("\n").filter(Boolean)) {
      if (allow.some((p) => f.startsWith(p))) continue;
      if (pathForbidden(f)) forbidden.push(f);
      let text; try { const b = fs.readFileSync(path.join(root, f)); if (b.includes(0)) continue; text = b.toString("utf8"); } catch { continue; }
      findings.push(...scanText(text, f));
    }
  } else { console.error("usage: scan.mjs --staged | --range A..B | --tree"); process.exit(2); }
  report(findings, forbidden);
  if (!findings.length && !forbidden.length) console.log("secret-scan: clean");
  process.exit(findings.length || forbidden.length ? 1 : 0);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
