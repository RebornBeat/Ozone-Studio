//! Per-instance jurisdiction POLICY surface.
//!
//! Hardening is not one fixed restriction. Every instance has its own agreements and requirements, so every enforcement point reads
//! THIS policy (durable, versioned, visible in the UI, changeable by the operator, shareable as a staged jurisdiction content file) instead
//! of hard-coded rules. The shipped defaults (`assets/jurisdiction/policy.default.json`, ON, operator opt-out) are content, not code: this
//! module contains no legal claim, only mechanism.
//!
//! Files under the data dir (`OZONE_ZSEI_DATA_DIR`, else `zsei_data`, like every other host-side reader):
//!   * `jurisdiction_policy.json`           — the live policy (latest version)
//!   * `jurisdiction_policy_history.jsonl`  — every saved version, append-only, never rotated
//!   * `jurisdiction_agreements.json`       — per-requirement acceptance (re-asked when a requirement's version/text changes)
//!   * `jurisdiction_outbound_approvals.jsonl` — operator approvals of outbound transfers (append-only)
//!   * `jurisdiction_decisions.jsonl`       — append-only decision log: entry point, hashes, rule conditions, policy/rules version, outcome.
//!                                            NEVER holds request content, file text or personal data — only hashes and rule vocabulary.
//!
//! Doctrine: no confidence scores (the optional personal-data judgment is a yes/no strength-N vote), no fixed caps, never fail open
//! (an outbound call that cannot be cleared is held as an awaiting item and retried by the existing pause/resume machinery), no skip.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::OnceLock;

pub const POLICY_FILE: &str = "jurisdiction_policy.json";
pub const POLICY_HISTORY: &str = "jurisdiction_policy_history.jsonl";
pub const AGREEMENTS_FILE: &str = "jurisdiction_agreements.json";
pub const APPROVALS_LOG: &str = "jurisdiction_outbound_approvals.jsonl";
pub const DECISION_LOG: &str = "jurisdiction_decisions.jsonl";

pub const KIND_OUTBOUND_TRANSFER: &str = "outbound_transfer";
pub const KIND_AGREEMENT: &str = "jurisdiction_agreement";
/// Prefix of the `Err` a held call returns, so callers (and the pause/resume machinery) recognise a HOLD, not a failure to fix.
pub const AWAITING_PREFIX: &str = "AWAITING_OPERATOR:";

tokio::task_local! {
    /// True inside a call that has ALREADY passed this gate (the adapter scopes its registry call with it) or that is the gate's own
    /// personal-data vote. A task-local, never an input key: an external caller cannot set it by putting a field in its JSON.
    static PASSED: bool;
}

/// Run `fut` marked as already gate-cleared (see `PASSED`).
pub async fn scoped_passed<F: std::future::Future>(fut: F) -> F::Output {
    PASSED.scope(true, fut).await
}

/// Whether the current call chain already passed the outbound gate.
pub fn passed() -> bool {
    PASSED.try_with(|v| *v).unwrap_or(false)
}

/// Convert a pipeline input map to JSON for scanning/classification. `Bytes` are not text and are skipped (never base64-expanded).
pub fn input_to_json(data: &std::collections::HashMap<String, crate::types::Value>) -> serde_json::Value {
    use crate::types::Value as V;
    fn conv(v: &V) -> serde_json::Value {
        match v {
            V::Null => serde_json::Value::Null,
            V::Bool(b) => serde_json::json!(b),
            V::Int(i) => serde_json::json!(i),
            V::Float(f) => serde_json::json!(f),
            V::String(s) => serde_json::Value::String(s.clone()),
            V::Bytes(_) => serde_json::Value::Null,
            V::Array(a) => serde_json::Value::Array(a.iter().map(conv).collect()),
            V::Map(m) => serde_json::Value::Object(m.iter().map(|(k, x)| (k.clone(), conv(x))).collect()),
        }
    }
    serde_json::Value::Object(data.iter().map(|(k, v)| (k.clone(), conv(v))).collect())
}

pub fn data_dir() -> String {
    std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn hash_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn t() -> bool {
    true
}

// ============================================================================
// POLICY
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProviderRule {
    /// The destination this row classifies: a HOST (or host suffix, `openai.com` also covers `api.openai.com`; with a port or a path prefix when
    /// the row has one), or a one-identity label (`agent:<name>`, `cli:<name>`, `mcp:<tool>`, matched exactly). Matching is on the endpoint's
    /// HOST, never on text elsewhere in the URL (see `row_matches`); a partial-host row such as `openai` no longer matches (fail-closed: such a
    /// destination takes `default_region_unlisted_endpoint`).
    pub endpoint_contains: String,
    /// Region label: `local`, `eea`, `third_country_verified`, `third_country_unverified` — or any label the operator defines.
    pub region: String,
    #[serde(default)]
    pub note: String,
}

/// A registered tool whose backing process reaches an EXTERNAL service even though the tool's own endpoint is a local sidecar
/// (`127.0.0.1:<port>`). The host only sees the sidecar address, so without this row the call would classify `local`. The `destination`
/// label is matched against `providers` like any endpoint (an unlisted label takes `default_region_unlisted_endpoint`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolEgressRule {
    /// Prefix of the registered tool name (`geo_`, `gcal_`...).
    pub tool_prefix: String,
    pub destination: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Requirement {
    pub key: String,
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub source: String,
    /// Bump to re-ask the operator after the requirement changed.
    #[serde(default)]
    pub version: u64,
    /// Which jurisdiction DECLARED this requirement (content file label: `global`, `eu`, `de`…); empty = the instance policy itself.
    /// Filled by the loader (`requirements.rs`), never trusted from a file.
    #[serde(default)]
    pub jurisdiction: String,
    /// `agreement` (default: the operator accepts it) | `action` (the operator marks it done) | `block` | `warn`.
    #[serde(default = "enforce_agreement")]
    pub enforcement: String,
    /// When it applies (all optional; empty/None = always): see `RequirementApplies`.
    #[serde(default)]
    pub applies: RequirementApplies,
    /// When the text and its sources were last checked against the published source (ISO date), so the operator can see how current it is.
    /// Empty = never re-checked since it was drafted (shown as such, never invented).
    #[serde(default)]
    pub reviewed: String,
}

fn enforce_agreement() -> String {
    "agreement".to_string()
}

/// Scope of a requirement. Every field narrows; none set = it applies to every outbound call.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RequirementApplies {
    /// `Some(false)` = not an outbound-call requirement (it governs only the entries named in `actions`).
    #[serde(default)]
    pub outbound: Option<bool>,
    /// `Some(true)` = only when the content carries personal-data shapes.
    #[serde(default)]
    pub personal_data: Option<bool>,
    /// Destination regions it covers (`third_country_unverified`, `eea`…); empty = any destination.
    #[serde(default)]
    pub regions: Vec<String>,
    /// Entry points it covers: `outbound` (model/tool calls) and/or `walk` (orchestrate intake). Empty = `outbound`.
    #[serde(default)]
    pub actions: Vec<String>,
    /// Destinations it covers, matched like `providers` rows (`row_matches`: a host or a subdomain of it, or the exact label `agent:<n>`,
    /// `cli:<n>`, `mcp:<tool>`). Lets a jurisdiction require something of ONE tool/MCP/agent/provider (e.g. a requirement for `mcp:geo_lookup`
    /// or `api.example.com`) instead of every outbound call. Empty = any destination. A call whose destination is not known to the gate
    /// (empty label) does NOT match a non-empty list — it is treated as not covered, and the destination-less requirements still apply.
    #[serde(default)]
    pub destinations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DetectionPolicy {
    #[serde(default = "t")]
    pub deterministic: bool,
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Yes/no strength-N vote on the outbound text ("does it contain personal data?"). It sends that text to a model, so it only runs
    /// on a model whose region the policy allows: `vote_model` (an identifier the operator names) in `vote_model_region`.
    #[serde(default = "t")]
    pub vote: bool,
    #[serde(default)]
    pub vote_model: String,
    #[serde(default)]
    pub vote_model_region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ErasurePolicy {
    #[serde(default = "t")]
    pub enabled: bool,
    /// A before-copy of an erased file would keep the personal data, so it is OFF unless the operator turns it on.
    #[serde(default)]
    pub keep_before_copy: bool,
    /// Operator-set retention horizon for personal data in logs; `None` = never rotated (doctrine).
    #[serde(default)]
    pub retention_days: Option<u64>,
    #[serde(default)]
    pub covers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct P2pPolicy {
    #[serde(default)]
    pub publish_kinds: Vec<String>,
    #[serde(default = "t")]
    pub recall_notice: bool,
    #[serde(default = "t")]
    pub share_policy_as_offer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JurisdictionPolicy {
    #[serde(default)]
    pub disclaimer: String,
    #[serde(default)]
    pub version: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub updated_by: String,
    /// Where this version came from: "defaults", "operator", or "adopted:<staged file>".
    #[serde(default)]
    pub origin: String,
    #[serde(default = "t")]
    pub enabled: bool,
    #[serde(default)]
    pub hosting_region: String,
    /// Free text residency note the operator keeps with the policy (provider, datacentre, DPA reference...).
    #[serde(default)]
    pub residency_note: String,
    #[serde(default)]
    pub providers: Vec<ProviderRule>,
    #[serde(default)]
    pub default_region_unlisted_endpoint: String,
    #[serde(default)]
    pub allow_personal_data_regions: Vec<String>,
    /// `await_operator` (default) | `block` | `allow_logged`.
    #[serde(default)]
    pub on_personal_data_outbound: String,
    /// What the gate does when no region is configured or detected: `global_only_flagged` (default) | `await_operator` | `block`.
    #[serde(default)]
    pub unknown_jurisdiction: String,
    /// `strictest` (default): every applicable rule acts and the strictest outcome wins. The instance may set another label; only
    /// `strictest` is implemented, anything else is treated as `strictest` and recorded as such.
    #[serde(default)]
    pub conflict_resolution: String,
    #[serde(default = "t")]
    pub require_agreements_before_outbound: bool,
    #[serde(default)]
    pub requirements: Vec<Requirement>,
    /// Jurisdictions that apply to THIS instance beyond its own region because of who it serves or exchanges with (an EU peer, EU users):
    /// the operator lists them (e.g. `["eu"]`) and their declared requirements then apply as if the instance sat there. Empty (default) =
    /// only `global` + the instance region apply, so a DO instance sees no EU requirement until an EU nexus is declared.
    #[serde(default)]
    pub nexus_jurisdictions: Vec<String>,
    #[serde(default = "default_detection")]
    pub detection: DetectionPolicy,
    #[serde(default = "default_erasure")]
    pub erasure: ErasurePolicy,
    #[serde(default = "default_p2p")]
    pub p2p: P2pPolicy,
    /// Pipeline ids the operator exempts from the outbound content check (e.g. a pipeline known never to leave the host).
    #[serde(default)]
    pub exempt_pipelines: Vec<u64>,
    /// Sidecar tools that reach an external destination (phase 3). `None` = the shipped rows (so an older saved policy still judges them);
    /// `Some(vec![])` = the operator explicitly clears the list.
    #[serde(default)]
    pub tool_egress: Option<Vec<ToolEgressRule>>,
    /// What the gate does with personal-data SHAPES in content bound for an agent that runs on its OWN terms (region `agent_own_terms`):
    /// `allow_logged` (default: the shape check runs and is recorded in the decision log, the call proceeds) | `await_operator` | `block`.
    /// Instance-region agreements and third-country holds do not apply to such agents; the operator can still tighten per agent by listing
    /// a `providers` row for it with another region, or tighten all of them with this key.
    #[serde(default)]
    pub agent_own_terms_on_personal_data: String,
}

/// Region label of an agent that runs on its own terms (a coding assistant the operator itself uses: Claude Code, ZCode). Only the GLOBAL
/// rule gate and the recorded shape check apply; no instance-region agreement, no third-country hold.
pub const REGION_AGENT_OWN_TERMS: &str = "agent_own_terms";
/// Region label of a model call that goes to an MCP tool / agent (`model_type "mcp"`, endpoint `mcp:<tool>`). The destination is the TOOL's own
/// (sidecar endpoint, `tool_egress` row, or the agent's own-terms region) and is judged at the `/mcp/call` hop with the same gate and decision
/// log, so this seam does not judge it a second time. An operator `providers` row for `mcp:<tool>` still wins (tighten).
pub const REGION_MCP_HOP: &str = "mcp_tool_hop";
/// Agent endpoints that are `agent_own_terms` even when a saved policy predates the shipped provider rows (an operator row for the same
/// agent, listed in `providers`, wins).
const OWN_TERMS_AGENTS: [&str; 3] = ["agent:claude-code", "agent:zcode", "agent:*"];

fn default_detection() -> DetectionPolicy {
    DetectionPolicy {
        deterministic: true,
        kinds: vec![
            "email".into(),
            "phone".into(),
            "iban".into(),
            "card_number".into(),
        ],
        vote: true,
        vote_model: String::new(),
        vote_model_region: String::new(),
    }
}
fn default_erasure() -> ErasurePolicy {
    ErasurePolicy {
        enabled: true,
        keep_before_copy: false,
        retention_days: None,
        covers: Vec::new(),
    }
}
fn default_p2p() -> P2pPolicy {
    P2pPolicy {
        publish_kinds: Vec::new(),
        recall_notice: true,
        share_policy_as_offer: true,
    }
}

/// The shipped defaults (content file, embedded at compile time so a missing data-dir copy never leaves an instance without a policy).
pub fn shipped_defaults() -> JurisdictionPolicy {
    const RAW: &str = include_str!("../../../assets/jurisdiction/policy.default.json");
    let mut p: JurisdictionPolicy = serde_json::from_str(RAW).unwrap_or_else(|e| {
        // A broken shipped file must be loud, never an empty (open) policy: fall back to the strictest mechanism defaults.
        tracing::error!("jurisdiction: shipped policy.default.json does not parse ({e}) — using the minimal strict defaults");
        JurisdictionPolicy {
            disclaimer: "minimal strict defaults (shipped policy file unreadable)".into(),
            version: 0,
            updated_at: 0,
            updated_by: String::new(),
            origin: "defaults".into(),
            enabled: true,
            hosting_region: "unspecified".into(),
            residency_note: String::new(),
            providers: vec![ProviderRule { endpoint_contains: "localhost".into(), region: "local".into(), note: String::new() }],
            default_region_unlisted_endpoint: "third_country_unverified".into(),
            allow_personal_data_regions: vec!["local".into(), "eea".into()],
            on_personal_data_outbound: "await_operator".into(),
            unknown_jurisdiction: "global_only_flagged".into(),
            conflict_resolution: "strictest".into(),
            require_agreements_before_outbound: true,
            requirements: Vec::new(),
            nexus_jurisdictions: Vec::new(),
            detection: DetectionPolicy {
                deterministic: true,
                kinds: vec!["email".into(), "phone".into(), "iban".into(), "card_number".into()],
                vote: true,
                vote_model: String::new(),
                vote_model_region: String::new(),
            },
            erasure: default_erasure(),
            p2p: default_p2p(),
            exempt_pipelines: Vec::new(),
            tool_egress: None,
            agent_own_terms_on_personal_data: "allow_logged".into(),
        }
    });
    p.origin = "defaults".to_string();
    p
}

fn path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(&data_dir()).join(name)
}

/// The live policy: the saved file when present and valid, else the shipped defaults. An unreadable/corrupt saved file is NOT treated as
/// "no policy": it is logged loudly and the shipped defaults apply (which are ON), never an open gate.
pub fn load_policy() -> JurisdictionPolicy {
    // Cached by file mtime: the gate runs on EVERY pipeline call, so the file is re-read only when it changed on disk.
    static CACHE: OnceLock<std::sync::Mutex<Option<(Option<std::time::SystemTime>, JurisdictionPolicy)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let mtime = std::fs::metadata(path(POLICY_FILE)).and_then(|m| m.modified()).ok();
    {
        let g = cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((m, p)) = g.as_ref() {
            if *m == mtime {
                return p.clone();
            }
        }
    }
    let fresh = load_policy_uncached();
    *cache.lock().unwrap_or_else(|p| p.into_inner()) = Some((mtime, fresh.clone()));
    fresh
}

fn load_policy_uncached() -> JurisdictionPolicy {
    match std::fs::read_to_string(path(POLICY_FILE)) {
        Ok(text) => match serde_json::from_str::<JurisdictionPolicy>(&text) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("jurisdiction: {POLICY_FILE} does not parse ({e}) — shipped defaults apply until the operator fixes it");
                shipped_defaults()
            }
        },
        Err(_) => shipped_defaults(),
    }
}

/// Save `next` as the next version: atomic write of the live file, then an append-only history row. Returns the saved policy.
pub fn save_policy(
    mut next: JurisdictionPolicy,
    by: &str,
    origin: &str,
) -> Result<JurisdictionPolicy, String> {
    let current = load_policy();
    next.version = current.version + 1;
    next.updated_at = now_ms();
    next.updated_by = by.to_string();
    next.origin = origin.to_string();
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("data dir: {e}"))?;
    let body = serde_json::to_string_pretty(&next).map_err(|e| e.to_string())?;
    let live = path(POLICY_FILE);
    let tmp = path(&format!("{POLICY_FILE}.tmp"));
    std::fs::write(&tmp, &body).map_err(|e| format!("write policy: {e}"))?;
    std::fs::rename(&tmp, &live).map_err(|e| format!("replace policy: {e}"))?;
    let line = serde_json::to_string(&next).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path(POLICY_HISTORY))
        .map_err(|e| format!("policy history: {e}"))?;
    writeln!(f, "{line}").map_err(|e| format!("policy history: {e}"))?;
    // G9: a policy change refreshes the call / step gate snapshot now.
    super::notify_rules_changed();
    Ok(next)
}

