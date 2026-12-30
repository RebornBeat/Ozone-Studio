# ozone-cli

The command-line client for the Ozone-Studio host (`ozone.mjs`, Node, no dependencies). It authenticates with its OWN device key, created on first use at
`~/.ozone-cli/device-key.pem` (mode 600). Run it from the repo root as `tools/ozone-cli/ozone <command>` or `tools/ozone-cli/ozone-cli <command>` (both launch `ozone.mjs`).

```
tools/ozone-cli/ozone status                              the host's /health
tools/ozone-cli/ozone order [--due today|overdue|week]    the order view
tools/ozone-cli/ozone capture "<text>" [--kind todo|note|meeting] [--due <ISO date>]
tools/ozone-cli/ozone chat "<prompt>"                     a blocking walk
tools/ozone-cli/ozone mcp list | mcp call <tool> '<json>' the gated tool route
tools/ozone-cli/ozone devices [keys]                      every device key the host knows: approved, PENDING, revoked
tools/ozone-cli/ozone devices approve <key-prefix> [--operator]
tools/ozone-cli/ozone devices revoke  <key-prefix>
```
Env: `OZONE_HOST` (default `http://127.0.0.1:50051`).

## Approving a device key (operator only)
A strict host does not enrol an unknown key: it records it as PENDING and says so (`PENDING_APPROVAL ... device key (efa68c99...)`). Approve it in the UI
(**Pairing -> Device keys**), or from a terminal with `tools/ozone-cli/ozone devices approve <the first 16 hex characters>`.
The CLI can only approve if ITS OWN key (`~/.ozone-cli/device-key.pem`) is already an approved **operator** key; otherwise it prints `PENDING_APPROVAL` for itself,
and that one is approved in the UI first. Approval takes effect at once: no host restart, and the waiting tool simply works on its next call.

## Putting it on your PATH (optional, your choice)
```
mkdir -p ~/.local/bin && ln -sf "$PWD/tools/ozone-cli/ozone-cli" ~/.local/bin/ozone-cli && ln -sf "$PWD/tools/ozone-cli/ozone" ~/.local/bin/ozone
```
(`~/.local/bin` must be on `PATH`.) Nothing here installs anything by itself.
