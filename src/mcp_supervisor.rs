//! MCP tool-server process supervisor (2026-10-18).
//!
//! `src/mcp.rs`'s registry has survived restarts since 2026-09-28, but
//! registration was never the same thing as a running process — confirmed
//! live this session: 134 tools registered in `zsei_data/mcp_tool_registry.json`,
//! zero of their backing Node.js processes actually listening. Nothing
//! ever started them, and nothing restarted one that died.
//!
//! This module is the other half, built operator-gated rather than
//! guessed: `McpTool::auto_start` is a real, persisted, per-tool opt-in
//! the operator sets explicitly (via the UI this backend exposes an API
//! for — see the new `/mcp/tools/:name/autostart` route in
//! `src/grpc/mod.rs`), default `false` for every tool. A tool with
//! `auto_start == true` is only actually started once every REAL
//! requirement it has is honestly met:
//! - `device_requirement`: confirmed this session that only `android-mcp`
//!   needs one (real `adb`-attached device) — nothing else in the fleet
//!   does, checked deliberately, not assumed.
//! - `credential_requirement`: confirmed only `gcal-mcp`/`zoom-mcp` need
//!   one (OAuth client id/secret + an exchanged token file) — everything
//!   else is either credential-free by design, or (terminal-mcp,
//!   android-mcp's shell access) gated by OS-level permissions that are
//!   the tool's own runtime concern, not a reason to withhold starting
//!   the process itself.
//!
//! Every other registered MCP tool-server (chemistry/dna/geospatial/
//! proteomics/web/security/re-mcp/terminal/visual/mesh/cerebrix/
//! connectome/threed/code/git-mcp, plus the 67-capability `bridges`
//! fleet) has neither requirement and starts as soon as the operator
//! flips `auto_start` on.
//!
//! - `requires_p2p_enabled` (2026-10-21): a third requirement kind, for
//!   `p2p-bridge-mcp` only — the operator's own tool for turning the
//!   manual SSH-tunnel-then-connect-peer sequence this session ran by
//!   hand into one MCP call. Gated on `NetworkConfig::enable_p2p` (the
//!   real top-level config the host already boots with) rather than
//!   guessed from the tool's own name — a bridge tool for a disabled
//!   transport has nothing real to do.
//!
//! Process identity is the real `(transport, endpoint)` pair, not the
//! registered tool `name` — one Node process backs many registered
//! capability names (`bridges` alone backs 67 on one port). The port
//! parsed out of `endpoint` is the actual supervision key.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Child;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::Duration;

use crate::mcp::{McpRegistry, McpTransport};

/// Real, confirmed-by-reading-the-source facts about each known MCP
/// tool-server process, keyed by the port it actually registers under
/// (not its coded default — confirmed this session those currently
/// match for all 19, but the registry's real endpoint is the source of
/// truth if they ever diverge).
#[derive(Debug, Clone, Copy)]
pub struct McpProcessFacts {
    /// Directory under `tools/`.
    pub dir: &'static str,
    /// Entry file to run, relative to that directory.
    pub entry: &'static str,
    /// Env var that controls its listen port.
    pub port_env: &'static str,
    pub device_requirement: Option<&'static str>,
    pub credential_requirement: Option<&'static str>,
    /// Third requirement kind (2026-10-21, p2p-bridge-mcp): only start if
    /// `NetworkConfig::enable_p2p` is true. A bridge/connect tool for a
    /// disabled transport has nothing real to do — same "only start once
    /// every real requirement is honestly met" doctrine as the other two.
    pub requires_p2p_enabled: bool,
}

const fn facts(
    dir: &'static str,
    entry: &'static str,
    port_env: &'static str,
) -> McpProcessFacts {
    McpProcessFacts {
        dir, entry, port_env,
        device_requirement: None,
        credential_requirement: None,
        requires_p2p_enabled: false,
    }
}

