//! Per-pipeline SCOPED CREDENTIALS (operator 2026-11-13: remote / self-registered / tool-created pipelines must be able to call the routes
//! the strict-session gate now protects, without borrowing the host's internal token or a human session).
//!
//! At `/pipelines/register` (itself session / internal-token protected) the host issues ONE credential per pipeline id:
//!   * a random token `ozp_<64 hex>` returned ONCE in the registration response (`credential`); only its blake3 hash is stored, durably, in
//!     `<data_dir>/pipeline_credentials.json`;
//!   * re-registration of the same id (the heartbeat) never rotates it (`credential_exists: true`, no token): a registrant that lost its
//!     token unregisters (which REVOKES it) and registers again;
//!   * it is accepted ONLY on the routes a pipeline legitimately calls (`ALLOWED_ROUTES`) and presented as `x-oz-pipeline`; on
//!     `/pipelines/register` the handler also requires the credential to belong to the id being registered;
//!   * `POST /pipelines/unregister` (session / internal token only) revokes it.
//! An unreadable registry FAILS CLOSED: no credential verifies and none is issued until it is fixed.

use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

const FILE: &str = "pipeline_credentials.json";

/// Route prefixes a pipeline credential is accepted on. NOT accepted on config, mcp/call, history, jurisdiction, devices, unregister, etc.
pub const ALLOWED_ROUTES: &[&str] = &["/pipelines/register", "/orchestration/", "/zsei/query", "/pipeline/execute"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub pipeline_id: u64,
    pub name: String,
    pub token_hash: String,
    pub issued_at: u64,
    pub issued_by: String,
    #[serde(default)]
    pub revoked: bool,
}

struct Reg {
    loaded: bool,
    /// The file exists but could not be read/parsed: nothing verifies, nothing is issued.
    corrupt: Option<String>,
    entries: Vec<Entry>,
}

fn reg() -> &'static Mutex<Reg> {
    static R: OnceLock<Mutex<Reg>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Reg { loaded: false, corrupt: None, entries: Vec::new() }))
}

