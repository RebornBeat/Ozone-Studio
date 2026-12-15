# Which deployment is the true one, and how a release is made (2026-12-15; corrected the same day)

## The production deployment: the host tarball under /opt/ozone-studio
Proven live (the EU Contabo server runs it), documented alike in docs/DEPLOY_WITH_OZONE_GUIDE.md, deploy/DEPLOY.md and deploy/install-local-production.sh, and the layout the host's own path code is written for: pipelines at `<binary dir>/pipelines/<name>`, assets beside the binary, tools by `OZONE_TOOLS_DIR` / exe-relative `tools/` / `cwd/tools` / `/opt/ozone-tools`, `data_dir` from the config.
Steps: `OZONE_BUILD_ALL=1 scripts/build-pipelines.sh` -> `cargo build --release` -> `scripts/package-release.sh` -> `scripts/release-check.sh dist/ozone-studio-<ver>-linux-x64.tar.gz` -> unpack to /opt/ozone-studio -> `config.toml` from `config.example.toml` (ABSOLUTE `data_dir`) -> systemd unit -> `ozone-studio doctor`.

## The desktop app (AppImage / .deb) is the same host with a window
`ui/dist-electron/OzoneStudio-<ver>-linux-x64.AppImage` (+ .deb) is the Electron shell. Before 2026-12-15 it carried NO host: ui/package.json had no `extraResources`, so a downloaded AppImage said "Backend not found". Now (EDITED, not built) electron-builder copies `dist/stage` (the same staged layout the tarball is cut from: host binary, pipelines/, assets/, tools/, config.example.toml, VERSION) into the app's resources; electron/main.js starts `resources/ozone-studio serve --config <userData>/config.toml --data-dir <userData>/zsei_data` from `<userData>` with `OZONE_TOOLS_DIR=resources/tools`, writing the config on first run with an ABSOLUTE data_dir (mode 0600).

## What does NOT go into git (and must stay out)
`dist/` (tarball 28 MB) and `ui/dist-electron/` (AppImage 135 MB, .deb 73 MB) are in .gitignore and untracked: they are RELEASE ASSETS only. The same holds for `zsei_data/`, every `config.toml`, `target/`, the `.venv` folders, BitNet/ and llama.cpp/ (1.9 GB). CI (ci.yml) fails a push that tracks any of them. Everything needed to rebuild is tracked: sources, every Cargo.lock (61), ui/package-lock.json, assets/, `git ls-files tools` = 510 files / 4.9 MB (the 14 GB under tools/ on a developer machine is virtual environments and data).

## How a release is made (GitHub builder, then the website)
`.github/workflows/release.yml` (on a `v*` tag; EDITED, not run): ubuntu-22.04, build every pipeline (OZONE_BUILD_ALL=1, OZONE_BUILD_JOBS=2), the host, `package-release.sh`, `release-check.sh`, the desktop app (`npm run electron:build:linux`), SHA256SUMS, then upload to the GitHub Release: tarball, AppImage, .deb, SHA256SUMS, latest-linux.yml (the desktop auto-update feed, provider github). An optional `mirror` job copies the same files to the website over ssh only when the repository secrets WEBSITE_HOST, WEBSITE_PATH and WEBSITE_SSH_KEY exist (WEBSITE_USER, WEBSITE_KNOWN_HOSTS optional); no secret is stored in the repo. `ci.yml` runs on every push: secret scan (tree), `bash -n` on the scripts, `node --check ui/electron/main.js`, JSON / TOML parse, the tracked-file hygiene check, and the host library tests.

## Corrections to the first version of this note
- The executor ALREADY prefers the installed layout: src/pipeline/executor.rs inserts `<binary dir>/pipelines/<name>` as the FIRST candidate when that file exists (fixed 2026-12-13). The compile-time `CARGO_MANIFEST_DIR/target/pipelines/release` path is only a fallback and does not exist on another machine. (My first note said it was searched first: wrong.)
- `scripts/build-pipelines.sh` built NOTHING on a fresh checkout: it only rebuilt pipelines that already had a binary in the shared target dir, so a clean clone printed `built=0`. The host build does not build pipelines either: they are 60 separate workspace roots, there is no build.rs. Fixed: `OZONE_BUILD_ALL=1` builds every crate; the script now exits non-zero on a failed crate or on `built=0`; `OZONE_BUILD_JOBS` sets the job count (default 1: a 7.6 GB laptop was OOM-killed at 3).
- The stale `dist/ozone-studio-0.4.0-linux-x64.tar.gz` (5 entries: no assets/, pipelines/ or tools/) is replaced by the next `package-release.sh` run, which refuses to run without pipeline binaries and refuses to package a config.toml, key or data folder.

## Still open for the first public release
- `bootstrap_peers` is empty: the repo records NO address of the initial hosts, so none was invented. The operator fills it (guide section "Joining the network"); sharing stays notify-and-gate.
- Model weights and Python environments (visual-mcp torch + ultralytics ~1.5 GB, BitNet, llama.cpp) are not part of any package: set up on the machine (guide section "Optional components").
- The AppImage has never been built with extraResources, and the workflows have never run: the first tag will be the first test. Do a dry run with `workflow_dispatch` (publish=false) first.
- Code signing / notarisation of the desktop app is not set up.
