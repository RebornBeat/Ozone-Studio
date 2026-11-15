//! Ozone pipeline serve mode — dependency-free (std only).
//!
//! Include from a pipeline's main.rs:
//!   #[path = "../../shared/ozone_serve.rs"]
//!   mod ozone_serve;
//!
//! Then in main():
//!   if let Some(opts) = ozone_serve::serve_mode() {
//!       ozone_serve::serve(opts, pipeline_id, name, handler);
//!       return;
//!   }
//!
//! The handler receives the UNWRAPPED action payload (the `data` envelope is
//! removed, same as the one-shot path) and returns the output JSON object —
//! the exact contract the host executor and CLI path speak. While serving,
//! the pipeline registers itself with the host (`--register <url>`, optional)
//! and re-announces on a heartbeat so the host's dispatch table stays live.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

/// Parsed `--serve` options.
pub struct ServeOptions {
    pub port: u16,
    /// Host registration endpoint, e.g. http://127.0.0.1:8080/pipelines/register
    pub register_url: Option<String>,
}

/// Detect `--serve [--port N] [--register <url>]` in the process args.
/// Returns None when this invocation is a normal one-shot run.
pub fn serve_mode() -> Option<ServeOptions> {
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().any(|a| a == "--serve") {
        return None;
    }
    let mut port = 0u16; // 0 = OS-assigned; actual printed to stderr
    let mut register_url = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().unwrap_or(0);
                i += 2;
            }
            "--register" if i + 1 < args.len() => {
                register_url = Some(args[i + 1].clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    Some(ServeOptions { port, register_url })
}

/// Serve `POST /execute` (body: PipelineInput JSON) until killed.
/// `handler` receives the unwrapped `data` payload and returns the output.
/// `roles` labels what this connection serves ("agent" | "model" | …);
/// the host's registry and dashboards display it.
pub fn serve(
    opts: ServeOptions,
    pipeline_id: u64,
    name: String,
    roles: Vec<String>,
    handler: Arc<dyn Fn(serde_json::Value) -> serde_json::Value + Send + Sync>,
) -> ! {
    let listener =
        TcpListener::bind(("127.0.0.1", opts.port)).expect("serve: failed to bind port");
    let actual_port = listener.local_addr().expect("serve: local addr").port();

    // Announce the actual port (tests and supervisors parse this).
    eprintln!("OZONE_PIPELINE_SERVING {pipeline_id} {name} {actual_port}");

    // CALL TOKEN (full-review FP-6 / EDIT #509): `/execute` runs any pipeline action, so it requires a secret only the host (via
    // its registration) or an operator who set `OZONE_PIPELINE_CALL_TOKEN` knows. The token is generated here from the OS RNG, handed
    // to the host ONCE in the registration body (loopback, credential-protected) and presented by the host as `x-oz-call`. It is
    // never printed. No token => no way to authenticate => the server refuses to serve (never an open fallback).
    let call_token = match std::env::var("OZONE_PIPELINE_CALL_TOKEN").ok().filter(|t| !t.is_empty()) {
        Some(t) => t,
        None => match random_token() {
            Some(t) => t,
            None => {
                eprintln!("ozone_serve: no OS randomness for the call token — refusing to serve /execute unauthenticated");
                std::process::exit(2);
            }
        },
    };
    if opts.register_url.is_none() && std::env::var("OZONE_PIPELINE_CALL_TOKEN").is_err() {
        eprintln!("ozone_serve: serving without --register and without OZONE_PIPELINE_CALL_TOKEN — /execute is unreachable (no caller can know the token)");
    }

    if let Some(url) = &opts.register_url {
        register_with_host(url, pipeline_id, &name, actual_port, &roles, &call_token);
        // Heartbeat: re-announce so the host's dispatch table stays current.
        let url = url.clone();
        let name = name.clone();
        let roles = roles.clone();
        let hb_token = call_token.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            register_with_host(&url, pipeline_id, &name, actual_port, &roles, &hb_token);
        });
    }

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let handler = handler.clone();
        let name = name.clone();
        let call_token = call_token.clone();
        std::thread::spawn(move || {
            let request = match read_request(&mut stream) {
                Some(r) => r,
                None => return,
            };
            let response = if request.path == "/execute" && request.method == "POST" {
                // AUTH (EDIT #509): the host's `x-oz-call` token, and never a browser-originated request (a page can POST to
                // 127.0.0.1 with a simple request; it can neither know the token nor omit the Origin header).
                let authed = request.origin_present == false
                    && request.call_token.as_deref().map(|t| ct_eq(t, &call_token)).unwrap_or(false);
                if !authed {
                    write_response_status(&mut stream, 401, &serde_json::json!({ "success": false, "error": "unauthorized: /execute requires the host call token" }));
                    return;
                }
                // Same envelope contract as the one-shot path: unwrap `data`. A body that is not JSON is a client error (EDIT #510),
                // never an empty action run through the handler.
                let envelope: serde_json::Value = match serde_json::from_slice(&request.body) {
                    Ok(v) => v,
                    Err(e) => {
                        write_response_status(&mut stream, 400, &serde_json::json!({ "success": false, "error": format!("request body is not valid JSON: {e}") }));
                        return;
                    }
                };
                let action_payload = envelope.get("data").cloned().unwrap_or(envelope);
                handler(action_payload)
            } else if request.path == "/health" {
                serde_json::json!({ "ok": true, "pipeline_id": pipeline_id, "name": name })
            } else {
                serde_json::json!({ "success": false, "error": "not found" })
            };
            write_response(&mut stream, &response);
        });
    }

    unreachable!("listener.incoming() never returns None")
}

