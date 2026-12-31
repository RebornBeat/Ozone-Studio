//! PER-JURISDICTION REQUIREMENTS (operator 2026-11-13: "per jurisdiction, where each jurisdiction may or can require something").
//!
//! The instance policy has always carried instance-wide `requirements` (agreements the operator accepts once). This module adds the other
//! half: a jurisdiction CONTENT file (`global.json`, `national/<code>.json`, `local/<code>.json`) may itself declare `requirements[]`, and
//! may `extends` other jurisdictions (e.g. a member state extends `eu`). The EFFECTIVE set for a call or a walk is
//!
//!   instance policy requirements  ∪  requirements of every applicable jurisdiction
//!
//! where "applicable" = `global` (always; UN-level, also for agent providers on their own terms) + the instance region + its national
//! prefix (`us-ca` -> `us`) + everything those extend + the scopes of the rules the gate itself loaded for the request. De-duplicated by
//! `key`, strictest enforcement wins (block > agreement > action > warn).
//!
//! Enforcement of a jurisdiction-declared requirement:
//!   * `agreement` — an applicable, unaccepted requirement HOLDS the call (awaiting item; pause, never allow, never skip).
//!   * `action`    — like `agreement`, but the operator "marks it done" (DPIA done, records kept…): same durable acceptance record.
//!   * `block`     — the call (or the walk, when `applies.actions` lists `walk`) is denied; acceptance cannot lift it.
//! A requirement's `applies.destinations` narrows it to specific tools/MCPs/agents/providers (matched like `providers` rows).
//!   * `warn`      — logged once per (jurisdiction, key, version) in the decision log and surfaced as a warning; never holds.
//! Acceptance is per (key, version, text) exactly like instance requirements (`/jurisdiction/agree`), and every decision row names the
//! jurisdiction whose requirement acted (`<jurisdiction>:<key>`).
//!
//! A content file whose `requirements` cannot be read FAILS CLOSED: it yields one synthetic `agreement` requirement
//! (`<label>:requirements_unreadable`) that holds until the file is fixed (or the operator explicitly accepts the gap). Nothing is skipped.
//! Engineering input, not legal advice: the shipped examples are acknowledgements drafted from the sources in
//! docs/evidence/jurisdiction-deepening/SOURCES.md, not statements of what a law requires.

use super::policy::{self, Agreement, JurisdictionPolicy, Requirement};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::SystemTime;

fn region_cell() -> &'static RwLock<Option<String>> {
    static R: OnceLock<RwLock<Option<String>>> = OnceLock::new();
    R.get_or_init(|| RwLock::new(None))
}

/// The instance region as the gate sees it (config or hardware-detected; `None` when unknown or jurisdiction enforcement is disabled —
/// only `global` then applies). Set at boot and whenever the config changes.
pub fn set_instance_region(region: Option<String>) {
    *region_cell().write().unwrap_or_else(|p| p.into_inner()) = region.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
}

pub fn instance_region() -> Option<String> {
    region_cell().read().unwrap_or_else(|p| p.into_inner()).clone()
}

fn valid_label(l: &str) -> bool {
    !l.is_empty() && l.len() <= 64 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn content_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from(policy::data_dir()).join("jurisdiction"),
        crate::bootstrap::BootstrapManager::resolve_assets_dir().join("jurisdiction"),
    ]
}

/// Every content file that may declare requirements for `label`, data-dir copy first, shipped copy second.
/// (rules, declared requirements) of the content this instance holds for `label`, or `None` when there is no content file for it.
pub fn content_summary(label: &str) -> Option<(usize, usize)> {
    let path = files_for(&label.to_lowercase()).into_iter().next()?;
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    Some((v["rules"].as_array().map_or(0, |a| a.len()), v["requirements"].as_array().map_or(0, |a| a.len())))
}

