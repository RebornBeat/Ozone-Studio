//! THE OZONE VAULT (docs/DESIGNED_NOT_BUILT_REGISTRY.md §5 — operator 2026-11-17: "there should be nothing in the designed-not-built registry, so
//! yes, build ozone-vault").
//!
//! DOCTRINE (fixed): secrets are never graph containers, never in prompts / LLM context, never in logs or ledger rows. Tooling touches a secret
//! only through a short-lived, single-use LEASE. Plaintext reveal is human-only: the operator re-enters the master passphrase at the CLI
//! (`ozone-studio vault reveal <label>`); the HTTP surface has no reveal at all.
//!
//! STORAGE: `{data_dir}/vault/vault.bin` = `OZVAULT1` ++ salt(16) ++ nonce(24) ++ XChaCha20-Poly1305(ciphertext of the JSON item list).
//! The key is Argon2id(passphrase, salt) (RFC 9106 default parameters of the `argon2` crate: m=19 MiB, t=2, p=1). The passphrase is never
//! stored. Every write re-encrypts the whole file under a FRESH nonce and replaces it atomically (tmp + rename), file mode 0600.
//! UNLOCK is in memory only, expires after an idle period (`OZONE_VAULT_UNLOCK_SECS`, default 900) and is zeroized on lock/expiry/drop.
//! AUDIT: append-only `{data_dir}/vault/audit.jsonl` — ts, action, label, who, outcome. NEVER a secret byte (tested).
//!
//! WHAT THIS IS NOT: the host's own INTERNAL TOKEN (`zsei_data/.internal_token`) authenticates the host to its own tool servers and pipelines at
//! boot, unattended — it cannot sit behind an interactive passphrase, so it stays a 0600 machine secret (see `internal_token_file_mode`). The
//! vault holds the OPERATOR's secrets (API keys, credentials, tokens, notes) that people or tools use on the operator's behalf.

use argon2::Argon2;
use chacha20poly1305::{aead::{Aead, KeyInit}, XChaCha20Poly1305, XNonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use zeroize::Zeroize;

const MAGIC: &[u8; 8] = b"OZVAULT1";
const MIN_PASSPHRASE_CHARS: usize = 12;
pub const MAX_LEASE_SECS: u64 = 300;
pub const KINDS: &[&str] = &["ApiKey", "Credential", "Token", "Note"];

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Clone, Serialize, Deserialize)]
struct Item {
    id: String,
    kind: String,
    label: String,
    secret: String,
    #[serde(default)]
    meta: serde_json::Value,
    created_at: u64,
    #[serde(default)]
    rotated_at: Option<u64>,
}

#[derive(Serialize, Deserialize, Default)]
struct Plain {
    items: Vec<Item>,
}

/// What `list` shows: everything but the secret.
#[derive(Serialize, Clone, Debug)]
pub struct ItemInfo {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub meta: serde_json::Value,
    pub created_at: u64,
    pub rotated_at: Option<u64>,
}

struct Unlocked {
    key: [u8; 32],
    salt: [u8; 16],
    plain: Plain,
    last_used: Instant,
}

impl Drop for Unlocked {
    fn drop(&mut self) {
        self.key.zeroize();
        for it in self.plain.items.iter_mut() {
            it.secret.zeroize();
        }
    }
}

struct Lease {
    label: String,
    expires: Instant,
    purpose: String,
}

pub struct Vault {
    dir: PathBuf,
    unlocked: Mutex<Option<Unlocked>>,
    leases: Mutex<HashMap<String, Lease>>,
    failures: Mutex<Vec<Instant>>,
}

fn derive(passphrase: &str, salt: &[u8; 16]) -> Result<[u8; 32], String> {
    let mut key = [0u8; 32];
    Argon2::default().hash_password_into(passphrase.as_bytes(), salt, &mut key).map_err(|e| format!("key derivation failed: {e}"))?;
    Ok(key)
}

