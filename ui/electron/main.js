/**
 * Ozone Studio - Electron Main Process v0.4.0
 *
 * BEHAVIOR:
 * 1. Check if backend is running
 * 2. If not, show countdown (5 seconds) then try to launch backend ONCE
 * 3. Continue checking for connection - UI stays on loading screen until connected
 * 4. Once connected, check if first launch and show setup wizard if needed
 *
 * IMPORTANT: UI navigation does NOT create tasks. Only PromptPipeline creates tasks.
 */

const { app, BrowserWindow, ipcMain, dialog } = require("electron");
const path = require("path");
const http = require("http");
const { spawn, execFile } = require("child_process");
const fs = require("fs");
const util = require("util");
const execFileAsync = util.promisify(execFile);

const log = require("electron-log");
log.transports.file.level = "info";
log.transports.file.resolvePath = () =>
  path.join(app.getPath("userData"), "ozone-studio.log");
log.info("Ozone Studio starting - logging enabled");

let mainWindow = null;
let isBackendConnected = false;
let backendProcess = null;
let hasAttemptedAutoLaunch = false;

// Configuration
const BACKEND_HOST = "127.0.0.1";
const BACKEND_PORT = 50051;
const DEV_SERVER = "http://localhost:5173";
const AUTO_LAUNCH_DELAY_SECONDS = 5;

// ============================================================================
// Whole-app resource monitoring (UI + Rust backend, not just this Electron
// process). The backend is very often launched manually in a separate
// terminal (this whole dev workflow does that constantly) rather than via
// tryLaunchBackend()'s spawn(), so backendProcess.pid is frequently null —
// resolve the real PID by who's actually listening on BACKEND_PORT instead
// of assuming we started it.
// ============================================================================
const CLK_TCK = 100; // Linux default (getconf CLK_TCK) — clock ticks/sec for /proc/[pid]/stat
let lastBackendCpuSample = null; // { pid, totalTicks, atMs }

async function findBackendPid() {
  if (backendProcess && !backendProcess.killed && backendProcess.pid) {
    return backendProcess.pid;
  }
  try {
    // ss -ltnp output line: LISTEN 0 4096 127.0.0.1:50051 ... users:(("ozone-studio",pid=1234,fd=11))
    const { stdout } = await execFileAsync("ss", ["-ltnp"]);
    const line = stdout
      .split("\n")
      .find((l) => l.includes(`:${BACKEND_PORT} `) || l.includes(`:${BACKEND_PORT}\t`));
    const match = line && line.match(/pid=(\d+)/);
    return match ? parseInt(match[1], 10) : null;
  } catch {
    return null; // ss unavailable or no permission — caller treats as "unknown"
  }
}

/** Real RSS memory (MB) + CPU% (delta-sampled across polls) for a PID, Linux /proc. */
function readProcStats(pid) {
  try {
    const statusRaw = fs.readFileSync(`/proc/${pid}/status`, "utf8");
    const rssMatch = statusRaw.match(/VmRSS:\s+(\d+)\s+kB/);
    const rssMb = rssMatch ? Math.round(parseInt(rssMatch[1], 10) / 1024) : null;

    const statRaw = fs.readFileSync(`/proc/${pid}/stat`, "utf8");
    // Fields after the (possibly space-containing) comm in parens; utime=14th, stime=15th (1-indexed).
    const afterComm = statRaw.slice(statRaw.lastIndexOf(")") + 2).split(" ");
    const utime = parseInt(afterComm[11], 10) || 0;
    const stime = parseInt(afterComm[12], 10) || 0;
    const totalTicks = utime + stime;
    const nowMs = Date.now();

    let cpuPercent = null;
    if (lastBackendCpuSample && lastBackendCpuSample.pid === pid) {
      const tickDelta = totalTicks - lastBackendCpuSample.totalTicks;
      const secDelta = (nowMs - lastBackendCpuSample.atMs) / 1000;
      if (secDelta > 0) {
        cpuPercent = Math.max(0, (tickDelta / CLK_TCK / secDelta) * 100);
      }
    }
    lastBackendCpuSample = { pid, totalTicks, atMs: nowMs };

    return { memoryMb: rssMb, cpuPercent };
  } catch {
    return { memoryMb: null, cpuPercent: null }; // process gone, or /proc unavailable (non-Linux)
  }
}

async function getBackendResourceUsage() {
  const pid = await findBackendPid();
  if (!pid) return { pid: null, memoryMb: null, cpuPercent: null };
  return { pid, ...readProcStats(pid) };
}

/**
 * Check if the backend is running via HTTP health check
 */
function checkBackendConnection() {
  return new Promise((resolve) => {
    const req = http.request(
      {
        hostname: BACKEND_HOST,
        port: BACKEND_PORT,
        path: "/health",
        method: "GET",
        timeout: 2000,
      },
      (res) => {
        resolve(true);
      },
    );

    req.on("error", () => resolve(false));
    req.on("timeout", () => {
      req.destroy();
      resolve(false);
    });

    req.end();
  });
}

/**
 * Try to launch the backend process (once only, silently)
 */