fn files_for(label: &str) -> Vec<PathBuf> {
    let l = label.to_lowercase();
    if !valid_label(&l) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for d in content_dirs() {
        let cands = if l == "global" {
            vec![d.join("global.json")]
        } else {
            vec![d.join("national").join(format!("{l}.json")), d.join("local").join(format!("{l}.json"))]
        };
        out.extend(cands.into_iter().filter(|c| c.is_file()));
    }
    out
}

#[derive(Clone, Default)]
pub struct Declared {
    pub requirements: Vec<Requirement>,
    pub extends: Vec<String>,
}

fn unreadable(label: &str, why: String) -> Declared {
    tracing::error!(jurisdiction = label, error = %why, "jurisdiction requirements unreadable — failing closed (a synthetic agreement requirement holds until the file is fixed)");
    Declared {
        requirements: vec![Requirement {
            key: format!("{label}:requirements_unreadable"),
            title: format!("Requirements declared by '{label}' could not be read"),
            text: format!(
                "The jurisdiction content file for '{label}' declares requirements that could not be read ({why}). Until it is fixed, calls it would govern are held. Accepting this acknowledges the gap; fixing the file removes it."
            ),
            source: String::new(),
            version: 1,
            jurisdiction: label.to_string(),
            enforcement: "agreement".to_string(),
            applies: policy::RequirementApplies::default(),
            reviewed: String::new(),
        }],
        extends: Vec::new(),
    }
}

type Signature = Vec<(String, SystemTime)>;

fn cache() -> &'static Mutex<HashMap<String, (Signature, Declared)>> {
    static C: OnceLock<Mutex<HashMap<String, (Signature, Declared)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// What one jurisdiction's content declares: the FIRST candidate file (data-dir copy, then the shipped copy) that carries a `requirements`
/// or `extends` key — so a data-dir copy synced before requirements existed does not mask the shipped declaration. Cached per file mtimes,
/// so a content sync is picked up on the next call.
pub fn read_declared(label: &str) -> Declared {
    let l = label.to_lowercase();
    let paths = files_for(&l);
    if paths.is_empty() {
        return Declared::default();
    }
    let sig: Signature = paths
        .iter()
        .map(|p| (p.to_string_lossy().to_string(), std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)))
        .collect();
    if let Some((s, d)) = cache().lock().unwrap_or_else(|p| p.into_inner()).get(&l) {
        if *s == sig {
            return d.clone();
        }
    }
    let declared = (|| -> Declared {
        for path in &paths {
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => return unreadable(&l, format!("{}: {e}", path.display())),
            };
            let v: serde_json::Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => return unreadable(&l, format!("{}: {e}", path.display())),
            };
            if v.get("requirements").is_none() && v.get("extends").is_none() {
                continue; // this copy predates requirements: try the next candidate
            }
            let extends: Vec<String> = v
                .get("extends")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|s| s.as_str().map(|s| s.to_lowercase())).filter(|s| valid_label(s)).collect())
                .unwrap_or_default();
            let mut requirements = Vec::new();
            if let Some(arr) = v.get("requirements").and_then(|x| x.as_array()) {
                for (i, item) in arr.iter().enumerate() {
                    match serde_json::from_value::<Requirement>(item.clone()) {
                        Ok(mut r) => {
                            r.jurisdiction = l.clone();
                            requirements.push(r);
                        }
                        Err(e) => {
                            // One bad entry must not silently vanish: it becomes the fail-closed synthetic requirement for this file.
                            let mut u = unreadable(&l, format!("entry {i}: {e}"));
                            requirements.append(&mut u.requirements);
                        }
                    }
                }
            }
            return Declared { requirements, extends };
        }
        Declared::default()
    })();
    cache().lock().unwrap_or_else(|p| p.into_inner()).insert(l, (sig, declared.clone()));
    declared
}