/// Port → process facts. Confirmed live against the real running host's
/// `target/release/zsei_data/mcp_tool_registry.json` (19 distinct
/// endpoints, 134 capability entries) cross-checked against each tool's
/// own `server.mjs`'s real `OZONE_*_PORT ?? <default>` line — not
/// guessed from directory names.
pub fn facts_for_port(port: u16) -> Option<McpProcessFacts> {
    match port {
        // BRIDGES INCORPORATION (2026-11-12): the engine bridge (pipelines 200-203 /execute + the 67 engine tools on /call) is vendored at
        // tools/engine-bridge. The previous entry (tools/bridges `dist/local.js`) was the standalone PROVIDER CONSOLE: it squatted :3210 (via
        // LOCAL_CONTROL_PORT) and answered neither /call nor /execute, so a supervised host had no working engine route. Model calls
        // (vendor APIs, CLI agents) belong to the host's own provider layer, not to a second console.
        3210 => Some(facts("engine-bridge", "dist/index.js", "OZONE_BRIDGE_PORT")),
        3215 => Some(facts("terminal-mcp", "server.mjs", "OZONE_TERMINAL_PORT")),
        3220 => Some(facts("visual-mcp", "server.mjs", "OZONE_VISUAL_PORT")),
        3225 => Some(facts("web-mcp", "server.mjs", "OZONE_WEB_PORT")),
        3230 => Some(facts("code-mcp", "server.mjs", "OZONE_CODE_PORT")),
        3235 => Some(facts("git-mcp", "server.mjs", "OZONE_GIT_PORT")),
        3240 => Some(facts("security-mcp", "server.mjs", "OZONE_SECURITY_PORT")),
        3241 => Some(McpProcessFacts {
            dir: "gcal-mcp",
            entry: "server.mjs",
            port_env: "OZONE_GCAL_PORT",
            device_requirement: None,
            credential_requirement: Some("google_oauth"),
            requires_p2p_enabled: false,
        }),
        3245 => Some(facts("cerebrix-mcp", "server.mjs", "OZONE_CEREBRIX_PORT")),
        3250 => Some(facts("threed-mcp", "server.mjs", "OZONE_THREED_PORT")),
        3255 => Some(facts("connectome-mcp", "server.mjs", "OZONE_CONNECTOME_PORT")),
        3260 => Some(facts("re-mcp", "server.mjs", "OZONE_RE_PORT")),
        3265 => Some(McpProcessFacts {
            dir: "zoom-mcp",
            entry: "server.mjs",
            port_env: "OZONE_ZOOM_PORT",
            device_requirement: None,
            credential_requirement: Some("zoom_oauth"),
            requires_p2p_enabled: false,
        }),
        3271 => Some(facts("dna-mcp", "server.mjs", "OZONE_DNA_PORT")),
        3272 => Some(facts("chemistry-mcp", "server.mjs", "OZONE_CHEM_PORT")),
        3273 => Some(facts("proteomics-mcp", "server.mjs", "OZONE_PROTEOMICS_PORT")),
        3274 => Some(facts("geospatial-mcp", "server.mjs", "OZONE_GEOSPATIAL_PORT")),
        3276 => Some(facts("mesh-mcp", "server.mjs", "OZONE_MESH_PORT")),
        3277 => Some(McpProcessFacts {
            dir: "android-mcp",
            entry: "server.mjs",
            port_env: "OZONE_ANDROID_PORT",
            device_requirement: Some("android"),
            credential_requirement: None,
            requires_p2p_enabled: false,
        }),
        3278 => Some(McpProcessFacts {
            dir: "p2p-bridge-mcp",
            entry: "server.mjs",
            port_env: "OZONE_P2P_BRIDGE_PORT",
            device_requirement: None,
            credential_requirement: None,
            requires_p2p_enabled: true,
        }),
        // code-graph-mcp (server.mjs default port 3279, env OZONE_CODE_GRAPH_PORT).
        // Known to the supervisor so on-demand start works; auto_start stays
        // a per-tool operator opt-in (default false) like every other tool.
        3279 => Some(facts("code-graph-mcp", "server.mjs", "OZONE_CODE_GRAPH_PORT")),
        3280 => Some(facts("browser-mcp", "server.mjs", "OZONE_BROWSER_PORT")),
        // 2026-12-30: renamed tools/browser-farm-mcp -> tools/farm-mcp (it commands any farm environment through the Command Center, not only Browser-Farm). `tools/farm-mcp/` must
        // exist wherever this binary runs; tools/browser-farm-mcp/server.mjs stays as a one-line forward for a host that still names the old directory.
        3281 => Some(facts("farm-mcp", "server.mjs", "OZONE_FARM_PORT")),
        // document-mcp (2026-11-02): PDF/Office text extraction tool the text modality calls onto.
        3282 => Some(facts("document-mcp", "server.mjs", "OZONE_DOCUMENT_PORT")),
        // ears-mcp (2026-11-17): sound identification as a TOOL stacked on the audio modality (per-device settings, consent-gated listening, optional background mode).
        3283 => Some(facts("ears-mcp", "server.mjs", "OZONE_EARS_PORT")),
        // roblox-mcp (2026-11-18): Roblox PLAYER (Cordial) + STUDIO (Vinegar) lifecycle on this device; launch is gated by a per-device setting.
        3284 => Some(facts("roblox-mcp", "server.mjs", "OZONE_ROBLOX_PORT")),
        // ee-mcp / cad-mcp (2026-11-18): KiCad (ERC/DRC + PCB study) and FreeCAD (CAD study) as read-only tools on local project files.
        3285 => Some(facts("ee-mcp", "server.mjs", "OZONE_EE_PORT")),
        3286 => Some(facts("cad-mcp", "server.mjs", "OZONE_CAD_PORT")),
        // affinity-runner (2026-11-18): runs the modality->tool affinity table's tools on a file through /mcp/call; optional folder scan, OFF by default.
        3287 => Some(facts("affinity-runner", "server.mjs", "OZONE_AFFINITY_PORT")),
        // craft-mcp (2026-11-18, craft-research fork): known-answer craft studies for video, geospatial, dna/proteomics/chemistry, kinematics, control, network, thermal, radar, sonar, IMU, EEG, haptic, depth, hyperspectral, antenna, tolerance stack-up.
        3288 => Some(facts("craft-mcp", "server.mjs", "OZONE_CRAFT_PORT")),
        // graph-mcp (2026-11-18, graph fork): per-modality graph extractors (nodes + typed relationships from raw files) and auto-run tools (scene detect, mesh check, geo, protein, chem, cinema, vfx).
        3289 => Some(facts("graph-mcp", "server.mjs", "OZONE_GRAPH_PORT")),
        _ => None,
    }
}

