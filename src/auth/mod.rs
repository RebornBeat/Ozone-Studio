//! Authentication system
//!
//! Based on Section 4 of the specification.
//!
//! Uses Ed25519 signatures for challenge-response authentication.
//! No passwords - cryptographic key pairs only.

use crate::config::AuthConfig;
use crate::types::{UserID, DeviceID, OzoneError, OzoneResult};
use crate::types::auth::{User, Session, DeviceRegistration, DeviceType, AuthChallenge};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

/// One device KEY the host knows about (operator 2026-11-12: a strict host must not enrol an unknown key by itself). Durable, in
/// `<keystore>/key_registry.json` (the in-memory user table is rebuilt on every boot, so approval has to live on disk).
/// `status`: `approved` | `pending` | `revoked`. `operator`: this key's session may approve/revoke other keys (the key that was enrolled first,
/// or one an operator marked). A session for a pending or revoked key is never issued.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyEntry {
    pub public_key_hex: String,
    pub status: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub operator: bool,
    #[serde(default)]
    pub first_seen: u64,
    #[serde(default)]
    pub decided_at: u64,
    #[serde(default)]
    pub decided_by: String,
    #[serde(default)]
    pub origin: String,
    /// Device profile on the PERSISTED key entry (2026-11-26, moved from pipeline 34 DeviceRegister; the in-memory users map is rebuilt on
    /// every authenticate, so a profile kept there would be lost on restart). Empty = not stated (never a guessed type).
    #[serde(default)]
    pub device_type: String,
    /// At most one key is primary; setting one clears the others.
    #[serde(default)]
    pub primary: bool,
}

/// The error prefix a client recognises: the key signed correctly but the operator has not approved it yet.
pub const PENDING_APPROVAL: &str = "PENDING_APPROVAL";

/// Authentication system
pub struct AuthSystem {
    /// Configuration
    config: AuthConfig,
    
    /// Registered users
    users: Arc<RwLock<HashMap<UserID, User>>>,
    
    /// Active sessions
    sessions: Arc<RwLock<HashMap<Vec<u8>, Session>>>,
    
    /// Pending challenges
    challenges: Arc<RwLock<HashMap<Vec<u8>, AuthChallenge>>>,
    
    /// Next user ID
    next_user_id: Arc<RwLock<UserID>>,
    
    /// Next device ID
    next_device_id: Arc<RwLock<DeviceID>>,

    /// Known device keys and whether the operator approved them (durable).
    registry: Arc<RwLock<HashMap<String, KeyEntry>>>,
    registry_path: PathBuf,
}

