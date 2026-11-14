//! OPT-IN USAGE LIMITS (operator 2026-11-13: "no quota gating is correct, but for MCP vs non-MCP allow a limit to be established; by default
//! none is established").
//!
//! The doctrine against quota GATING stands: nothing here is on by default, nothing is created automatically, nothing rotates providers, and
//! background actors are not throttled unless the OPERATOR names a limit for them. The configuration file `<data_dir>/usage_limits.json`
//! does not exist until the operator saves one; an absent or empty config behaves exactly like today (no counting, no holds, no cost).
//!
//! Two classes, separate keys:
//!   * `mcp`     — calls to MCP tools (`/mcp/call`, in-process tool calls). Keys: a tool name, a prefix with a trailing `*` (`geo_*`), or the
//!                 calling agent name (`agent:<name>`).
//!   * `non_mcp` — model/provider calls (the prompt and zero-shot pipelines). Keys: a model name, an endpoint host, a provider label
//!                 (`cli:codex`), or a prefix with a trailing `*`.
//! Each class has an optional `default` limit and per-key limits. A limit is `per_hour` and/or `per_day` (rolling windows).
//!
//! REACHING A LIMIT HOLDS THE CALL (pause/await, like every other gate): the call returns `AWAITING_OPERATOR: usage limit…` with the window
//! and the reset time, a durable awaiting item (`usage_limit`) is opened, and the caller's pause/retry machinery tries again; the item is
//! resolved when the call passes. It is never failed open, never silently dropped, never moved to another provider. The operator can raise or
//! remove the limit at any time (Settings → Usage limits); a change wakes every held call.
//!
//! Events are counted (and persisted, `usage_events.jsonl`, append-only) ONLY for keys that have a limit — zero overhead when none is set.
//! A held call is not counted; the call that finally passes is.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

const FILE: &str = "usage_limits.json";
const HISTORY: &str = "usage_limits_history.jsonl";
const EVENTS: &str = "usage_events.jsonl";
pub const KIND_USAGE_LIMIT: &str = "usage_limit";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Limit {
    #[serde(default)]
    pub per_hour: Option<u64>,
    #[serde(default)]
    pub per_day: Option<u64>,
}

impl Limit {
    fn is_empty(&self) -> bool {
        self.per_hour.is_none() && self.per_day.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ClassLimits {
    /// Applies to every call of the class that has no per-key limit. `None` = unlimited.
    #[serde(default)]
    pub default: Option<Limit>,
    #[serde(default)]
    pub keys: BTreeMap<String, Limit>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct UsageLimits {
    #[serde(default)]
    pub version: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub updated_by: String,
    #[serde(default)]
    pub mcp: ClassLimits,
    #[serde(default)]
    pub non_mcp: ClassLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    Mcp,
    NonMcp,
}

impl Class {
    fn tag(self) -> &'static str {
        match self {
            Class::Mcp => "mcp",
            Class::NonMcp => "non_mcp",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Held {
    pub class: &'static str,
    /// The configured rule that was reached (`default` or the key).
    pub rule: String,
    /// `hour` | `day`.
    pub window: &'static str,
    pub limit: u64,
    pub used: u64,
    pub resets_in_secs: u64,
}

impl Held {
    pub fn message(&self) -> String {
        format!(
            "{} usage limit reached for '{}' ({}): {} of {} per {} used; resets in {}s. The call is held and retried; the operator can raise or remove the limit in Settings -> Usage limits.",
            crate::orchestrator::jurisdiction::policy::AWAITING_PREFIX,
            self.rule,
            self.class,
            self.used,
            self.limit,
            self.window,
            self.resets_in_secs
        )
    }
}

pub enum Verdict {
    Allowed,
    Held(Held),
}

fn data_dir() -> String {
    std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())
}

fn path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(&data_dir()).join(name)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ── configuration (cached per file mtime) ───────────────────────────────────

fn cfg_cache() -> &'static Mutex<Option<(SystemTime, UsageLimits)>> {
    static C: OnceLock<Mutex<Option<(SystemTime, UsageLimits)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

/// The operator's limits. A missing file = nothing established (the default). An unreadable file is reported loudly and treated as
/// "nothing established" ONLY because it was never an enforced safety gate — a limit is an operator preference, not a guard.
pub fn current() -> UsageLimits {
    let p = path(FILE);
    let Ok(meta) = std::fs::metadata(&p) else { return UsageLimits::default() };
    let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    if let Some((t, c)) = cfg_cache().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if *t == mtime {
            return c.clone();
        }
    }
    let parsed = match std::fs::read_to_string(&p).map(|t| serde_json::from_str::<UsageLimits>(&t)) {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            // LAST KNOWN GOOD (2026-11-13, R1 follow-up): an operator-established limit does not silently vanish because the file was
            // damaged — the previously parsed limits keep applying until the file is fixed.
            if let Some((_, c)) = cfg_cache().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                tracing::error!(error = %e, "usage_limits.json is not valid — the last good limits keep applying until it is fixed");
                return c.clone();
            }
            tracing::error!(error = %e, "usage_limits.json is not valid — no limit is enforced until it is fixed (limits are an operator preference, not a safety gate)");
            UsageLimits::default()
        }
        Err(e) => {
            if let Some((_, c)) = cfg_cache().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                tracing::error!(error = %e, "usage_limits.json could not be read — the last good limits keep applying until it can be");
                return c.clone();
            }
            tracing::error!(error = %e, "usage_limits.json could not be read — no limit is enforced until it can be");
            UsageLimits::default()
        }
    };
    *cfg_cache().lock().unwrap_or_else(|e| e.into_inner()) = Some((mtime, parsed.clone()));
    parsed
}