/// Parse the port out of an `http://host:port/path` endpoint. `None` for
/// non-HTTP endpoints (stdio tools have no port at all).
pub fn extract_port(endpoint: &str) -> Option<u16> {
    let after_scheme = endpoint.split("://").nth(1)?;
    let host_port = after_scheme.split('/').next()?;
    host_port.rsplit(':').next()?.parse().ok()
}

/// PROVIDER identity of a registered endpoint (2026-11-04, operator doctrine: "work with providers" — a PROVIDER is the MCP
/// server process behind one or more tool names, the unit you install, trust, start/stop and share). The id is the
/// `tools/<dir>` name from the port table (`threed-mcp`, `mesh-mcp`, `bridges`, …); an endpoint with no table entry gets
/// `endpoint-<port>` (or the raw endpoint for stdio/unparseable) so it is still addressable, never silently dropped.
pub fn provider_for_endpoint(endpoint: &str) -> String {
    match extract_port(endpoint) {
        Some(port) => facts_for_port(port)
            // The vendored engine bridge keeps the provider id `bridges` (stored methodology/blueprint bindings and registry rows name it).
            .map(|f| if f.dir == "engine-bridge" { "bridges".to_string() } else { f.dir.to_string() })
            .unwrap_or_else(|| format!("endpoint-{port}")),
        None => endpoint.to_string(),
    }
}

/// Where the fleet's source lives. Resolution order (first that exists):
/// 1. `OZONE_TOOLS_DIR` (explicit operator override, honored as-is),
/// 2. `<exe dir>/../../tools` (the dev layout: binary in `target/release/`),
/// 3. `<cwd>/tools` (repo root),
/// 4. `/opt/ozone-tools` (the EU/server layout),
/// 5. the historical cwd-relative `../../tools` (the real host used to run
///    with cwd `target/release/`) — kept as the last-resort fallback so
///    nothing that worked before stops working.
/// The resolved path is logged once per process.
pub fn tools_dir() -> PathBuf {
    static RESOLVED: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    RESOLVED
        .get_or_init(|| {
            if let Ok(p) = std::env::var("OZONE_TOOLS_DIR") {
                let p = PathBuf::from(p);
                tracing::info!("mcp-supervisor: tools dir = {} (OZONE_TOOLS_DIR)", p.display());
                return p;
            }
            let mut candidates: Vec<PathBuf> = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("../../tools"));
                }
            }
            if let Ok(cwd) = std::env::current_dir() {
                candidates.push(cwd.join("tools"));
            }
            candidates.push(PathBuf::from("/opt/ozone-tools"));
            for c in candidates {
                if c.is_dir() {
                    tracing::info!("mcp-supervisor: tools dir = {}", c.display());
                    return c;
                }
            }
            let fallback = PathBuf::from("../../tools");
            tracing::warn!(
                "mcp-supervisor: no tools dir found via OZONE_TOOLS_DIR / exe-relative / cwd/tools / /opt/ozone-tools — falling back to {}",
                fallback.display()
            );
            fallback
        })
        .clone()
}