impl AuthSystem {
    /// Create new auth system
    pub fn new(config: &AuthConfig) -> OzoneResult<Self> {
        // Ensure keystore directory exists
        std::fs::create_dir_all(&config.keystore_path)
            .map_err(|e| OzoneError::AuthError(format!("Failed to create keystore: {}", e)))?;
        
        let registry_path = PathBuf::from(&config.keystore_path).join("key_registry.json");
        let mut registry: HashMap<String, KeyEntry> = HashMap::new();
        match std::fs::read_to_string(&registry_path) {
            Ok(text) => match serde_json::from_str::<Vec<KeyEntry>>(&text) {
                Ok(rows) => {
                    for r in rows {
                        registry.insert(r.public_key_hex.clone(), r);
                    }
                }
                // An unreadable registry is never an open door: fail the boot loudly rather than start with "no keys known" (which on a
                // strict host would let the first key in as the operator).
                Err(e) => {
                    return Err(OzoneError::AuthError(format!(
                        "key registry {} does not parse ({e}); fix or move it — the host will not start with an unreadable key registry",
                        registry_path.display()
                    )))
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(OzoneError::AuthError(format!("key registry unreadable: {e}"))),
        }
        // Operator pre-approval: OZONE_APPROVED_KEYS = comma-separated public keys (hex). Seeds approved operator keys without any UI.
        if let Ok(list) = std::env::var("OZONE_APPROVED_KEYS") {
            for k in list.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()) {
                registry.entry(k.clone()).and_modify(|e| e.status = "approved".into()).or_insert(KeyEntry {
                    public_key_hex: k,
                    status: "approved".into(),
                    name: "pre-approved (OZONE_APPROVED_KEYS)".into(),
                    operator: true,
                    first_seen: now_secs(),
                    decided_at: now_secs(),
                    decided_by: "env".into(),
                    origin: "OZONE_APPROVED_KEYS".into(),
                    device_type: String::new(),   // not stated (never a guessed type)
                    primary: false,
                });
            }
        }
        Ok(Self {
            config: config.clone(),
            users: Arc::new(RwLock::new(HashMap::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            challenges: Arc::new(RwLock::new(HashMap::new())),
            next_user_id: Arc::new(RwLock::new(1)),
            next_device_id: Arc::new(RwLock::new(1)),
            registry: Arc::new(RwLock::new(registry)),
            registry_path,
        })
    }

    fn persist_registry(&self, map: &HashMap<String, KeyEntry>) -> OzoneResult<()> {
        let mut rows: Vec<&KeyEntry> = map.values().collect();
        rows.sort_by(|a, b| a.first_seen.cmp(&b.first_seen).then(a.public_key_hex.cmp(&b.public_key_hex)));
        let text = serde_json::to_string_pretty(&rows).map_err(|e| OzoneError::AuthError(format!("key registry serialize: {e}")))?;
        let tmp = self.registry_path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp).map_err(|e| OzoneError::AuthError(format!("key registry unwritable: {e}")))?;
            f.write_all(text.as_bytes()).map_err(|e| OzoneError::AuthError(format!("key registry unwritable: {e}")))?;
            f.sync_all().map_err(|e| OzoneError::AuthError(format!("key registry unwritable: {e}")))?;
        }
        std::fs::rename(&tmp, &self.registry_path).map_err(|e| OzoneError::AuthError(format!("key registry unwritable: {e}")))
    }

    /// The key gate (after the signature proved possession of the key). `require_approval` = a strict host whose setup is complete.
    /// Approved -> proceed. Pending/revoked -> refuse. Unknown: not strict -> enrol approved (the first key ever becomes an operator key);
    /// strict and the registry has NO approved key yet (a host upgraded from the auto-enrol build) -> trust-on-first-use, logged loudly, that
    /// key is the operator; strict otherwise -> record PENDING and refuse until an operator approves it. A registry write failure refuses too.
    async fn gate_key(&self, public_key: &[u8], require_approval: bool) -> OzoneResult<()> {
        let hex_key = hex::encode(public_key);
        let now = now_secs();
        let mut reg = self.registry.write().await;
        match reg.get(&hex_key).map(|e| e.status.clone()) {
            Some(st) if st == "approved" => Ok(()),
            Some(st) if st == "revoked" => Err(OzoneError::AuthError(format!(
                "KEY_REVOKED: the operator revoked this device key ({}…)",
                &hex_key[..hex_key.len().min(16)]
            ))),
            Some(_) => Err(OzoneError::AuthError(pending_message(&hex_key))),
            None => {
                let approved_count = reg.values().filter(|e| e.status == "approved").count();
                let (status, origin, operator) = if !require_approval {
                    ("approved", "auto-enrolled (setup incomplete or non-strict host)", approved_count == 0)
                } else if approved_count == 0 {
                    ("approved", "trust-on-first-use: first key on a strict host with an empty key registry", true)
                } else {
                    ("pending", "unknown key on a strict host — awaiting operator approval", false)
                };
                reg.insert(
                    hex_key.clone(),
                    KeyEntry {
                        public_key_hex: hex_key.clone(),
                        status: status.into(),
                        name: String::new(),
                        operator,
                        first_seen: now,
                        decided_at: if status == "approved" { now } else { 0 },
                        decided_by: if status == "approved" { "host".into() } else { String::new() },
                        origin: origin.into(),
                        device_type: String::new(),
                        primary: false,
                    },
                );
                if let Err(e) = self.persist_registry(&reg) {
                    reg.remove(&hex_key);
                    return Err(e);
                }
                if status == "approved" {
                    if require_approval {
                        tracing::warn!(key = %&hex_key[..16.min(hex_key.len())], "auth: {origin} — this key is now the operator key; verify it is yours");
                    }
                    Ok(())
                } else {
                    tracing::warn!(key = %&hex_key[..16.min(hex_key.len())], "auth: unknown device key recorded as PENDING — approve it in the UI or with the internal-token route");
                    Err(OzoneError::AuthError(pending_message(&hex_key)))
                }
            }
        }
    }

    /// Set a key's device profile (name, device type, primary) — persisted with the key registry. `None` leaves a field as is; an empty name
    /// or type is refused (clear it by naming it). Primary = true clears it on every other key. Key = hex or a unique 8+ character prefix.
    pub async fn set_key_profile(&self, key_ref: &str, name: Option<String>, device_type: Option<String>, primary: Option<bool>) -> OzoneResult<KeyEntry> {
        let key_ref = key_ref.trim().to_lowercase();
        if key_ref.len() < 8 { return Err(OzoneError::AuthError("give at least 8 characters of the key".into())); }
        if name.as_deref().map_or(false, |n| n.trim().is_empty()) || device_type.as_deref().map_or(false, |t| t.trim().is_empty()) {
            return Err(OzoneError::AuthError("an empty name or device type is refused".into()));
        }
        let mut reg = self.registry.write().await;
        let hits: Vec<String> = reg.keys().filter(|k| k.starts_with(&key_ref)).cloned().collect();
        let key = match hits.as_slice() {
            [one] => one.clone(),
            [] => return Err(OzoneError::NotFound(format!("no key starting with {key_ref}"))),
            _ => return Err(OzoneError::AuthError("that prefix matches several keys; give more characters".into())),
        };
        let before = reg.clone();
        if primary == Some(true) { for e in reg.values_mut() { e.primary = false; } }
        if let Some(e) = reg.get_mut(&key) {
            if let Some(n) = name { e.name = n.trim().to_string(); }
            if let Some(t) = device_type { e.device_type = t.trim().to_string(); }
            if let Some(p) = primary { e.primary = p; }
        }
        if let Err(e) = self.persist_registry(&reg) { *reg = before; return Err(e); }
        Ok(reg.get(&key).cloned().expect("key present"))
    }

    /// The device and key entry behind a live session ("which device is this").
    pub async fn current_device(&self, token: &[u8]) -> OzoneResult<(crate::types::auth::DeviceRegistration, Option<KeyEntry>)> {
        let session = self.validate_session(token).await?;
        let users = self.users.read().await;
        let dev = users.get(&session.user_id).and_then(|u| u.registered_devices.iter().find(|d| d.device_id == session.device_id).cloned())
            .ok_or_else(|| OzoneError::NotFound(format!("device {} of user {} not found", session.device_id, session.user_id)))?;
        drop(users);
        let entry = self.registry.read().await.get(&hex::encode(&dev.public_key)).cloned();
        Ok((dev, entry))
    }

    /// Every user (replaces the 1..1000 id scan in `/devices`, a hidden cap).
    pub async fn all_users(&self) -> Vec<User> {
        let mut v: Vec<User> = self.users.read().await.values().cloned().collect();
        v.sort_by_key(|u| u.user_id);
        v
    }

    /// Every known key (pending first, then by first sight).
    pub async fn list_keys(&self) -> Vec<KeyEntry> {
        let mut v: Vec<KeyEntry> = self.registry.read().await.values().cloned().collect();
        v.sort_by(|a, b| (a.status != "pending").cmp(&(b.status != "pending")).then(a.first_seen.cmp(&b.first_seen)));
        v
    }

    /// Approve or revoke one key (hex or a unique prefix of at least 8 characters). Revoking also ends that key's live sessions.
    pub async fn decide_key(&self, key_ref: &str, approve: bool, name: Option<String>, operator: bool, by: &str) -> OzoneResult<KeyEntry> {
        let key_ref = key_ref.trim().to_lowercase();
        if key_ref.len() < 8 {
            return Err(OzoneError::AuthError("give at least 8 characters of the key".into()));
        }
        let mut reg = self.registry.write().await;
        let hits: Vec<String> = reg.keys().filter(|k| k.starts_with(&key_ref)).cloned().collect();
        let key = match hits.as_slice() {
            [one] => one.clone(),
            [] => return Err(OzoneError::NotFound(format!("no key starting with {key_ref}"))),
            _ => return Err(OzoneError::AuthError("that prefix matches several keys; give more characters".into())),
        };
        // The LAST approved operator key can neither be revoked nor demoted: nothing would be left to approve other keys (the internal-token
        // route still can, but an operator should never have to rely on it). Approve another operator key first.
        if let Some(e) = reg.get(&key) {
            if e.status == "approved" && e.operator && (!approve || !operator) {
                let others = reg.values().filter(|x| x.public_key_hex != key && x.status == "approved" && x.operator).count();
                if others == 0 {
                    return Err(OzoneError::AuthError(
                        "this is the last approved operator key: approve another operator key first, then revoke or demote this one".into(),
                    ));
                }
            }
        }
        let before = reg.get(&key).cloned();
        if let Some(e) = reg.get_mut(&key) {
            e.status = if approve { "approved".into() } else { "revoked".into() };
            e.decided_at = now_secs();
            e.decided_by = by.to_string();
            if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
                e.name = n;
            }
            if approve {
                e.operator = operator;
            } else {
                e.operator = false;
            }
        }
        if let Err(e) = self.persist_registry(&reg) {
            if let Some(b) = before {
                reg.insert(key, b);
            }
            return Err(e);
        }
        let entry = reg.get(&key).cloned().ok_or_else(|| OzoneError::NotFound("key vanished".into()))?;
        drop(reg);
        if !approve {
            let raw = hex::decode(&key).unwrap_or_default();
            let uid = {
                let users = self.users.read().await;
                users.values().find(|u| u.public_key == raw).map(|u| u.user_id)
            };
            if let Some(uid) = uid {
                self.sessions.write().await.retain(|_, s| s.user_id != uid);
            }
        }
        Ok(entry)
    }