fn normalise(mut l: UsageLimits) -> UsageLimits {
    for c in [&mut l.mcp, &mut l.non_mcp] {
        if c.default.as_ref().map_or(false, Limit::is_empty) {
            c.default = None;
        }
        c.keys = c.keys.iter().filter(|(k, v)| !k.trim().is_empty() && !v.is_empty()).map(|(k, v)| (k.trim().to_lowercase(), v.clone())).collect();
    }
    l
}

/// Save the operator's limits (versioned, history appended, never rotated). An all-empty config is saved as such (= unlimited). A change
/// wakes every held call so it re-checks at once.
pub fn save(new: UsageLimits, by: &str) -> Result<UsageLimits, String> {
    let prev = current();
    let mut n = normalise(new);
    n.version = prev.version + 1;
    n.updated_at = now_ms();
    n.updated_by = by.to_string();
    let body = serde_json::to_string_pretty(&n).map_err(|e| e.to_string())?;
    crate::durable_write::replace(path(FILE), body.into_bytes());
    crate::durable_write::append_json(path(HISTORY), &serde_json::to_value(&n).map_err(|e| e.to_string())?);
    *cfg_cache().lock().unwrap_or_else(|e| e.into_inner()) = None;
    crate::orchestrator::awaiting::await_wake().notify_waiters();
    Ok(n)
}

// ── matching ────────────────────────────────────────────────────────────────

fn rule_matches(rule: &str, key: &str) -> bool {
    match rule.strip_suffix('*') {
        Some(prefix) => key.starts_with(prefix),
        None => rule == key,
    }
}

/// The limit that governs a call: the first per-key rule matching any candidate key (exact beats prefix), else the class default.
fn governing(cl: &ClassLimits, keys: &[String]) -> Option<(String, Limit)> {
    let lowered: Vec<String> = keys.iter().map(|k| k.to_lowercase()).filter(|k| !k.is_empty()).collect();
    for k in &lowered {
        if let Some(l) = cl.keys.get(k) {
            return Some((k.clone(), l.clone()));
        }
    }
    let mut best: Option<(&String, &Limit)> = None;
    for (rule, l) in &cl.keys {
        if rule.ends_with('*') && lowered.iter().any(|k| rule_matches(rule, k)) {
            if best.map_or(true, |(b, _)| rule.len() > b.len()) {
                best = Some((rule, l));
            }
        }
    }
    if let Some((r, l)) = best {
        return Some((r.clone(), l.clone()));
    }
    cl.default.clone().map(|l| ("default".to_string(), l))
}