/// Whether something is already accepting connections on `127.0.0.1:port`
/// (~300ms budget). Used so a tool managed outside this host (systemd on
/// the EU box) is recognized as running instead of being re-spawned.
pub async fn port_is_listening(port: u16) -> bool {
    matches!(
        tokio::time::timeout(
            Duration::from_millis(300),
            tokio::net::TcpStream::connect(("127.0.0.1", port)),
        )
        .await,
        Ok(Ok(_))
    )
}

/// Last up-to-`n` lines of a log file, best-effort (empty string on error).
fn tail_lines(path: &std::path::Path, n: usize) -> String {
    match std::fs::read_to_string(path) {
        Ok(s) => {
            let lines: Vec<&str> = s.lines().collect();
            let start = lines.len().saturating_sub(n);
            lines[start..].join("\n")
        }
        Err(_) => String::new(),
    }
}

fn adb_binary() -> String {
    if let Ok(p) = std::env::var("OZONE_ADB") {
        return p;
    }
    if let Ok(home) = std::env::var("ANDROID_HOME") {
        let p = std::path::Path::new(&home).join("platform-tools").join("adb");
        if p.exists() {
            return p.to_string_lossy().into_owned();
        }
    }
    "adb".to_string()
}

/// Real device-presence check — mirrors `android-mcp/server.mjs`'s own
/// `adb`-resolution + `adb devices` convention exactly, rather than
/// re-deriving a separate notion of "device paired." Note deliberately
/// NOT reusing `src/pairing.rs`'s `DeviceType`/`registered_devices` —
/// that tracks phones paired for multi-device UI session auth, a
/// different concept from "a USB-attached Android device `adb` can see
/// right now."
pub fn device_available(requirement: &str) -> bool {
    match requirement {
        "android" => {
            let bin = adb_binary();
            let adb_sees = match std::process::Command::new(&bin).arg("devices").output() {
                Ok(out) if out.status.success() => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    text.lines()
                        .skip(1)
                        .any(|line| line.split_whitespace().nth(1) == Some("device"))
                }
                _ => false,
            };
            // OTG mode (2026-11-24): a phone with USB debugging OFF is invisible to adb but is still a USB device `scrcpy --otg` can drive — so a phone-like USB device also satisfies the requirement
            adb_sees || usb_phone_present()
        }
        _ => false,
    }
}

/// A USB device that looks like a phone/Android accessory (Linux sysfs): Android Open Accessory ids (18d1:2d00-2d05) or a manufacturer/product string naming a phone brand or MTP/PTP. Hubs are skipped.
fn usb_phone_present() -> bool {
    let Ok(rd) = std::fs::read_dir("/sys/bus/usb/devices") else { return false };
    for e in rd.flatten() {
        let base = e.path();
        let get = |f: &str| std::fs::read_to_string(base.join(f)).ok().map(|t| t.trim().to_string());
        let (Some(vid), Some(pid)) = (get("idVendor"), get("idProduct")) else { continue };
        if get("bDeviceClass").as_deref() == Some("09") { continue; }
        if vid == "18d1" && matches!(pid.as_str(), "2d00" | "2d01" | "2d02" | "2d03" | "2d04" | "2d05") { return true; }
        let text = format!("{} {}", get("manufacturer").unwrap_or_default(), get("product").unwrap_or_default()).to_lowercase();
        if ["android", "phone", "infinix", "tecno", "itel", "transsion", "samsung", "xiaomi", "oppo", "vivo", "realme", "motorola", "google", "huawei", "oneplus", "nokia", "mediatek", "mtp", "ptp"].iter().any(|k| text.contains(k)) { return true; }
    }
    false
}