/// Content hash of the live policy (the value written into decision rows so an outcome is tied to the exact policy that produced it).
pub fn policy_fingerprint(p: &JurisdictionPolicy) -> String {
    let mut canon = p.clone();
    canon.updated_at = 0;
    hash_hex(serde_json::to_string(&canon).unwrap_or_default().as_bytes())[..16].to_string()
}

// ============================================================================
// AGREEMENTS (per requirement; re-asked when its version or text changes)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Agreement {
    pub key: String,
    pub version: u64,
    pub text_hash: String,
    pub accepted: bool,
    pub by: String,
    pub at: u64,
}

pub(crate) fn requirement_hash(r: &Requirement) -> String {
    hash_hex(format!("{}\n{}\n{}", r.key, r.version, r.text).as_bytes())[..16].to_string()
}

pub fn load_agreements() -> Vec<Agreement> {
    std::fs::read_to_string(path(AGREEMENTS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Agreement>>(&t).ok())
        .unwrap_or_default()
}

/// Record acceptance (or withdrawal) of ONE requirement at its CURRENT version/text. The file keeps the latest row per key; every change
/// is also appended to the decision log so acceptance history is auditable.
pub fn record_agreement(key: &str, accepted: bool, by: &str) -> Result<Agreement, String> {
    let policy = load_policy();
    // The EFFECTIVE set: instance requirements plus those declared by the jurisdictions that apply (requirements.rs).
    let req = super::requirements::effective_for_instance(&policy)
        .into_iter()
        .find(|r| r.key == key)
        .ok_or_else(|| format!("no requirement '{key}' in policy v{} or in an applicable jurisdiction", policy.version))?;
    if accepted && req.enforcement == "block" {
        return Err(format!("requirement '{key}' (declared by '{}') is a block: acceptance cannot lift it", req.jurisdiction));
    }
    let row = Agreement {
        key: key.to_string(),
        version: req.version,
        text_hash: requirement_hash(&req),
        accepted,
        by: by.to_string(),
        at: now_ms(),
    };
    let mut all = load_agreements();
    all.retain(|a| a.key != key);
    all.push(row.clone());
    let body = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    let tmp = path(&format!("{AGREEMENTS_FILE}.tmp"));
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path(AGREEMENTS_FILE)).map_err(|e| e.to_string())?;
    record_decision(
        "agreement",
        &row.text_hash,
        None,
        &policy,
        "",
        if accepted { "accepted" } else { "withdrawn" },
        &[super::requirements::tag(&req)],
        &format!("requirement '{key}' v{} (jurisdiction '{}', {}) by {by}", req.version, req.jurisdiction, req.enforcement),
    );
    Ok(row)
}

/// One row per requirement with whether the operator has accepted its CURRENT version and text.
pub fn agreement_status(policy: &JurisdictionPolicy) -> Vec<serde_json::Value> {
    let all = load_agreements();
    super::requirements::effective_for_instance(policy)
        .iter()
        .map(|r| {
            let h = requirement_hash(r);
            let row = all.iter().find(|a| a.key == r.key);
            let current = row.map(|a| a.accepted && a.text_hash == h).unwrap_or(false);
            serde_json::json!({
                "key": r.key, "title": r.title, "text": r.text, "source": r.source, "version": r.version,
                "jurisdiction": r.jurisdiction, "enforcement": r.enforcement, "applies": r.applies, "reviewed": r.reviewed,
                "accepted_current": current,
                "accepted_version": row.map(|a| a.version),
                "stale": row.map(|a| a.accepted && a.text_hash != h).unwrap_or(false),
                "by": row.map(|a| a.by.clone()), "at": row.map(|a| a.at),
            })
        })
        .collect()
}

