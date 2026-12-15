# Deploying Ozone Studio on an Ubuntu VPS

This ships the host (HTTP API + orchestrator + CLI) as a single binary.
Everything — routes, MCP supervisor, security MCP, CLI — is the same binary
you run locally; `serve` is just the headless mode.

> 2026-12-15: the release layout, the absolute data folder, `scripts/release-check.sh`, the desktop app's role, joining the network (bootstrap peers) and the
> optional components are described in docs/DEPLOY_WITH_OZONE_GUIDE.md sections 1b-1d. The short version: one tarball = host + pipelines/ + assets/ + tools/ (tracked
> sources) + config.example.toml; write an ABSOLUTE `data_dir`; run `ozone-studio doctor`; the AppImage / .deb are the same host with a window, not another deployment.

## 1. Transfer and unpack

```bash
scp ozone-studio-<ver>-linux-x64.tar.gz user@your-vps:/tmp/
ssh user@your-vps
sudo mkdir -p /opt/ozone-studio
sudo tar -xzf /tmp/ozone-studio-<ver>-linux-x64.tar.gz -C /opt/ozone-studio --strip-components=1
cd /opt/ozone-studio
```

## 2. Config

```bash
sudo -u ozone cp config.example.toml config.toml   # or craft your own
```

Key settings for a VPS:
- `[grpc] address = "127.0.0.1"` (default, secure) — expose via SSH tunnel
  (`ssh -L 50051:127.0.0.1:50051 user@vps`) or a reverse proxy. Only set
  `address = "0.0.0.0"` if you have firewall rules guarding it.
- `[general] data_dir` — where graphs/registries/history live. Keep it on a
  volume with real headroom (it grows). Use an ABSOLUTE path (e.g. `/var/lib/ozone-studio/zsei_data`):
  a relative one resolves against the folder the host is started from (two folders = two stores).
- `[network] bootstrap_peers` — the initial hosts a new install dials once at start (libp2p multiaddrs with peer id);
  pairing stays yours. See the guide, section 1c.

## 3. Run as a service

```bash
sudo useradd -r -s /usr/sbin/nologin ozone
sudo chown -R ozone:ozone /opt/ozone-studio
sudo cp ozone-studio.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now ozone-studio
systemctl status ozone-studio
```

## 4. CLI

The same binary is the operator CLI (works locally or over SSH on the VPS):

```bash
./ozone-studio version
./ozone-studio doctor                 # real environment checks
./ozone-studio serve --host 0.0.0.0   # expose (only with firewall rules)
./ozone-studio mcp list               # from the VPS: all registered tools + running state
./ozone-studio mcp autostart sec_firewall_status on   # e.g. the security monitor
./ozone-studio mcp start <tool>       # on-demand start (hook-based model)
```

## 5. Security MCP on the VPS

The security monitor (read-only: firewall status, listening ports, process
top, network connections) is the one tool with auto-start enabled by ruling.
On the VPS:

```bash
./ozone-studio mcp list               # sec_* tools should show auto=True after config
```

If it shows `auto=False` (fresh registry), flip it once:

```bash
./ozone-studio mcp autostart sec_firewall_status on
```

The supervisor then starts it and revives it if it ever dies.

## 6. Firewall baseline

```bash
sudo apt install -y ufw
sudo ufw allow OpenSSH
sudo ufw enable
# Only open 50051 if you bound to 0.0.0.0 deliberately:
# sudo ufw allow from <your-ip> to any port 50051 proto tcp
```

## 7. Pipelines (optional)

The tarball ships the host only. If the VPS should run the modality
pipeline fleet, also copy `target/pipelines/release/` to
`/opt/ozone-studio/pipelines/` and re-run `./ozone-studio doctor` — it
reports how many pipeline binaries it can see.

## Local production install (this machine)

One path for production, the same as the server: **`/opt/ozone-studio`** (binary, `assets/`, `pipelines/`, `zsei_data/`, `config.toml`).

```bash
tools/build_guarded.sh . build --release        # the host
scripts/build-pipelines.sh                       # the pipelines
sudo deploy/install-local-production.sh <base data folder> <config.toml>
cd /opt/ozone-studio && ./ozone-studio
```

It copies; the source folders are not changed. Records of another store are **never** brought in by copying files: every store numbers its
own containers, so the same id is a different record. Bring methodologies over through the peer marketplace (offer, your download decision,
re-hashed and imported through the normal create path, nothing overwritten); identity is name + body hash (`tools/sync/store_diff.py`).