/// Jurisdiction labels that apply: `global` + region + national prefix + everything those `extends` + `extra` (scopes the rule gate loaded).
pub fn applicable_jurisdictions(region: Option<&str>, extra: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec!["global".to_string()];
    let mut seen: HashSet<String> = out.iter().cloned().collect();
    let mut queue: Vec<String> = Vec::new();
    if let Some(r) = region {
        let r = r.trim().to_lowercase();
        if valid_label(&r) {
            if let Some((nat, _)) = r.split_once('-') {
                queue.push(nat.to_string());
            }
            queue.push(r);
        }
    }
    queue.extend(extra.iter().map(|s| s.to_lowercase()).filter(|s| valid_label(s)));
    while let Some(l) = queue.pop() {
        if !seen.insert(l.clone()) {
            continue;
        }
        out.push(l.clone());
        queue.extend(read_declared(&l).extends);
    }
    out
}

fn rank(enforcement: &str) -> u8 {
    match enforcement {
        "block" => 3,
        "agreement" => 2,
        "action" => 1,
        "warn" => 0,
        _ => 2, // an unknown label is treated strictly
    }
}

/// instance requirements ∪ requirements of every applicable jurisdiction, de-duplicated by key (strictest enforcement wins).
pub fn effective_requirements(policy: &JurisdictionPolicy, region: Option<&str>, extra_jurisdictions: &[String]) -> Vec<Requirement> {
    let mut all: Vec<Requirement> = policy.requirements.clone();
    for l in applicable_jurisdictions(region, extra_jurisdictions) {
        all.extend(read_declared(&l).requirements);
    }
    let mut out: Vec<Requirement> = Vec::new();
    let mut idx: HashMap<String, usize> = HashMap::new();
    for r in all {
        match idx.get(&r.key) {
            Some(&i) => {
                if rank(&r.enforcement) > rank(&out[i].enforcement) {
                    out[i] = r;
                }
            }
            None => {
                idx.insert(r.key.clone(), out.len());
                out.push(r);
            }
        }
    }
    out
}

/// `effective_requirements` for the instance's own region.
pub fn effective_for_instance(policy: &JurisdictionPolicy) -> Vec<Requirement> {
    // `nexus_jurisdictions`: jurisdictions that apply because of who the instance serves or exchanges with (an EU peer, EU users).
    effective_requirements(policy, instance_region().as_deref(), &policy.nexus_jurisdictions)
}

/// Whether a requirement's `applies` scope covers ONE outbound call (shared by the instance step and the jurisdiction-declared step, so the
/// two can never disagree). `personal` is only evaluated when the requirement asks for it.
fn call_in_scope(r: &Requirement, dest_region: &str, dest_label: &str, personal: &mut dyn FnMut() -> bool) -> bool {
    let a = &r.applies;
    if a.outbound == Some(false) {
        return false;
    }
    if !a.actions.is_empty() && !a.actions.iter().any(|x| x == "outbound") {
        return false;
    }
    if !a.regions.is_empty() && !a.regions.iter().any(|x| x == dest_region) {
        return false;
    }
    if !a.destinations.is_empty() && (dest_label.is_empty() || !a.destinations.iter().any(|row| policy::row_matches(dest_label, &row.to_lowercase()))) {
        return false;
    }
    if a.personal_data == Some(true) && !personal() {
        return false;
    }
    true
}

/// Keys of the INSTANCE-level requirements (jurisdiction empty) that hold THIS call: in scope, not a `warn`, and either a `block` (acceptance
/// cannot lift it) or not yet accepted. Nothing is dropped: a held call waits and retries.
pub fn instance_holds_for_call(policy: &JurisdictionPolicy, dest_region: &str, dest_label: &str, text_fn: &dyn Fn() -> String, forced_personal: bool) -> Vec<String> {
    let agreements = policy::load_agreements();
    let mut personal: Option<bool> = None;
    let mut out = Vec::new();
    for r in effective_for_instance(policy).into_iter().filter(|r| r.jurisdiction.is_empty()) {
        if r.enforcement == "warn" {
            continue;
        }
        let mut has_personal = || *personal.get_or_insert_with(|| forced_personal || !policy::detect_personal_data_shapes(&text_fn(), &policy.detection.kinds).is_empty());
        if !call_in_scope(&r, dest_region, dest_label, &mut has_personal) {
            continue;
        }
        if r.enforcement == "block" || !is_accepted(&r, &agreements) {
            out.push(r.key.clone());
        }
    }
    out
}