/// Keys of requirements whose CURRENT version is not accepted.
///
/// Instance-level requirements only (jurisdiction `""`), NOT scoped to a call: used for the pending-count badge. What a given call is held
/// for is `requirements::instance_holds_for_call`, which honours each requirement's `applies`. Requirements DECLARED by a
/// jurisdiction are judged per call, with their own `applies` scope, by `requirements::outbound_effects` (see `unaccepted_all`).
pub fn unaccepted_requirements(policy: &JurisdictionPolicy) -> Vec<String> {
    agreement_status(policy)
        .into_iter()
        .filter(|v| v["jurisdiction"].as_str().map_or(true, |j| j.is_empty()))
        // Every enforcement except `warn` holds at the instance level: `agreement` / `action` until accepted / marked done, `block` always
        // (acceptance cannot lift it: `record_agreement` refuses), and an unknown label is treated strictly (same as `requirements::rank`).
        // The earlier filter kept only `agreement`, so an instance row saved with `action` or `block` was enforced nowhere.
        .filter(|v| !matches!(v["enforcement"].as_str(), Some("warn")))
        .filter(|v| !v["accepted_current"].as_bool().unwrap_or(false))
        .filter_map(|v| v["key"].as_str().map(str::to_string))
        .collect()
}

/// Every effective requirement still awaiting the operator (agreement or action, any jurisdiction) — for the UI badge.
pub fn unaccepted_all(policy: &JurisdictionPolicy) -> Vec<String> {
    agreement_status(policy)
        .into_iter()
        .filter(|v| matches!(v["enforcement"].as_str(), Some("agreement") | Some("action") | None))
        .filter(|v| !v["accepted_current"].as_bool().unwrap_or(false))
        .filter_map(|v| v["key"].as_str().map(str::to_string))
        .collect()
}

// ============================================================================
// DECISION LOG (append-only, never rotated, no personal content)
// ============================================================================

/// Fingerprint of the rule set that was applied (conditions + actions + sources, order-independent).
pub fn rules_fingerprint(rules: &[super::JurisdictionRule]) -> String {
    let mut lines: Vec<String> = rules
        .iter()
        .map(|r| format!("{:?}|{}|{:?}|{}", r.scope, r.condition, r.action, r.source))
        .collect();
    lines.sort();
    hash_hex(lines.join("\n").as_bytes())[..16].to_string()
}

/// Append one decision row. `subject_hash` is a hash of the checked text (never the text). `matched` holds rule CONDITIONS or detector KINDS
/// (rule vocabulary), never content. Failure to write is loud and returned to no one — the check itself already acted; the row is retried
/// by the caller-independent append below only once, because the log is the audit trail and must not silently lose rows: on error the row is
/// kept in a process-local queue and flushed before the next append.
#[allow(clippy::too_many_arguments)]
pub fn record_decision(
    entry_point: &str,
    subject_hash: &str,
    region: Option<&str>,
    policy: &JurisdictionPolicy,
    rules_fp: &str,
    outcome: &str,
    matched: &[String],
    detail: &str,
) {
    let row = serde_json::json!({
        "at": now_ms(),
        "entry_point": entry_point,
        "subject_hash": subject_hash,
        "region": region,
        "region_known": region.is_some(),
        "policy_version": policy.version,
        "policy_fp": policy_fingerprint(policy),
        "rules_fp": rules_fp,
        "outcome": outcome,
        "matched": matched,
        "detail": detail,
    });
    pending_rows()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(row.to_string());
    flush_pending();
}

fn pending_rows() -> &'static std::sync::Mutex<Vec<String>> {
    static Q: OnceLock<std::sync::Mutex<Vec<String>>> = OnceLock::new();
    Q.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// Drain queued rows in order into the append-only log. A row that cannot be written stays queued (and the failure is logged) until a later
/// append succeeds — rows are never dropped.
pub fn flush_pending() {
    let mut q = pending_rows().lock().unwrap_or_else(|p| p.into_inner());
    if q.is_empty() {
        return;
    }
    let _ = std::fs::create_dir_all(data_dir());
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path(DECISION_LOG));
    match file {
        Ok(mut f) => {
            let mut written = 0usize;
            for row in q.iter() {
                if writeln!(f, "{row}").is_err() {
                    break;
                }
                written += 1;
            }
            q.drain(..written);
            if !q.is_empty() {
                tracing::error!("jurisdiction decision log: {} row(s) still queued after a failed write — retried on the next append", q.len());
            }
        }
        Err(e) => tracing::error!("jurisdiction decision log: cannot open {DECISION_LOG} ({e}) — {} row(s) queued, retried on the next append", q.len()),
    }
}

/// Read the decision log (all rows, oldest first). `since_ms` filters by time; no row cap (the caller chunks).
pub fn read_decisions(since_ms: u64) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path(DECISION_LOG))
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .filter(|v| v["at"].as_u64().unwrap_or(0) >= since_ms)
                .collect()
        })
        .unwrap_or_default()
}

// ============================================================================
// OUTBOUND CONTENT GATE
// ============================================================================

#[derive(Debug, Clone, Default, Serialize)]
pub struct OutboundVerdict {
    pub allow: bool,
    pub region: String,
    pub kinds: Vec<String>,
    pub reason: String,
    pub await_id: Option<String>,
}

/// Does the provider row `row` classify the destination `endpoint` (both lower-cased)?
///
/// The earlier rule was a plain substring (`endpoint.contains(row)`), which let a destination that merely MENTIONS a local row ride its
/// classification: `https://evil.example/v1?u=localhost`, `http://localhost.evil.com`, `http://localhost@evil.com` all contain `localhost` and
/// classified `local`. Now:
///   * a row naming one identity (`agent:`, `cli:`, `mcp:`) matches that identity EXACTLY (`agent:claude-code-evil` is not `agent:claude-code`);
///   * a plain URL is matched on its HOST only (userinfo, path and query are never consulted): the host equals the row or is a subdomain of it
///     (a row with a port, e.g. `localhost:11434`, is compared with host:port; a row with a path part must be a prefix of host+path);
///   * anything else (a free-form label such as a `tool_egress` destination, or a scheme-less endpoint) keeps the containment match.
pub(crate) fn row_matches(endpoint: &str, row: &str) -> bool {
    if row.is_empty() {
        return false;
    }
    if row.starts_with("agent:") || row.starts_with("cli:") || row.starts_with("mcp:") {
        return endpoint == row;
    }
    if let Some((_, rest)) = endpoint.split_once("://") {
        if !rest.contains("://") && !endpoint.chars().any(|c| c.is_whitespace()) {
            let auth_end = rest.find(|c: char| c == '/' || c == '?' || c == '#').unwrap_or(rest.len());
            let (authority, tail) = rest.split_at(auth_end);
            let hostport = authority.rsplit('@').next().unwrap_or(authority);
            if row.contains('/') {
                let path = tail.split(|c: char| c == '?' || c == '#').next().unwrap_or("");
                return format!("{hostport}{path}").starts_with(row);
            }
            if row.contains(':') {
                return hostport == row || hostport.ends_with(&format!(".{row}"));
            }
            let host = if let Some(stripped) = hostport.strip_prefix('[') {
                stripped.split(']').next().unwrap_or("")
            } else {
                hostport.split(':').next().unwrap_or(hostport)
            };
            return host == row || host.ends_with(&format!(".{row}"));
        }
    }
    endpoint.contains(row)
}

/// The first `providers` row that classifies `endpoint_lower` (rows in operator order).
fn provider_region(policy: &JurisdictionPolicy, endpoint_lower: &str) -> Option<String> {
    policy
        .providers
        .iter()
        .find(|p| row_matches(endpoint_lower, &p.endpoint_contains.to_lowercase()))
        .map(|p| p.region.clone())
}