fn path() -> std::path::PathBuf {
    let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    std::path::Path::new(&dir).join(FILE)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Constant-time string equality for credential material (no early exit on the first differing byte).
fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn hash(token: &str) -> String {
    blake3::hash(token.as_bytes()).to_hex().to_string()
}

fn load(r: &mut Reg) {
    if r.loaded {
        return;
    }
    r.loaded = true;
    let p = path();
    match std::fs::read_to_string(&p) {
        Ok(t) => match serde_json::from_str::<Vec<Entry>>(&t) {
            Ok(v) => r.entries = v,
            Err(e) => {
                let why = format!("{}: {e}", p.display());
                tracing::error!(error = %why, "pipeline credential registry is unreadable — no pipeline credential verifies or is issued until it is fixed");
                r.corrupt = Some(why);
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            let why = format!("{}: {e}", p.display());
            tracing::error!(error = %why, "pipeline credential registry could not be read — failing closed");
            r.corrupt = Some(why);
        }
    }
}

fn persist(r: &Reg) -> Result<(), String> {
    let body = serde_json::to_string_pretty(&r.entries).map_err(|e| e.to_string())?;
    crate::durable_write::replace(path(), body.into_bytes());
    Ok(())
}

/// Issue the credential for `pipeline_id` unless an active one exists. `Ok(Some(token))` = newly issued (shown once); `Ok(None)` = one
/// already exists (the heartbeat case).
pub fn issue_if_absent(pipeline_id: u64, name: &str, by: &str) -> Result<Option<String>, String> {
    let mut r = reg().lock().unwrap_or_else(|e| e.into_inner());
    load(&mut r);
    if let Some(why) = &r.corrupt {
        return Err(format!("pipeline credential registry is unreadable ({why}); fix or move the file, then register again"));
    }
    if r.entries.iter().any(|e| e.pipeline_id == pipeline_id && !e.revoked) {
        return Ok(None);
    }
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token = format!("ozp_{}", hex::encode(raw));
    r.entries.retain(|e| e.pipeline_id != pipeline_id); // a revoked row of this id is replaced
    r.entries.push(Entry { pipeline_id, name: name.to_string(), token_hash: hash(&token), issued_at: now_ms(), issued_by: by.to_string(), revoked: false });
    persist(&r)?;
    Ok(Some(token))
}

/// Revoke the credential of `pipeline_id` (on unregister). Returns whether an active one existed.
pub fn revoke(pipeline_id: u64) -> bool {
    let mut r = reg().lock().unwrap_or_else(|e| e.into_inner());
    load(&mut r);
    let mut any = false;
    for e in r.entries.iter_mut().filter(|e| e.pipeline_id == pipeline_id && !e.revoked) {
        e.revoked = true;
        any = true;
    }
    if any {
        if let Err(e) = persist(&r) {
            tracing::error!(pipeline_id, error = %e, "could not persist a credential revocation");
        }
    }
    any
}

fn spawn_mac(key: &str, pipeline_id: u64) -> String {
    let k: [u8; 32] = *blake3::hash(key.as_bytes()).as_bytes();
    blake3::keyed_hash(&k, format!("ozone-pipeline-spawn:{pipeline_id}").as_bytes()).to_hex().to_string()
}

/// The scoped token the HOST hands a custom pipeline it spawns (`OZONE_PIPELINE_TOKEN`): `ozs_<id>_<mac>`, derived from the host's internal
/// token so nothing is stored and it only works for that pipeline id on the same routes. `None` when the host has no internal token.
pub fn spawn_token(pipeline_id: u64) -> Option<String> {
    let key = crate::grpc::internal_token()?;
    Some(format!("ozs_{pipeline_id}_{}", spawn_mac(&key, pipeline_id)))
}

/// The pipeline id a valid, un-revoked credential belongs to.
pub fn owner_of(token: &str) -> Option<u64> {
    if let Some(rest) = token.strip_prefix("ozs_") {
        let (id_s, mac_s) = rest.split_once('_')?;
        let id: u64 = id_s.parse().ok()?;
        let key = crate::grpc::internal_token()?;
        return ct_eq(&spawn_mac(&key, id), mac_s).then_some(id);
    }
    if !token.starts_with("ozp_") {
        return None;
    }
    let mut r = reg().lock().unwrap_or_else(|e| e.into_inner());
    load(&mut r);
    if r.corrupt.is_some() {
        return None;
    }
    let h = hash(token);
    r.entries.iter().find(|e| !e.revoked && ct_eq(&e.token_hash, &h)).map(|e| e.pipeline_id)
}

/// Is `token` a valid pipeline credential for a call to `route_path`? (Route scope only; the register handler also checks the id.)
pub fn verify(token: &str, route_path: &str) -> Option<u64> {
    if !ALLOWED_ROUTES.iter().any(|p| route_path.starts_with(p)) {
        return None;
    }
    owner_of(token)
}

/// Public listing (never a token or hash).
pub fn list_public() -> Vec<serde_json::Value> {
    let mut r = reg().lock().unwrap_or_else(|e| e.into_inner());
    load(&mut r);
    r.entries
        .iter()
        .map(|e| serde_json::json!({ "pipeline_id": e.pipeline_id, "name": e.name, "issued_at": e.issued_at, "issued_by": e.issued_by, "revoked": e.revoked }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_scope_is_enforced_and_unknown_tokens_fail() {
        assert!(verify("ozp_not_a_real_token", "/zsei/query").is_none());
        assert!(!ALLOWED_ROUTES.iter().any(|p| "/config/set".starts_with(p)));
        assert!(!ALLOWED_ROUTES.iter().any(|p| "/pipelines/unregister".starts_with(p)));
        assert!(owner_of("not-prefixed").is_none());
    }
}