function tryLaunchBackend() {
  if (hasAttemptedAutoLaunch) return false;
  hasAttemptedAutoLaunch = true;

  const isProduction = app.isPackaged;
  const backendPath = isProduction
    ? path.join(process.resourcesPath, "ozone-studio")
    : path.join(__dirname, "..", "..", "target", "release", "ozone-studio");

  console.log("Attempting to auto-launch backend:", backendPath);

  // Check if file exists
  if (!fs.existsSync(backendPath)) {
    console.log("Backend binary not found at:", backendPath);
    if (mainWindow) {
      mainWindow.webContents.send("backend-launch-status", {
        success: false,
        error: "Backend not found. Start manually: ./ozone-studio (a packaged app carries its own host in its resources; a missing one means a damaged install)",
        path: backendPath,
      });
    }
    return false;
  }

  // PACKAGED (2026-12-15): the host runs from the app's own resources (host binary, pipelines/, assets/, tools/ sit beside it: electron-builder extraResources),
  // and its config and data live in the user's data folder under ABSOLUTE paths. A relative data_dir would resolve against wherever the app happened to be
  // started from, which is how a second data store appeared. First run: config.example.toml is copied with data_dir pointing at <userData>/zsei_data (0600).
  let hostArgs = [];
  let hostCwd;
  let extraEnv = {};
  if (isProduction) {
    const home = app.getPath("userData");
    const dataDir = path.join(home, "zsei_data");
    const cfg = path.join(home, "config.toml");
    try {
      fs.mkdirSync(dataDir, { recursive: true });
      if (!fs.existsSync(cfg)) {
        const example = path.join(process.resourcesPath, "config.example.toml");
        const text = fs.readFileSync(example, "utf8").replace(/^data_dir\s*=.*$/m, "data_dir = " + JSON.stringify(dataDir));
        fs.writeFileSync(cfg, text, { mode: 0o600 });
      }
    } catch (e) {
      console.error("Could not prepare the data folder / config:", e.message);
    }
    hostArgs = ["serve", "--config", cfg, "--data-dir", dataDir];
    hostCwd = home;
    extraEnv = { OZONE_TOOLS_DIR: path.join(process.resourcesPath, "tools"), OZONE_ZSEI_DATA_DIR: dataDir };
  }

  try {
    backendProcess = spawn(backendPath, hostArgs, {
      detached: false,
      cwd: hostCwd,
      stdio: ["ignore", "pipe", "pipe"],
      env: {
        // O1 (2026-12-01): glibc arena fragmentation grew the host to 4.7 GB in 8 min; 2 arenas held it near 1.6-2.0 GB (register O1, experiment B).
        // A default only: an operator's own MALLOC_ARENA_MAX in the environment wins.
        MALLOC_ARENA_MAX: "2",
        ...process.env,
        OZONE_CONFIG: isProduction
          ? path.join(app.getPath("userData"), "config.toml")
          : path.join(
              __dirname,
              "..",
              "..",
              "target",
              "release",
              "config.toml",
            ),
        ...extraEnv,
      },
    });

    backendProcess.stdout.on("data", (data) => {
      console.log("[Backend]", data.toString().trim());
    });

    backendProcess.stderr.on("data", (data) => {
      console.error("[Backend Error]", data.toString().trim());
    });

    backendProcess.on("error", (err) => {
      console.error("Failed to start backend:", err.message);
      if (mainWindow) {
        mainWindow.webContents.send("backend-launch-status", {
          success: false,
          error: `Launch failed: ${err.message}`,
        });
      }
    });

    backendProcess.on("close", (code) => {
      console.log("Backend process exited with code:", code);
      backendProcess = null;
    });

    if (mainWindow) {
      mainWindow.webContents.send("backend-launch-status", {
        success: true,
        message: "Backend launched, awaiting connection...",
      });
    }

    return true;
  } catch (err) {
    console.error("Error spawning backend:", err.message);
    if (mainWindow) {
      mainWindow.webContents.send("backend-launch-status", {
        success: false,
        error: `Spawn error: ${err.message}`,
      });
    }
    return false;
  }
}

/**
 * Monitor backend connection with countdown and auto-launch
 */
let countdownStarted = false;
let countdownValue = AUTO_LAUNCH_DELAY_SECONDS;