/// Classify a model endpoint into a policy region. `None` endpoint = the instance's configured default (env `OZONE_API_ENDPOINT`);
/// no endpoint anywhere and a `local`/`bitnet`/`llama` model type = `local`. An endpoint no provider rule matches takes the policy's
/// `default_region_unlisted_endpoint` (never silently "allowed").
/// The model endpoint a call would use (override, else the process default), the same resolution `classify_destination` uses.
pub fn model_endpoint(input: &serde_json::Value) -> Option<String> {
    input
        .get("model_override_config")
        .and_then(|o| o.get("api_endpoint"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| std::env::var("OZONE_API_ENDPOINT").ok())
        .filter(|s| !s.is_empty())
}

pub fn classify_destination(policy: &JurisdictionPolicy, input: &serde_json::Value) -> String {
    let over = input.get("model_override_config");
    let endpoint = over
        .and_then(|o| o.get("api_endpoint"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| std::env::var("OZONE_API_ENDPOINT").ok())
        .filter(|s| !s.is_empty());
    let mtype = over
        .and_then(|o| o.get("model_type"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| std::env::var("OZONE_MODEL_TYPE").ok())
        .unwrap_or_default()
        .to_lowercase();
    match endpoint {
        Some(ep) => {
            let lower = ep.to_lowercase();
            provider_region(policy, &lower)
                .unwrap_or_else(|| {
                    if lower.starts_with("mcp:") {
                        REGION_MCP_HOP.to_string()
                    } else if policy.default_region_unlisted_endpoint.is_empty() {
                        "third_country_unverified".to_string()
                    } else {
                        policy.default_region_unlisted_endpoint.clone()
                    }
                })
        }
        None => {
            if mtype == "mcp" {
                REGION_MCP_HOP.to_string()
            } else if matches!(
                mtype.as_str(),
                "local" | "bitnet" | "llama" | "llama_cpp" | "gguf"
            ) {
                // S12 gap (a) / E8: a local runtime served through a keep-warm server on ANOTHER machine leaves the device; only a
                // loopback OZONE_LLAMA_SERVER_URL (or none) is local. The URL is classified like any endpoint.
                match std::env::var("OZONE_LLAMA_SERVER_URL").ok().filter(|u| !u.trim().is_empty()) {
                    Some(u) if !crate::privacy::url_is_loopback(&u) => provider_region(policy, &u.to_lowercase()).unwrap_or_else(|| {
                        if policy.default_region_unlisted_endpoint.is_empty() {
                            "third_country_unverified".to_string()
                        } else {
                            policy.default_region_unlisted_endpoint.clone()
                        }
                    }),
                    _ => "local".to_string(),
                }
            } else if mtype.is_empty() {
                // Nothing says where the call goes — never assume local.
                if policy.default_region_unlisted_endpoint.is_empty() {
                    "third_country_unverified".to_string()
                } else {
                    policy.default_region_unlisted_endpoint.clone()
                }
            } else {
                policy.default_region_unlisted_endpoint.clone()
            }
        }
    }
}

fn collect_strings(v: &serde_json::Value, out: &mut String) {
    match v {
        serde_json::Value::String(s) => {
            out.push_str(s);
            out.push('\n');
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_strings(x, out)),
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                // Configuration, not content: never scanned and never logged.
                if matches!(
                    k.as_str(),
                    "api_key"
                        | "api_key_env"
                        | "model_override_config"
                        | "_execution_context"
                ) {
                    continue;
                }
                collect_strings(x, out);
            }
        }
        _ => {}
    }
}

/// E7 / S18 (2026-12-01): Luhn alone passes about 1 in 10 digit runs, so LibriSpeech utterance IDs ("777-126732-0009", 13 digits) were held
/// as card numbers: 8 of 82 IDs in one transcript; 493 keyword calls held in a day. A card number also has a CARD LAYOUT: no separators,
/// or separator groups of a card format (4-4-4-4 with an optional trailing group of 1–3, Amex 4-6-5, Diners 4-6-4), and a payment-network
/// prefix (Visa 4, Mastercard 51–55 / 2221–2720, Amex 34 / 37, Discover 6011 / 644–649 / 65, JCB 3528–3589, Diners 300–305 / 36 / 38,
/// UnionPay 62). Still a detector that only nominates: a match holds the content for the operator, it never drops it.
fn card_layout_ok(m: &str) -> bool {
    let groups: Vec<&str> = m.split(|c: char| c == ' ' || c == '-').filter(|g| !g.is_empty()).collect();
    let lens: Vec<usize> = groups.iter().map(|g| g.len()).collect();
    let layout = groups.len() == 1
        || matches!(lens.as_slice(), [4, 6, 5] | [4, 6, 4])
        || (lens.len() >= 4 && lens[..4].iter().all(|&l| l == 4) && (lens.len() == 4 || (lens.len() == 5 && (1..=3).contains(&lens[4]))));
    if !layout {
        return false;
    }
    let d: String = m.chars().filter(|c| c.is_ascii_digit()).collect();
    let p = |n: usize| d.get(..n).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
    d.starts_with('4')
        || (51..=55).contains(&p(2))
        || (2221..=2720).contains(&p(4))
        || matches!(p(2), 34 | 37 | 36 | 38 | 65 | 62)
        || p(4) == 6011
        || (644..=649).contains(&p(3))
        || (3528..=3589).contains(&p(4))
        || (300..=305).contains(&p(3))
}

fn luhn_ok(digits: &str) -> bool {
    let ds: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if ds.len() < 13 || ds.len() > 19 {
        return false;
    }
    let mut sum = 0u32;
    for (i, d) in ds.iter().rev().enumerate() {
        let mut x = *d;
        if i % 2 == 1 {
            x *= 2;
            if x > 9 {
                x -= 9;
            }
        }
        sum += x;
    }
    sum % 10 == 0
}

/// Is this digit run the fraction or the whole part of a decimal number (`26.5564…`)? Then it is a measurement, never a card number. Live 2026-12-30/31: the 15 decimals of a
/// code-complexity score passed Luhn and the layout test, and the one question holding them was held and re-asked about 380 times, with the whole cross-modal judge behind it.
fn part_of_a_decimal(text: &str, start: usize, end: usize) -> bool {
    let b = text.as_bytes();
    let digit = |i: Option<usize>| i.and_then(|i| b.get(i)).map_or(false, |c| c.is_ascii_digit());
    let fraction = start.checked_sub(1).and_then(|i| b.get(i)) == Some(&b'.') && digit(start.checked_sub(2));
    let whole = b.get(end) == Some(&b'.') && digit(Some(end + 1));
    fraction || whole
}

/// Deterministic personal-data SHAPE detector (email, phone, IBAN, card number with Luhn). Returns the KINDS found, never the values.
pub fn detect_personal_data_shapes(text: &str, kinds: &[String]) -> Vec<String> {
    static EMAIL: OnceLock<regex::Regex> = OnceLock::new();
    static PHONE: OnceLock<regex::Regex> = OnceLock::new();
    static IBAN: OnceLock<regex::Regex> = OnceLock::new();
    static CARD: OnceLock<regex::Regex> = OnceLock::new();
    let on = |k: &str| kinds.iter().any(|x| x == k);
    let mut found = Vec::new();
    if on("email") {
        let re = EMAIL.get_or_init(|| {
            regex::Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}")
                .expect("email regex")
        });
        if re.is_match(text) {
            found.push("email".to_string());
        }
    }
    if on("phone") {
        let re =
            PHONE.get_or_init(|| regex::Regex::new(r"\+\d[\d\s().\-]{7,}\d").expect("phone regex"));
        if re.is_match(text) {
            found.push("phone".to_string());
        }
    }
    if on("iban") {
        let re = IBAN.get_or_init(|| {
            regex::Regex::new(r"\b[A-Z]{2}\d{2}[A-Z0-9]{11,30}\b").expect("iban regex")
        });
        if re.is_match(text) {
            found.push("iban".to_string());
        }
    }
    if on("card_number") {
        let re =
            CARD.get_or_init(|| regex::Regex::new(r"\b(?:\d[ \-]?){13,19}\b").expect("card regex"));
        if re.find_iter(text).any(|m| luhn_ok(m.as_str()) && card_layout_ok(m.as_str()) && !part_of_a_decimal(text, m.start(), m.end())) {
            found.push("card_number".to_string());
        }
    }
    found
}

fn approved(policy_region: &str, content_hash: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(path(APPROVALS_LOG)) else {
        return false;
    };
    let mut state = false;
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let scope = v["scope"].as_str().unwrap_or("");
        let key = v["key"].as_str().unwrap_or("");
        let hit = (scope == "content" && key == content_hash)
            || (scope == "region" && key == policy_region);
        if hit {
            state = v["approve"].as_bool().unwrap_or(false);
        }
    }
    state
}

/// Operator decision on an outbound transfer. `scope` = `content` (one content hash) or `region` (every personal-data transfer to a region
/// label — an explicit instance policy decision). Append-only; the latest row for a key wins. Resolves the awaiting item when given.
pub fn record_outbound_approval(
    scope: &str,
    key: &str,
    approve: bool,
    by: &str,
    await_id: Option<&str>,
) -> Result<(), String> {
    if scope != "content" && scope != "region" {
        return Err("scope must be 'content' or 'region'".into());
    }
    let row = serde_json::json!({ "at": now_ms(), "scope": scope, "key": key, "approve": approve, "by": by });
    std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path(APPROVALS_LOG))
        .map_err(|e| e.to_string())?;
    writeln!(f, "{row}").map_err(|e| e.to_string())?;
    let policy = load_policy();
    record_decision(
        "outbound_approval",
        key,
        None,
        &policy,
        "",
        if approve { "approved" } else { "denied" },
        &[scope.to_string()],
        &format!("by {by}"),
    );
    if let Some(id) = await_id {
        let dd = data_dir();
        if approve {
            crate::orchestrator::awaiting::mark_resolved(&dd, id, "approved by operator");
        } else {
            crate::orchestrator::awaiting::mark_cancelled(&dd, id, "denied by operator");
        }
    }
    Ok(())
}

/// G11: held calls return an `Err` that callers may retry. To keep ANY caller (a loop, a strength-N vote, a boot hook) from hot-looping on a
/// held call, the executor seam waits here before handing the `Err` back: a per-key doubling delay (250 ms .. 30 s, reset after 5 quiet
/// minutes) that ends EARLY the moment the operator decides anything (`awaiting::await_wake`). It never turns a hold into an allow — it only
/// paces the retries — and the awaiting item stays open the whole time.
pub async fn held_backoff(key: &str) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static STATE: OnceLock<Mutex<HashMap<String, (u32, Instant)>>> = OnceLock::new();
    let delay = {
        let mut m = STATE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        let e = m.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(e.1) > Duration::from_secs(300) {
            e.0 = 0;
        }
        e.1 = now;
        let d = Duration::from_millis(250u64.saturating_mul(1u64 << e.0.min(7))).min(Duration::from_secs(30));
        e.0 = e.0.saturating_add(1);
        d
    };
    tokio::select! {
        _ = tokio::time::sleep(delay) => {}
        _ = crate::orchestrator::awaiting::await_wake().notified() => {}
    }
}

/// The outbound content gate. Called by the single pipeline-executor seam (`adapters::RegistryExecutorAdapter::execute`) before ANY pipeline
/// runs, because every model call, graph analysis and loop prompt travels through it.
///
/// Order: policy enabled? → destination region → region allowed for personal data → agreements accepted → deterministic shape detection
/// (+ optional strength-N vote on an allowed vote model) → operator approvals → policy action. A call that cannot be cleared returns
/// `allow=false` with `AWAITING_PREFIX` in the reason and an open awaiting item; it is NEVER let through unjudged.
pub async fn check_outbound(
    pipeline_id: u64,
    input: &serde_json::Value,
    executor: Option<&dyn crate::orchestrator::PipelineExecutor>,
) -> OutboundVerdict {
    check_outbound_inner(pipeline_id, None, None, input, executor).await
}

/// G4 (jurisdiction phase 2): the SAME outbound gate for content handed to a participating MCP AGENT (agent-provider steps). The
/// destination is the agent's endpoint (`agent:<name>`) matched against the instance policy's `providers` rows (an operator who runs a
/// local agent lists `agent:<name>` → `local`); an unlisted agent takes `default_region_unlisted_endpoint` (never silently local: an agent
/// such as a hosted coding assistant forwards content to its own provider). Nothing is let through unjudged.
pub async fn check_outbound_to_agent(
    agent_endpoint: &str,
    input: &serde_json::Value,
    executor: Option<&dyn crate::orchestrator::PipelineExecutor>,
) -> OutboundVerdict {
    let policy = load_policy();
    let lower = agent_endpoint.to_lowercase();
    let region = provider_region(&policy, &lower)
        .unwrap_or_else(|| {
            if OWN_TERMS_AGENTS.iter().any(|a| lower == *a) {
                REGION_AGENT_OWN_TERMS.to_string()
            } else if policy.default_region_unlisted_endpoint.is_empty() {
                "third_country_unverified".to_string()
            } else {
                policy.default_region_unlisted_endpoint.clone()
            }
        });
    crate::privacy::record_model_destination(&region, agent_endpoint, "agent"); // E8 / S13: MCP-as-model destination
    check_outbound_inner(0, Some(region), Some(lower.clone()), input, executor).await
}

/// The destination label a registered tool really reaches, when it is not its own sidecar endpoint: the first matching `tool_egress` row
/// of the instance policy (shipped rows when the saved policy carries none). `None` = the sidecar endpoint IS the destination.
pub fn tool_egress_destination(tool_name: &str) -> Option<String> {
    let policy = load_policy();
    let rows = match policy.tool_egress {
        Some(r) => r,
        None => shipped_defaults().tool_egress.unwrap_or_default(),
    };
    rows.iter()
        .find(|r| !r.tool_prefix.is_empty() && tool_name.starts_with(&r.tool_prefix))
        .map(|r| r.destination.clone())
}