/// Real credential-presence check — both the OAuth client id/secret env
/// vars AND an actually-exchanged token file, matching each tool's own
/// documented requirement exactly (confirmed by reading `gcal-mcp`/
/// `zoom-mcp`'s own header comments this session).
pub fn credential_available(requirement: &str) -> bool {
    match requirement {
        "google_oauth" => {
            std::env::var("OZONE_GCAL_CLIENT_ID").is_ok()
                && std::env::var("OZONE_GCAL_CLIENT_SECRET").is_ok()
                && tools_dir().join("gcal-mcp").join("tokens.json").exists()
        }
        "zoom_oauth" => {
            std::env::var("OZONE_ZOOM_CLIENT_ID").is_ok()
                && std::env::var("OZONE_ZOOM_CLIENT_SECRET").is_ok()
                && tools_dir().join("zoom-mcp").join("tokens.json").exists()
        }
        _ => false,
    }
}

/// Real device/credential requirement lookups keyed by a registered
/// tool NAME (resolves name → endpoint → port → facts) — the shape the
/// UI needs per capability row.
pub async fn device_requirement_for(registry: &McpRegistry, tool_name: &str) -> Option<&'static str> {
    let tool = registry.get(tool_name).await?;
    let port = extract_port(&tool.endpoint)?;
    facts_for_port(port)?.device_requirement
}

pub async fn credential_requirement_for(registry: &McpRegistry, tool_name: &str) -> Option<&'static str> {
    let tool = registry.get(tool_name).await?;
    let port = extract_port(&tool.endpoint)?;
    facts_for_port(port)?.credential_requirement
}

/// Tracks the real child processes this host has started, keyed by
/// port. `start_port`/`stop_port` are real process control, not a
/// simulation — kept deliberately small (no retry backoff, no log
/// rotation) since the crash-supervision loop below already provides
/// the one real resilience property that matters (a dead tool comes
/// back within one tick).
pub struct McpProcessSupervisor {
    children: Mutex<HashMap<u16, Child>>,
}

impl McpProcessSupervisor {
    pub fn new() -> Self {
        Self { children: Mutex::new(HashMap::new()) }
    }