    /// Does this session belong to an approved OPERATOR key? (Pairing sessions and agent keys are not operators.)
    pub async fn session_is_operator(&self, token: &[u8]) -> bool {
        let uid = match self.sessions.read().await.get(token) {
            Some(s) => s.user_id,
            None => return false,
        };
        let key_hex = match self.users.read().await.get(&uid) {
            Some(u) => hex::encode(&u.public_key),
            None => return false,
        };
        self.registry.read().await.get(&key_hex).map(|e| e.status == "approved" && e.operator).unwrap_or(false)
    }
    
    /// Create authentication challenge
    pub async fn create_challenge(&self, public_key: &[u8]) -> OzoneResult<AuthChallenge> {
        // Generate random challenge
        let mut challenge_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut challenge_bytes);
        
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let challenge = AuthChallenge {
            challenge_id: rand::random(),
            challenge: challenge_bytes.to_vec(),
            nonce: challenge_bytes,
            public_key: public_key.to_vec(),
            created_at: now,
            expires_at: now + self.config.challenge_expiry_secs,
        };
        
        // Store challenge
        self.challenges.write().await
            .insert(public_key.to_vec(), challenge.clone());
        
        Ok(challenge)
    }
    
    /// Authenticate with signed challenge, key gate OFF (the key is enrolled as approved). Strict hosts use `authenticate_gated`.
    pub async fn authenticate(
        &self,
        public_key: &[u8],
        signature: &[u8],
    ) -> OzoneResult<Session> {
        self.authenticate_gated(public_key, signature, false).await
    }

    /// Authenticate with signed challenge. `require_approval` (a strict host with setup complete): an unknown key is recorded PENDING and
    /// refused (`PENDING_APPROVAL: …`) until the operator approves it.
    pub async fn authenticate_gated(
        &self,
        public_key: &[u8],
        signature: &[u8],
        require_approval: bool,
    ) -> OzoneResult<Session> {
        // Get pending challenge
        let challenge = self.challenges.write().await
            .remove(public_key)
            .ok_or_else(|| OzoneError::AuthError("No pending challenge".into()))?;
        
        // Check expiry
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        if now > challenge.expires_at {
            return Err(OzoneError::AuthError("Challenge expired".into()));
        }
        
        // Verify signature
        self.verify_signature(public_key, &challenge.challenge, signature)?;

        // Key gate: possession is proven; is this key APPROVED on this host?
        self.gate_key(public_key, require_approval).await?;
        
        // Get or create user
        let user = self.get_or_create_user(public_key).await?;
        
        // Get or create device for this public key
        let device_id = self.get_or_create_device(&user, public_key).await?;
        
        // Create session
        let mut session_token = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut session_token);
        
        let session = Session {
            session_id: rand::random(),
            session_token: session_token.to_vec(),
            token: session_token.to_vec(),
            user_id: user.user_id,
            device_id,
            created_at: now,
            expires_at: now + self.config.session_duration_secs,
            last_activity: now,
            active_workspace: None,
            active_project: None,
        };
        
        // Store session
        self.sessions.write().await
            .insert(session_token.to_vec(), session.clone());
        
        tracing::info!("User {} authenticated", user.user_id);
        
        Ok(session)
    }
    
    /// Verify Ed25519 signature
    fn verify_signature(
        &self,
        public_key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> OzoneResult<()> {
        // Parse public key
        let pk_bytes: [u8; 32] = public_key.try_into()
            .map_err(|_| OzoneError::AuthError("Invalid public key length".into()))?;
        
        let verifying_key = VerifyingKey::from_bytes(&pk_bytes)
            .map_err(|e| OzoneError::AuthError(format!("Invalid public key: {}", e)))?;
        
        // Parse signature
        let sig_bytes: [u8; 64] = signature.try_into()
            .map_err(|_| OzoneError::AuthError("Invalid signature length".into()))?;
        
        let sig = Signature::from_bytes(&sig_bytes);
        
        // Verify
        verifying_key.verify(message, &sig)
            .map_err(|_| OzoneError::AuthError("Invalid signature".into()))?;
        
        Ok(())
    }
    
    /// Get or create user by public key
    async fn get_or_create_user(&self, public_key: &[u8]) -> OzoneResult<User> {
        // Check if user exists
        let users = self.users.read().await;
        for user in users.values() {
            if user.public_key == public_key {
                return Ok(user.clone());
            }
        }
        drop(users);
        
        // Create new user
        let mut next_id = self.next_user_id.write().await;
        let user_id = *next_id;
        *next_id += 1;
        drop(next_id);
        
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let user = User {
            user_id,
            public_key: public_key.to_vec(),
            private_key_hash: Vec::new(),
            registered_devices: Vec::new(),
            devices: Vec::new(),
            workspaces: Vec::new(),
            permissions: crate::types::auth::Permissions::default(),
            contribution_score: 0.0,
            contribution_rank: None,
            contribution_count: 0,
            reputation: 0.5,
            created_at: now,
            last_login: now,
            last_seen: now,
        };
        
        self.users.write().await.insert(user_id, user.clone());
        // the person behind this id, for the jurisdictions they stated (jurisdiction/people.rs)
        crate::orchestrator::jurisdiction::people::note_user(user_id, public_key);

        tracing::info!("Created new user {}", user_id);
        
        Ok(user)
    }
    
    /// Get or create device for a user based on public key
    async fn get_or_create_device(&self, user: &User, public_key: &[u8]) -> OzoneResult<DeviceID> {
        // Check if device with this public key exists for user
        let users = self.users.read().await;
        if let Some(u) = users.get(&user.user_id) {
            for device in &u.registered_devices {
                if device.public_key == public_key {
                    return Ok(device.device_id);
                }
            }
        }
        drop(users);
        
        // Create new device
        let mut next_id = self.next_device_id.write().await;
        let device_id = *next_id;
        *next_id += 1;
        drop(next_id);
        
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let device = DeviceRegistration {
            device_id,
            device_name: format!("Device-{}", device_id),
            device_type: DeviceType::Custom("unknown".to_string()),
            public_key: public_key.to_vec(),
            registered_at: now,
            last_seen: now,
            status: crate::types::auth::DeviceStatus::Online,
            resource_contribution: crate::types::auth::ResourceAllocation::default(),
            capabilities: Vec::new(),
        };
        
        // Add device to user
        let mut users = self.users.write().await;
        if let Some(u) = users.get_mut(&user.user_id) {
            u.registered_devices.push(device);
        }
        
        tracing::info!("Created new device {} for user {}", device_id, user.user_id);
        
        Ok(device_id)
    }
    
    /// Validate session token
    pub async fn validate_session(&self, token: &[u8]) -> OzoneResult<Session> {
        let sessions = self.sessions.read().await;
        let session = sessions.get(token)
            .ok_or_else(|| OzoneError::AuthError("Invalid session".into()))?;
        
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        if now > session.expires_at {
            drop(sessions);
            self.sessions.write().await.remove(token);
            return Err(OzoneError::AuthError("Session expired".into()));
        }
        
        Ok(session.clone())
    }
    
    /// Update session activity
    pub async fn touch_session(&self, token: &[u8]) -> OzoneResult<()> {
        let mut sessions = self.sessions.write().await;
        let session = sessions.get_mut(token)
            .ok_or_else(|| OzoneError::AuthError("Invalid session".into()))?;
        
        session.last_activity = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        Ok(())
    }
    
    /// Logout (invalidate session)
    pub async fn logout(&self, token: &[u8]) -> OzoneResult<()> {
        self.sessions.write().await.remove(token);
        Ok(())
    }
    
    /// Get user by ID
    pub async fn get_user(&self, user_id: UserID) -> Option<User> {
        self.users.read().await.get(&user_id).cloned()
    }
    
    /// Register a device for a user
    pub async fn register_device(
        &self,
        user_id: UserID,
        device: DeviceRegistration,
    ) -> OzoneResult<DeviceID> {
        let mut users = self.users.write().await;
        let user = users.get_mut(&user_id)
            .ok_or_else(|| OzoneError::NotFound(format!("User {} not found", user_id)))?;

        let mut next_id = self.next_device_id.write().await;
        let device_id = *next_id;
        *next_id += 1;

        let mut device = device;
        device.device_id = device_id;

        user.registered_devices.push(device);

        Ok(device_id)
    }

    /// Create a session for a QR-paired device (see `crate::pairing`).
    ///
    /// The phone's approval is the factor; the paired device receives the
    /// returned session token exactly like an Ed25519-authenticated client.
    /// All pairing devices attach to one reserved owner so the multi-device
    /// registry (users → devices) stays coherent without inventing users.
    pub async fn create_pairing_session(
        &self,
        device_name: String,
        device_type: DeviceType,
    ) -> OzoneResult<Session> {
        // Reserved marker "key" — pairing devices hold session tokens, they
        // never authenticate by signature.
        const PAIRING_OWNER_KEY: &[u8] = b"ozone-pairing-owner-v1";

        let owner = self.get_or_create_user(PAIRING_OWNER_KEY).await?;
        let device_id = self.get_or_create_device(&owner, PAIRING_OWNER_KEY).await?;

        // Fill in the friendly name/type on the freshly created device.
        {
            let mut users = self.users.write().await;
            if let Some(u) = users.get_mut(&owner.user_id) {
                for d in u.registered_devices.iter_mut() {
                    if d.device_id == device_id && d.device_name.starts_with("Device-") {
                        d.device_name = device_name.clone();
                        d.device_type = device_type.clone();
                    }
                }
            }
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let mut session_token = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut session_token);

        let session = Session {
            session_id: rand::random(),
            session_token: session_token.to_vec(),
            token: session_token.to_vec(),
            user_id: owner.user_id,
            device_id,
            created_at: now,
            expires_at: now + self.config.session_duration_secs,
            last_activity: now,
            active_workspace: None,
            active_project: None,
        };

        self.sessions.write().await.insert(session_token.to_vec(), session.clone());

        tracing::info!(
            "Pairing session created for device {} (user {})",
            device_id,
            owner.user_id
        );

        Ok(session)
    }
}


fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn pending_message(hex_key: &str) -> String {
    format!(
        "{PENDING_APPROVAL}: this device key ({}…) signed correctly but the operator has not approved it on this host. Approve it in the UI (Pairing → Device keys) or with `ozone-cli devices approve {}`; until then no session is issued.",
        &hex_key[..hex_key.len().min(16)],
        &hex_key[..hex_key.len().min(16)]
    )
}