async function monitorBackendConnection() {
  const wasConnected = isBackendConnected;
  isBackendConnected = await checkBackendConnection();

  // Connection state changed
  if (isBackendConnected !== wasConnected && mainWindow) {
    mainWindow.webContents.send("connection-change", {
      connected: isBackendConnected,
    });
    console.log(
      "Backend connection:",
      isBackendConnected ? "CONNECTED" : "DISCONNECTED",
    );

    if (isBackendConnected) {
      countdownStarted = false;
      countdownValue = AUTO_LAUNCH_DELAY_SECONDS;
    }

    // Push stats update when connected
    if (isBackendConnected && mainWindow) {
      try {
        const health = await backendRequest("GET", "/health");
        const configResult = await backendRequest("POST", "/config/get", {
          session_token: "",
        });
        const config = configResult.config || {};
        const backendUsage = await getBackendResourceUsage();

        mainWindow.webContents.send("stats-update", {
          backendConnected: true,
          // p2pEnabled/peerCount are now real: GET /health returns
          // p2p_enabled/peer_count straight from NetworkManager::get_status
          // (src/grpc/mod.rs `health()`). The contribution/ZSEI fields below
          // still have no backend source (no config.stats or endpoint exists
          // yet) — left at their 0 fallback as an honest placeholder for
          // that future collective-stats feature, not deleted.
          p2pEnabled: health.p2p_enabled ?? false,
          peerCount: health.peer_count ?? 0,
          totalContributions: config.stats?.total_contributions ?? 0,
          myContributions: config.stats?.my_contributions ?? 0,
          methodologiesShared: config.stats?.methodologies_shared ?? 0,
          blueprintsShared: config.stats?.blueprints_shared ?? 0,
          findingsShared: config.stats?.findings_shared ?? 0,
          zseiContainers: config.stats?.zsei_containers ?? 0,
          zseiDepth: config.stats?.zsei_depth ?? 0,
          consciousnessEnabled: config.consciousness?.enabled ?? false,
          consciousnessState: config.consciousness?.enabled
            ? "Active"
            : undefined,
          iLoopStatus: config.consciousness?.enabled ? "Running" : undefined,
          uptime: health.uptime_secs || 0,
          // UI (this Electron process) heap — separate from the backend,
          // labeled distinctly in StatusBar.
          memoryUsage:
            (process.memoryUsage().heapUsed / process.memoryUsage().heapTotal) *
            100,
          // Real Rust backend process usage (found by whoever's actually
          // listening on BACKEND_PORT, not just processes we spawned —
          // covers the very common case of the backend launched manually in
          // a separate terminal, not through this Electron app).
          backendMemoryMb: backendUsage.memoryMb,
          backendCpuPercent: backendUsage.cpuPercent,
          activeTaskCount: health.active_tasks || 0,
        });
      } catch (e) {
        // Stats push is best-effort
      }
    }
  }

  // Handle countdown and auto-launch when not connected
  if (!isBackendConnected) {
    if (!countdownStarted) {
      countdownStarted = true;
      countdownValue = AUTO_LAUNCH_DELAY_SECONDS;
    }

    // Send countdown to UI
    if (mainWindow) {
      mainWindow.webContents.send("connection-countdown", {
        secondsUntilRetry: Math.max(0, countdownValue),
        willAutoLaunch: !hasAttemptedAutoLaunch,
        hasAttemptedLaunch: hasAttemptedAutoLaunch,
      });
    }

    // Decrement countdown
    if (countdownValue > 0) {
      countdownValue--;
    } else if (!hasAttemptedAutoLaunch) {
      // Time to try auto-launch (once only)
      tryLaunchBackend();
    }
  }

  // Check every 1s during countdown, every 10s once connected
  const interval =
    !isBackendConnected && !hasAttemptedAutoLaunch ? 1000 : 10000;
  setTimeout(monitorBackendConnection, interval);
}

/**
 * Create the main application window
 */
function createWindow() {
  mainWindow = new BrowserWindow({
    width: 1400,
    height: 900,
    minWidth: 800,
    minHeight: 600,
    webPreferences: {
      nodeIntegration: false,
      contextIsolation: true,
      preload: path.join(__dirname, "preload.js"),
    },
    titleBarStyle: "hiddenInset",
    title: "Ozone Studio",
    show: false,
  });

  if (process.env.NODE_ENV === "development") {
    mainWindow.loadURL(DEV_SERVER);
    mainWindow.webContents.openDevTools();
  } else {
    mainWindow.loadFile(path.join(__dirname, "..", "dist", "index.html"));
  }

  mainWindow.once("ready-to-show", () => {
    mainWindow.show();
  });

  mainWindow.webContents.on("console-message", (event, level, message) => {
    log.info(`[Renderer] ${message}`);
  });

  mainWindow.on("closed", () => {
    mainWindow = null;
  });
}

// ============================================================================
// IPC Handlers - Communication with Rust Backend
// ============================================================================

// ── Device identity + session (Ed25519 challenge-response) ───────────────
// The desktop is a first-class device: it holds an Ed25519 keypair in
// userData, authenticates against /auth/challenge + /auth/authenticate,
// and injects the session token into every backend call that carries one.
// A rejected session clears the cache so the next call re-authenticates.
let cachedSessionToken = null;

async function ensureSessionToken() {
  if (cachedSessionToken) return cachedSessionToken;
  const crypto = require("crypto");
  const fs = require("fs");
  const keyPath = path.join(app.getPath("userData"), "device-key.pem");
  let privateKeyPem;
  if (fs.existsSync(keyPath)) {
    privateKeyPem = fs.readFileSync(keyPath, "utf8");
  } else {
    const kp = crypto.generateKeyPairSync("ed25519");
    privateKeyPem = kp.privateKey.export({ type: "pkcs8", format: "pem" });
    // A private key: owner-only (it was written with the default mode before 2026-11-13).
    fs.writeFileSync(keyPath, privateKeyPem, { mode: 0o600 });
  }
  const privateKey = crypto.createPrivateKey(privateKeyPem);
  const spki = crypto
    .createPublicKey(privateKey)
    .export({ type: "spki", format: "der" });
  // Raw 32-byte ed25519 public key = trailing 32 bytes of the SPKI DER.
  const rawPub = spki.subarray(spki.length - 32).toString("hex");

  const ch = await rawRequest("POST", "/auth/challenge", {
    public_key: rawPub,
  });
  if (!ch || !ch.challenge) throw new Error("no challenge from host");
  const signature = crypto
    .sign(null, Buffer.from(ch.challenge, "hex"), privateKey)
    .toString("hex");
  const auth = await rawRequest("POST", "/auth/authenticate", {
    public_key: rawPub,
    signature,
  });
  if (!auth || !auth.success || !auth.session_token) {
    throw new Error("host auth failed: " + ((auth && auth.error) || "unknown"));
  }
  cachedSessionToken = auth.session_token;
  log.info(`[AUTH] desktop authenticated (device_id ${auth.device_id})`);
  return cachedSessionToken;
}

