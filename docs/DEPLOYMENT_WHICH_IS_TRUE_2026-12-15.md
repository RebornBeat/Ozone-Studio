# Which deployment is the true one (2026-12-15, read from the repo; merge to be done together)

## The production deployment: the host tarball under /opt/ozone-studio
Proven live (the EU Contabo server runs it), documented three times alike (docs/DEPLOY_WITH_OZONE_GUIDE.md, deploy/DEPLOY.md, deploy/install-local-production.sh), and the layout the host's own path code is written for (pipelines at `<binary dir>/pipelines/<name>`, assets beside the binary, tools by `OZONE_TOOLS_DIR` / exe-relative / `cwd/tools` / `/opt/ozone-tools`, `data_dir = "zsei_data"` relative to the working directory).
Steps: build host + pipelines (tools/build_guarded.sh, scripts/build-pipelines.sh) -> scripts/package-release.sh -> `dist/ozone-studio-<ver>-linux-x64.tar.gz` -> unpack to /opt/ozone-studio -> copy config.example.toml to config.toml -> systemd unit (User=ozone, WorkingDirectory=/opt/ozone-studio, `serve --config`) -> `ozone-studio doctor`. Locally the same layout via deploy/install-local-production.sh.

## The AppImage is not a deployment: it is the UI client
`ui/dist-electron/Ozone Studio-0.4.0.AppImage` (+ .deb) is the Electron window. Packaged, it tries to start `process.resourcesPath/ozone-studio` (electron/main.js), but ui/package.json has NO `extraResources`: the AppImage holds no host, no pipelines, no assets, no tools. It works only when a host is already listening on 127.0.0.1:50051 (or, in the dev tree, `../target/release/ozone-studio`). Downloaded alone it says "Backend not found. Start manually: ./ozone-studio".

## What a person who downloads from GitHub would hit today
1. The existing `dist/ozone-studio-0.4.0-linux-x64.tar.gz` is STALE: 5 entries (binary, config.example.toml, service unit, DEPLOY.md). No assets/, no pipelines/. scripts/package-release.sh now copies both: it must be re-run after the pipelines are built (the packaged host cannot spawn a pipeline without them).
2. tools/ (the MCP servers: security, visual/YOLO, document, browser ... Node and Python environments, model weights) is not packaged at all; the supervisor finds none.
3. executor.rs resolves the pipeline folder first from `CARGO_MANIFEST_DIR`, a path compiled in from the build machine (documented hazard, DESIGNED_NOT_BUILT section 8). The installed layout must be the test, and that candidate must not be what finds pipelines in production.
4. `data_dir = "zsei_data"` is relative to the working directory: run from /opt/ozone-studio (systemd does) it is /opt/ozone-studio/zsei_data; run from target/release it makes a second store (it happened). Production config should state an absolute data_dir.
5. Weights, venvs and the BitNet model are not part of any package.

## To merge (together)
One release = the /opt tarball (host + pipelines + assets + tools or a documented tools install + config.example + unit + doctor) AND the desktop shell built with `extraResources` carrying that same layout so the AppImage starts its own host with an absolute data_dir in the user's data folder; one DEPLOY document; a release check that unpacks the tarball into an empty folder, runs `doctor`, starts the host and reaches /health.