// ── counting (events only for limited rules) ────────────────────────────────

struct Events {
    loaded: bool,
    /// (class tag, rule) -> event times (ms), oldest first.
    by_rule: HashMap<(String, String), Vec<u64>>,
    /// await ids opened by a hold, resolved when the call passes.
    held_ids: HashSet<String>,
}

fn events() -> &'static Mutex<Events> {
    static E: OnceLock<Mutex<Events>> = OnceLock::new();
    E.get_or_init(|| Mutex::new(Events { loaded: false, by_rule: HashMap::new(), held_ids: HashSet::new() }))
}

fn load_events_once(e: &mut Events) {
    if e.loaded {
        return;
    }
    e.loaded = true;
    let cutoff = now_ms().saturating_sub(86_400_000);
    if let Ok(text) = std::fs::read_to_string(path(EVENTS)) {
        for line in text.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            let (Some(t), Some(c), Some(k)) = (v["t"].as_u64(), v["c"].as_str(), v["k"].as_str()) else { continue };
            if t >= cutoff {
                e.by_rule.entry((c.to_string(), k.to_string())).or_default().push(t);
            }
        }
    }
}

/// Count one call against the class's governing limit, or report that the limit is reached. No limit established = `Allowed`, nothing
/// recorded. `keys` are the candidate identities of the call (tool/agent for MCP; model/endpoint host/provider for non-MCP).
pub fn check_and_count(class: Class, keys: &[String]) -> Verdict {
    let cfg = current();
    let cl = match class {
        Class::Mcp => &cfg.mcp,
        Class::NonMcp => &cfg.non_mcp,
    };
    if cl.default.is_none() && cl.keys.is_empty() {
        return Verdict::Allowed;
    }
    let Some((rule, limit)) = governing(cl, keys) else { return Verdict::Allowed };
    let now = now_ms();
    let tag = class.tag().to_string();
    let mut ev = events().lock().unwrap_or_else(|e| e.into_inner());
    load_events_once(&mut ev);
    let id = crate::orchestrator::awaiting::make_await_id(KIND_USAGE_LIMIT, &format!("{tag}:{rule}"), None);
    let times = ev.by_rule.entry((tag.clone(), rule.clone())).or_default();
    times.retain(|t| *t >= now.saturating_sub(86_400_000));
    for (win, ms, cap) in [("hour", 3_600_000u64, limit.per_hour), ("day", 86_400_000u64, limit.per_day)] {
        let Some(cap) = cap else { continue };
        let in_window: Vec<u64> = times.iter().copied().filter(|t| *t + ms > now).collect();
        if in_window.len() as u64 >= cap {
            // the window frees a slot when its OLDEST counted event leaves it (cap == 0 = fully paused: reset unknown -> the window length)
            let resets = in_window.first().map(|t| (*t + ms).saturating_sub(now) / 1000 + 1).unwrap_or(ms / 1000);
            let held = Held { class: class.tag(), rule: rule.clone(), window: win, limit: cap, used: in_window.len() as u64, resets_in_secs: resets };
            ev.held_ids.insert(id.clone());
            drop(ev);
            let _ = crate::orchestrator::awaiting::open(&data_dir(), KIND_USAGE_LIMIT, &format!("{tag}:{rule}"), None, None, &held.message());
            return Verdict::Held(held);
        }
    }
    times.push(now);
    let resolved = ev.held_ids.remove(&id);
    drop(ev);
    crate::durable_write::append_json(path(EVENTS), &serde_json::json!({ "t": now, "c": tag, "k": rule }));
    if resolved {
        let _ = crate::orchestrator::awaiting::mark_resolved(&data_dir(), &id, "window rolled or limit changed");
    }
    Verdict::Allowed
}

