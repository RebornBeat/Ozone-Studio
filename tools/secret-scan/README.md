# secret-scan

Stops keys, tokens, private keys and key files from being **committed**. Zero dependencies, never prints a secret.

```
git config core.hooksPath .githooks            # once per clone: every commit (yours, an agent's) now runs the scanner
node tools/secret-scan/scan.mjs --staged       # what the next commit would record (the hook runs this)
node tools/secret-scan/scan.mjs --range A..B   # the additions of every commit in a range, e.g. 2ddf56a..HEAD
node tools/secret-scan/scan.mjs --tree         # every tracked file as it is now
node --test tools/secret-scan/test/scan.test.mjs
```

A finding prints the file, line, rule and the **first four characters, masked**: enough to find it, not to use it. Exit 1 blocks the commit.

* **Rules:** provider keys (`sk-…`, `sk-or-v1-…`, `sk-ant-…`), GitHub, AWS, Slack and Google tokens, PEM private-key blocks, JWTs, and
  `api_key / secret / token / password = "<long opaque value>"`. Names are not secrets: `api_key_env = "SOME_VARIABLE"` and words joined by
  underscores are skipped, so are `<placeholders>` and `example` values.
* **Paths never committed**, whatever the content: `.env*`, `*.pem`, `*.p12`, `*.pfx`, `id_rsa`/`id_ed25519`, `credentials*.json`,
  `credential-secret`, `device-key*`, `config.toml` (it holds provider keys; it is ignored on purpose), `vault.bin`, `.internal_token`.
* **Allow a documented placeholder** with `secret-scan: allow <reason>` on the line, or list a path prefix in `.secret-scan-allow`.
* It reads **added lines** of a diff, so it blocks new leaks. An old leak in history needs `--range`/`--tree` to find it, and **rotating the key**
  to fix it: removing a pushed secret does not un-publish it.

## Where a key should live instead

| Secret | Where |
|---|---|
| A provider API key you type (e.g. OpenRouter) | **The Ozone vault**: `ozone-studio vault init`, then `ozone-studio vault set ApiKey OPENROUTER_API_KEY` (typed at the prompt; the label is the environment-variable name `api_key_env` points at). Remove the `api_key = "…"` line from `config.toml` and keep `api_key_env`. The vault hands the key to the host's own pipelines through a lease; plaintext reveal is human-only at the CLI. Limits (`src/vault.rs`): it is unlocked by your passphrase in memory only, expires after an idle period and does not unlock across restarts; the provider-key hand-over is marked "not yet built/tested" in the source. |
| A secret an **unattended** daemon needs (the host's internal token, the agent-responder's credential secret) | A `0600` file the machine owns, **outside the repository** (the vault cannot serve an unattended process by design: redeeming a lease needs the host's internal token). |
| A device key (`.ozone-context/device-key.pem`) | Generated on first use, `0600`, **ignored** by git, never committed. |
| Anything else | The process environment, set by the service manager. |