    /// Start the process backing `port` if it isn't already tracked as
    /// alive. `Ok(true)` = just started, `Ok(false)` = already running,
    /// `Err` = no known facts for this port, or the real spawn failed
    /// (missing `node`, missing script, port in use — all surfaced
    /// honestly, never swallowed).
    pub async fn start_port(&self, port: u16, zsei_data_dir: &str) -> Result<bool, String> {
        let facts = facts_for_port(port).ok_or_else(|| format!("no known process facts for port {port}"))?;
        let log_path = {
            let mut children = self.children.lock().await;
            if let Some(child) = children.get_mut(&port) {
                if matches!(child.try_wait(), Ok(None)) {
                    return Ok(false);
                }
            }
            // Something else already owns the port (e.g. the EU box runs
            // security-mcp under systemd): not ours to start, and spawning
            // a duplicate would only die on EADDRINUSE. Not an error.
            if port_is_listening(port).await {
                tracing::debug!(
                    "mcp-supervisor: {} (port {port}) already listening — externally managed, not spawning",
                    facts.dir
                );
                return Ok(false);
            }
            let script = tools_dir().join(facts.dir).join(facts.entry);
            if !script.exists() {
                return Err(format!("entry script not found: {}", script.display()));
            }
            // stdout+stderr go to <data_dir>/logs/mcp-<dir>.log (append) so a
            // spawn-and-die failure (port in use, missing dependency, syntax
            // error) is visible instead of vanishing into /dev/null. Falls
            // back to null only if the log file genuinely cannot be opened.
            let logs_dir = std::path::Path::new(zsei_data_dir).join("logs");
            let _ = std::fs::create_dir_all(&logs_dir);
            let log_path = logs_dir.join(format!("mcp-{}.log", facts.dir));
            let (out_stdio, err_stdio, logged) = match std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
            {
                Ok(f) => match f.try_clone() {
                    Ok(f2) => (
                        std::process::Stdio::from(f),
                        std::process::Stdio::from(f2),
                        true,
                    ),
                    Err(_) => (std::process::Stdio::from(f), std::process::Stdio::null(), true),
                },
                Err(e) => {
                    tracing::warn!(
                        "mcp-supervisor: cannot open log file {} ({e}) — {} output will be discarded",
                        log_path.display(),
                        facts.dir
                    );
                    (std::process::Stdio::null(), std::process::Stdio::null(), false)
                }
            };
            let child = std::process::Command::new("node")
                .arg(&script)
                .env(facts.port_env, port.to_string())
                .env("OZONE_ZSEI_DATA_DIR", zsei_data_dir)
                // Tells a tool server it runs under the supervisor (stdin is /dev/null): the engine bridge then skips its stdio MCP surface.
                .env("OZONE_SUPERVISED", "1")
                // The loopback guard (tools/shared/guard.mjs) verifies the host's
                // x-oz-internal header against this token. Absent token => the guard
                // searches the data dir files itself.
                .envs(crate::grpc::internal_token().map(|t| ("OZONE_INTERNAL_TOKEN", t)))
                .stdin(std::process::Stdio::null())
                .stdout(out_stdio)
                .stderr(err_stdio)
                .spawn()
                .map_err(|e| format!("spawn failed: {e}"))?;
            if logged {
                tracing::info!(
                    "mcp-supervisor: spawned {} on port {port}; output → {}",
                    facts.dir,
                    log_path.display()
                );
            }
            children.insert(port, child);
            if logged { Some(log_path) } else { None }
        };

        // Give it a moment, then say so loudly if it already died — the
        // previous behavior reported "started" over a process that exited
        // within milliseconds.
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let mut children = self.children.lock().await;
        if let Some(child) = children.get_mut(&port) {
            if let Ok(Some(status)) = child.try_wait() {
                let tail = log_path
                    .as_ref()
                    .map(|p| tail_lines(p, 8))
                    .unwrap_or_default();
                tracing::warn!(
                    "mcp-supervisor: {} (port {port}) exited immediately with {status}; last log lines:\n{tail}",
                    facts.dir
                );
            }
        }
        Ok(true)
    }

    /// Whether `port` is served by a process this host did NOT spawn (a
    /// systemd unit, a manual start). Additive helper for callers that want
    /// to distinguish "ours" from "someone else's" — `is_running` already
    /// reports true for both.
    pub async fn is_externally_managed(&self, port: u16) -> bool {
        let owned = {
            let mut children = self.children.lock().await;
            match children.get_mut(&port) {
                Some(child) => matches!(child.try_wait(), Ok(None)),
                None => false,
            }
        };
        !owned && port_is_listening(port).await
    }

    /// Kill and stop tracking the process on `port`, if any. `true` if a
    /// tracked child was actually killed.
    pub async fn stop_port(&self, port: u16) -> bool {
        let mut children = self.children.lock().await;
        if let Some(mut child) = children.remove(&port) {
            let _ = child.kill();
            true
        } else {
            false
        }
    }

    /// Whether the tool on `port` is up: a tracked still-alive child OR
    /// anything else listening on the port (e.g. a systemd-managed unit).
    /// Previously this checked only the children map, so an externally
    /// managed tool looked permanently down and was re-spawned every sweep.
    pub async fn is_running(&self, port: u16) -> bool {
        let owned = {
            let mut children = self.children.lock().await;
            match children.get_mut(&port) {
                Some(child) => matches!(child.try_wait(), Ok(None)),
                None => false,
            }
        };
        owned || port_is_listening(port).await
    }
}

impl Default for McpProcessSupervisor {
    fn default() -> Self {
        Self::new()
    }
}