// Real orchestration can walk a multi-model fallback chain (BitNet included,
// measured ~1.5 tok/s load-dominated) across a multi-stage pipeline — 10s
// was nowhere near enough and turned genuine in-progress work into a false
// "Error: timeout" in the chat UI. Slow, known-long-running routes get a
// generous budget; everything else keeps the original fast timeout.
// NO wall-clock cap on the long routes (operator 2026-11-06: "timeouts should not be a limiter as long as it is doing work"). Node's
// `timeout` option is an IDLE-SOCKET timeout and the host sends nothing until the detached walk finishes, so the old 45-minute value
// acted as a hard cap that turned a still-working walk into a client error. 0 disables it; TCP keepalive (set on the socket below)
// still detects a genuinely dead connection (e.g. a remote host going away), so a dead peer is not waited on forever.
const SLOW_ENDPOINT_TIMEOUT_MS = 0;
const SLOW_ENDPOINTS = ["/orchestrate", "/task/step/rerun", "/consciousness/review_pass"];

// Routes that need no credential (liveness, the auth handshake itself, pairing pages).
const PUBLIC_PATHS = ["/health", "/auth/", "/pairing/", "/pair/"];

// STRICT SESSION (default ON): the host's gate reads `Authorization: Bearer <session>` on its protected route families (/task/, /marketplace/,
// /network/, /mcp/, /history/, /jurisdiction/, ...). The body `session_token` alone does not satisfy it, so every non-public call carries the
// device session as a header too. A failed handshake (host not up, setup not finished) sends no header — the host's first-run exemption covers
// the setup wizard, and a strict host refuses with a real 401 that the caller sees.
async function authHeaders(path) {
  if (PUBLIC_PATHS.some((p) => path.startsWith(p))) return undefined;
  try {
    return { Authorization: `Bearer ${await ensureSessionToken()}` };
  } catch (e) {
    log.warn(`[HTTP] no session header for ${path}: ${e && e.message ? e.message : e}`);
    return undefined;
  }
}

async function backendRequest(method, path, body = null) {
  if (body && typeof body === "object" && "session_token" in body) {
    body.session_token = await ensureSessionToken();
  }
  return rawRequest(method, path, body, undefined, await authHeaders(path));
}

function rawRequest(method, path, body = null, timeoutMs, extraHeaders) {
  const start = Date.now();
  // VAULT (2026-12-01): a /vault/ body can carry the master passphrase or a secret — it is NEVER logged, not even a prefix.
  log.info(
    path.startsWith("/vault/")
      ? `[HTTP] ${method} ${path} body=<withheld: vault>`
      : `[HTTP] ${method} ${path} body=${JSON.stringify(body).slice(0, 200)}...`,
  );
  const effectiveTimeout =
    timeoutMs ?? (SLOW_ENDPOINTS.some((p) => path.startsWith(p)) ? SLOW_ENDPOINT_TIMEOUT_MS : 10000);

  return new Promise((resolve, reject) => {
    const options = {
      hostname: BACKEND_HOST,
      port: BACKEND_PORT,
      path: path,
      method: method,
      headers: { "Content-Type": "application/json", ...(extraHeaders || {}) },
      timeout: effectiveTimeout,
    };

    const req = http.request(options, (res) => {
      let data = "";
      res.on("data", (chunk) => (data += chunk));
      res.on("end", () => {
        const duration = Date.now() - start;
        log.info(`[HTTP OK] ${method} ${path} - ${Date.now() - start}ms`);
        try {
          const parsed = JSON.parse(data);
          if (
            parsed &&
            typeof parsed.error === "string" &&
            parsed.error.includes("Invalid session")
          ) {
            cachedSessionToken = null;
          }
          log.debug(`HTTP Response:`, parsed);
          resolve(parsed);
        } catch (e) {
          resolve(data);
        }
      });
    });

    // dead-peer detection without a time cap: probe the idle connection every 30 s
    req.on("socket", (sock) => {
      try {
        sock.setKeepAlive(true, 30000);
      } catch (_) {}
    });
    req.on("error", (err) => {
      log.error(`[HTTP ERROR] ${method} ${path}:`, err);
      reject(err);
    });
    req.on("timeout", () => {
      log.error(`[HTTP TIMEOUT] ${method} ${path}`);
      req.destroy();
      reject(new Error("client-timeout: timeout waiting for host response (the task may still be running server-side)"));
    });

    if (body) req.write(JSON.stringify(body));
    req.end();
  });
}

function requireConnection() {
  if (!isBackendConnected) {
    throw new Error("Backend not connected");
  }
}

// Configuration

ipcMain.handle("config:get", async (event, section) => {
  requireConnection();
  const result = await backendRequest("POST", "/config/get", {
    section: section || "",
    session_token: "",
  });

  // Section-scoped fetch (e.g. "k_algorithms" for its live registry state,
  // not just the persisted value) — return as-is, no full-document reshaping.
  if (section) return result;

  const fullConfig = result.config || {};
  const setupComplete = fullConfig.general?.user_setup_complete ?? false;

  return {
    backend_connected: true,
    is_first_launch: !setupComplete,
    ...fullConfig, // keep everything else
  };
});