/// Tags of unaccepted requirements scoped to the `p2p` action (content leaving for a peer), instance or jurisdiction-declared.
pub fn p2p_holds(policy: &JurisdictionPolicy) -> Vec<String> {
    let agreements = policy::load_agreements();
    effective_for_instance(policy)
        .into_iter()
        .filter(|r| r.applies.actions.iter().any(|x| x == "p2p") && r.enforcement != "warn")
        .filter(|r| r.enforcement == "block" || !is_accepted(r, &agreements))
        .map(|r| tag(&r))
        .collect()
}

pub fn is_accepted(r: &Requirement, agreements: &[Agreement]) -> bool {
    agreements
        .iter()
        .find(|a| a.key == r.key)
        .map(|a| a.accepted && a.text_hash == policy::requirement_hash(r))
        .unwrap_or(false)
}

fn warned_once(tag: &str) -> bool {
    static W: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(|p| p.into_inner()).insert(tag.to_string())
}

fn line(r: &Requirement) -> String {
    let who = if r.jurisdiction.is_empty() { "instance" } else { r.jurisdiction.as_str() };
    format!("[{}] {}: {}", who.to_uppercase(), r.title, r.text)
}

/// What the jurisdiction-declared requirements demand of ONE outbound call.
#[derive(Default)]
pub struct OutboundEffects {
    pub hold: Vec<Requirement>,
    pub deny: Vec<Requirement>,
    pub warn: Vec<Requirement>,
}

/// Evaluate jurisdiction-declared requirements (not the instance-wide ones, which the agreement step already covers) for a call to
/// destination `region` carrying `text`. `own_terms` (an agent on its own terms): only GLOBAL requirements apply.
pub fn outbound_effects(policy: &JurisdictionPolicy, dest_region: &str, dest_label: &str, text_fn: &dyn Fn() -> String, forced_personal: bool, own_terms: bool) -> OutboundEffects {
    let agreements = policy::load_agreements();
    let mut personal: Option<bool> = None;
    let mut fx = OutboundEffects::default();
    for r in effective_for_instance(policy).into_iter().filter(|r| !r.jurisdiction.is_empty()) {
        if own_terms && r.jurisdiction != "global" {
            continue;
        }
        let mut has_personal = || *personal.get_or_insert_with(|| forced_personal || !policy::detect_personal_data_shapes(&text_fn(), &policy.detection.kinds).is_empty());
        if !call_in_scope(&r, dest_region, dest_label, &mut has_personal) {
            continue;
        }
        let enforcement = r.enforcement.clone();
        match enforcement.as_str() {
            "block" => fx.deny.push(r),
            "warn" => fx.warn.push(r),
            _ => {
                if !is_accepted(&r, &agreements) {
                    fx.hold.push(r);
                }
            }
        }
    }
    fx
}

/// Decision-log label naming which jurisdiction's requirement acted.
pub fn tag(r: &Requirement) -> String {
    format!("{}:{}", if r.jurisdiction.is_empty() { "instance" } else { r.jurisdiction.as_str() }, r.key)
}

/// Log a `warn` requirement once per (jurisdiction, key, version); returns whether it was newly logged.
pub fn log_warn_once(policy: &JurisdictionPolicy, r: &Requirement, entry_point: &str) -> bool {
    if !warned_once(&format!("{}@{}", tag(r), r.version)) {
        return false;
    }
    policy::record_decision(entry_point, &blake3::hash(tag(r).as_bytes()).to_hex()[..32], instance_region().as_deref(), policy, "", "warned_requirement", &[tag(r)], &line(r));
    true
}