/// Boot-time autostart pass + ongoing crash supervision. Same
/// `tokio::spawn` + `interval.tick()`-first convention as
/// `file_beacon::spawn` — the first tick fires immediately (the real
/// boot-time pass), every tick after that (every 30s) is the crash
/// check. Only ever starts a process when every real requirement it has
/// is honestly met; every skip is logged with its real reason, never
/// silent.
pub fn spawn_autostart_supervisor(
    registry: Arc<McpRegistry>,
    zsei_data_dir: String,
    enable_p2p: bool,
) -> Arc<McpProcessSupervisor> {
    let supervisor = Arc::new(McpProcessSupervisor::new());
    let sup = supervisor.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            let groups = registry.auto_start_groups().await;
            for (transport, endpoint, names) in &groups {
                if *transport != McpTransport::Http {
                    // stdio tools are agent-owned processes (e.g. this
                    // session's own ozone-shared-context) — not something
                    // the host spawns.
                    continue;
                }
                let Some(port) = extract_port(endpoint) else { continue };
                let Some(facts) = facts_for_port(port) else {
                    tracing::warn!(
                        "mcp-supervisor: auto_start set for {:?} (port {port}) but no known process facts — skipping",
                        names
                    );
                    continue;
                };
                if let Some(req) = facts.device_requirement {
                    if !device_available(req) {
                        tracing::info!(
                            "mcp-supervisor: skipping {} (port {port}) — device requirement '{req}' not met",
                            facts.dir
                        );
                        continue;
                    }
                }
                if let Some(req) = facts.credential_requirement {
                    if !credential_available(req) {
                        tracing::info!(
                            "mcp-supervisor: skipping {} (port {port}) — credential requirement '{req}' not met",
                            facts.dir
                        );
                        continue;
                    }
                }
                if facts.requires_p2p_enabled && !enable_p2p {
                    tracing::info!(
                        "mcp-supervisor: skipping {} (port {port}) — requires enable_p2p=true, P2P is disabled",
                        facts.dir
                    );
                    continue;
                }
                if !sup.is_running(port).await {
                    match sup.start_port(port, &zsei_data_dir).await {
                        Ok(true) => tracing::info!("mcp-supervisor: started {} on port {port}", facts.dir),
                        Ok(false) => {}
                        Err(e) => tracing::warn!(
                            "mcp-supervisor: failed to start {} on port {port}: {e}",
                            facts.dir
                        ),
                    }
                }
            }
        }
    });
    supervisor
}


// ── ON-CALL START (2026-11-30, operator design: "auto start on startup only [the per-tool flag] … autorun on call, which all have — no need
// to define for each"). Moved here from the /mcp/call route (2026-10-21 on-demand start) so EVERY caller gets it: the route AND
// mcp::call_global (the security sensor tick, loops), which had none (found live: security-mcp never started, findings 40123/40186/40196).
// No longer gated on the boot flag `auto_start`; the real requirement gates (device / credential / p2p) are unchanged, and the
// jurisdiction gate runs before every call. A start that fails is logged and the call then fails honestly ("tool unreachable").
static ON_CALL: std::sync::OnceLock<(std::sync::Arc<McpProcessSupervisor>, String, bool)> = std::sync::OnceLock::new();

pub fn install_on_call_start(sup: std::sync::Arc<McpProcessSupervisor>, data_dir: String, enable_p2p: bool) {
    let _ = ON_CALL.set((sup, data_dir, enable_p2p));
}

/// Start the process behind a tool's endpoint if it is not running (requirements honoured), then wait briefly for it to answer.
pub async fn ensure_started_on_call(endpoint: &str) {
    let Some((sup, data_dir, enable_p2p)) = ON_CALL.get() else { return };
    let Some(port) = extract_port(endpoint) else { return };
    if sup.is_running(port).await {
        return;
    }
    let Some(facts) = facts_for_port(port) else { return };
    let mut requirement_met = true;
    if let Some(req) = facts.device_requirement {
        requirement_met &= device_available(req);
    }
    if let Some(req) = facts.credential_requirement {
        requirement_met &= credential_available(req);
    }
    if facts.requires_p2p_enabled {
        requirement_met &= *enable_p2p;
    }
    if !requirement_met {
        tracing::info!("on-demand start of {} (port {port}) skipped — a real requirement isn't met", facts.dir);
        return;
    }
    match sup.start_port(port, data_dir).await {
        Ok(_) => {
            // Brief best-effort readiness wait — Node start is fast but not instant. Not every tool implements GET /status; a timeout here
            // just falls through to the real call, which fails honestly if the process genuinely isn't up yet.
            let status_url = endpoint.replace("/call", "/status");
            for _ in 0..25 {
                if reqwest::Client::new().get(&status_url).timeout(std::time::Duration::from_millis(300)).send().await.is_ok() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }
        Err(e) => tracing::warn!("on-demand start of {} (port {port}) failed: {e}", facts.dir),
    }
}