/// PHASE 3: content that leaves to PEERS. A body a peer fetches (methodology, tool, pipeline, rule set, policy) is scanned with the same
/// deterministic personal-data shapes as every other outbound hop (the destination region is `p2p_peers`: never in `allow_personal_data_regions`
/// unless the operator lists it). A body carrying a shape is WITHHELD — not served — and an operator item is opened for that content hash; once the
/// operator approves the hash the peer's next fetch passes. Nothing is served unjudged; no text = nothing to judge. Returns `Err(reason)` when held.
pub fn check_p2p_body(item_type: &str, name: &str, body: &str) -> Result<(), String> {
    let policy = load_policy();
    if !policy.enabled {
        return Ok(());
    }
    let region = "p2p_peers".to_string();
    // Requirements scoped to the `p2p` action (e.g. "peer sharing cannot be recalled") hold what leaves for a peer until accepted.
    let p2p_missing = super::requirements::p2p_holds(&policy);
    if !p2p_missing.is_empty() {
        let content_hash = hash_hex(body.as_bytes())[..32].to_string();
        let _ = crate::orchestrator::awaiting::open(
            &data_dir(),
            KIND_AGREEMENT,
            &format!("p2p:{}", hash_hex(p2p_missing.join("+").as_bytes())[..16].to_string()),
            None,
            None,
            &format!("content for peers waits for the operator to accept: {}", p2p_missing.join(", ")),
        );
        record_decision("p2p_serve", &content_hash, None, &policy, "", "held_agreements", &p2p_missing, &format!("{item_type} '{name}'"));
        return Err(format!("{AWAITING_PREFIX} serving {item_type} '{name}' to a peer waits for the operator to accept: {}", p2p_missing.join(", ")));
    }
    if policy.allow_personal_data_regions.iter().any(|r| r == &region) {
        return Ok(());
    }
    let kinds = if policy.detection.deterministic {
        detect_personal_data_shapes(body, &policy.detection.kinds)
    } else {
        Vec::new()
    };
    let content_hash = hash_hex(body.as_bytes())[..32].to_string();
    if kinds.is_empty() {
        record_decision("p2p_serve", &content_hash, None, &policy, "", "allowed_no_personal_data", &[], &format!("{item_type} '{name}'"));
        return Ok(());
    }
    if approved(&region, &content_hash) {
        record_decision("p2p_serve", &content_hash, None, &policy, "", "allowed_operator_approved", &kinds, &format!("{item_type} '{name}'"));
        return Ok(());
    }
    let _ = crate::orchestrator::awaiting::open(
        &data_dir(),
        KIND_OUTBOUND_TRANSFER,
        &content_hash,
        None,
        None,
        &format!("a peer asked for {item_type} '{name}' whose body carries personal-data shapes ({}) — approve this content to serve it", kinds.join(", ")),
    );
    record_decision("p2p_serve", &content_hash, None, &policy, "", "held_operator", &kinds, &format!("{item_type} '{name}'"));
    Err(format!("{AWAITING_PREFIX} body of {item_type} '{name}' carries personal-data shapes ({}); withheld until the operator approves content {content_hash}", kinds.join(", ")))
}

/// PHASE 3: the SAME outbound gate for content handed to ANY non-model endpoint — a registered HTTP/SSE MCP tool's `endpoint`, a
/// self-registered remote pipeline's `execute_url`, a web-search provider. The destination is matched against the policy's `providers`
/// rows (`localhost`/`127.0.0.1` → `local` ships by default); an unlisted endpoint takes `default_region_unlisted_endpoint`. An
/// adapter-cleared mark (`scoped_passed`) does NOT apply here: it cleared the MODEL destination, and this is a different hop.
pub async fn check_outbound_to_endpoint(
    endpoint: &str,
    input: &serde_json::Value,
    executor: Option<&dyn crate::orchestrator::PipelineExecutor>,
) -> OutboundVerdict {
    check_outbound_to_agent(endpoint, input, executor).await
}

/// How a BUILT-IN pipeline sends content out of the process (jurisdiction phase 3). The earlier gate classified EVERY pipeline by the
/// instance's MODEL endpoint, which is wrong both ways: web search / voice / browser navigation leave to a different destination than the
/// model (could be judged "local" while the query goes to a third-country search API), and local-only pipelines were held merely because
/// a model endpoint is configured. Shipped pipelines are audited: ids 1..=127 (bootstrap registry). A pipeline that calls a model through
/// the host (`/pipeline/execute` → pipeline 9) is judged at THAT hop, so it needs no verdict of its own. Any other id (tool-created,
/// self-registered, imported) is unaudited and takes its own destination label (see below).
enum Egress {
    /// Judge by the instance's model endpoint (prompt pipeline, zero-shot simulation).
    Model,
    /// Judge by this endpoint/URL; `forced_kind` is recorded as a detected kind (content that is personal by nature, e.g. a voice recording).
    Endpoint { dest: String, forced_kind: Option<&'static str> },
    /// No egress of its own (audited local pipeline).
    None,
}

/// First http(s) URL anywhere in a JSON value. Its only user was the removed BrowserNavigation (25) arm; kept for per-URL egress verdicts.
#[allow(dead_code)]
fn first_url(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => {
            let l = s.trim().to_lowercase();
            (l.starts_with("http://") || l.starts_with("https://")).then(|| s.trim().to_string())
        }
        serde_json::Value::Array(a) => a.iter().find_map(first_url),
        serde_json::Value::Object(m) => m.values().find_map(first_url),
        _ => None,
    }
}

fn pipeline_egress(pipeline_id: u64, _input: &serde_json::Value) -> Egress {
    match pipeline_id {
        // Prompt (model call). (16 ZeroShotSimulation removed 2026-11-26: the host's own stage-4 simulation calls the model through 9.)
        9 => Egress::Model,
        // WebSearch: the QUERY leaves to the configured search provider.
        56 => Egress::Endpoint {
            dest: std::env::var("OZONE_WEB_SEARCH_ENDPOINT")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "https://api.search.brave.com/res/v1/web/search".to_string()),
            forced_kind: None,
        },
        // Voice: only the `api` transcription backend sends the recording out; whisper_rs / whisper_cpp stay on the machine.
        10 => {
            let backend = std::env::var("OZONE_VOICE_BACKEND").unwrap_or_else(|_| "whisper_cpp".to_string());
            if backend == "api" {
                Egress::Endpoint {
                    dest: std::env::var("OZONE_VOICE_API_ENDPOINT").unwrap_or_default(),
                    forced_kind: Some("voice_recording"),
                }
            } else {
                Egress::None
            }
        }
        // (25 BrowserNavigation removed 2026-11-26: browsing is browser-mcp, judged as a TOOL egress row through /mcp/call.)
        // AUDITED = an id that EXISTS among the shipped pipelines: the compile-time registry (general + consciousness) or the fixed modality
        // range 100..=127. Was `1..=127`: with pipelines removed (15, 16, 19, 22–29, 33–38, 55 …), a pipeline later registered under a freed
        // id would have been judged local without review (found 2026-11-26).
        id if crate::pipeline::registry::PIPELINE_INFO.contains_key(&id) || (100..=127).contains(&id) => Egress::None,
        // Unaudited (tool-created, self-registered, imported): its code may reach ANY destination, so it is never judged by the model endpoint
        // (a local model would make it look local). It takes the destination label `unaudited-pipeline:<id>` — an unlisted label takes
        // `default_region_unlisted_endpoint` (never silently local); the operator lists the label in `providers`, or exempts the id, once reviewed.
        other => Egress::Endpoint { dest: format!("unaudited-pipeline:{other}"), forced_kind: None },
    }
}