/// What the requirements demand at WALK ENTRY (Stage 0).
#[derive(Default)]
pub struct WalkEffects {
    pub blocked: Vec<String>,
    pub warnings: Vec<String>,
    pub held: Option<String>,
}

/// `rule_labels` = scopes of the rules the gate loaded for this request (the same resolution the rule gate uses).
pub fn walk_effects(policy: &JurisdictionPolicy, region: Option<&str>, rule_labels: &[String]) -> WalkEffects {
    let agreements = policy::load_agreements();
    let mut fx = WalkEffects::default();
    let mut held: Vec<String> = Vec::new();
    let mut labels: Vec<String> = rule_labels.to_vec();
    labels.extend(policy.nexus_jurisdictions.iter().cloned());
    // 2026-12-31 (jurisdiction review finding 7): an INSTANCE requirement (empty `jurisdiction`) scoped to walks (`applies.actions` lists "walk") was filtered
    // out here, so it never held, warned or blocked a walk although this module's own doc says `block` denies the walk when the actions list `walk`. It is kept now;
    // an instance requirement NOT scoped to walks stays out (it governs the outbound calls it covers, in `instance_holds_for_call`).
    for r in effective_requirements(policy, region, &labels)
        .into_iter()
        .filter(|r| !r.jurisdiction.is_empty() || r.applies.actions.iter().any(|x| x == "walk"))
    {
        let walk_scoped = r.applies.actions.iter().any(|x| x == "walk");
        match r.enforcement.as_str() {
            "block" => {
                if walk_scoped {
                    fx.blocked.push(line(&r));
                } else {
                    fx.warnings.push(format!("{} (blocks the outbound calls it covers)", line(&r)));
                }
            }
            "warn" => {
                fx.warnings.push(line(&r));
                log_warn_once(policy, &r, "orchestrate_intake");
            }
            _ => {
                if !is_accepted(&r, &agreements) {
                    if walk_scoped {
                        held.push(tag(&r));
                    }
                    fx.warnings.push(format!("{} — accept / mark done in the Jurisdiction panel", line(&r)));
                }
            }
        }
    }
    if !held.is_empty() {
        fx.held = Some(format!("jurisdiction requirements not accepted before this walk: {}", held.join(", ")));
    }
    fx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupe_keeps_strictest_enforcement() {
        let mk = |enf: &str, j: &str| Requirement {
            key: "k".into(),
            title: "t".into(),
            text: "x".into(),
            source: String::new(),
            version: 1,
            jurisdiction: j.into(),
            enforcement: enf.into(),
            applies: policy::RequirementApplies::default(),
            reviewed: String::new(),
        };
        let mut p = policy::shipped_defaults();
        p.requirements = vec![mk("warn", "")];
        let eff = effective_requirements(&p, None, &[]);
        let k = eff.iter().find(|r| r.key == "k").unwrap();
        assert_eq!(k.enforcement, "warn");
        assert!(rank("block") > rank("agreement") && rank("agreement") > rank("action") && rank("action") > rank("warn"));
    }

    fn req(key: &str, enf: &str, applies: policy::RequirementApplies) -> Requirement {
        Requirement {
            key: key.into(),
            title: key.into(),
            text: "x".into(),
            source: String::new(),
            version: 1,
            jurisdiction: String::new(),
            enforcement: enf.into(),
            applies,
            reviewed: String::new(),
        }
    }

    #[test]
    fn an_instance_requirement_holds_only_the_calls_its_scope_covers() {
        let mut p = policy::shipped_defaults();
        // not an outbound requirement: never holds a model call
        p.requirements = vec![req("logs", "agreement", policy::RequirementApplies { outbound: Some(false), actions: vec!["walk".into()], ..Default::default() })];
        let t = || "hello there".to_string();
        assert!(instance_holds_for_call(&p, "third_country_unverified", "api.example.com", &t, false).is_empty());
        // no scope: holds every outbound call (the documented default)
        p.requirements = vec![req("all", "agreement", policy::RequirementApplies::default())];
        assert_eq!(instance_holds_for_call(&p, "third_country_unverified", "api.example.com", &t, false), vec!["all".to_string()]);
        // personal-data scoped: holds only content that carries a personal-data shape
        p.requirements = vec![req("pd", "agreement", policy::RequirementApplies { personal_data: Some(true), ..Default::default() })];
        assert!(instance_holds_for_call(&p, "third_country_unverified", "api.example.com", &t, false).is_empty());
        let with_email = || "write to someone@example.com today".to_string();
        assert_eq!(instance_holds_for_call(&p, "third_country_unverified", "api.example.com", &with_email, false), vec!["pd".to_string()]);
        // a warn never holds
        p.requirements = vec![req("w", "warn", policy::RequirementApplies::default())];
        assert!(instance_holds_for_call(&p, "x", "", &t, false).is_empty());
    }

    // 2026-12-31 (finding 7): an instance requirement scoped to walks holds the walk until accepted; one NOT scoped to walks never does.
    #[test]
    fn an_instance_requirement_scoped_to_walks_holds_the_walk() {
        let mut p = policy::shipped_defaults();
        p.requirements = vec![req("walk-ack", "agreement", policy::RequirementApplies { outbound: Some(false), actions: vec!["walk".into()], ..Default::default() })];
        let fx = walk_effects(&p, None, &[]);
        assert!(fx.held.as_deref().map_or(false, |h| h.contains("walk-ack")), "an unaccepted walk-scoped instance requirement holds the walk");
        p.requirements = vec![req("call-only", "agreement", policy::RequirementApplies { outbound: Some(true), actions: vec!["outbound".into()], ..Default::default() })];
        let fx = walk_effects(&p, None, &[]);
        assert!(fx.held.as_deref().map_or(true, |h| !h.contains("call-only")), "an outbound-only instance requirement does not hold a walk");
    }

    #[test]
    fn eu_agreements_apply_to_a_do_instance_only_with_an_eu_nexus() {
        let p = policy::shipped_defaults();
        let keys = |extra: &[String]| -> Vec<String> { effective_requirements(&p, Some("do"), extra).into_iter().map(|r| r.key).collect() };
        let plain = keys(&[]);
        for k in ["transfer-awareness", "erasure-and-logs", "peer-exposure"] {
            assert!(!plain.iter().any(|x| x == k), "{k} must not apply to a DO instance without an EU nexus");
        }
        let with_eu = keys(&["eu".to_string()]);
        for k in ["transfer-awareness", "erasure-and-logs", "peer-exposure"] {
            assert!(with_eu.iter().any(|x| x == k), "{k} must apply once an EU nexus is declared");
        }
        let eu = effective_requirements(&p, Some("do"), &["eu".to_string()]);
        let r = |k: &str| eu.iter().find(|r| r.key == k).unwrap().clone();
        assert_eq!(r("transfer-awareness").applies.personal_data, Some(true));
        assert_eq!(r("erasure-and-logs").applies.outbound, Some(false));
        assert!(r("peer-exposure").applies.actions.iter().any(|a| a == "p2p"));
        assert_eq!(r("transfer-awareness").jurisdiction, "eu");
        assert!(!r("transfer-awareness").reviewed.is_empty(), "the review date is shown, not left blank");
    }

    #[test]
    fn labels_are_validated_and_global_always_applies() {
        let l = applicable_jurisdictions(Some("US-CA"), &["../etc".to_string()]);
        assert!(l.contains(&"global".to_string()));
        assert!(!l.iter().any(|x| x.contains('/')));
    }
}