struct HttpRequest {
    #[allow(dead_code)]
    method: String,
    path: String,
    body: Vec<u8>,
    /// `x-oz-call` header value (the host's per-registration call token), if sent.
    call_token: Option<String>,
    /// Any `Origin` header present = a browser-originated request.
    origin_present: bool,
}

fn read_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let mut buf = vec![0u8; 65536];
    let mut total = 0usize;
    // Read until end of headers.
    let header_end = loop {
        if total >= buf.len() {
            return None;
        }
        let n = stream.read(&mut buf[total..]).ok()?;
        if n == 0 {
            return None;
        }
        total += n;
        if let Some(pos) = find_subsequence(&buf[..total], b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let headers = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = headers.split("\r\n");
    let request_line = lines.next()?.to_string();
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    // Content-Length body.
    let content_length = headers
        .to_lowercase()
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = buf[header_end..total].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
    }
    body.truncate(content_length);

    let mut call_token: Option<String> = None;
    let mut origin_present = false;
    for line in headers.split("\r\n").skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            if k == "x-oz-call" {
                call_token = Some(v.trim().to_string());
            } else if k == "origin" {
                origin_present = true;
            }
        }
    }

    Some(HttpRequest { method, path, body, call_token, origin_present })
}

fn write_response(stream: &mut TcpStream, json: &serde_json::Value) {
    write_response_status(stream, 200, json);
}

/// Honest status line (EDIT #512): 200 only when the body serialized; a serialization failure is a 500 with a real error body,
/// never an empty 200.
fn write_response_status(stream: &mut TcpStream, status: u16, json: &serde_json::Value) {
    let (status, body) = match serde_json::to_string(json) {
        Ok(b) => (status, b),
        Err(e) => (500, format!("{{\"success\":false,\"error\":\"response not serializable: {}\"}}", e.to_string().replace('"', "'"))),
    };
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        _ => "Internal Server Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// Where this pipeline keeps its SCOPED credential (src/pipeline_creds.rs): `OZONE_PIPELINE_CRED_DIR`, else `$HOME/.ozone-pipelines`.
/// The host returns the credential ONCE, at first registration; later heartbeats present it as `x-oz-pipeline`.
fn cred_path(pipeline_id: u64) -> std::path::PathBuf {
    let dir = std::env::var("OZONE_PIPELINE_CRED_DIR").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| {
        format!("{}/.ozone-pipelines", std::env::var("HOME").unwrap_or_else(|_| ".".to_string()))
    });
    std::path::Path::new(&dir).join(format!("pipeline-{pipeline_id}.cred"))
}