async fn check_outbound_inner(
    pipeline_id: u64,
    region_override: Option<String>,
    override_dest: Option<String>,
    input: &serde_json::Value,
    executor: Option<&dyn crate::orchestrator::PipelineExecutor>,
) -> OutboundVerdict {
    let policy = load_policy();
    // E8 / S13: the PRIVACY indicator records where EVERY model call goes, before any exemption / policy-off early return (privacy is
    // reported whatever the jurisdiction decision is). Same classifier as the gate; no content is recorded.
    if region_override.is_none() && matches!(pipeline_egress(pipeline_id, input), Egress::Model) {
        let label = input
            .get("model_override_config")
            .and_then(|o| o.get("model_identifier"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| model_endpoint(input))
            .unwrap_or_else(|| "base model (config)".to_string());
        crate::privacy::record_model_destination(&classify_destination(&policy, input), &label, "model");
    }
    if !policy.enabled {
        return OutboundVerdict {
            allow: true,
            region: String::new(),
            kinds: Vec::new(),
            reason: "policy disabled by operator".into(),
            await_id: None,
        };
    }
    if (region_override.is_none() && passed()) || policy.exempt_pipelines.contains(&pipeline_id) {
        return OutboundVerdict {
            allow: true,
            region: String::new(),
            kinds: Vec::new(),
            reason: "exempt".into(),
            await_id: None,
        };
    }
    let mut forced_kind: Option<&'static str> = None;
    let mut dest_label = override_dest.unwrap_or_default();
    let region = match region_override {
        Some(r) => r,
        None => match pipeline_egress(pipeline_id, input) {
            Egress::Model => {
                dest_label = model_endpoint(input).unwrap_or_default().to_lowercase();
                classify_destination(&policy, input)
            }
            Egress::None => {
                return OutboundVerdict {
                    allow: true,
                    region: "local".to_string(),
                    kinds: Vec::new(),
                    reason: "audited built-in pipeline with no egress of its own (calls out only through the gated prompt pipeline)".into(),
                    await_id: None,
                };
            }
            Egress::Endpoint { dest, forced_kind: fk } => {
                forced_kind = fk;
                let lower = dest.to_lowercase();
                dest_label = lower.clone();
                provider_region(&policy, &lower)
                    .unwrap_or_else(|| {
                        if policy.default_region_unlisted_endpoint.is_empty() {
                            "third_country_unverified".to_string()
                        } else {
                            policy.default_region_unlisted_endpoint.clone()
                        }
                    })
            }
        },
    };
    // A model call to an MCP tool / agent is judged at the /mcp/call hop (the tool's real destination), not here.
    if region == REGION_MCP_HOP {
        return OutboundVerdict {
            allow: true,
            region,
            kinds: Vec::new(),
            reason: "mcp model: judged at the /mcp/call hop against the tool's own destination".into(),
            await_id: None,
        };
    }
    // PER-JURISDICTION REQUIREMENTS (requirements.rs): the effective set includes requirements declared by the jurisdictions that apply
    // (global always — also for an agent on its own terms; the instance region + what it extends). Evaluated BEFORE the allowed-region
    // shortcut because a jurisdiction may require something even of an in-region call. A block denies; an unaccepted agreement/action
    // HOLDS (awaiting item, pause + retry — never allow, never skip); a warn is logged once and proceeds.
    {
        let input_ref = input;
        let text_fn = move || {
            let mut t = String::new();
            collect_strings(input_ref, &mut t);
            t
        };
        let fx = super::requirements::outbound_effects(&policy, &region, &dest_label, &text_fn, forced_kind.is_some(), region == REGION_AGENT_OWN_TERMS);
        for w in &fx.warn {
            super::requirements::log_warn_once(&policy, w, "outbound");
        }
        if !fx.deny.is_empty() || !fx.hold.is_empty() {
            let content_hash = hash_hex(text_fn().as_bytes())[..32].to_string();
            let reg = super::requirements::instance_region();
            if !fx.deny.is_empty() {
                let tags: Vec<String> = fx.deny.iter().map(super::requirements::tag).collect();
                record_decision("outbound", &content_hash, reg.as_deref(), &policy, "", "blocked_requirement", &tags, &format!("pipeline {pipeline_id} region {region}"));
                return OutboundVerdict {
                    allow: false,
                    region,
                    kinds: Vec::new(),
                    reason: format!("blocked by a jurisdiction requirement: {}", tags.join(", ")),
                    await_id: None,
                };
            }
            let tags: Vec<String> = fx.hold.iter().map(super::requirements::tag).collect();
            let titles: Vec<String> = fx.hold.iter().map(|r| r.title.clone()).collect();
            let subject = format!("jreq:{}", hash_hex(tags.join("+").as_bytes())[..16].to_string());
            let item = crate::orchestrator::awaiting::open(
                &data_dir(),
                KIND_AGREEMENT,
                &subject,
                None,
                None,
                &format!("outbound calls to region '{region}' wait for the operator to accept / mark done: {}", titles.join("; ")),
            );
            record_decision("outbound", &content_hash, reg.as_deref(), &policy, "", "held_requirement", &tags, &format!("pipeline {pipeline_id} region {region}"));
            return OutboundVerdict {
                allow: false,
                region,
                kinds: Vec::new(),
                reason: format!("{AWAITING_PREFIX} jurisdiction requirements not accepted: {}", tags.join(", ")),
                await_id: item.ok().map(|i| i.await_id),
            };
        }
    }
    // Destination allowed for personal data: nothing to scan, nothing to ask.
    if policy
        .allow_personal_data_regions
        .iter()
        .any(|r| r == &region)
    {
        return OutboundVerdict {
            allow: true,
            region,
            kinds: Vec::new(),
            reason: "destination region allowed by policy".into(),
            await_id: None,
        };
    }
    let mut text = String::new();
    collect_strings(input, &mut text);
    if text.trim().is_empty() && forced_kind.is_none() {
        return OutboundVerdict {
            allow: true,
            region,
            kinds: Vec::new(),
            reason: "no text content".into(),
            await_id: None,
        };
    }
    let content_hash = hash_hex(text.as_bytes())[..32].to_string();
    let dd = data_dir();

    // An agent on its OWN terms (operator ruling 2026-11-12): instance-region agreements and third-country holds do not apply; the GLOBAL
    // rule gate still ran at the plan stages, and the personal-data SHAPE check below still runs and is recorded.
    let own_terms = region == REGION_AGENT_OWN_TERMS;

    // 1. Agreements: a third-country / unverified transfer needs the operator's acceptance of every current requirement.
    if policy.require_agreements_before_outbound && !own_terms {
        // SCOPED (2026-11-15): an instance requirement holds only the calls its `applies` covers (outbound / destination / region /
        // personal-data shapes), exactly as `RequirementApplies` documents. It used to hold EVERY call to a non-allowed region, so a
        // requirement about logs or peers (`outbound: false`) stopped all model calls and every background loop.
        let text_for_scope = text.clone();
        let missing = super::requirements::instance_holds_for_call(&policy, &region, &dest_label, &move || text_for_scope.clone(), forced_kind.is_some());
        if !missing.is_empty() {
            let subject = format!("agreements:{}", policy_fingerprint(&policy));
            let item = crate::orchestrator::awaiting::open(
                &dd,
                KIND_AGREEMENT,
                &subject,
                None,
                None,
                &format!(
                    "outbound calls to region '{region}' wait for the operator to accept: {}",
                    missing.join(", ")
                ),
            );
            let id = item.ok().map(|i| i.await_id);
            record_decision(
                "outbound",
                &content_hash,
                None,
                &policy,
                "",
                "held_agreements",
                &missing,
                &format!("pipeline {pipeline_id} region {region}"),
            );
            return OutboundVerdict {
                allow: false,
                region,
                kinds: Vec::new(),
                reason: format!(
                    "{AWAITING_PREFIX} requirements not accepted for the current policy: {}",
                    missing.join(", ")
                ),
                await_id: id,
            };
        }
    }

    // 2. Personal-data detection.
    let mut kinds = if policy.detection.deterministic {
        detect_personal_data_shapes(&text, &policy.detection.kinds)
    } else {
        Vec::new()
    };
    let mut detector = if policy.detection.deterministic {
        "deterministic".to_string()
    } else {
        "none".to_string()
    };
    if let Some(fk) = forced_kind {
        // Content that is personal data by its nature (a voice recording is biometric): no detector needed, the kind is recorded.
        kinds.push(fk.to_string());
    }
    if kinds.is_empty() && policy.detection.vote && !own_terms {
        let voter_region_ok = !policy.detection.vote_model.is_empty()
            && policy
                .allow_personal_data_regions
                .iter()
                .any(|r| r == &policy.detection.vote_model_region);
        match (voter_region_ok, executor) {
            (true, Some(ex)) => {
                if vote_has_personal_data(ex, &policy.detection.vote_model, &text).await {
                    kinds.push("personal_data_vote".to_string());
                }
                detector.push_str("+vote");
            }
            _ => detector.push_str("+vote_unavailable(no allowed vote model configured)"),
        }
    }
    if kinds.is_empty() {
        // 2026-12-31 (jurisdiction review finding 16 / health review 15e): "no personal data" was recorded even when the ONLY check that ran was the four
        // shapes (email, +phone, IBAN, card) and the backstop vote did not (the shipped `vote_model` is empty, so on this instance 96 % of 13,649 rows said
        // "no personal data" on the strength of a regex). The row now says what was actually checked: `allowed_no_personal_data` only when the vote ran and
        // found none; otherwise `allowed_shapes_only` (nothing was held either way; the label is honest, so the health monitor can show the truth).
        let vote_ran = detector.contains("+vote") && !detector.contains("vote_unavailable");
        let outcome = if vote_ran { "allowed_no_personal_data" } else { "allowed_shapes_only" };
        record_decision(
            "outbound",
            &content_hash,
            None,
            &policy,
            "",
            outcome,
            &[],
            &format!("pipeline {pipeline_id} region {region} detector {detector}"),
        );
        return OutboundVerdict {
            allow: true,
            region,
            kinds,
            reason: if vote_ran {
                format!("no personal data detected ({detector})")
            } else {
                format!("no personal-data shape found; the backstop vote did not run ({detector})")
            },
            await_id: None,
        };
    }

    // 3. Operator approvals (this content, or this region as an explicit instance decision).
    if approved(&region, &content_hash) {
        record_decision(
            "outbound",
            &content_hash,
            None,
            &policy,
            "",
            "allowed_operator_approved",
            &kinds,
            &format!("pipeline {pipeline_id} region {region}"),
        );
        return OutboundVerdict {
            allow: true,
            region,
            kinds,
            reason: "approved by operator".into(),
            await_id: None,
        };
    }

    // 4. Policy action (an agent on its own terms: its own key, default allow_logged = shape recorded, call proceeds).
    let action: &str = if own_terms {
        if policy.agent_own_terms_on_personal_data.is_empty() {
            "allow_logged"
        } else {
            policy.agent_own_terms_on_personal_data.as_str()
        }
    } else {
        policy.on_personal_data_outbound.as_str()
    };
    match action {
        "allow_logged" => {
            record_decision(
                "outbound",
                &content_hash,
                None,
                &policy,
                "",
                "allowed_logged",
                &kinds,
                &format!("pipeline {pipeline_id} region {region}"),
            );
            OutboundVerdict {
                allow: true,
                region,
                kinds,
                reason: "policy allow_logged".into(),
                await_id: None,
            }
        }
        "block" => {
            record_decision(
                "outbound",
                &content_hash,
                None,
                &policy,
                "",
                "blocked",
                &kinds,
                &format!("pipeline {pipeline_id} region {region}"),
            );
            OutboundVerdict {
                allow: false,
                region: region.clone(),
                reason: format!("personal data ({}) may not be sent to region '{region}' under the instance policy (block)", kinds.join(", ")),
                kinds,
                await_id: None,
            }
        }
        _ => {
            // WHO SENT IT (live review 2026-12-31): one held content was retried 296+ times over 17 hours and neither the awaiting item nor the decision row said which
            // caller sent it (task none, no call site). The caller's identity is a task-local the loops and walks install (`keyword_program::Origin`: `graph-on-link`,
            // `meta-loop`, `amt-loop`, `orchestrate` ...); it is read here, so a hold names its sender, and its task, when it has one, links the item to that task.
            let origin = crate::keyword_program::current_origin();
            let origin_label = origin.as_ref().map(|o| o.call_site.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "no origin installed".to_string());
            let origin_task = origin.as_ref().and_then(|o| o.task_id).map(|t| t.to_string());
            let item = crate::orchestrator::awaiting::open(
                &dd,
                KIND_OUTBOUND_TRANSFER,
                &content_hash,
                origin_task.as_deref(),
                None,
                &format!("personal data ({}) in content bound for region '{region}' — operator approval required (content or region scope); caller: {origin_label}", kinds.join(", ")),
            );
            let id = item.ok().map(|i| i.await_id);
            record_decision(
                "outbound",
                &content_hash,
                None,
                &policy,
                "",
                "held_operator",
                &kinds,
                &format!("pipeline {pipeline_id} region {region} caller {origin_label}"),
            );
            OutboundVerdict {
                allow: false,
                region: region.clone(),
                reason: format!("{AWAITING_PREFIX} personal data ({}) bound for region '{region}' (content {content_hash})", kinds.join(", ")),
                kinds,
                await_id: id,
            }
        }
    }
}

/// Strength-N yes/no vote: does `text` contain personal data of natural persons? Runs on the operator-named in-region `vote_model` and is
/// scoped as already-cleared (it IS the gate). An unusable answer is NOT "no": it counts as not-yes, and the deterministic result stands.
async fn vote_has_personal_data(
    executor: &dyn crate::orchestrator::PipelineExecutor,
    vote_model: &str,
    text: &str,
) -> bool {
    use crate::shared_contracts::k_validation;
    let strength = k_validation::configured_strength();
    let policy = k_validation::ValidationPolicy { strength };
    let prompt = format!(
        "TEXT:\n{text}\n\nQUESTION: Does the TEXT above contain personal data about identifiable natural persons (names tied to other details, contact details, identifiers, health, financial or location data of a person)? Answer YES only if it clearly does. Answer NO if it does not or you are unsure."
    );
    let model = vote_model.to_string();
    k_validation::confirm_consecutive_yes_with(
        move || {
            let mut input = k_validation::yes_no_input(&prompt);
            input["model_override_config"] =
                serde_json::json!({ "model_identifier": model.clone() });
            async move {
                match scoped_passed(executor.execute(9, input)).await {
                    Ok(r) => r
                        .get("response")
                        .and_then(|x| x.as_str())
                        .and_then(k_validation::parse_yes_no),
                    Err(_) => None,
                }
            }
        },
        &policy,
    )
    .await
}

// ============================================================================
// ERASURE (minimal real part: plan + file-level redaction; the rest is listed in the report)
// ============================================================================

#[derive(Debug, Clone, Serialize, Default)]
pub struct ErasureFile {
    pub path: String,
    pub matches: usize,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ErasurePlan {
    pub needle_hash: String,
    pub files: Vec<ErasureFile>,
    pub total_matches: usize,
    /// Places this pass does NOT reach (store-held copies, hashes, indexes, peers) — named, never silently skipped.
    pub not_covered: Vec<String>,
    /// HISTORY STORE (src/history): versions (files AND containers) whose text contains the needle. Apply turns each into a tombstone and
    /// deletes chunk objects no remaining version references.
    #[serde(default)]
    pub history: Vec<crate::history::ErasureHit>,
    /// History versions that are not UTF-8 text (not searched) and versions that could not be rebuilt (named, never silently skipped).
    #[serde(default)]
    pub history_binary_versions: usize,
    #[serde(default)]
    pub history_unreadable: Vec<String>,
    /// Operator-triggered retention filter that produced this plan (only items OLDER than this many days); `None` = no age filter.
    #[serde(default)]
    pub older_than_days: Option<u64>,
    /// Set by apply: tombstoned history versions, chunk objects removed, bytes freed.
    #[serde(default)]
    pub applied_history: Option<(usize, usize, u64)>,
}

fn is_sensitive_infra(rel: &str) -> bool {
    // history/ holds content-addressed chunk objects (name = hash of content): rewriting one in place would corrupt it. The history store is
    // handled by its own reference-aware path (History::erasure_scan / erase), never by the plain-file walk.
    rel.starts_with("history/")
        || rel.starts_with(".internal_token")
        || rel == AGREEMENTS_FILE
        || rel == POLICY_FILE
        || rel == POLICY_HISTORY
        || rel == DECISION_LOG
        || rel == APPROVALS_LOG
}

fn walk_files(
    root: &std::path::Path,
    dir: &std::path::Path,
    out: &mut Vec<std::path::PathBuf>,
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        // Symlinks are never followed (no escape from the data dir, no cycles).
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if seen.insert(p.clone()) {
                walk_files(root, &p, out, seen);
            }
        } else if meta.is_file() {
            out.push(p);
        }
    }
}