ipcMain.handle("config:set", async (event, updates) => {
  requireConnection();
  return await backendRequest("POST", "/config/set", {
    updates,
    session_token: "",
  });
});

// System
ipcMain.handle("system:getStats", async () => {
  requireConnection();
  const health = await backendRequest("GET", "/health");
  const configResult = await backendRequest("POST", "/config/get", {
    session_token: "",
  });
  const config = configResult.config || {};
  const backendUsage = await getBackendResourceUsage();

  return {
    backendConnected: true,
    // See stats-update above: p2pEnabled/peerCount are real (GET /health);
    // the contribution/ZSEI fields are honest 0-placeholders awaiting a
    // real backend collective-stats endpoint.
    p2pEnabled: health.p2p_enabled ?? false,
    peerCount: health.peer_count ?? 0,
    totalContributions: config.stats?.total_contributions ?? 0,
    myContributions: config.stats?.my_contributions ?? 0,
    methodologiesShared: config.stats?.methodologies_shared ?? 0,
    blueprintsShared: config.stats?.blueprints_shared ?? 0,
    findingsShared: config.stats?.findings_shared ?? 0,
    zseiContainers: config.stats?.zsei_containers ?? 0,
    zseiDepth: config.stats?.zsei_depth ?? 0,
    consciousnessEnabled: config.consciousness?.enabled ?? false,
    consciousnessState: config.consciousness?.enabled ? "Active" : undefined,
    iLoopStatus: config.consciousness?.enabled ? "Running" : undefined,
    uptime: health.uptime_secs || 0,
    // This is the Electron UI process's own heap usage, not the Rust
    // backend's memory — labeled as such in StatusBar.
    memoryUsage:
      (process.memoryUsage().heapUsed / process.memoryUsage().heapTotal) * 100,
    // Real backend process usage — found by port, so this works whether the
    // backend was launched by this app or manually in a separate terminal.
    backendMemoryMb: backendUsage.memoryMb,
    backendCpuPercent: backendUsage.cpuPercent,
    activeTaskCount: health.active_tasks || 0,
  };
});

// System - isFirstLaunch
ipcMain.handle("system:isFirstLaunch", async () => {
  try {
    requireConnection();
    const resp = await backendRequest("POST", "/config/get", {
      session_token: "",
    });
    const fullConfig = resp.config || {};
    return !(fullConfig.general?.user_setup_complete ?? false);
  } catch (err) {
    console.error("[isFirstLaunch] failed:", err);
    return true;
  }
});

ipcMain.handle("system:markSetupComplete", async () => {
  requireConnection();
  return await backendRequest("POST", "/config/set", {
    updates: { user_setup_complete: true },
    session_token: "",
  });
});

// File selection dialog
ipcMain.handle("system:selectFile", async (event, options) => {
  const filters = [];
  if (options?.filters && options.filters.length > 0) {
    filters.push({
      name: "Model Files",
      extensions: options.filters.map((f) => f.replace(".", "")),
    });
  }
  filters.push({ name: "All Files", extensions: ["*"] });

  const result = await dialog.showOpenDialog(mainWindow, {
    properties: ["openFile"],
    filters: filters,
  });

  if (result.canceled || result.filePaths.length === 0) {
    return null;
  }

  return result.filePaths[0];
});

// Folder selection dialog (mirrors system:selectFile for directory-linking)
ipcMain.handle("system:selectFolder", async (event) => {
  const result = await dialog.showOpenDialog(mainWindow, {
    properties: ["openDirectory"],
  });

  if (result.canceled || result.filePaths.length === 0) {
    return null;
  }

  return result.filePaths[0];
});

// Check which whisper models are installed
ipcMain.handle("system:checkWhisperModels", async () => {
  const whisperDir = path.join(app.getPath("userData"), "whisper");
  const modelNames = ["tiny", "base", "small", "medium", "large"];
  const installed = [];

  try {
    if (fs.existsSync(whisperDir)) {
      const files = fs.readdirSync(whisperDir);
      for (const name of modelNames) {
        // Check for various whisper model file patterns
        if (
          files.some(
            (f) => f.includes(`ggml-${name}`) || f.includes(`whisper-${name}`),
          )
        ) {
          installed.push(name);
        }
      }
    }
  } catch (err) {
    console.warn("Could not check whisper models:", err);
  }

  return installed;
});

// Authentication
ipcMain.handle("auth:challenge", async (event, publicKey) => {
  requireConnection();
  return await backendRequest("POST", "/auth/challenge", {
    public_key: publicKey,
  });
});

ipcMain.handle("auth:authenticate", async (event, { publicKey, signature }) => {
  requireConnection();
  return await backendRequest("POST", "/auth/authenticate", {
    public_key: publicKey,
    signature: signature,
  });
});

// Real device session for the renderer: the main process signs the host's challenge with the device key (ensureSessionToken) and keeps
// the token; the renderer only learns whether the session exists. Never a forged key or signature.
ipcMain.handle("auth:ensure", async () => {
  try {
    requireConnection();
    await ensureSessionToken();
    return { success: true };
  } catch (err) {
    return { success: false, error: String((err && err.message) || err) };
  }
});