fn load_cred(pipeline_id: u64) -> Option<String> {
    std::fs::read_to_string(cred_path(pipeline_id)).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn save_cred(pipeline_id: u64, token: &str) {
    let p = cred_path(pipeline_id);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if write_secret_file(&p, &format!("{token}\n")).is_err() {
        eprintln!("ozone_serve: could not store the pipeline credential at {} — unregister and register again after fixing it", p.display());
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
}

/// Minimal raw-TCP JSON POST (no deps) for host registration + heartbeat. Credentials (strict host): the pipeline's own scoped credential
/// (`x-oz-pipeline`) once it has one, else the host's internal token from `OZONE_INTERNAL_TOKEN` (`x-oz-internal`) for the FIRST
/// registration. The credential in the response is stored (0600) and never printed.
fn register_with_host(register_url: &str, pipeline_id: u64, name: &str, port: u16, roles: &[String], call_token: &str) {
    // Split host:port from path BEFORE connect — ToSocketAddrs rejects a
    // trailing path component.
    let bare = register_url.trim_start_matches("http://").trim_start_matches("https://");
    let (hostport, path) = match bare.find('/') {
        Some(i) => (&bare[..i], &bare[i..]),
        None => (bare, "/"),
    };
    let Ok(mut stream) = TcpStream::connect(hostport) else {
        eprintln!("ozone_serve: host not reachable at {register_url} (will retry)");
        return;
    };
    let body = serde_json::json!({
        "pipeline_id": pipeline_id,
        "name": name,
        "execute_url": format!("http://127.0.0.1:{port}/execute"),
        "roles": roles,
        "call_token": call_token,
    })
    .to_string();
    let mut extra = String::new();
    if let Some(c) = load_cred(pipeline_id) {
        extra.push_str(&format!("x-oz-pipeline: {c}\r\n"));
    } else if let Some(t) = std::env::var("OZONE_PIPELINE_TOKEN").ok().filter(|t| !t.is_empty()) {
        // a custom pipeline the host spawned carries its own scoped token (never the broad internal token)
        extra.push_str(&format!("x-oz-pipeline: {t}\r\n"));
    } else if let Ok(t) = std::env::var("OZONE_INTERNAL_TOKEN") {
        if !t.is_empty() {
            extra.push_str(&format!("x-oz-internal: {t}\r\n"));
        }
    }
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {hostport}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let _ = stream.write_all(request.as_bytes());
    let _ = stream.flush();
    // Read the whole response (Connection: close); failures are retried by the heartbeat.
    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    if let Some(i) = find_subsequence(&resp, b"\r\n\r\n") {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&resp[i + 4..]) {
            if let Some(tok) = v.get("credential").and_then(|c| c.as_str()) {
                save_cred(pipeline_id, tok);
            }
        }
    }
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

/// Write a secret file created with owner-only permissions from the first byte (EDIT #511): no write-then-chmod window in which the
/// default umask (typically 0644) leaves the credential readable.
fn write_secret_file(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        f.write_all(contents.as_bytes())?;
        f.flush()
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, contents)
    }
}

/// 256-bit random token (hex) from the OS RNG. `None` when no OS randomness is readable — the caller must then refuse to serve
/// rather than fall back to anything guessable (no clock/pid seeds).
fn random_token() -> Option<String> {
    #[cfg(unix)]
    {
        let mut f = std::fs::File::open("/dev/urandom").ok()?;
        let mut b = [0u8; 32];
        f.read_exact(&mut b).ok()?;
        Some(b.iter().map(|x| format!("{x:02x}")).collect())
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Constant-time equality for secret material.
fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for i in 0..a.len() {
        d |= a[i] ^ b[i];
    }
    d == 0
}