fn encrypt(key: &[u8; 32], salt: &[u8; 16], plain: &Plain) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let mut json = serde_json::to_vec(plain).map_err(|e| e.to_string())?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let ct = cipher.encrypt(XNonce::from_slice(&nonce), json.as_ref()).map_err(|_| "encryption failed".to_string())?;
    json.zeroize();
    let mut out = Vec::with_capacity(8 + 16 + 24 + ct.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

fn decrypt(passphrase: &str, bytes: &[u8]) -> Result<([u8; 32], [u8; 16], Plain), String> {
    if bytes.len() < 8 + 16 + 24 + 16 || &bytes[..8] != MAGIC {
        return Err("not a vault file".to_string());
    }
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&bytes[8..24]);
    let nonce = &bytes[24..48];
    let key = derive(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let mut json = cipher.decrypt(XNonce::from_slice(nonce), &bytes[48..]).map_err(|_| "wrong passphrase or corrupt vault".to_string())?;
    let plain: Plain = serde_json::from_slice(&json).map_err(|e| format!("vault content unreadable: {e}"))?;
    json.zeroize();
    Ok((key, salt, plain))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let tmp = path.with_extension("bin.tmp");
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

impl Vault {
    pub fn new(data_dir: &Path) -> Self {
        Vault { dir: data_dir.join("vault"), unlocked: Mutex::new(None), leases: Mutex::new(HashMap::new()), failures: Mutex::new(Vec::new()) }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("vault.bin")
    }

    /// Append one audit row. Never takes a secret: callers pass label/outcome only.
    pub fn audit(&self, action: &str, label: &str, who: &str, outcome: &str) {
        use std::io::Write;
        let _ = std::fs::create_dir_all(&self.dir);
        let row = serde_json::json!({ "ts": now_secs(), "action": action, "label": label, "who": who, "outcome": outcome });
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("audit.jsonl")) {
            let _ = writeln!(f, "{row}");
        }
    }

    pub fn audit_tail(&self, n: usize) -> Vec<serde_json::Value> {
        let rows: Vec<serde_json::Value> = crate::durable_write::read_jsonl(self.dir.join("audit.jsonl"));   // 2026-11-27: lossy + counted reader
        rows.into_iter().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect()
    }

    pub fn exists(&self) -> bool {
        self.file().exists()
    }

    fn idle_limit() -> Duration {
        Duration::from_secs(std::env::var("OZONE_VAULT_UNLOCK_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(900))
    }

    /// Drop the unlock when idle too long. Called by every operation.
    fn expire(&self) {
        let mut g = self.unlocked.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref().map(|u| u.last_used.elapsed() > Self::idle_limit()).unwrap_or(false) {
            *g = None;
            drop(g);
            self.audit("lock", "", "system", "idle-expired");
        }
    }

    pub fn is_unlocked(&self) -> bool {
        self.expire();
        self.unlocked.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    fn throttle(&self) -> Result<(), String> {
        let mut f = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        f.retain(|t| t.elapsed() < Duration::from_secs(60));
        if f.len() >= 5 {
            return Err("too many failed attempts — wait a minute".to_string());
        }
        Ok(())
    }

    pub fn init(&self, passphrase: &str, who: &str) -> Result<(), String> {
        if passphrase.chars().count() < MIN_PASSPHRASE_CHARS {
            return Err(format!("the master passphrase needs at least {MIN_PASSPHRASE_CHARS} characters"));
        }
        if self.exists() {
            self.audit("init", "", who, "refused: vault already exists");
            return Err("a vault already exists here — it is never overwritten".to_string());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let mut salt = [0u8; 16];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        let key = derive(passphrase, &salt)?;
        let plain = Plain::default();
        write_atomic(&self.file(), &encrypt(&key, &salt, &plain)?)?;
        *self.unlocked.lock().unwrap_or_else(|e| e.into_inner()) = Some(Unlocked { key, salt, plain, last_used: Instant::now() });
        self.audit("init", "", who, "ok");
        Ok(())
    }

    pub fn unlock(&self, passphrase: &str, who: &str) -> Result<(), String> {
        self.throttle().map_err(|e| {
            self.audit("unlock", "", who, "refused: throttled");
            e
        })?;
        let bytes = std::fs::read(self.file()).map_err(|_| "no vault here yet — run init".to_string())?;
        match decrypt(passphrase, &bytes) {
            Ok((key, salt, plain)) => {
                *self.unlocked.lock().unwrap_or_else(|e| e.into_inner()) = Some(Unlocked { key, salt, plain, last_used: Instant::now() });
                self.audit("unlock", "", who, "ok");
                Ok(())
            }
            Err(e) => {
                self.failures.lock().unwrap_or_else(|e| e.into_inner()).push(Instant::now());
                self.audit("unlock", "", who, "failed");
                Err(e)
            }
        }
    }

    pub fn lock(&self, who: &str) {
        *self.unlocked.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.leases.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.audit("lock", "", who, "ok");
    }

    fn with_unlocked<T>(&self, f: impl FnOnce(&mut Unlocked) -> Result<T, String>) -> Result<T, String> {
        self.expire();
        let mut g = self.unlocked.lock().unwrap_or_else(|e| e.into_inner());
        let u = g.as_mut().ok_or_else(|| "the vault is locked — unlock it first".to_string())?;
        u.last_used = Instant::now();
        f(u)
    }

    fn persist(&self, u: &Unlocked) -> Result<(), String> {
        write_atomic(&self.file(), &encrypt(&u.key, &u.salt, &u.plain)?)
    }

    /// Store a secret (a second `set` for the same label is a ROTATION: new secret, `rotated_at` stamped). Returns the item id.
    pub fn set(&self, kind: &str, label: &str, secret: &str, meta: serde_json::Value, who: &str) -> Result<String, String> {
        if !KINDS.contains(&kind) {
            return Err(format!("kind must be one of {}", KINDS.join(" | ")));
        }
        let label = label.trim();
        if label.is_empty() || label.len() > 120 {
            return Err("label must be 1..120 characters".to_string());
        }
        if secret.is_empty() {
            return Err("an empty secret is not stored".to_string());
        }
        // LABEL GUARD (2026-12-01; the first live `vault set` stored the OpenRouter key AS ITS LABEL, so the audit row carried the key in plain
        // text and `provider_env_for_pipelines` skipped it): the label is a NAME, never the secret. A refused label is NOT written to the audit.
        if label == secret.trim() {
            self.audit("set", "(label withheld: it equals the secret)", who, "refused");
            return Err("the label equals the secret: the label is a NAME (e.g. OPENROUTER_API_KEY); the secret is typed at the prompt".to_string());
        }
        if kind == "ApiKey" && !is_env_var_name(label) {
            self.audit("set", "(label withheld: not an environment-variable name)", who, "refused");
            return Err("an ApiKey label must be the environment-variable name the host reads (A-Z, 0-9, _; e.g. OPENROUTER_API_KEY)".to_string());
        }
        let r = self.with_unlocked(|u| {
            let id;
            if let Some(it) = u.plain.items.iter_mut().find(|i| i.label == label) {
                it.secret.zeroize();
                it.secret = secret.to_string();
                it.kind = kind.to_string();
                it.meta = meta;
                it.rotated_at = Some(now_secs());
                id = it.id.clone();
            } else {
                let mut raw = [0u8; 8];
                rand::rngs::OsRng.fill_bytes(&mut raw);
                id = hex::encode(raw);
                u.plain.items.push(Item { id: id.clone(), kind: kind.to_string(), label: label.to_string(), secret: secret.to_string(), meta, created_at: now_secs(), rotated_at: None });
            }
            self.persist(u)?;
            Ok(id)
        });
        self.audit("set", label, who, if r.is_ok() { "ok" } else { "failed" });
        r
    }

    pub fn list(&self) -> Result<Vec<ItemInfo>, String> {
        self.with_unlocked(|u| {
            Ok(u.plain.items.iter().map(|i| ItemInfo { id: i.id.clone(), kind: i.kind.clone(), label: i.label.clone(), meta: i.meta.clone(), created_at: i.created_at, rotated_at: i.rotated_at }).collect())
        })
    }

    pub fn delete(&self, label: &str, who: &str) -> Result<(), String> {
        let r = self.with_unlocked(|u| {
            let before = u.plain.items.len();
            u.plain.items.retain(|i| i.label != label);
            if u.plain.items.len() == before {
                return Err("no such label".to_string());
            }
            self.persist(u)
        });
        self.audit("delete", label, who, if r.is_ok() { "ok" } else { "failed" });
        r
    }

    /// Delete by item id (shown by `list`): removes an item whose label must not be typed or logged again (e.g. a secret stored as its label).
    /// The audit row names the id only.
    pub fn delete_id(&self, id: &str, who: &str) -> Result<(), String> {
        let r = self.with_unlocked(|u| {
            let before = u.plain.items.len();
            u.plain.items.retain(|i| i.id != id);
            if u.plain.items.len() == before {
                return Err("no such id".to_string());
            }
            self.persist(u)
        });
        self.audit("delete", &format!("id:{id}"), who, if r.is_ok() { "ok" } else { "failed" });
        r
    }

    /// The ONLY way tooling touches a secret: a single-use token that expires in at most `MAX_LEASE_SECS`. The token is not the secret.
    pub fn lease(&self, label: &str, ttl_secs: u64, purpose: &str, who: &str) -> Result<(String, u64), String> {
        let ttl = ttl_secs.clamp(1, MAX_LEASE_SECS);
        let exists = self.with_unlocked(|u| Ok(u.plain.items.iter().any(|i| i.label == label)))?;
        if !exists {
            self.audit("lease", label, who, "failed: no such label");
            return Err("no such label".to_string());
        }
        let mut raw = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut raw);
        let token = hex::encode(raw);
        let mut l = self.leases.lock().unwrap_or_else(|e| e.into_inner());
        l.retain(|_, v| v.expires > Instant::now());
        l.insert(token.clone(), Lease { label: label.to_string(), expires: Instant::now() + Duration::from_secs(ttl), purpose: purpose.chars().take(200).collect() });
        drop(l);
        self.audit("lease", label, who, &format!("ok ttl={ttl}s purpose={}", purpose.chars().take(80).collect::<String>()));
        Ok((token, now_secs() + ttl))
    }

    /// Exchange a lease token for the secret, once. Host-internal callers only (the HTTP route demands the internal token).
    pub fn redeem(&self, token: &str, who: &str) -> Result<(String, String), String> {
        let lease = {
            let mut l = self.leases.lock().unwrap_or_else(|e| e.into_inner());
            l.remove(token)
        };
        let Some(lease) = lease else {
            self.audit("redeem", "", who, "refused: unknown, used or expired token");
            return Err("unknown, already used or expired lease".to_string());
        };
        if lease.expires <= Instant::now() {
            self.audit("redeem", &lease.label, who, "refused: expired");
            return Err("the lease has expired".to_string());
        }
        let r = self.with_unlocked(|u| u.plain.items.iter().find(|i| i.label == lease.label).map(|i| i.secret.clone()).ok_or_else(|| "the secret no longer exists".to_string()));
        let outcome = if r.is_ok() { format!("ok purpose={}", lease.purpose.chars().take(80).collect::<String>()) } else { "failed".to_string() };
        self.audit("redeem", &lease.label, who, &outcome);
        r.map(|s| (lease.label, s))
    }

    /// PROVIDER KEYS FOR THE HOST'S OWN PIPELINES (config key migration; written 2026-11-23, NOT yet built/tested): `ApiKey` items whose label is an environment-variable name
    /// (e.g. `OPENROUTER_API_KEY`, the name `[models] api_key_env` points at) are handed to a pipeline CHILD process as that variable — only when the vault is unlocked and the
    /// host's own environment does not already set it. Every hand-over is a lease + redeem and is audited (label and purpose only, never the secret); a locked vault yields nothing
    /// (the pipeline then fails loudly on the missing key, exactly as before). The value goes straight into the child's environment and is never logged.
    pub fn provider_env_for_pipelines(&self, who: &str) -> Vec<(String, String)> {
        let Ok(items) = self.list() else { return Vec::new() };
        let mut out = Vec::new();
        for it in items {
            let ok_name = !it.label.is_empty() && it.label.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false) && it.label.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            if it.kind != "ApiKey" || !ok_name || std::env::var(&it.label).map(|v| !v.is_empty()).unwrap_or(false) {
                continue;
            }
            if let Ok((tok, _)) = self.lease(&it.label, 5, "host pipeline provider key", who) {
                if let Ok((label, secret)) = self.redeem(&tok, who) {
                    out.push((label, secret));
                }
            }
        }
        out
    }

    /// Human-only plaintext reveal: decrypts the file afresh with the passphrase the operator just typed (independent of any unlock).
    pub fn reveal_with_passphrase(&self, label: &str, passphrase: &str) -> Result<String, String> {
        self.throttle()?;
        let bytes = std::fs::read(self.file()).map_err(|_| "no vault here yet".to_string())?;
        match decrypt(passphrase, &bytes) {
            Ok((mut key, _salt, plain)) => {
                key.zeroize();
                self.audit("reveal", label, "operator-cli", "ok");
                plain.items.iter().find(|i| i.label == label).map(|i| i.secret.clone()).ok_or_else(|| "no such label".to_string())
            }
            Err(e) => {
                self.failures.lock().unwrap_or_else(|e| e.into_inner()).push(Instant::now());
                self.audit("reveal", label, "operator-cli", "failed");
                Err(e)
            }
        }
    }
}

/// Process-wide vault over the host's data dir.
/// An environment-variable name as the host's `[models] api_key_env` uses it: an uppercase letter, then A-Z / 0-9 / `_`, at most 64 characters.
pub fn is_env_var_name(s: &str) -> bool {
    s.len() <= 64 && s.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false) && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

pub fn global() -> &'static Vault {
    static V: std::sync::OnceLock<Vault> = std::sync::OnceLock::new();
    V.get_or_init(|| Vault::new(Path::new(&std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()))))
}

/// The host's machine token file mode (it must not be group/world readable). `None` = no such file / not unix.
pub fn internal_token_file_mode(data_dir: &Path) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(data_dir.join(".internal_token")).ok().map(|m| m.permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    {
        let _ = data_dir;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vault-test-{tag}-{}-{}", std::process::id(), now_secs()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip_wrong_passphrase_and_no_plaintext_on_disk() {
        let d = tmp("rt");
        let v = Vault::new(&d);
        v.init("correct horse battery", "t").unwrap();
        v.set("ApiKey", "OPENROUTER_API_KEY", "sk-SECRET-VALUE-12345", serde_json::json!({}), "t").unwrap();
        v.lock("t");
        assert!(v.list().is_err(), "locked");
        assert!(v.unlock("wrong passphrase here", "t").is_err());
        v.unlock("correct horse battery", "t").unwrap();
        assert_eq!(v.list().unwrap().len(), 1);
        // grep the whole vault dir for the secret: ciphertext only, and the audit file carries no secret bytes
        for e in std::fs::read_dir(d.join("vault")).unwrap() {
            let bytes = std::fs::read(e.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("SECRET-VALUE"), "secret found in plaintext");
        }
        assert!(v.reveal_with_passphrase("OPENROUTER_API_KEY", "correct horse battery").unwrap().contains("SECRET-VALUE"));
        assert!(v.reveal_with_passphrase("OPENROUTER_API_KEY", "nope nope nope nope").is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(d.join("vault/vault.bin")).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn provider_keys_reach_pipelines_only_when_unlocked_named_like_env_vars_and_not_already_set() {
        let d = tmp("provenv");
        let v = Vault::new(&d);
        v.init("correct horse battery", "t").unwrap();
        v.set("ApiKey", "OZ_TEST_PROVIDER_KEY_A", "secret-a", serde_json::json!({}), "t").unwrap();
        v.set("ApiKey", "OZ_TEST_PROVIDER_KEY_B", "secret-b", serde_json::json!({}), "t").unwrap();
        assert!(v.set("ApiKey", "not an env name", "secret-c", serde_json::json!({}), "t").is_err(), "an ApiKey label must be an env-var name");
        v.set("Token", "not an env name", "secret-c", serde_json::json!({}), "t").unwrap(); // other kinds keep free-form labels; never handed to pipelines
        v.set("Note", "OZ_TEST_NOTE", "secret-d", serde_json::json!({}), "t").unwrap();
        std::env::set_var("OZ_TEST_PROVIDER_KEY_B", "already-set");
        let got = v.provider_env_for_pipelines("t");
        assert_eq!(got, vec![("OZ_TEST_PROVIDER_KEY_A".to_string(), "secret-a".to_string())], "only the unset, env-named ApiKey");
        v.lock("t");
        assert!(v.provider_env_for_pipelines("t").is_empty(), "a locked vault yields nothing");
        let a = std::fs::read_to_string(d.join("vault/audit.jsonl")).unwrap();
        assert!(!a.contains("secret-a"), "audit never holds a secret");
        std::env::remove_var("OZ_TEST_PROVIDER_KEY_B");
    }

    #[test]
    fn lease_is_single_use_and_expires_and_init_never_overwrites() {
        let d = tmp("lease");
        let v = Vault::new(&d);
        v.init("correct horse battery", "t").unwrap();
        assert!(v.init("another passphrase!!", "t").is_err());
        v.set("Token", "t1", "tok-abc", serde_json::json!({}), "t").unwrap();
        let (tok, _) = v.lease("t1", 5, "test", "t").unwrap();
        assert_eq!(v.redeem(&tok, "tool").unwrap().1, "tok-abc");
        assert!(v.redeem(&tok, "tool").is_err(), "single use");
        assert!(v.lease("missing", 5, "x", "t").is_err());
        // an expired lease is refused
        let (tok2, _) = v.lease("t1", 1, "test", "t").unwrap();
        v.leases.lock().unwrap().get_mut(&tok2).unwrap().expires = Instant::now() - Duration::from_secs(1);
        assert!(v.redeem(&tok2, "tool").is_err());
        // ttl is clamped
        let (_t, until) = v.lease("t1", 99999, "x", "t").unwrap();
        assert!(until <= now_secs() + MAX_LEASE_SECS + 1);
        // audit never holds a secret
        let a = std::fs::read_to_string(d.join("vault/audit.jsonl")).unwrap();
        assert!(!a.contains("tok-abc"));
    }

    #[test]
    fn rotation_stamps_and_short_passphrase_is_refused() {
        let d = tmp("rot");
        let v = Vault::new(&d);
        assert!(v.init("short", "t").is_err());
        v.init("correct horse battery", "t").unwrap();
        v.set("ApiKey", "K", "one", serde_json::json!({}), "t").unwrap();
        v.set("ApiKey", "K", "two", serde_json::json!({}), "t").unwrap();
        let l = v.list().unwrap();
        assert_eq!(l.len(), 1);
        assert!(l[0].rotated_at.is_some());
        assert!(v.set("Nope", "k2", "x", serde_json::json!({}), "t").is_err());
    }

    #[test]
    fn a_secret_typed_as_the_label_is_refused_and_never_audited_and_delete_id_names_only_the_id() {
        // the 2026-11-25 incident: `vault set ApiKey <the key>` stored the key as its label and the audit row carried it in plain text
        let d = tmp("label");
        let v = Vault::new(&d);
        v.init("correct horse battery", "t").unwrap();
        assert!(v.set("ApiKey", "sk-or-v1-LEAKED0123456789", "sk-or-v1-LEAKED0123456789", serde_json::json!({}), "t").is_err());
        assert!(v.set("Note", "sk-or-v1-LEAKED0123456789", "sk-or-v1-LEAKED0123456789", serde_json::json!({}), "t").is_err(), "label == secret, any kind");
        assert!(v.set("ApiKey", "sk-or-v1-LEAKED0123456789", "real-secret", serde_json::json!({}), "t").is_err(), "a key-shaped ApiKey label");
        let id = v.set("ApiKey", "OPENROUTER_API_KEY", "real-secret", serde_json::json!({}), "t").unwrap();
        v.delete_id(&id, "t").unwrap();
        assert!(v.list().unwrap().is_empty());
        let a = std::fs::read_to_string(d.join("vault/audit.jsonl")).unwrap();
        assert!(!a.contains("LEAKED"), "a refused label is never written to the audit");
        assert!(!a.contains("real-secret"));
        assert!(a.contains(&format!("id:{id}")));
    }
}