// Logout ends the session ON THE HOST (POST /auth/logout, added 2026-11-26), then drops the cached token. Before this the UI only cleared
// its own state and the token stayed valid on the host.
ipcMain.handle("auth:logout", async () => {
  const tok = cachedSessionToken;
  cachedSessionToken = null;
  if (!tok) return { success: true };
  try {
    requireConnection();
    return await rawRequest("POST", "/auth/logout", { session_token: tok });
  } catch (err) {
    return { success: false, error: String((err && err.message) || err) };
  }
});

// Pipeline execution -
ipcMain.handle(
  "pipeline:execute",
  async (event, { pipelineId, input, sessionToken }) => {
    requireConnection();
    // Envelope contract: PipelineInput = { data, context }. The UI sends
    // bare action objects — wrap them here so every call deserializes.
    const hasEnvelope =
      input && typeof input === "object" && !Array.isArray(input) && "data" in input;
    const payload = hasEnvelope
      ? input
      : {
          data: input && typeof input === "object" ? input : {},
          context: {
            user_id: 0,
            device_id: 0,
            workspace_id: null,
            project_id: null,
            task_context_id: null,
            metadata: {},
          },
        };
    return await backendRequest("POST", "/pipeline/execute", {
      pipeline_id: pipelineId,
      input: payload,
      session_token: sessionToken || "",
    }).then((out) => {
      // Capture real usage in the monitor feed — skip poll-style actions so
      // the feed stays readable.
      const action = payload?.data?.action ?? "";
      if (!/^(Get|List|Is|Poll)/i.test(action)) {
        backendRequest("POST", "/monitor/activity", {
          kind: "job",
          level: out?.success === false ? "warn" : "info",
          source: "desktop-ui",
          message: `Pipeline ${pipelineId} ${action || "execute"} ${
            out?.success === false ? "failed" : "ok"
          }`,
        }).catch(() => {});
      }
      return out;
    });
  },
);

// Connected pipelines — the connect-model registry (GET /pipelines/remote).
// Any agent/pipeline that registered itself appears here; the dashboard's
// Connected-Agents panel polls this every few seconds.
ipcMain.handle("pipelines:remote", async () => {
  requireConnection();
  return await backendRequest("GET", "/pipelines/remote");
});

// Monitor — activity hub + one-shot summary for the Connected-Agents panel.
ipcMain.handle("monitor:activity", async (event, query) => {
  requireConnection();
  const params = new URLSearchParams();
  if (query?.limit) params.set("limit", String(query.limit));
  if (query?.kind) params.set("kind", query.kind);
  const qs = params.toString();
  return await backendRequest("GET", `/monitor/activity${qs ? `?${qs}` : ""}`);
});

ipcMain.handle("monitor:push", async (event, activity) => {
  requireConnection();
  return await backendRequest("POST", "/monitor/activity", activity);
});

ipcMain.handle("monitor:summary", async () => {
  requireConnection();
  return await backendRequest("GET", "/monitor/summary");
});

// Pipeline registration — lets ZCode / browser plugin / any agent announce
// itself through the same surface the dashboard reads.
ipcMain.handle("pipelines:register", async (event, registration) => {
  requireConnection();
  return await backendRequest("POST", "/pipelines/register", registration);
});

// Orchestration endpoint — routes to backend /orchestrate ONLY this creates tasks
ipcMain.handle("orchestrate", async (event, request) => {
  requireConnection();
  // SUBMIT + POLL (operator 2026-11-06: no wall-clock limiter while the walk is working). The host acknowledges immediately with a
  // run_token and runs the walk detached; we poll /orchestrate/status with SHORT requests until it is no longer "running"; the status
  // record carries the full blocking-call response under `result`, so the chat renders exactly what the blocking call used to return.
  // RETRIES, not give-ups:
  //  - SUBMIT: a connection-level failure BEFORE the host could have received the request (refused / unreachable / DNS) is retried with
  //    backoff (the host may be starting). An ambiguous failure (timeout/reset after sending) is NOT retried blindly — that could start
  //    a duplicate walk — it rejects and the chat's task-discovery recovers by the baseline task-id set.
  //  - POLL: an unreachable host is retried FOREVER with backoff (2 s → 15 s); the wait is not a failure while the host is away.
  //  - A LIVE host that answers "no such run" (found:false — it restarted and lost the in-memory run record) can never produce this run
  //    again, so waiting is pointless: reject at once and let the chat recover from the durable task record.
  const isPreSend = (e) => /ECONNREFUSED|ENOTFOUND|EHOSTUNREACH|ENETUNREACH|EAI_AGAIN/.test(String((e && (e.code || e.message)) || e));
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  let ack;
  for (let attempt = 0; ; attempt++) {
    try {
      ack = await rawRequest("POST", "/orchestrate", { ...request, submit_only: true, session_token: await ensureSessionToken() }, 60000, await authHeaders("/orchestrate"));
      break;
    } catch (e) {
      if (!isPreSend(e) || attempt >= 9) throw e; // not delivered ⇒ safe to retry; 10 tries (~1 min of host start-up) then surface the real error
      await sleep(Math.min(2000 * (attempt + 1), 8000));
    }
  }
  if (!ack || !ack.accepted || !ack.run_token) return ack; // an older host answered blocking-style (or rejected): return as is
  let backoff = 2000;
  for (;;) {
    await sleep(backoff);
    let s;
    try {
      s = await rawRequest("GET", `/orchestrate/status?run_token=${encodeURIComponent(ack.run_token)}`, null, 10000);
      backoff = 2000;
    } catch (e) {
      backoff = Math.min(backoff * 1.5, 15000); // host unreachable: keep retrying, slower each time
      continue;
    }
    if (!s || s.found === false) {
      throw new Error("client-timeout: the host no longer has this run record (it restarted) — the task may still exist; recovering from the task list");
    }
    if (s.state && s.state !== "running") {
      if (s.result) return s.result;
      return {
        success: !!s.success,
        response: null,
        task_id: s.task_id ?? null,
        blueprint_id: s.blueprint_id ?? null,
        error: s.error ?? null,
        awaiting: !!s.awaiting,
        await_id: s.await_id ?? null,
        status: s.awaiting ? "awaiting" : undefined,
      };
    }
  }
});