/// Live view for the UI: the configuration plus, for every limited rule, usage in each window and when the next slot frees.
pub fn state() -> serde_json::Value {
    let cfg = current();
    let now = now_ms();
    let mut ev = events().lock().unwrap_or_else(|e| e.into_inner());
    load_events_once(&mut ev);
    let mut rows = Vec::new();
    for (class, cl) in [(Class::Mcp, &cfg.mcp), (Class::NonMcp, &cfg.non_mcp)] {
        let mut rules: Vec<(String, Limit)> = cl.keys.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        if let Some(d) = &cl.default {
            rules.push(("default".to_string(), d.clone()));
        }
        for (rule, l) in rules {
            let times: Vec<u64> = ev.by_rule.get(&(class.tag().to_string(), rule.clone())).cloned().unwrap_or_default();
            let used = |ms: u64| times.iter().filter(|t| **t + ms > now).count() as u64;
            rows.push(serde_json::json!({
                "class": class.tag(), "rule": rule, "per_hour": l.per_hour, "per_day": l.per_day,
                "used_hour": used(3_600_000), "used_day": used(86_400_000),
                "held": ev.held_ids.contains(&crate::orchestrator::awaiting::make_await_id(KIND_USAGE_LIMIT, &format!("{}:{}", class.tag(), rule), None)),
            }));
        }
    }
    serde_json::json!({ "limits": cfg, "rules": rows, "any_established": !rows.is_empty() })
}

/// Candidate identities of a model call, from the pipeline input (`model_override_config`) and the environment.
pub fn model_keys(input: &serde_json::Value) -> Vec<String> {
    let over = input.get("model_override_config");
    let s = |k: &str| over.and_then(|o| o.get(k)).and_then(|v| v.as_str()).map(str::to_string);
    let mut keys: Vec<String> = Vec::new();
    for k in ["model_name", "model", "provider", "model_type"] {
        if let Some(v) = s(k) {
            keys.push(v);
        }
    }
    let endpoint = s("api_endpoint").or_else(|| std::env::var("OZONE_API_ENDPOINT").ok()).unwrap_or_default();
    if !endpoint.is_empty() {
        let lower = endpoint.to_lowercase();
        keys.push(lower.clone());
        if let Some(rest) = lower.split("://").nth(1) {
            keys.push(rest.split('/').next().unwrap_or("").to_string());
        }
    }
    if let Ok(m) = std::env::var("OZONE_MODEL_NAME") {
        keys.push(m);
    }
    keys.retain(|k| !k.is_empty());
    keys
}

/// `true` when a model call is really an MCP call (judged and counted on the MCP side).
pub fn is_mcp_model(input: &serde_json::Value) -> bool {
    let over = input.get("model_override_config");
    let t = over.and_then(|o| o.get("model_type")).and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    let ep = over.and_then(|o| o.get("api_endpoint")).and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    t == "mcp" || ep.starts_with("mcp:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_unlimited() {
        let cl = ClassLimits::default();
        assert!(cl.default.is_none() && cl.keys.is_empty());
        assert!(governing(&cl, &["anything".to_string()]).is_none());
    }

    #[test]
    fn exact_beats_prefix_beats_default() {
        let mut cl = ClassLimits::default();
        cl.default = Some(Limit { per_hour: Some(1), per_day: None });
        cl.keys.insert("geo_*".into(), Limit { per_hour: Some(2), per_day: None });
        cl.keys.insert("geo_lookup".into(), Limit { per_hour: Some(3), per_day: None });
        assert_eq!(governing(&cl, &["GEO_lookup".to_string()]).unwrap().0, "geo_lookup");
        assert_eq!(governing(&cl, &["geo_other".to_string()]).unwrap().0, "geo_*");
        assert_eq!(governing(&cl, &["zzz".to_string()]).unwrap().0, "default");
    }

    #[test]
    fn empty_limits_are_dropped_on_save_normalisation() {
        let mut l = UsageLimits::default();
        l.mcp.default = Some(Limit::default());
        l.mcp.keys.insert("  ".into(), Limit { per_hour: Some(1), per_day: None });
        l.mcp.keys.insert("Tool".into(), Limit { per_hour: None, per_day: None });
        let n = normalise(l);
        assert!(n.mcp.default.is_none() && n.mcp.keys.is_empty());
    }
}