fn file_kind(rel: &str) -> &'static str {
    if rel.ends_with(".jsonl") {
        "jsonl_logs"
    } else if rel.starts_with("runs/") || rel.contains("/runs/") {
        "run_files"
    } else {
        "json_state"
    }
}

/// Read-only: where does `needle` (case-insensitive) occur in the data dir's text files? Never returns the surrounding text.
pub fn erasure_plan(needle: &str) -> Result<ErasurePlan, String> {
    erasure_plan_with(needle, None)
}

/// `older_than_days` is the OPERATOR-TRIGGERED retention filter (G8 decision 2026-11-12: logs and history are never rotated automatically;
/// `erasure.retention_days` is only a suggested default shown in the UI). When given, only files last modified, and history versions captured,
/// more than that many days ago are listed.
pub fn erasure_plan_with(needle: &str, older_than_days: Option<u64>) -> Result<ErasurePlan, String> {
    let cutoff_ms: Option<u64> = older_than_days.map(|d| now_ms().saturating_sub(d.saturating_mul(86_400_000)));
    if needle.trim().chars().count() < 4 {
        return Err(
            "needle must be at least 4 characters (a short needle would match unrelated content)"
                .into(),
        );
    }
    let root = std::path::PathBuf::from(data_dir());
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    walk_files(&root, &root, &mut files, &mut seen);
    let lower = needle.to_lowercase();
    let mut plan = ErasurePlan {
        needle_hash: hash_hex(lower.as_bytes())[..16].to_string(),
        older_than_days,
        ..Default::default()
    };
    for p in files {
        if let Some(c) = cutoff_ms {
            let mtime_ms = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(u64::MAX);
            if mtime_ms >= c {
                continue;
            }
        }
        let rel = p
            .strip_prefix(&root)
            .map(|r| r.to_string_lossy().to_string())
            .unwrap_or_default();
        if is_sensitive_infra(&rel) {
            continue;
        }
        // Binary or non-UTF-8 files are not read as text; they are listed as not covered below.
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let n = text.to_lowercase().matches(&lower).count();
        if n > 0 {
            plan.total_matches += n;
            plan.files.push(ErasureFile {
                path: rel.clone(),
                matches: n,
                kind: file_kind(&rel).to_string(),
            });
        }
    }
    // HISTORY STORE: read-only scan of every version (file and container scope), text only.
    let hist = crate::history::open_shared(root.join("history"));
    let scan = hist.erasure_scan(&lower, cutoff_ms);
    plan.total_matches += scan.hits.iter().map(|h| h.matches).sum::<usize>();
    plan.history = scan.hits;
    plan.history_binary_versions = scan.binary_versions;
    plan.history_unreadable = scan.unreadable;
    plan.not_covered = vec![
        "the LIVE container record held by the ZSEI store (the global memory-mapped store and caches are not text files; erase the live record with UpdateContainer/DeleteContainer per container — its history versions ARE covered above)".into(),
        "history versions that are not UTF-8 text, and versions that could not be rebuilt (counts above)".into(),
        "keyword and relationship indexes derived from the data (rebuilt from containers)".into(),
        "binary or non-UTF-8 files".into(),
        "copies already published to peers (cannot be recalled)".into(),
        "provider-side copies at model providers (governed by their terms; see the transfer requirement)".into(),
        "backups outside the data dir".into(),
    ];
    Ok(plan)
}

/// Destructive: replace every case-insensitive occurrence of `needle` with `[erased]` in the data dir's text files. Requires the operator's
/// confirmation phrase, a needle of >= 4 characters and `erasure.enabled`. Writes an audit row (needle HASH only). Optional before-copy only
/// when the policy keeps one. Returns the plan that was executed.
pub fn erasure_apply(needle: &str, confirm: &str, by: &str) -> Result<ErasurePlan, String> {
    erasure_apply_with(needle, confirm, by, None)
}

pub fn erasure_apply_with(needle: &str, confirm: &str, by: &str, older_than_days: Option<u64>) -> Result<ErasurePlan, String> {
    let policy = load_policy();
    if !policy.erasure.enabled {
        return Err("erasure is disabled by the instance policy".into());
    }
    if confirm != "ERASE" {
        return Err("confirmation phrase must be exactly ERASE".into());
    }
    let plan = erasure_plan_with(needle, older_than_days)?;
    let root = std::path::PathBuf::from(data_dir());
    let lower = needle.to_lowercase();
    let stamp = now_ms();
    for f in &plan.files {
        let p = root.join(&f.path);
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        if policy.erasure.keep_before_copy {
            let bak = root
                .join("erasure_before")
                .join(stamp.to_string())
                .join(&f.path);
            if let Some(parent) = bak.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("before-copy dir: {e}"))?;
            }
            std::fs::write(&bak, &text).map_err(|e| format!("before-copy: {e}"))?;
        }
        // Case-insensitive replace by walking the lowercase copy's match offsets. `to_lowercase` can change byte lengths for some scripts,
        // so only files whose lowercase form has the same length are rewritten in place; others are reported, not guessed at.
        let low = text.to_lowercase();
        if low.len() != text.len() {
            tracing::warn!("erasure: {} changes byte length when lower-cased — not rewritten (listed for manual handling)", f.path);
            continue;
        }
        let mut out = String::with_capacity(text.len());
        let mut last = 0usize;
        for (idx, _) in low.match_indices(&lower) {
            if idx < last
                || !text.is_char_boundary(idx)
                || !text.is_char_boundary(idx + lower.len())
            {
                continue;
            }
            out.push_str(&text[last..idx]);
            out.push_str("[erased]");
            last = idx + lower.len();
        }
        out.push_str(&text[last..]);
        let tmp = p.with_extension("erasing.tmp");
        std::fs::write(&tmp, &out).map_err(|e| format!("write {}: {e}", f.path))?;
        std::fs::rename(&tmp, &p).map_err(|e| format!("replace {}: {e}", f.path))?;
    }
    // HISTORY: tombstone every matching version and delete chunk objects nothing references any more (reference-aware).
    let mut plan = plan;
    if !plan.history.is_empty() {
        let hist = crate::history::open_shared(root.join("history"));
        let r = hist.erase(&plan.history, &plan.needle_hash).map_err(|e| format!("history erase: {e}"))?;
        plan.applied_history = Some(r);
    }
    record_decision(
        "erasure",
        &plan.needle_hash,
        None,
        &policy,
        "",
        "applied",
        &[],
        &format!(
            "{} file(s), {} history version(s), {} match(es) by {by}",
            plan.files.len(),
            plan.history.len(),
            plan.total_matches
        ),
    );
    Ok(plan)
}

// ============================================================================
// ADOPT / EXPORT (policy sharing is manifest-only, staged, operator-gated)
// ============================================================================

/// The kinds this instance may PUBLISH to peers (G5). `p2p.publish_kinds` empty = the four shipped kinds (methodology,
/// jurisdiction_rule_set, pipeline, tool); a non-empty list is exactly what the operator chose. `jurisdiction_policy` (the instance's own
/// policy offered as a manifest) is only ever publishable when the operator listed it AND `p2p.share_policy_as_offer` is true — it is never
/// part of the default set. Blueprints, containers and results are not publishable kinds at all (the network door refuses them).
pub fn publish_kind_allowed(kind: &str) -> bool {
    publish_kind_allowed_by(&load_policy(), kind)
}

pub fn publish_kind_allowed_by(policy: &JurisdictionPolicy, kind: &str) -> bool {
    const DEFAULT_KINDS: [&str; 4] = ["methodology", "jurisdiction_rule_set", "pipeline", "tool"];
    if kind == "jurisdiction_policy" {
        return policy.p2p.share_policy_as_offer && policy.p2p.publish_kinds.iter().any(|k| k == kind);
    }
    if policy.p2p.publish_kinds.is_empty() {
        DEFAULT_KINDS.contains(&kind)
    } else {
        policy.p2p.publish_kinds.iter().any(|k| k == kind)
    }
}

/// Adopt the `policy` block of a STAGED jurisdiction content file (`peer_staging/jurisdiction/<file>.json`) as the next policy version.
/// Operator-gated (the HTTP route requires an authenticated operator call); nothing is applied automatically when a peer offer is staged.
pub fn adopt_staged_policy(rel_path: &str, by: &str) -> Result<JurisdictionPolicy, String> {
    if rel_path.contains("..") || !rel_path.starts_with("peer_staging/jurisdiction/") {
        return Err("path must be under peer_staging/jurisdiction/".into());
    }
    let text =
        std::fs::read_to_string(path(rel_path)).map_err(|e| format!("read staged file: {e}"))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("staged file is not JSON: {e}"))?;
    let block = v
        .get("policy")
        .cloned()
        .ok_or("staged file carries no `policy` block")?;
    let candidate: JurisdictionPolicy =
        serde_json::from_value(block).map_err(|e| format!("policy block invalid: {e}"))?;
    if candidate.providers.is_empty() || candidate.allow_personal_data_regions.is_empty() {
        return Err(
            "a policy must name providers and allowed regions (an empty policy is not adopted)"
                .into(),
        );
    }
    save_policy(candidate, by, &format!("adopted:{rel_path}"))
}