// Generic HTTP bridges — renderer panels call the host through the main
// process, so no cross-origin fetch from the file:// renderer (Chromium
// Private Network Access blocks those against localhost).
ipcMain.handle("http:post", async (event, { path, body }) => {
  requireConnection();
  return await backendRequest("POST", path, body ?? {});
});

ipcMain.handle("http:get", async (event, { path }) => {
  requireConnection();
  return await backendRequest("GET", path);
});

ipcMain.handle("pipeline:list", async () => {
  requireConnection();
  // Real registry from the host — no hardcoded stubs.
  const out = await backendRequest("POST", "/pipeline/registry", {
    session_token: "",
  });
  const registry = out?.registry ?? [];
  return {
    pipelines: registry.map((p) => ({ id: p.pipeline_id, name: p.name })),
  };
});

// v0.4.0 - Pipeline Registry - THE SINGLE SOURCE OF TRUTH
ipcMain.handle("pipeline:registry", async () => {
  requireConnection();
  return await backendRequest("POST", "/pipeline/registry", {
    session_token: "",
  });
});

// v0.4.0 - Get Pipeline UI Component (component.js content)
ipcMain.handle("pipeline:ui-component", async (event, pipelineId) => {
  requireConnection();
  return await backendRequest("POST", "/pipeline/ui-component", {
    pipeline_id: pipelineId,
    session_token: "",
  });
});

// Task management - ONLY retrieves tasks, UI NEVER creates tasks directly
ipcMain.handle("task:list", async () => {
  requireConnection();
  return await backendRequest("POST", "/task/list", { session_token: "" });
});

ipcMain.handle("task:status", async (event, taskId) => {
  requireConnection();
  return await backendRequest("POST", "/task/get", {
    task_id: taskId,
    session_token: "",
  });
});

ipcMain.handle("task:cancel", async (event, taskId) => {
  requireConnection();
  return await backendRequest("POST", "/task/cancel", {
    task_id: taskId,
    session_token: "",
  });
});

ipcMain.handle("task:rerunStep", async (event, { taskId, stepIndex, modelOverride, carryForwardContext }) => {
  requireConnection();
  return await backendRequest("POST", "/task/step/rerun", {
    task_id: taskId,
    step_index: stepIndex,
    model_override: modelOverride ?? null,
    carry_forward_context: !!carryForwardContext,
    session_token: "",
  });
});

// ZSEI queries
ipcMain.handle("zsei:query", async (event, query) => {
  requireConnection();
  return await backendRequest("POST", "/zsei/query", {
    query,
    session_token: "",
  });
});

// ============================================================================
// Guarded file content I/O (F0) — real read/write, but ONLY for files that
// are really registered as a FileReference container via the file_link
// pipeline. This is deliberately NOT general filesystem access: the renderer
// can ask to read/write a path, but main.js refuses anything that isn't a
// real, linked project file, confirmed against the host on every call.
//
// Why the check works the way it does: `file_link`'s `link_reference_to_graph`
// (assets/pipelines/general/file_link/main.rs) stores the container's
// `local_state.metadata.name` as the literal string `"File: {path}"` (the
// exact path the user linked, not canonicalized) and tags it with keywords
// `[basename.toLowerCase(), modality.toLowerCase()]`. There is no dedicated
// by-path lookup query, so registration is confirmed by searching for the
// real basename keyword (exact strategy, container_type filter) and then
// matching the container's `metadata.name` against `"File: " + filePath`
// verbatim — the same string file_link itself constructed.
// ============================================================================
const MAX_FILE_BYTES = 2 * 1024 * 1024; // 2 MB cap, both directions.

function unwrapZseiEnvelope(body) {
  if (body && typeof body === "object" && "success" in body && "result" in body) {
    if (body.success === false) {
      throw new Error(
        typeof body.error === "string" && body.error
          ? body.error
          : "zsei query failed (host returned success:false)",
      );
    }
    return body.result;
  }
  return body;
}

async function zseiQueryHost(query) {
  const body = await backendRequest("POST", "/zsei/query", {
    query,
    session_token: "",
  });
  return unwrapZseiEnvelope(body);
}

/**
 * Resolve `filePath` to a real, live FileReference container id, or null if
 * no such registration exists. Best-effort against transient host errors —
 * any failure to confirm registration is treated as "not registered", never
 * as "assume it's fine".
 */