/// EXPLICIT operator action (never automatic): add the shipped default rows that a SAVED policy predates — `providers` (by `endpoint_contains`),
/// `tool_egress` (by `tool_prefix`, only when the saved policy carries an explicit list) and `requirements` (by `key`) — without touching
/// anything the operator already has: an existing row is never overwritten, reordered or removed. `preview = true` returns the diff only
/// and writes nothing. A real merge is one versioned history row (origin `merge_defaults`). Returns the added rows either way.
pub fn merge_shipped_defaults(preview: bool, by: &str) -> Result<serde_json::Value, String> {
    let current = load_policy();
    let defaults = shipped_defaults();
    let mut next = current.clone();
    let mut added_providers: Vec<ProviderRule> = Vec::new();
    for d in &defaults.providers {
        if !current.providers.iter().any(|c| c.endpoint_contains == d.endpoint_contains) {
            added_providers.push(d.clone());
        }
    }
    next.providers.extend(added_providers.iter().cloned());
    let mut added_egress: Vec<ToolEgressRule> = Vec::new();
    if let Some(cur_rows) = current.tool_egress.as_ref() {
        // `None` already means "the shipped rows apply", so there is nothing to merge; an explicit list may predate newer shipped rows.
        for d in defaults.tool_egress.clone().unwrap_or_default() {
            if !cur_rows.iter().any(|c| c.tool_prefix == d.tool_prefix) {
                added_egress.push(d);
            }
        }
        let mut rows = cur_rows.clone();
        rows.extend(added_egress.iter().cloned());
        next.tool_egress = Some(rows);
    }
    let mut added_requirements: Vec<Requirement> = Vec::new();
    for d in &defaults.requirements {
        if !current.requirements.iter().any(|c| c.key == d.key) {
            added_requirements.push(d.clone());
        }
    }
    next.requirements.extend(added_requirements.iter().cloned());
    let changed = !added_providers.is_empty() || !added_egress.is_empty() || !added_requirements.is_empty();
    let mut out = serde_json::json!({
        "preview": preview,
        "changed": changed,
        "from_version": current.version,
        "added": {
            "providers": added_providers,
            "tool_egress": added_egress,
            "requirements": added_requirements.iter().map(|r| serde_json::json!({"key": r.key, "title": r.title, "version": r.version})).collect::<Vec<_>>(),
        },
        "note": "Existing rows are never overwritten. A newly added requirement is unaccepted until the operator accepts it (it holds outbound calls until then).",
    });
    if !preview && changed {
        let saved = save_policy(next, by, "merge_defaults")?;
        out["to_version"] = serde_json::json!(saved.version);
    }
    Ok(out)
}

/// The live policy as a jurisdiction content file (disclaimer + one marker rule + `policy`) that the existing marketplace staging accepts.
pub fn export_policy_as_content() -> serde_json::Value {
    let p = load_policy();
    serde_json::json!({
        "disclaimer": "Instance jurisdiction POLICY exported for sharing as a manifest. Engineering configuration, NOT legal advice; the receiving operator reviews it and adopts it deliberately (never automatic). Contains no personal data and no content.",
        "rules": [{
            "scope": "Global",
            "condition": "jurisdiction policy",
            "action": "Log",
            "source": "instance policy export (marker rule so the staging validator accepts the file)",
            "retrieved_snippet": null,
            "official_source": null,
            "aliases": []
        }],
        "policy": p,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_policy_parses_and_is_never_open() {
        let p = shipped_defaults();
        assert!(p.enabled && p.require_agreements_before_outbound);
        assert!(!p.providers.is_empty() && !p.allow_personal_data_regions.is_empty());
        // The GDPR-sourced agreements are declared by the EU jurisdiction content (national/eu.json), not instance-wide: a DO instance
        // sees none of them unless an EU nexus is declared (see requirements.rs tests).
        assert!(p.requirements.is_empty() && p.nexus_jurisdictions.is_empty());
        assert_eq!(p.on_personal_data_outbound, "await_operator");
        assert_ne!(p.version.to_string(), "", "version is a number");
    }

    #[test]
    fn detector_finds_shapes_and_returns_kinds_not_values() {
        let kinds: Vec<String> = ["email", "phone", "iban", "card_number"].iter().map(|s| s.to_string()).collect();
        // 2026-12-31: the public test card number is JOINED at run time, so that this source file holds no card-shaped run when a pipeline analyses it. (It was changed on the
        // belief that this file caused the repeated hold of 12-30; it did not: see `part_of_a_decimal`.)
        let found = detect_personal_data_shapes(&format!("mail me at a.b@example.org or +44 20 7946 0958; card {}", ["4111", "1111", "1111", "1111"].join(" ")), &kinds);
        assert!(found.contains(&"email".to_string()));
        assert!(found.contains(&"phone".to_string()));
        assert!(found.contains(&"card_number".to_string()));
        assert!(detect_personal_data_shapes("list the first five prime numbers", &kinds).is_empty());
        // a 16-digit number that fails Luhn is not a card number
        assert!(!detect_personal_data_shapes("order 1234 5678 9012 3456", &kinds).contains(&"card_number".to_string()));
    }

    #[test]
    fn unlisted_or_unknown_destination_is_never_allowed_by_default() {
        let p = shipped_defaults();
        let over = serde_json::json!({ "model_override_config": { "api_endpoint": "https://api.example-llm.com/v1" } });
        let region = classify_destination(&p, &over);
        assert!(!p.allow_personal_data_regions.contains(&region), "an endpoint no provider rule matches must not be treated as allowed");
        let local = serde_json::json!({ "model_override_config": { "api_endpoint": "http://localhost:8080/v1" } });
        assert_eq!(classify_destination(&p, &local), "local");
    }

    #[test]
    fn pipeline_egress_is_per_pipeline_not_the_model_endpoint() {
        let none = serde_json::Value::Null;
        // audited local pipelines have no egress of their own; the prompt pipeline is judged by the model endpoint
        assert!(matches!(pipeline_egress(5, &none), Egress::None));
        assert!(matches!(pipeline_egress(102, &none), Egress::None));
        assert!(matches!(pipeline_egress(9, &none), Egress::Model));
        // web search leaves to the search provider; a browser navigation to its URL's host
        assert!(matches!(pipeline_egress(56, &none), Egress::Endpoint { .. }));
        // a REMOVED shipped id (25 BrowserNavigation, 2026-11-26) is no longer audited: something registered under it is unaudited
        match pipeline_egress(25, &none) {
            Egress::Endpoint { dest, .. } => assert_eq!(dest, "unaudited-pipeline:25"),
            _ => panic!("a freed id must not be judged local"),
        }
        // an unaudited (tool-created / self-registered) id is never judged "local" by default
        match pipeline_egress(4242, &none) {
            Egress::Endpoint { dest, .. } => assert_eq!(dest, "unaudited-pipeline:4242"),
            _ => panic!("an unaudited pipeline must take its own destination label"),
        }
    }

    #[test]
    fn shipped_tool_egress_rows_cover_the_external_sidecars() {
        let rows = shipped_defaults().tool_egress.unwrap_or_default();
        // 2026-12-31 (review M17): chem_ (PubChem) and protein_ (UniProt) reach remote hosts and had no row, so they passed as local
        for prefix in ["web_search", "geo_", "gcal_", "zoom_", "farm_", "chem_", "protein_"] {
            assert!(rows.iter().any(|r| r.tool_prefix == prefix), "missing tool_egress row for {prefix}");
        }
    }

    #[test]
    fn provider_rows_match_the_host_not_a_mention() {
        assert!(row_matches("http://localhost:8080/v1", "localhost"));
        assert!(row_matches("https://api.openai.com/v1/chat", "api.openai.com"));
        assert!(row_matches("https://eu.api.openai.com", "api.openai.com"));
        // a destination that only MENTIONS a local row is not local
        assert!(!row_matches("https://evil.example/v1?u=localhost", "localhost"));
        assert!(!row_matches("http://localhost.evil.com/", "localhost"));
        assert!(!row_matches("http://localhost@evil.com/", "localhost"));
        assert!(!row_matches("http://127.0.0.1.evil.com", "127.0.0.1"));
        assert!(row_matches("http://127.0.0.1:50051/x", "127.0.0.1"));
        assert!(row_matches("http://localhost:11434", "localhost:11434"));
        // one-identity labels are exact
        assert!(row_matches("agent:claude-code", "agent:claude-code"));
        assert!(!row_matches("agent:claude-code-evil", "agent:claude-code"));
        assert!(row_matches("cli:codex", "cli:codex"));
        // free-form labels keep containment
        assert!(row_matches("https://nominatim.openstreetmap.org + https://overpass-api.de", "overpass-api.de"));
    }

    #[test]
    fn an_utterance_id_is_not_a_card_number_but_real_card_layouts_are() {
        // S18 (live 2026-12-01): LibriSpeech IDs pass Luhn by chance; their 3-6-4 layout and prefix are not a card's
        assert!(luhn_ok("777-126732-0009"), "the id passes Luhn (that was the false positive)");
        assert!(!card_layout_ok("777-126732-0009"));
        // (the test numbers are joined at run time so this file holds no card-shaped run; see the note in `detector_finds_shapes_and_returns_kinds_not_values`)
        assert!(card_layout_ok(&["4111", "1111", "1111", "1111"].join(" ")));
        assert!(card_layout_ok(&["4111", "1111", "1111", "1111"].concat()));
        assert!(card_layout_ok(&["3782", "822463", "10005"].join(" ")), "Amex 4-6-5");
        assert!(card_layout_ok(&["5555", "5555", "5555", "4444"].join("-")));
        assert!(!card_layout_ok("1234 5678 9012 3456"), "no network prefix");
    }

    // 2026-12-31 (live): the decimals of a code metric pass Luhn and the layout test; a number inside a decimal is no card, a card beside punctuation still is
    #[test]
    fn the_digits_of_a_decimal_are_not_a_card_number() {
        let kinds = vec!["card_number".to_string()];
        let metric = "complexity_metrics: {\"maintainability_index\":26.556413650512695}";
        assert!(luhn_ok("556413650512695") && card_layout_ok("556413650512695"), "that is why it was held");
        assert!(detect_personal_data_shapes(metric, &kinds).is_empty());
        let card = ["4111", "1111", "1111", "1111"].concat();
        assert!(detect_personal_data_shapes(&format!("total {card}.75 units"), &kinds).is_empty());
        for real in [format!("card: {card}."), format!("card no.{card}"), format!("({card})"), format!("ends. {card}")] {
            assert_eq!(detect_personal_data_shapes(&real, &kinds), kinds, "{real}");
        }
    }

    #[test]
    fn luhn_accepts_a_valid_number_and_rejects_a_bad_one() {
        assert!(luhn_ok(&["4111", "1111", "1111", "1111"].concat()));
        assert!(!luhn_ok(&["4111", "1111", "1111", "1112"].concat()));
    }
}