async function findRegisteredFileContainerId(filePath) {
  const base = path.basename(filePath).toLowerCase();
  if (!base) return null;

  let searchResult;
  try {
    searchResult = await zseiQueryHost({
      SearchContainersByKeywords: {
        keywords: [base],
        container_type: "FileReference",
        strategy: "exact",
      },
    });
  } catch (e) {
    log.warn(`[files] registration search failed for ${filePath}: ${e.message}`);
    return null;
  }

  const ids = Array.isArray(searchResult?.Containers) ? searchResult.Containers : [];
  const expectedName = `File: ${filePath}`;

  for (const id of ids) {
    let containerResult;
    try {
      containerResult = await zseiQueryHost({ GetContainer: { container_id: id } });
    } catch {
      continue;
    }
    const meta = containerResult?.Container?.local_state?.metadata;
    if (meta && meta.container_type === "FileReference" && meta.name === expectedName) {
      return id;
    }
  }
  return null;
}

function assertRegularFile(stat, filePath) {
  if (!stat.isFile()) {
    throw new Error(`Refusing non-regular-file path: ${filePath}`);
  }
}

ipcMain.handle("files:read", async (event, filePath) => {
  requireConnection();
  if (typeof filePath !== "string" || filePath.length === 0) {
    throw new Error("files:read requires a non-empty path");
  }

  const containerId = await findRegisteredFileContainerId(filePath);
  if (containerId === null) {
    throw new Error(
      `Refusing to read an unregistered path (no matching FileReference container): ${filePath}`,
    );
  }

  let real;
  try {
    real = await fs.promises.realpath(filePath);
  } catch {
    throw new Error(`File not found on disk: ${filePath}`);
  }

  const stat = await fs.promises.stat(real);
  assertRegularFile(stat, real);

  const readLen = Math.min(stat.size, MAX_FILE_BYTES);
  const fd = await fs.promises.open(real, "r");
  try {
    const buf = Buffer.alloc(readLen);
    await fd.read(buf, 0, readLen, 0);
    if (buf.includes(0)) {
      throw new Error(`Refusing binary content (NUL byte found): ${filePath}`);
    }
    return {
      path: real,
      content: buf.toString("utf8"),
      sizeBytes: stat.size,
      mtimeMs: stat.mtimeMs,
      truncated: stat.size > MAX_FILE_BYTES,
    };
  } finally {
    await fd.close();
  }
});

ipcMain.handle("files:write", async (event, { path: filePath, content, expectedMtimeMs } = {}) => {
  requireConnection();
  if (typeof filePath !== "string" || filePath.length === 0) {
    throw new Error("files:write requires a non-empty path");
  }
  if (typeof content !== "string") {
    throw new Error("files:write requires string content");
  }
  const byteLen = Buffer.byteLength(content, "utf8");
  if (byteLen > MAX_FILE_BYTES) {
    throw new Error(`Refusing to write ${byteLen} bytes (cap ${MAX_FILE_BYTES}): ${filePath}`);
  }
  if (content.includes("\u0000")) {
    throw new Error(`Refusing to write binary content (NUL character found): ${filePath}`);
  }

  const containerId = await findRegisteredFileContainerId(filePath);
  if (containerId === null) {
    throw new Error(
      `Refusing to write an unregistered path (no matching FileReference container): ${filePath}`,
    );
  }

  let real;
  try {
    real = await fs.promises.realpath(filePath);
  } catch {
    throw new Error(`File not found on disk: ${filePath}`);
  }

  const stat = await fs.promises.stat(real);
  assertRegularFile(stat, real);
  if (typeof expectedMtimeMs === "number" && Math.abs(stat.mtimeMs - expectedMtimeMs) > 1) {
    throw new Error(`File changed on disk since it was last read — reload before saving: ${filePath}`);
  }

  const dir = path.dirname(real);
  const tmp = path.join(dir, `.${path.basename(real)}.ozone-tmp-${process.pid}-${Date.now()}`);
  await fs.promises.writeFile(tmp, content, { encoding: "utf8", mode: stat.mode });
  await fs.promises.rename(tmp, real);
  const newStat = await fs.promises.stat(real);
  return { ok: true, mtimeMs: newStat.mtimeMs };
});

// ============================================================================
// App Lifecycle
// ============================================================================

app.whenReady().then(async () => {
  console.log(
    "╔═══════════════════════════════════════════════════════════════════╗",
  );
  console.log(
    "║                    OZONE STUDIO UI v0.4.0                         ║",
  );
  console.log(
    "╚═══════════════════════════════════════════════════════════════════╝",
  );
  console.log("");

  isBackendConnected = await checkBackendConnection();
  console.log(
    "Initial backend status:",
    isBackendConnected ? "CONNECTED" : "NOT RUNNING",
  );

  if (!isBackendConnected) {
    console.log(
      `Will attempt auto-launch in ${AUTO_LAUNCH_DELAY_SECONDS} seconds...`,
    );
  }

  monitorBackendConnection();
  createWindow();

  app.on("activate", () => {
    if (BrowserWindow.getAllWindows().length === 0) {
      createWindow();
    }
  });
});

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") {
    app.quit();
  }
});

app.on("before-quit", () => {
  if (backendProcess) {
    console.log("Stopping backend process...");
    backendProcess.kill();
  }
});
