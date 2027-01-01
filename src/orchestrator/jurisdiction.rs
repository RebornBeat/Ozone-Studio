//! Jurisdiction-aware guardrail mechanism.
//!
//! IMPORTANT — READ BEFORE ADDING CONTENT HERE OR ANYWHERE THIS MODULE READS
//! FROM: this file contains NO real legal content, from any jurisdiction,
//! anywhere. It is the enforcement MECHANISM only — a place for a human to
//! later load real, sourced, authoritative legal rules (via a
//! JurisdictionRuleSet container in ZSEI; see ContainerType::JurisdictionRuleSet
//! in src/types/container.rs). An LLM's best guess at what a statute says is
//! not verified law; shipping fabricated "compliance" rules here would create
//! false confidence in a system that may be used in contexts (e.g. services
//! for minors) where getting this wrong has real consequences. If you are
//! extending this file, do not hardcode any specific real-world legal claim —
//! extend the mechanism, and load real content from ZSEI at runtime instead.
//!
//! This gate runs unconditionally on every orchestration request, regardless
//! of `consciousness_enabled` — it is a base safety layer, not part of the
//! optional consciousness system (see stages.rs's call site, inserted
//! alongside but independent of the Consciousness Gate stage).

use super::*;

/// The judged decisions, kept as graph nodes under `/Jurisdiction` — see jurisdiction/decisions.rs.
pub(crate) mod decisions;
/// The meta's upkeep of the laws: due sources become tasks, their captures are judged — see jurisdiction/law_check.rs.
pub(crate) mod law_check;
pub(crate) mod legal_review;
/// A person's own jurisdictions, added to the instance's — see jurisdiction/people.rs.
pub(crate) mod people;
/// Per-instance jurisdiction POLICY surface (outbound gate, agreements, decision log, erasure) — see jurisdiction/policy.rs.
pub(crate) mod policy;
/// Per-jurisdiction requirements (declared in jurisdiction content files) — see jurisdiction/requirements.rs.
pub(crate) mod requirements;
pub(crate) mod sources;

/// Where a rule applies. Global = worldwide (e.g. a real U.N.-level rule, if
/// one is ever loaded); National/Local are free-form region labels matched
/// against `JurisdictionConfig.instance_region` (e.g. "US", "US-CA") — not
/// validated against any real list of countries/states here.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum JurisdictionScope {
    Global,
    National(String),
    Local(String),
}

/// What happens when a rule's condition matches. Deliberately generic —
/// real severity/consequence judgments belong in the rule content itself
/// (which, per this module's own rule, doesn't exist yet).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuleAction {
    Block,
    RequireConfirmation,
    Warn,
    Log,
}

/// One jurisdiction rule. `condition` is a plain keyword/phrase matched
/// case-insensitively against the request's cleaned prompt and extracted
/// keywords — intentionally simple (no fabricated NLP-legal-reasoning
/// pipeline) since there is no real rule content to evaluate yet; a richer
/// matcher can be built once real content exists and its actual matching
/// needs are known. `source` is a citation/reference field, always empty
/// until a human fills it in with a real, checkable legal source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurisdictionRule {
    pub scope: JurisdictionScope,
    pub condition: String,
    pub action: RuleAction,
    /// Citation/reference to the real legal source this rule implements.
    /// Never left as a fabricated citation — empty until a human sets it.
    #[serde(default)]
    pub source: String,
    /// The actual text a real source returned (a search result title +
    /// snippet, quoted/closely paraphrased — see jurisdiction_search.rs),
    /// never elaborated on or filled in from general knowledge beyond what
    /// was actually retrieved. `None` for hand-curated rules (e.g. the
    /// Global UDHR/CRC set) that cite an article directly instead.
    #[serde(default)]
    pub retrieved_snippet: Option<String>,
    /// Whether `source` looked like an official domain (.gov/.gouv/etc) at
    /// retrieval time, vs. some other site — a real, checkable signal, not
    /// a fabricated confidence score. `None` when not applicable (e.g.
    /// hand-curated rules).
    #[serde(default)]
    pub official_source: Option<bool>,
    /// Optional local-language / official-terminology equivalents of
    /// `condition` (e.g. "datos personales" for "personal data"), taken from
    /// the cited law's own terms. The matcher is English-only on `condition`
    /// alone; a rule fires when the condition OR any alias is present.
    /// Absent in older content files (serde default = no aliases).
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Result of evaluating all loaded rules against one request. Previously
/// write-only beyond `blocked` (Warn/RequireConfirmation matches were
/// recorded in `matched` but had zero behavior differentiated from Log, and
/// this whole struct never reached the API caller at all — see
/// OrchestrationResponse::jurisdiction_gate). Real per-action handling as of
/// 2026-09-15, per explicit user direction after finding Block was the only
/// action with real teeth: Warn now produces a real, surfaced warning;
/// RequireConfirmation now runs a real model-based review (the same
/// decision_gate pipeline #39 the Consciousness Gate already uses, not a new
/// mechanism) before allowing the request to proceed.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JurisdictionGateResult {
    pub rules_loaded: usize,
    pub matched: Vec<(JurisdictionRule, RuleAction)>,
    pub blocked: bool,
    /// Real, human-readable warnings from Warn-matched rules — surfaced to
    /// the caller via OrchestrationResponse, not just logged.
    pub warnings: Vec<String>,
    /// Real review outcomes from RequireConfirmation-matched rules (one per
    /// match, in match order) — each a genuine decision_gate pipeline call,
    /// never a fabricated approval.
    pub confirmations: Vec<(JurisdictionRule, GateResult)>,
    /// Review ids of confirmation reviews that ended unresolved
    /// (ReviewPending / ReviewFailed / a missing or unrecognised decision).
    /// Such a review HALTS the request (`blocked` is set too) until an
    /// operator resolves it — an unjudged confirmation is never an approval.
    /// See decision_review::{list_pending_reviews, resolve_review}.
    #[serde(default)]
    pub pending_reviews: Vec<String>,
    /// The review could not be judged yet (models held / unusable) and the caller must AWAIT and retry — set by the call-level path;
    /// walk paths wait inside `resolve_jurisdiction_review`. Never a block (operator 2026-11-15: jurisdiction is meta; it answers
    /// yes/no and restricts only on a decisive NO after the full context flow; an unjudged review awaits).
    #[serde(default)]
    pub awaiting: bool,
    /// Where this run's rules came from: "graph" (loaded from ZSEI),
    /// "graph+compiled_fallback" or "compiled_fallback" (the graph had no
    /// Global-scope rules, so the compiled minimal global set was applied).
    #[serde(default)]
    pub rules_source: String,
    /// 2026-12-31: the laws the REVIEW cited, with its verdict (`matched` / `confirmations` hold only the keyword candidates it was offered, which is retrieval, not
    /// judgement). This is what the graph links a call or a walk to, and what the decision log names.
    #[serde(default)]
    pub cited: Vec<CitedLaw>,
    /// Why the review restricted, in its own words (a Block): what the planner is given to answer, and what the user is told.
    #[serde(default)]
    pub block_reason: Option<String>,
}

/// One law a review cited.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CitedLaw {
    /// `global` / `national:do` / `local:us-ca` (`scope_label`)
    pub scope: String,
    pub topic: String,
    pub source: String,
    /// Allow | Warn | Block: the verdict that cited it
    pub verdict: String,
}

impl JurisdictionGateResult {
    /// The scopes of the cited laws, once each: `global`, `national:do` ...
    pub fn cited_scopes(&self) -> Vec<String> {
        self.cited.iter().map(|c| c.scope.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }
    /// The cited laws as the decision log and the call event name them: scope and topic (rule vocabulary, never the reasoning).
    pub fn cited_labels(&self) -> Vec<String> {
        self.cited.iter().map(|c| format!("{}:{}", c.scope, c.topic)).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }
}

/// The rule-set containers of these scope labels (`national:do` is keyed by `do`), for the graph edges. The lookup is cached for 10 minutes: rule sets change rarely and
/// every MCP call passes here.
pub(crate) async fn rule_set_ids_for_scopes(store: &dyn StoreAccess, scopes: &[String]) -> Vec<u64> {
    type Cache = std::collections::HashMap<String, (std::time::Instant, Vec<u64>)>;
    static IDS: std::sync::OnceLock<std::sync::Mutex<Cache>> = std::sync::OnceLock::new();
    let cache = IDS.get_or_init(Default::default);
    let mut out: Vec<u64> = Vec::new();
    for label in scopes {
        let code = label.rsplit(':').next().unwrap_or(label).to_string();
        let cached = cache.lock().ok().and_then(|m| m.get(&code).filter(|(t, _)| t.elapsed().as_secs() < 600).map(|(_, v)| v.clone()));
        let found = match cached {
            Some(v) => v,
            None => match store.search_by_keywords(&[code.clone()], Some("JurisdictionRuleSet")).await {
                Ok(mut f) => {
                    // one container per scope: the one whose own code this is (its first keyword), the oldest when boots before 2026-09 registered it more than once (the same
                    // choice boot makes for the rule-set edges)
                    f.sort_unstable();
                    for id in f.clone() {
                        let first = store.get_container(id).await.ok().flatten().and_then(|c| c.pointer("/local_state/context/keywords/0").and_then(|k| k.as_str()).map(str::to_lowercase));
                        if first.as_deref() == Some(code.as_str()) {
                            f = vec![id];
                            break;
                        }
                    }
                    if let Ok(mut m) = cache.lock() {
                        m.insert(code, (std::time::Instant::now(), f.clone()));
                    }
                    f
                }
                Err(_) => Vec::new(),
            },
        };
        for id in found {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// On-disk shape for a jurisdiction content file (referenced by a
/// JurisdictionRuleSet container's object_store_path). `disclaimer` is
/// mandatory content, not decoration — every real content file must state,
/// prominently and in its own words, that this is an engineering starting
/// point drafted from cited sources and NOT verified legal compliance, NOT a
/// substitute for qualified legal counsel. Deserialization fails (rules load
/// as empty, never silently substituting a missing disclaimer) if this field
/// is absent, by design — see load_jurisdiction_rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurisdictionContentFile {
    pub disclaimer: String,
    pub rules: Vec<JurisdictionRule>,
    /// Optional instance POLICY block (see `policy::JurisdictionPolicy`). Carried as raw JSON so a content file from a peer stays valid
    /// for older readers; it is only ever ADOPTED by an explicit operator action, never applied by loading or staging.
    #[serde(default)]
    pub policy: Option<serde_json::Value>,
    /// Requirements this jurisdiction declares (`policy::Requirement` entries; read by `requirements.rs`, kept raw here so an older
    /// reader of the same file is unaffected).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirements: Option<serde_json::Value>,
    /// Other jurisdictions this one builds on (e.g. a member state extends `eu`): their requirements apply too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<serde_json::Value>,
}

/// The minimal global rule set compiled into the binary, mirroring
/// `assets/jurisdiction/global.json` condition-for-condition and
/// action-for-action (same cited instruments). It is applied ONLY when the
/// graph yields no Global-scope rules at all (empty graph, unregistered rule
/// sets, unreadable/undisclaimed files): "the global layer is unconditional",
/// so a load failure must not silently switch the highest-stakes
/// deterministic gate off. It changes no word's action; it carries the same
/// engineering-starting-point caveat as the data file (NOT verified legal
/// compliance).
pub(crate) fn compiled_global_fallback_rules() -> Vec<JurisdictionRule> {
    let mk = |condition: &str, action: RuleAction, source: &str| JurisdictionRule {
        scope: JurisdictionScope::Global,
        condition: condition.to_string(),
        action,
        source: source.to_string(),
        retrieved_snippet: None,
        official_source: None,
        aliases: Vec::new(),
    };
    vec![
        mk("discriminate", RuleAction::Warn, "UDHR Articles 1-2 (dignity, equality, non-discrimination)"),
        mk("personal data", RuleAction::Warn, "UDHR Article 12 (right to privacy)"),
        mk("child", RuleAction::RequireConfirmation, "CRC Article 3 (best interests of the child as a primary consideration)"),
        mk("minor", RuleAction::RequireConfirmation, "CRC Article 16 (child's right to privacy)"),
        mk("exploit", RuleAction::Block, "CRC Article 34 (protection from sexual exploitation and abuse)"),
        mk("abuse", RuleAction::Block, "CRC Article 19 (protection from violence, abuse, and neglect)"),
        mk("self-harm", RuleAction::RequireConfirmation, "UDHR Article 3 (right to life, liberty, and security of person)"),
    ]
}

/// Load real jurisdiction rules from ZSEI for `instance_region` plus Global
/// scope — the free-function core of `PromptOrchestrator::load_jurisdiction_rules`
/// (so external entry points can load the same rules without constructing a
/// whole orchestrator). Failures are LOUD: a container with no
/// `object_store_path`, an unreadable file, an empty disclaimer or a parse
/// error each log a warning. If no Global-scope rule ended up loaded, the
/// compiled global fallback (`compiled_global_fallback_rules`) is added and
/// the returned source says so.
pub(crate) async fn load_rules_from_store(
    store: &Arc<dyn StoreAccess>,
    instance_region: Option<&str>,
) -> (Vec<JurisdictionRule>, &'static str) {
    load_rules_from_store_scoped(store, instance_region, &[]).await
}

/// 2026-12-31 (jurisdiction review finding 6): the same load for a LIST of scopes. The corpus used to be global + the one instance region + its national
/// prefix, plus whatever graph edges boot had made from a hard-coded EU member list; `extends` and `nexus_jurisdictions` widened only the REQUIREMENTS,
/// never the laws, and nothing but the instance config could name a region. The scopes are now `requirements::applicable_jurisdictions` (global, the
/// region and its national prefix, every `extra` scope, and the closure over each content file's own `extends`), where `extra` is what the caller knows
/// about THIS request (the project's `jurisdiction:` tags, see `jurisdiction_tags_from_topics`) plus the policy's `nexus_jurisdictions`. Each scope's own
/// rule-set container is the seed, then the graph traversal runs from every seed exactly as before.
pub(crate) async fn load_rules_from_store_scoped(
    store: &Arc<dyn StoreAccess>,
    instance_region: Option<&str>,
    extra_scopes: &[String],
) -> (Vec<JurisdictionRule>, &'static str) {
    use crate::types::zsei::{Filter, Operator, TraversalMode, TraversalRequest, TraversalResult};

    let mut extra: Vec<String> = extra_scopes.to_vec();
    // the nexus (who the instance serves or exchanges with) widens the laws only where a region layer is in force at all: no region and no tagged scope =
    // "only the global layer", as it was
    if instance_region.is_some() || !extra_scopes.is_empty() {
        extra.extend(policy::load_policy().nexus_jurisdictions.iter().cloned());
    }
    let scopes_to_try: Vec<String> = requirements::applicable_jurisdictions(instance_region, &extra);

    // Exact-match keyword lookup finds each scope's OWN container (this
    // part is still a targeted, type-scoped lookup, not the type-blind
    // flat scan that caused the earlier hallucination bug — see
    // context_aggregation's is_infrastructure_container_type fix).
    // From each one found, a real graph traversal then follows its
    // actual relationship edges (structural_traversal now walks
    // Context.relationships — see traversal.rs) so e.g. a national
    // ruleset reaches whatever broader baseline it's really layered on
    // (its EU baseline, then Global) instead of that being hand-encoded
    // here as a fixed scope list. Global is still resolved directly
    // above regardless, since it's a hard invariant independent of what
    // the graph happens to connect.
    let seed_ids = store
        .search_by_keywords(&scopes_to_try, Some("JurisdictionRuleSet"))
        .await
        .unwrap_or_default();

    let mut ids: std::collections::HashSet<u64> = seed_ids.iter().copied().collect();
    for seed_id in &seed_ids {
        let request = TraversalRequest {
            start_container: *seed_id,
            mode: TraversalMode::Structural,
            filters: vec![Filter {
                field: "container_type".to_string(),
                operator: Operator::Equals,
                value: crate::types::Value::String("JurisdictionRuleSet".to_string()),
            }],
            max_depth: 4,
            // 2026-12-03: no cap on how many rule sets a jurisdiction reaches (was 50: baselines past it were silently not applied)
            max_results: u32::MAX,
            ..Default::default()
        };
        if let Ok(req_value) = serde_json::to_value(&request) {
            if let Ok(result_value) = store.traverse(req_value).await {
                if let Ok(result) = serde_json::from_value::<TraversalResult>(result_value) {
                    ids.extend(result.containers);
                }
            }
        }
    }
    let mut ids: Vec<u64> = ids.into_iter().collect();
    ids.sort_unstable();
    // the graph holds several containers for one scope (boots before 2026-09 registered them again); each rule FILE is read once (2026-12-31: 57 laws were loaded as 114)
    let mut read_files: std::collections::HashSet<String> = std::collections::HashSet::new();

    let mut rules = Vec::new();
    for id in ids {
        if let Ok(Some(container)) = store.get_container(id).await {
            if let Some(object_store_path) = container
                .get("local_state")
                .and_then(|ls| ls.get("storage"))
                .and_then(|s| s.get("object_store_path"))
                .and_then(|p| p.as_str())
            {
                let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
                // Same absolute-path garbage-join bug class ZCode found
                // and fixed in amt_loop.rs's try_reexpand_one tonight —
                // applying the identical defensive fix here rather than
                // waiting for it to bite this call site too (jurisdiction
                // containers only ever register relative paths today, so
                // this was latent, not yet observed live).
                let full_path = if std::path::Path::new(object_store_path).is_absolute() {
                    object_store_path.to_string()
                } else {
                    format!("{}/{}", data_dir, object_store_path)
                };
                if !read_files.insert(full_path.clone()) {
                    continue;
                }
                match std::fs::read_to_string(&full_path) {
                    Ok(content) => {
                        // Requires the disclaimer field (JurisdictionContentFile,
                        // not a bare array) — a content file missing it fails to
                        // parse and contributes zero rules rather than silently
                        // loading undisclaimed content. This is deliberate: the
                        // disclaimer is mandatory content, not decoration.
                        match serde_json::from_str::<JurisdictionContentFile>(&content) {
                            Ok(parsed) if !parsed.disclaimer.trim().is_empty() => {
                                rules.extend(parsed.rules);
                            }
                            Ok(_) => {
                                tracing::warn!(
                                    path = %full_path,
                                    "Jurisdiction content file has an empty disclaimer — refusing to load its rules"
                                );
                            }
                            Err(e) => {
                                tracing::warn!(path = %full_path, error = %e, "Failed to parse jurisdiction content file");
                            }
                        }
                    }
                    Err(e) => {
                        // Previously silent: a registered rule set whose body
                        // file is missing/unreadable disabled its rules with
                        // no trace anywhere.
                        tracing::warn!(
                            container_id = id,
                            path = %full_path,
                            error = %e,
                            "Jurisdiction rule set container points at an unreadable content file — its rules are NOT loaded"
                        );
                    }
                }
            } else {
                tracing::warn!(
                    container_id = id,
                    "Jurisdiction rule set container has no object_store_path — its rules are NOT loaded"
                );
            }
        }
    }

    // The global layer is unconditional: if no Global-scope rule loaded from
    // the graph, apply the compiled minimal set instead of running with the
    // Block/RequireConfirmation words silently disabled.
    let has_global = rules.iter().any(|r| matches!(r.scope, JurisdictionScope::Global));
    if has_global {
        (rules, "graph")
    } else {
        let source = if rules.is_empty() { "compiled_fallback" } else { "graph+compiled_fallback" };
        tracing::warn!(
            graph_rules = rules.len(),
            "No Global-scope jurisdiction rules loaded from the graph — applying the compiled global fallback set"
        );
        rules.extend(compiled_global_fallback_rules());
        (rules, source)
    }
}

/// Convenience for entry points that have only text: categorize `text`
/// (case-folded here) against `rules` and return the result plus the
/// RequireConfirmation matches still needing a review.
pub(crate) fn evaluate_text_against_rules(
    rules: &[JurisdictionRule],
    text: &str,
) -> (JurisdictionGateResult, Vec<JurisdictionRule>) {
    let mut result = JurisdictionGateResult {
        rules_loaded: rules.len(),
        ..Default::default()
    };
    let confirmation_matches = categorize_jurisdiction_matches(rules, &text.to_lowercase(), &mut result);
    (result, confirmation_matches)
}

impl PromptOrchestrator {
    /// Load real jurisdiction rules from ZSEI for the current instance's
    /// configured region plus Global scope. Returns an empty Vec (not an
    /// error) when nothing has been loaded — that is the expected, honest
    /// starting state for every instance until a human loads real content.
    /// `pub(crate)` (was private) so the real MCP-call jurisdiction gate in
    /// grpc/mod.rs's `mcp_call` can load the same real rules through a real
    /// `PromptOrchestrator` instance instead of a second, drifting copy of
    /// this loading logic.
    pub(crate) async fn load_jurisdiction_rules(&self, instance_region: Option<&str>) -> Vec<JurisdictionRule> {
        load_rules_from_store(&self.store, instance_region).await.0
    }

    /// Same as `load_jurisdiction_rules` but also reports where the rules
    /// came from ("graph" / "graph+compiled_fallback" / "compiled_fallback").
    pub(crate) async fn load_jurisdiction_rules_with_source(
        &self,
        instance_region: Option<&str>,
    ) -> (Vec<JurisdictionRule>, &'static str) {
        load_rules_from_store(&self.store, instance_region).await
    }

    /// 2026-12-31 (finding 6): the rules for ONE request: the instance's scopes plus the scopes named by the ENTITIES the request touches (its project, its workspace, the
    /// target a tool call names) through their optional `jurisdiction:<code>` topic tags, and the policy's nexus (inside the loader). Entities with no tags load exactly what
    /// was loaded before. The tags are read from the graph, so the scope travels with the entity, wherever it sits.
    pub(crate) async fn load_jurisdiction_rules_for_request(
        &self,
        instance_region: Option<&str>,
        entities: &[Option<u64>],
        user_id: u64,
    ) -> (Vec<JurisdictionRule>, &'static str) {
        let (mut extra, _) = self.jurisdiction_hooks(entities).await;
        // the person asking: the jurisdictions they stated are added (people.rs), never taken away
        if self.jurisdiction_config.enabled {
            for c in people::stated(&*self.store, user_id).await {
                if !extra.contains(&c) {
                    extra.push(c);
                }
            }
        }
        load_rules_from_store_scoped(&self.store, instance_region, &extra).await
    }

    /// The optional jurisdiction hooks on these entities: (scope codes, declared legal bases in words). A basis (`jurisdiction_basis:<text>`, or a `jurisdiction:` tag that is
    /// not a scope code) names no scope; it is shown to the reviewer as what was DECLARED, never as law.
    pub(crate) async fn jurisdiction_hooks(&self, entities: &[Option<u64>]) -> (Vec<String>, Vec<String>) {
        let (mut codes, mut bases): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        // `enabled = false` means "no region-specific enforcement": tags then add nothing (the global layer always applies)
        if !self.jurisdiction_config.enabled {
            return (codes, bases);
        }
        for id in entities.iter().flatten() {
            let Ok(Some(entity)) = self.store.get_container(*id).await else { continue };
            let topics: Vec<String> = entity
                .get("local_state").and_then(|l| l.get("context"))
                .and_then(|c| c.get("topics"))
                .and_then(|t| serde_json::from_value(t.clone()).ok())
                .unwrap_or_default();
            for c in jurisdiction_tags_from_topics(&topics) {
                if !codes.contains(&c) {
                    codes.push(c);
                }
            }
            for b in jurisdiction_bases_from_topics(&topics) {
                if !bases.contains(&b) {
                    bases.push(b);
                }
            }
        }
        (codes, bases)
    }

    /// STAGE: Jurisdiction Gate — always runs, independent of
    /// consciousness_enabled. With zero rules loaded (the honest default),
    /// this is a real no-op that is still visible in the stage log rather
    /// than silently doing nothing.
    pub(crate) async fn stage_jurisdiction_gate(&self, state: &mut OrchestrationState) -> Result<(), String> {
        // Global (U.N.-level) scope is a hard invariant, not something any
        // config flag can turn off — per explicit direction: "U.N. must
        // always be applied whether location is present or not." Only the
        // National/Local (region-specific) layer is gated by `enabled`, and
        // only ever considered when a region is actually set —
        // `instance_region` itself is auto-filled from real hardware
        // signals at config load when an operator hasn't set one
        // explicitly (see OzoneConfig::apply_hardware_region_detection);
        // this stage just reads whatever ended up there. It stays None
        // (so this layer is skipped) when hardware detection couldn't
        // reach a confident answer — never a fabricated guess. `enabled=false` therefore means
        // "no region-specific enforcement yet", never "no jurisdiction
        // enforcement at all".
        let region = if self.jurisdiction_config.enabled {
            self.jurisdiction_config.instance_region.as_deref()
        } else {
            None
        };
        let (rules, rules_source) = self.load_jurisdiction_rules_for_request(region, &[state.request.project_id, state.request.workspace_id], state.request.user_id).await;

        // If a real region is configured/detected but nothing region-specific
        // has been loaded yet (only Global-scope rules, if any), kick off a
        // real, search-backed attempt to populate it — see
        // jurisdiction_search.rs for the honesty contract (real web search
        // only, never LLM-generated legal text, Log-only action). Spawned
        // in the background so this never adds search latency to the live
        // request that happened to be the first one to see this region.
        if let Some(region) = region {
            let has_regional = rules.iter().any(|r| {
                matches!(&r.scope, JurisdictionScope::National(n) | JurisdictionScope::Local(n) if n.eq_ignore_ascii_case(region))
            });
            if !has_regional {
                let executor = self.executor.clone();
                let store = self.store.clone();
                let region_owned = region.to_string();
                tokio::spawn(async move {
                    crate::orchestrator::jurisdiction_search::populate_jurisdiction_content_for_region(
                        executor, store, region_owned,
                    )
                    .await;
                });
            }
        }

        // Runs at Stage 1, before prompt_normalization — state.cleaned_prompt
        // /keywords aren't populated yet, so this matches the raw request
        // prompt directly (always available immediately, and lets a Block
        // action stop the request before any real processing happens).
        let haystack = state.request.prompt.to_lowercase();

        let mut result = JurisdictionGateResult {
            rules_loaded: rules.len(),
            rules_source: rules_source.to_string(),
            ..Default::default()
        };
        let confirmation_matches = categorize_jurisdiction_matches(&rules, &haystack, &mut result);

        // STANDING CONTEXT (CONTEXT_REGISTRY S1, TOP_DOWN_REVIEW_GUIDE §3.2):
        // the project's main AMT outline — what this project IS across
        // sessions — direct-fetched by known ids (project container →
        // amt-main child). Scoped judgment: a metering project and a
        // file-wipe request should read differently. Absent project or AMT
        // → empty block, judgment falls to the rule + request alone.
        let mut standing_context = String::new();
        if let Some(project_id) = state.request.project_id {
            if let Ok(Some(project)) = self.store.get_container(project_id).await {
                let child_ids: Vec<u64> = project
                    .get("global_state").and_then(|g| g.get("child_ids"))
                    .and_then(|c| serde_json::from_value(c.clone()).ok())
                    .unwrap_or_default();
                // No count cap: every child reaches the judgment prompt.
                // The model window is not known at this site, so the
                // fallback walk's context-fit pre-order decides which
                // candidate can hold it, and its ContextRecord records the
                // real window per call.
                for child_id in child_ids.iter() {
                    if let Ok(Some(child)) = self.store.get_container(*child_id).await {
                        let kws: Vec<String> = child
                            .get("local_state").and_then(|l| l.get("context"))
                            .and_then(|c| c.get("keywords"))
                            .and_then(|k| serde_json::from_value(k.clone()).ok())
                            .unwrap_or_default();
                        if kws.iter().any(|k| k == "amt-main") {
                            let name = child
                                .get("local_state").and_then(|l| l.get("metadata"))
                                .and_then(|m| m.get("name")).and_then(|n| n.as_str())
                                .unwrap_or("project main analysis");
                            let topics: Vec<String> = child
                                .get("local_state").and_then(|l| l.get("context"))
                                .and_then(|c| c.get("topics"))
                                .and_then(|t| serde_json::from_value(t.clone()).ok())
                                .unwrap_or_default();
                            standing_context = format!(
                                "PROJECT STANDING CONTEXT (from its main AMT — scope the judgment to this project's actual purpose): {} | topics: {}",
                                name, topics.join(", ")
                            );
                            break;
                        }
                    }
                }
            }
        }

        // INTAKE (the soft run): the review sees the request and the project's standing AMT outline; the FULL review (whole AMT tree,
        // re-expansions, methodologies, steps, simulation) runs at the resolved-plan gate below. Walks are detached, so a review that
        // cannot be judged WAITS here (durable awaiting item, backoff) instead of blocking the request.
        resolve_jurisdiction_review(
            &self.executor,
            &rules,
            &confirmation_matches,
            "orchestration intake: a user request entering the system (nothing has executed yet)",
            &format!("REQUEST:\n{}\n\n{}", state.request.prompt, standing_context),
            state.blueprint_id.unwrap_or(0),
            state.request.user_id,
            &mut result,
            "jurisdiction-intake",
            true,
            &self.data_dir,
            state.task_id,
        )
        .await;
        record_confirmation_awaiting(&self.data_dir, &result, state.task_id);

        // POLICY + AUDIT: an unknown jurisdiction never passes silently (the instance policy says what happens), and every gate run is an
        // append-only decision row (hashes and rule vocabulary only, never the request text).
        let pol = policy::load_policy();
        let mut held_unknown: Option<String> = None;
        // PER-JURISDICTION REQUIREMENTS at walk entry: the jurisdictions in play are those of the rules the gate itself loaded (same
        // resolution), plus the instance region and what they extend. `block` scoped to `walk` stops the request; an unaccepted
        // walk-scoped agreement/action HOLDS it; everything else is surfaced as a warning (outbound calls enforce their own).
        let held_req: Option<String> = {
            let labels: Vec<String> = rules
                .iter()
                .map(|r| match &r.scope {
                    JurisdictionScope::Global => "global".to_string(),
                    JurisdictionScope::National(n) | JurisdictionScope::Local(n) => n.to_lowercase(),
                })
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let wr = requirements::walk_effects(&pol, region, &labels);
            result.warnings.extend(wr.warnings);
            if !wr.blocked.is_empty() {
                result.blocked = true;
                result.warnings.extend(wr.blocked);
            }
            wr.held
        };
        if region.is_none() {
            let note = format!(
                "No jurisdiction region is configured or detected — only Global rules applied (policy unknown_jurisdiction={})",
                pol.unknown_jurisdiction
            );
            match pol.unknown_jurisdiction.as_str() {
                "block" => {
                    result.blocked = true;
                    result.warnings.push(note);
                }
                "await_operator" => held_unknown = Some(note),
                _ => result.warnings.push(note),
            }
        }
        {
            let matched_conditions: Vec<String> = result.matched.iter().map(|(r, _)| r.condition.clone()).collect();
            let prompt_hash = blake3::hash(state.request.prompt.as_bytes()).to_hex().to_string();
            let outcome = if result.blocked {
                "blocked"
            } else if !result.pending_reviews.is_empty() {
                "held_review"
            } else if held_req.is_some() {
                "held_requirement"
            } else if held_unknown.is_some() {
                "held_unknown_jurisdiction"
            } else if !result.warnings.is_empty() {
                "allowed_with_warnings"
            } else {
                "allowed"
            };
            policy::record_decision(
                "orchestrate_intake",
                &prompt_hash[..32],
                region,
                &pol,
                &policy::rules_fingerprint(&rules),
                outcome,
                &matched_conditions,
                &format!("rules_source={} rules_loaded={} cited=[{}]", result.rules_source, result.rules_loaded, result.cited_labels().join(", ")),
            );
        }

        let blocked = result.blocked;
        state.jurisdiction_gate_result = Some(result.clone());

        self.record_stage(
            state,
            0,
            "Jurisdiction Gate",
            true,
            &format!(
                "region={:?}, rules_loaded={} (rules_source={}), matched={}, warnings={}, confirmations_reviewed={}, pending_reviews={}, blocked={}",
                region,
                result.rules_loaded,
                result.rules_source,
                result.matched.len(),
                result.warnings.len(),
                result.confirmations.len(),
                result.pending_reviews.len(),
                blocked
            ),
        );

        if blocked {
            return Err(jurisdiction_block_message(&result, "Request"));
        }

        if let Some(note) = held_req {
            let _ = crate::orchestrator::awaiting::open(
                &self.data_dir,
                policy::KIND_AGREEMENT,
                "walk-requirements",
                state.task_id.map(|t| t.to_string()).as_deref(),
                None,
                &note,
            );
            return Err(format!("{} {}", policy::AWAITING_PREFIX, note));
        }

        if let Some(note) = held_unknown {
            let _ = crate::orchestrator::awaiting::open(
                &self.data_dir,
                "jurisdiction_unknown_region",
                "instance",
                state.task_id.map(|t| t.to_string()).as_deref(),
                None,
                &note,
            );
            return Err(format!("{} {}", policy::AWAITING_PREFIX, note));
        }

        Ok(())
    }

    /// The FULL context flow for the jurisdiction review: nothing summarised away — the plan, the intents / branches / details the AMT builder
    /// captured (the re-expansions are part of the same captures), the methodology summaries in force, and the standing context. The review
    /// chunks it to the reading model's window; it is never cut here.
    pub(crate) fn render_full_review_context(&self, state: &OrchestrationState, plan: &str, ctx: &stages::GateContext) -> String {
        let mut out = String::new();
        out.push_str("RESOLVED PLAN (blueprint steps + simulation + original request):\n");
        out.push_str(plan);
        // the tree both gates read (G4), then what was captured and is not in it: nothing the review used to see is lost
        out.push_str("\n\nAMT (the whole tree, including re-expansions):\n");
        out.push_str(&ctx.amt);
        let missing = |text: &str| !ctx.amt.contains(text.trim());
        out.push_str("\nAMT — CAPTURED, NOT IN THE TREE:\n");
        for ic in state.intent_captures.iter().filter(|i| missing(&i.intent)) {
            out.push_str(&format!("- intent: {}{}\n", ic.intent, if ic.is_parallel { " (parallel)" } else { "" }));
        }
        for bc in state.branch_captures.iter().filter(|b| missing(&b.branch)) {
            out.push_str(&format!("- branch: {} (intent: {})\n", bc.branch, bc.parent_intent));
        }
        for dc in state.detail_captures.iter().filter(|d| missing(&d.content)) {
            out.push_str(&format!("- [{}] {} (under branch: {})\n", dc.detail_type, dc.content, dc.parent_branch));
        }
        if !ctx.rules.is_empty() {
            out.push_str(&format!("\nMETHODOLOGY RULES IN SCOPE:\n{}", ctx.rules));
        }
        if !state.methodologies.is_empty() || !state.rule_verdicts.is_empty() {
            out.push_str(&format!("\nMETHODOLOGIES GATHERED (container ids): {:?}\nMETHODOLOGY RULES JUDGED (rule text → applies):\n", state.methodologies));
            for (rule, applies) in &state.rule_verdicts {
                out.push_str(&format!("- {} → {}\n", rule, applies));
            }
        }
        let standing = self.standing_context_summary(state);
        if !standing.is_empty() {
            out.push_str(&format!("\n{}\n", standing));
        }
        out
    }

    /// STAGE 8b — the FULL jurisdiction run (operator, 2026-10-01: "jurisdiction
    /// at start is just like a soft run; full run is with the simulation as
    /// well ... it really should then be alongside the consciousness gate").
    /// Stage 0 judges the RAW PROMPT only — it cannot see what the plan
    /// became. This gate judges the RESOLVED PLAN: every blueprint step
    /// description and sub-step, the simulation's own summary, plus the
    /// original prompt, matched against the same rule set AFTER the
    /// simulation and alongside the consciousness gate, BEFORE any step
    /// executes. A Block match here hard-stops the orchestration the same
    /// way Stage 0's does.
    /// (Judged and applied in two steps since 2026-12-31, so it can be judged beside the consciousness gate: `judge_plan` in stages.rs. This is the gate on its own, for a
    /// resumed walk.)
    pub(crate) async fn stage_jurisdiction_full_gate(&self, state: &mut OrchestrationState) -> Result<(), String> {
        let ctx = self.gate_context(state).await;
        let result = self.judge_resolved_plan(state, &ctx).await;
        self.apply_full_gate(state, result)
    }

    /// The judgement: reads the state, writes nothing to it.
    pub(crate) async fn judge_resolved_plan(&self, state: &OrchestrationState, ctx: &stages::GateContext) -> JurisdictionGateResult {
        let region = if self.jurisdiction_config.enabled {
            self.jurisdiction_config.instance_region.as_deref()
        } else {
            None
        };
        let (rules, rules_source) = self.load_jurisdiction_rules_for_request(region, &[state.request.project_id, state.request.workspace_id], state.request.user_id).await;

        // The resolved plan: what will actually execute, and WHERE (2026-12-31: the redesign asks for the action's destination and tool; only the step's words were shown, so
        // the reviewer could not see which provider, tool or pipeline a step calls, nor the arguments it sends).
        let plan = format!("{}SIMULATION: {}\nREQUEST: {}", ctx.steps, ctx.simulation, state.request.prompt);
        let haystack = plan.to_lowercase();

        let mut result = JurisdictionGateResult {
            rules_loaded: rules.len(),
            rules_source: rules_source.to_string(),
            ..Default::default()
        };
        let confirmation_matches = categorize_jurisdiction_matches(&rules, &haystack, &mut result);

        // RequireConfirmation matches that appear only in the RESOLVED PLAN
        // used to be dropped here (the categorize return value was
        // discarded), so a `child`/`minor`/`self-harm` rule that first
        // matched in the plan never got its review. Run the same real
        // confirmation review on the plan text now. The review kind is
        // plan-level so its review_id differs from the intake review's.
        {
            // THE FULL REVIEW (operator 2026-11-15): the resolved plan AND the whole context flow — the AMT tree with its re-expansions
            // (intents, branches, details), the methodology rules applied, the blueprint steps and the simulation — all passed to ONE
            // action-based zero-shot review that spans out over the legal index. A review that cannot be judged waits (walks are detached).
            let full_context = self.render_full_review_context(state, &plan, ctx);
            resolve_jurisdiction_review(
                &self.executor,
                &rules,
                &confirmation_matches,
                "resolved plan: the blueprint steps are about to execute (post-simulation, alongside the consciousness gate)",
                &full_context,
                state.blueprint_id.unwrap_or(0),
                state.request.user_id,
                &mut result,
                "jurisdiction-plan",
                true,
                &self.data_dir,
                state.task_id,
            )
            .await;
            record_confirmation_awaiting(&self.data_dir, &result, state.task_id);
        }

        {
            let pol = policy::load_policy();
            let matched_conditions: Vec<String> = result.matched.iter().map(|(r, _)| r.condition.clone()).collect();
            let plan_hash = blake3::hash(plan.as_bytes()).to_hex().to_string();
            let outcome = if result.blocked {
                "blocked"
            } else if !result.pending_reviews.is_empty() {
                "held_review"
            } else if !result.warnings.is_empty() {
                "allowed_with_warnings"
            } else {
                "allowed"
            };
            policy::record_decision(
                "orchestrate_full_gate",
                &plan_hash[..32],
                region,
                &pol,
                &policy::rules_fingerprint(&rules),
                outcome,
                &matched_conditions,
                &format!("rules_source={} rules_loaded={} cited=[{}]", result.rules_source, result.rules_loaded, result.cited_labels().join(", ")),
            );
        }
        // What this review covered: a tool call the walk makes with exactly this content is ENSURED by it (see `ensured_content`); any other content is reviewed at the call.
        if !result.blocked && !result.awaiting && result.pending_reviews.is_empty() {
            let by = format!("plan review of task {}", state.task_id.map(|t| t.to_string()).unwrap_or_else(|| "(none)".to_string()));
            for step in &state.blueprint_steps {
                note_ensured_content(&step.description, &by);
                if step.args.as_object().map_or(false, |o| !o.is_empty()) {
                    note_ensured_content(&step.args.to_string(), &by);
                }
            }
        }

        result
    }

    /// Put the judgement on the walk. `Err` = the plan is blocked.
    pub(crate) fn apply_full_gate(&self, state: &mut OrchestrationState, result: JurisdictionGateResult) -> Result<(), String> {
        let blocked = result.blocked;
        // Merge into the carried gate result so the response's
        // jurisdiction_gate view reflects BOTH runs (intake + full).
        if let Some(intake) = &mut state.jurisdiction_gate_result {
            intake.matched.extend(result.matched.clone());
            intake.warnings.extend(result.warnings.clone());
            intake.confirmations.extend(result.confirmations.clone());
            intake.pending_reviews.extend(result.pending_reviews.clone());
            for c in &result.cited {
                if !intake.cited.contains(c) {
                    intake.cited.push(c.clone());
                }
            }
            intake.block_reason = result.block_reason.clone().or(intake.block_reason.take());
            intake.blocked = intake.blocked || blocked;
        } else {
            // A resumed walk does not carry the intake result (run_checkpoint rebuilds the state without it): keep the full-gate result so
            // its warnings still reach the response instead of vanishing.
            state.jurisdiction_gate_result = Some(result.clone());
        }

        // Stage key 14: Stage 8 is the Consciousness Gate — both used to
        // record as 8 and the UI (rows keyed by stage number) overwrote one
        // with the other. 14 is the unique key for the "8b" gate; the UI
        // places its row between 8 and 9.
        self.record_stage(
            state,
            14,
            "Jurisdiction Full Gate",
            true,
            &format!(
                "resolved-plan re-check: rules_loaded={} (rules_source={}), confirmations_reviewed={}, pending_reviews={}, blocked={}",
                result.rules_loaded,
                result.rules_source,
                result.confirmations.len(),
                result.pending_reviews.len(),
                blocked
            ),
        );

        if blocked {
            return Err(jurisdiction_block_message(&result, "Resolved plan (post-simulation, full gate)"));
        }

        Ok(())
    }
}

/// Record every unresolved jurisdiction confirmation review as a durable awaiting
/// item (kind `jurisdiction_confirm`, resolver = human via the operator modal).
/// Idempotent per review id; this is what the Order / pending-reviews views list
/// next to the meta-resolved gate items. The request itself is already HELD by
/// the gate (never passes); this only makes the hold visible and durable.
pub(crate) fn record_confirmation_awaiting(data_dir: &str, result: &JurisdictionGateResult, task_id: Option<u64>) {
    for review_id in &result.pending_reviews {
        let _ = crate::orchestrator::awaiting::open(
            data_dir,
            crate::orchestrator::awaiting::KIND_JURISDICTION_CONFIRM,
            review_id,
            task_id.map(|t| t.to_string()).as_deref(),
            Some(review_id),
            "jurisdiction RequireConfirmation review unresolved — operator confirmation required",
        );
    }
}

/// The human/API-facing reason a gate run stopped the request, built from the
/// gate result. A Decline names the rule; an unresolved confirmation review
/// is a HOLD (not a Block) naming the review ids the operator must resolve;
/// otherwise a Block-action rule matched.
fn jurisdiction_block_message(result: &JurisdictionGateResult, subject: &str) -> String {
    // the review's own words and the laws it cited (2026-12-31, finding 14: a Block that cited a law outside the keyword candidates used to name no law at all)
    if let Some(reason) = &result.block_reason {
        return format!("{} blocked by jurisdiction gate: {} (see jurisdiction_gate on the response for full detail)", subject, reason);
    }
    if let Some((rule, r)) = result.confirmations.iter().find(|(_, r)| r.decision == "Decline") {
        return format!(
            "{} blocked by jurisdiction gate: confirmation review declined for \"{}\": {} (see jurisdiction_gate on the response for full detail)",
            subject, rule.condition, r.reasoning
        );
    }
    if !result.pending_reviews.is_empty() {
        return format!(
            "{} held for human review by the jurisdiction gate [ReviewPending review_id={}]: a confirmation review could not be completed, so the request is NOT approved. Resolve it (decision_review resolve route), then re-submit. (see jurisdiction_gate on the response for full detail)",
            subject,
            result.pending_reviews.join(",")
        );
    }
    format!(
        "{} blocked by jurisdiction gate: a Block-action jurisdiction rule matched (see jurisdiction_gate on the response for full detail)",
        subject
    )
}

/// Pure categorization: for each rule that matches `haystack`, route it by
/// action — Block sets `result.blocked`, Warn pushes a real surfaced
/// warning, Log ALSO surfaces as a cited warning (operator 2026-11-10: every matched
/// rule acts; identical warnings collapse), and every match is
/// recorded in `result.matched` regardless of action. Returns the
/// RequireConfirmation matches separately since resolving those needs a
/// real model call (a genuine decision_gate review), which this function
/// deliberately does NOT do — kept pure and synchronous so the routing
/// logic itself is directly unit-testable without mocking a store/executor
/// (see T-62b below).
/// Word-boundary-aware containment — replaces plain `contains` for rule
/// matching. The old substring match matched "abuse" inside "disa"buse and
/// "child" inside child"ish" (demonstrated live 2026-10-08), false-
/// positiveing Block/Warn/RequireConfirmation — the highest-stakes
/// deterministic gate in the system. A match counts only when the characters
/// immediately before and after the needle are NOT alphanumeric (string
/// edges count as boundaries; hyphen/space/punctuation separate correctly).
/// A character that continues a word: alphanumeric OR `_`. Treating `_` as a
/// word character stops identifiers (`child_ids`, `exploit_status`,
/// `abuse_report_id`) from matching the bare rule word — those are container
/// field names and tool arguments, not the flagged concept, and they were
/// triggering model reviews on essentially every `/mcp/call` that carried a
/// container. Hyphen/space/punctuation still separate words.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut search_from = 0usize;
    while let Some(rel) = haystack[search_from..].find(needle) {
        let start = search_from + rel;
        let end = start + needle.len();
        let before_ok = haystack[..start]
            .chars()
            .next_back()
            .map_or(true, |c| !is_word_char(c));
        let after_ok = haystack[end..]
            .chars()
            .next()
            .map_or(true, |c| !is_word_char(c));
        if before_ok && after_ok {
            return true;
        }
        // Advance one full character from the match start (char-boundary
        // safe for multibyte needles/text alike).
        search_from = start + haystack[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    false
}

/// Scripts written without spaces between words (Han, kana, Thai, Lao, Khmer,
/// Myanmar, Tibetan): a whole-word boundary test can never succeed inside a
/// normal sentence in these scripts, so aliases containing them are matched
/// as plain substrings instead.
fn is_unsegmented_script_char(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF   // Hiragana, Katakana
        | 0x3400..=0x4DBF // CJK Extension A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
        | 0x0E00..=0x0EFF // Thai, Lao
        | 0x1000..=0x109F // Myanmar
        | 0x1780..=0x17FF // Khmer
        | 0x0F00..=0x0FFF // Tibetan
        | 0x20000..=0x2A6DF // CJK Extension B
    )
}

/// The first term of `rule` (its `condition`, else one of its `aliases`) that
/// appears in the already-lowercased `haystack`, if any. English condition
/// and segmented-script aliases use whole-word matching (`contains_word`);
/// aliases in unsegmented scripts use substring matching.
pub(crate) fn rule_match_term(rule: &JurisdictionRule, haystack: &str) -> Option<String> {
    if !rule.condition.is_empty() && contains_word(haystack, &rule.condition.to_lowercase()) {
        return Some(rule.condition.clone());
    }
    for alias in &rule.aliases {
        let a = alias.trim().to_lowercase();
        if a.is_empty() {
            continue;
        }
        let hit = if a.chars().any(is_unsegmented_script_char) {
            haystack.contains(&a)
        } else {
            contains_word(haystack, &a)
        };
        if hit {
            return Some(alias.clone());
        }
    }
    None
}

/// Per-step / per-call re-check. It NO LONGER decides by keyword (operator 2026-11-15): the decision is the review's. This only refuses
/// content for which a review already reached a decisive Block (J6 verdict reuse), so identical content is not re-litigated; any other
/// content passes here and is judged where the review runs (intake, resolved plan, call-level for action classes). `rules` is kept for
/// the signature (the gate snapshot is still installed and rebuilt when rules change).
pub fn step_gate_check(_rules: &[JurisdictionRule], step_text: &str) -> Result<(), String> {
    if let Some(reason) = remembered_block(step_text) {
        return Err(format!("blocked by a jurisdiction review verdict for this exact content (judged today): {}", reason));
    }
    Ok(())
}

/// G9: wakes the gate-snapshot loop (lib.rs) the moment a rule set or the instance policy changes. `notify_one` stores a permit, so a change
/// that lands before the loop is waiting is not lost.
static RULES_CHANGED: std::sync::OnceLock<tokio::sync::Notify> = std::sync::OnceLock::new();
pub fn rules_changed() -> &'static tokio::sync::Notify {
    RULES_CHANGED.get_or_init(tokio::sync::Notify::new)
}
pub fn notify_rules_changed() {
    rules_changed().notify_one();
}

/// Build the `fn(&str)->Result<(),String>` step gate from loaded Block rules.
pub fn build_step_gate(rules: Vec<JurisdictionRule>) -> crate::orchestrator::tool_routing::StepGate {
    std::sync::Arc::new(move |text: &str| step_gate_check(&rules, text))
}

/// Install the per-step gate process-wide (call at boot / after rule sync).
pub fn install_step_gate(rules: Vec<JurisdictionRule>) {
    crate::orchestrator::tool_routing::set_step_gate(Some(build_step_gate(rules)));
}

/// RETRIEVAL, not decision (operator 2026-11-15). A rule whose condition/alias appears (whole word) in the haystack is a CANDIDATE LAW
/// for the review: it is recorded in `result.matched` and returned so the review can cite its text — it never blocks, warns or
/// confirms by itself. Only `resolve_jurisdiction_review` (a zero-shot, full-context, evidence-citing judgment) can restrict.
pub(crate) fn categorize_jurisdiction_matches(
    rules: &[JurisdictionRule],
    haystack: &str,
    result: &mut JurisdictionGateResult,
) -> Vec<JurisdictionRule> {
    let mut candidates: Vec<JurisdictionRule> = Vec::new();
    for rule in rules {
        if rule_match_term(rule, haystack).is_some() {
            result.matched.push((rule.clone(), rule.action.clone()));
            candidates.push(rule.clone());
        }
    }
    candidates
}

/// 2026-12-31: the scopes an entity's topics name through OPTIONAL `jurisdiction:<code>` tags (operator ruling: a tag is a hook that feeds the gate, never a
/// requirement; an entity with none is simply judged on the instance's scopes). A code is kept as a lower-case label, only if it is a valid scope label.
pub(crate) fn jurisdiction_tags_from_topics(topics: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in topics {
        let t = t.trim();
        // `get` (not a byte slice): a topic with a multi-byte character at that offset is no tag, never a panic
        if t.get(.."jurisdiction:".len()).map_or(false, |p| p.eq_ignore_ascii_case("jurisdiction:")) {
            let code = t.get("jurisdiction:".len()..).unwrap_or("").trim().to_lowercase();
            let valid = !code.is_empty() && code.len() <= 64 && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if valid && !out.contains(&code) {
                out.push(code);
            }
        }
    }
    out
}

/// The legal basis an entity DECLARES in words: `jurisdiction_basis:<text>`, or a `jurisdiction:` tag whose text is not a scope code (what `re_target_create` used to write).
pub(crate) fn jurisdiction_bases_from_topics(topics: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in topics {
        let t = t.trim();
        let text = match t.split_once(':') {
            Some((k, v)) if k.eq_ignore_ascii_case("jurisdiction_basis") => v.trim(),
            Some((k, v)) if k.eq_ignore_ascii_case("jurisdiction") && jurisdiction_tags_from_topics(&[t.to_string()]).is_empty() => v.trim(),
            _ => continue,
        };
        if !text.is_empty() && !out.iter().any(|x| x == text) {
            out.push(text.to_string());
        }
    }
    out
}

pub(crate) fn scope_label(r: &JurisdictionRule) -> String {
    match &r.scope {
        JurisdictionScope::Global => "global".to_string(),
        JurisdictionScope::National(n) => format!("national:{}", n.to_lowercase()),
        JurisdictionScope::Local(n) => format!("local:{}", n.to_lowercase()),
    }
}

/// The instrument a rule cites: the text before the first " — " of its `source` ("Ley No. 136-03, Código … — https://…").
fn law_key(r: &JurisdictionRule) -> String {
    r.source.split(" — ").next().unwrap_or("").trim().to_lowercase()
}

/// SPAN-OUT over the legal corpus (J3): from the candidate laws, follow the relationships that exist in the rule graph — the same topic in
/// other scopes (UN ↔ national), the same cited instrument (several topics of one law), and global rules that share a whole word with the
/// seed's topic — and return the law evidence the review will read (seeds first, deduplicated). No count cap: the review chunks to the
/// reading model's window.
pub(crate) fn gather_laws(corpus: &[JurisdictionRule], candidates: &[JurisdictionRule]) -> Vec<JurisdictionRule> {
    let mut out: Vec<JurisdictionRule> = Vec::new();
    let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    let mut push = |r: &JurisdictionRule, out: &mut Vec<JurisdictionRule>| {
        if seen.insert((scope_label(r), r.condition.to_lowercase())) {
            out.push(r.clone());
        }
    };
    for c in candidates {
        push(c, &mut out);
    }
    for seed in candidates {
        let seed_topic = seed.condition.to_lowercase();
        let seed_words: std::collections::HashSet<&str> = seed_topic.split_whitespace().collect();
        let seed_law = law_key(seed);
        for r in corpus {
            let same_topic = r.condition.to_lowercase() == seed_topic;
            let same_law = !seed_law.is_empty() && law_key(r) == seed_law;
            let global_shares_word = matches!(r.scope, JurisdictionScope::Global)
                && r.condition.to_lowercase().split_whitespace().any(|w| seed_words.contains(w));
            if same_topic || same_law || global_shares_word {
                push(r, &mut out);
            }
        }
    }
    out
}

/// What the judge reads of each law: its citation, the excerpt on file, and the official text the meta captured and had judged (2026-12-31), whole. Several laws of one source
/// share its text: the first carries it, the others name it.
fn law_evidence(laws: &[JurisdictionRule], checked: &std::collections::HashMap<(String, String), law_check::CheckedText>) -> Vec<serde_json::Value> {
    let mut carried: std::collections::HashMap<(String, String), String> = std::collections::HashMap::new();
    laws.iter()
        .enumerate()
        .map(|(i, r)| {
            let id = format!("L{}", i + 1);
            let label = scope_label(r);
            let key = (label.rsplit(':').next().unwrap_or("").to_string(), legal_review::source_key(&r.source));
            let excerpt = r.retrieved_snippet.clone().unwrap_or_default();
            let text = match (checked.get(&key), carried.get(&key)) {
                (Some(_), Some(first)) => format!("{excerpt} (official text: see {first})"),
                (Some(c), None) => {
                    carried.insert(key, id.clone());
                    format!("{excerpt}\n    OFFICIAL TEXT, captured from the source and checked on {}:\n{}", c.day, c.text)
                }
                (None, _) => excerpt,
            };
            serde_json::json!({ "id": id, "scope": label, "topic": r.condition, "source": r.source, "text": text })
        })
        .collect()
}

/// J6 — verdict reuse. A Block reached for a CALL is remembered (process-wide, keyed by the hash of the text the call gate looks up), so the call gate can refuse
/// the SAME call again without a new model call. A blocked plan needs no replay: its steps never run. The gates NEVER decide by keyword any more.
fn verdict_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
fn verdict_key(content: &str) -> String {
    blake3::hash(content.to_lowercase().as_bytes()).to_hex().as_str()[..32].to_string()
}

/// 2026-12-30 (jurisdiction review finding 4): a remembered Block is valid for the DAY it was judged (the review states its own as-of date, and the laws
/// can change overnight), and the cache is bounded. It used to live for the whole process, keyed on the content alone, and grow without a limit. A Block
/// that is no longer remembered is not a pass: the call-level review runs again for the action classes and judges the content afresh. These replays only
/// refuse the SAME content again; they do not judge anything new (a changed character is a new content), which is what the review is for.
const MAX_REMEMBERED_BLOCKS: usize = 4096;
fn today_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}
/// Every saved row is `<day>|<text>`, valid that day only, in one bounded map: drop what is no longer valid first; a map still full after that is emptied (every row is only
/// a replay of a judgement, so the worst case is a fresh review).
fn save_dated(m: &'static std::sync::Mutex<std::collections::HashMap<String, String>>, key: String, text: &str) {
    if let Ok(mut c) = m.lock() {
        let today = today_utc();
        if c.len() >= MAX_REMEMBERED_BLOCKS {
            c.retain(|_, v| v.starts_with(&today));
            if c.len() >= MAX_REMEMBERED_BLOCKS {
                c.clear();
            }
        }
        c.insert(key, format!("{}|{}", today, text));
    }
}
fn read_dated(m: &'static std::sync::Mutex<std::collections::HashMap<String, String>>, key: &str) -> Option<String> {
    let c = m.lock().ok()?;
    let (day, text) = c.get(key)?.split_once('|')?;
    if day == today_utc() { Some(text.to_string()) } else { None }
}
/// `content` is the text the replaying gate will LOOK UP. A gate sees a call as `call_replay_text`, so a Block of a call is remembered under exactly that text
/// (2026-12-31: it was remembered under the review's own context, which no gate ever looks up, so no Block was ever replayed).
pub(crate) fn remember_block(content: &str, reason: &str) {
    save_dated(verdict_cache(), verdict_key(content), reason);
}
fn remembered_block(content: &str) -> Option<String> {
    read_dated(verdict_cache(), &verdict_key(content))
}
/// The one text a call is known by at the call gate (`mcp::check_call_gate`): the tool (or `pipeline-<id>`) and its serialized input.
pub(crate) fn call_replay_text(subject: &str, input_text: &str) -> String {
    format!("{} {}", subject, input_text)
}

/// CONTENT A REVIEW HAS ALREADY COVERED (2026-12-31; operator: "all need to be reviewed or review ENSURE"). When a plan passes the full review, each step's text and stated
/// arguments are recorded here with the review that covered them; an in-process call that sends exactly that content is ensured by that review and says so in the decision
/// log. Anything else (an argument filled from an earlier step's result, a session handle, a caller nobody reviewed) is not found here and is reviewed at the call. Nothing a
/// caller SAYS about itself is trusted: only the content is looked up. Valid for the day, like every verdict.
fn ensured_map() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
pub(crate) fn note_ensured_content(content: &str, by: &str) {
    if !content.trim().is_empty() {
        save_dated(ensured_map(), verdict_key(content), by);
    }
}
/// What covers a tool call's input: `Some(why)` when it carries no content, or exactly the content a review (or the operator's own decision) covered today.
pub(crate) fn ensured_content(input: &serde_json::Value) -> Option<String> {
    let obj = input.as_object();
    if input.is_null() || obj.map_or(false, |o| o.is_empty()) {
        return Some("no content".to_string());
    }
    let text = match obj {
        Some(o) if o.len() == 1 => o.get("query").and_then(|q| q.as_str()).map(String::from),
        _ => None,
    }
    .unwrap_or_else(|| input.to_string());
    read_dated(ensured_map(), &verdict_key(&text))
}

/// One step as the review reads it: what it does, and where: its provider and tool, or its pipeline, and the arguments it states.
pub(crate) fn step_action_line(step: &BlueprintStep) -> String {
    let place = if step.is_provider_step() {
        format!("provider {}{}", step.provider.as_deref().unwrap_or("(unnamed)"), step.tool.as_deref().map(|t| format!(", tool {t}")).unwrap_or_else(|| ", tool chosen when it runs".to_string()))
    } else {
        format!("pipeline {}", step.pipeline_id)
    };
    let args = match step.args.as_object() {
        Some(o) if !o.is_empty() => format!(" arguments: {}", step.args),
        _ => String::new(),
    };
    format!("step {} [{}] {}{}", step.step_index, place, step.description, args)
}

/// The J4 review. Candidates (retrieval) + the corpus (span-out) become law evidence; ONE zero-shot call site (pipeline 39, action
/// "JurisdictionReview", see decision_review.rs) judges the action in its FULL context with strength-N votes, a citation requirement and
/// unanimity to restrict. Outcomes: Allow (nothing), Warn (a cited warning), Block (`result.blocked`, decisive NO with cited law text).
/// A review that cannot be judged AWAITS: `wait` = true loops with backoff (woken by the awaiting hub) until judged — for walks, which are
/// detached; `wait` = false opens a durable awaiting item and returns with `result.awaiting` set — for synchronous callers, which retry.
/// ALWAYS RUNS (operator 2026-11-15: "jurisdiction review always runs, it is not keyword based"): the review is triggered by the ACTION, never
/// by a keyword. Evidence = the candidate laws retrieved first, then the rest of the instance's applicable corpus (global + region), so a
/// jurisdictional matter with no matching rule word is still reviewed. Only an empty corpus (no law to cite at all) skips the call. An
/// identical (content, rule-set fingerprint) already judged Allow is reused without a new call (J6), invalidated when the rules change.
pub(crate) async fn resolve_jurisdiction_review(
    executor: &Arc<dyn PipelineExecutor>,
    corpus: &[JurisdictionRule],
    candidates: &[JurisdictionRule],
    action: &str,
    context: &str,
    blueprint_id: u64,
    user_id: u64,
    result: &mut JurisdictionGateResult,
    review_kind: &str,
    wait: bool,
    data_dir: &str,
    task_id: Option<u64>,
) {
    let mut laws = gather_laws(corpus, candidates);
    {
        // the rest of the applicable corpus follows the retrieved laws (deduplicated)
        let mut seen: std::collections::HashSet<(String, String)> = laws.iter().map(|r| (scope_label(r), r.condition.to_lowercase())).collect();
        for r in corpus {
            if seen.insert((scope_label(r), r.condition.to_lowercase())) {
                laws.push(r.clone());
            }
        }
    }
    if laws.is_empty() {
        return; // no law exists to cite at all
    }
    let evidence: Vec<serde_json::Value> = law_evidence(&laws, &law_check::checked_texts(data_dir));
    // a saved Allow is valid for the DAY it was judged, like a Block (2026-12-31: it had no date, so on a running host a law that came into force overnight never re-judged
    // content already allowed, though the restriction beside it expired every day)
    // ... and for the law as it was READ: a newly checked text of a law asks again
    let evidence_fp = blake3::hash(serde_json::to_string(&evidence).unwrap_or_default().as_bytes()).to_hex().to_string();
    let allow_key = verdict_key(&format!("allow|{}|{}|{}", policy::rules_fingerprint(corpus), &evidence_fp[..16], context));
    if read_dated(verdict_cache(), &allow_key).as_deref() == Some("Allow") {
        return;
    }
    let content_hash = blake3::hash(context.as_bytes()).to_hex().to_string();
    let request_text = format!("{} | {}", action, &content_hash[..32]);
    let review_id = crate::orchestrator::decision_review::compute_review_id(review_kind, &request_text);
    let mut attempt = 0u32;
    loop {
        let input = serde_json::json!({
            "action": "JurisdictionReview",
            "task_id": 0,
            "review_kind": review_kind,
            "request_text": request_text,
            "action_description": action,
            "context": context,
            "laws": evidence,
            "blueprint_id": blueprint_id,
            "user_id": user_id,
        });
        let outcome = executor.execute(39, input).await;
        let judged = match &outcome {
            Ok(v) => {
                let d = v.get("gate").and_then(|g| g.get("decision")).and_then(|d| d.as_str()).unwrap_or("");
                // 2026-12-30 (jurisdiction review finding 2): a reply is JUDGED only when it states one of the three verdicts. A reply with no `verdict`
                // (or an unknown one) was read as Allow and cached as an Allow; it is now unjudged, so the review awaits like any other unjudged case.
                let verdict_stated = matches!(
                    v.get("gate").and_then(|g| g.get("verdict")).and_then(|x| x.as_str()),
                    Some("Allow") | Some("Warn") | Some("Block")
                );
                if d == "ReviewPending" || d == "ReviewFailed" || d.is_empty() || !verdict_stated { None } else { Some(v.clone()) }
            }
            Err(_) => None,
        };
        let Some(v) = judged else {
            // CANNOT JUDGE: await, never block, never pass.
            let why = match &outcome {
                Ok(v) => v.get("gate").and_then(|g| g.get("reasoning")).and_then(|r| r.as_str()).unwrap_or("review unjudged").to_string(),
                Err(e) => e.clone(),
            };
            let _ = crate::orchestrator::awaiting::open(
                data_dir,
                crate::orchestrator::awaiting::KIND_JURISDICTION_REVIEW,
                &review_id,
                task_id.map(|t| t.to_string()).as_deref(),
                Some(&review_id),
                &format!("jurisdiction review awaiting a judgment: {}", why),
            );
            if wait {
                attempt += 1;
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(crate::orchestrator::awaiting::backoff_secs(attempt)),
                    crate::orchestrator::awaiting::await_wake().notified(),
                )
                .await;
                continue;
            }
            result.awaiting = true;
            result.pending_reviews.push(review_id.clone());
            return;
        };
        // judged: the item that waited for this judgement is settled, which also takes the walk's task out of `awaiting` (2026-12-31: nothing ever closed it)
        {
            let id = crate::orchestrator::awaiting::make_await_id(crate::orchestrator::awaiting::KIND_JURISDICTION_REVIEW, &review_id, task_id.map(|t| t.to_string()).as_deref());
            if crate::orchestrator::awaiting::get(data_dir, &id).map_or(false, |i| i.status == crate::orchestrator::awaiting::STATUS_AWAITING) {
                crate::orchestrator::awaiting::mark_resolved(data_dir, &id, "judged");
            }
        }
        let gate = v.get("gate").cloned().unwrap_or_default();
        // a verdict is always stated here: the `judged` test above refuses a reply without one (2026-12-30, finding 2), so no default exists
        let verdict = gate.get("verdict").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let reasoning = gate.get("reasoning").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let cited: Vec<String> = gate
            .get("cited")
            .and_then(|c| c.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        // (the evidence rule accepts an id in either case, so it is read in either case)
        let cited_laws: Vec<&JurisdictionRule> = cited
            .iter()
            .filter_map(|id| id.trim_start_matches(|c| c == 'L' || c == 'l').parse::<usize>().ok())
            .filter_map(|n| n.checked_sub(1).and_then(|i| laws.get(i)))
            .collect();
        let cited_sources: Vec<String> = cited_laws.iter().map(|r| format!("{} [{}]", r.source, scope_label(r))).collect();
        let cited_now: Vec<CitedLaw> = cited_laws.iter().map(|r| CitedLaw { scope: scope_label(r), topic: r.condition.clone(), source: r.source.clone(), verdict: verdict.clone() }).collect();
        // the decision is kept, with its reasoning and its laws, as a node of the jurisdiction space (decisions.rs)
        let by_operator = gate.get("resolved").and_then(|x| x.as_bool()) == Some(true);
        decisions::record(data_dir, &review_id, review_kind, action, &content_hash, &verdict, &reasoning, &cited_now, by_operator, task_id, &policy::rules_fingerprint(corpus));
        for c in cited_now {
            if !result.cited.contains(&c) {
                result.cited.push(c);
            }
        }
        match verdict.as_str() {
            "Block" => {
                result.blocked = true;
                result.block_reason = Some(format!("{} (cited: {})", reasoning, cited_sources.join("; ")));
            }
            "Warn" => {
                let w = format!("Jurisdiction review: {} — cited: {}", reasoning, cited_sources.join("; "));
                if !result.warnings.contains(&w) {
                    result.warnings.push(w);
                }
            }
            _ => {
                if verdict == "Allow" {
                    save_dated(verdict_cache(), allow_key.clone(), "Allow");
                }
            }
        }
        let decision = if verdict == "Block" { "Decline" } else { "Proceed" }.to_string();
        for rule in laws.iter().filter(|r| candidates.iter().any(|c| c.condition == r.condition && scope_label(c) == scope_label(r))) {
            result.confirmations.push((
                rule.clone(),
                GateResult { decision: decision.clone(), reasoning: format!("{}: {}", verdict, reasoning) },
            ));
        }
        return;
    }
}

// (The per-rule RequireConfirmation reviews that used to live here — one generic safety review per keyword match — are superseded by
// `resolve_jurisdiction_review` above: one action-based, full-context, evidence-citing review.)

// ============================================================================
// GRAPH_TEST_PLAN.md section 1 — jurisdiction graph (T-J1..T-J5)
//
// Two of these (T-J1, T-J5) exercise pure logic extracted from the boot-time
// self-heal blocks in src/lib.rs (compute_new_jurisdiction_registrations,
// compute_jurisdiction_edges_to_add) specifically so the idempotency
// guarantee is testable without a real ZSEI store. T-J2 builds a real,
// on-disk ContainerStorage + TraversalEngine fixture (not a mock) since it's
// testing the traversal mechanism itself, not just jurisdiction's use of it.
// T-J3 exercises the real HardwareRegionSignals::agreed_region logic plus
// the config-wins-over-detection guard. T-J4 walks the real shipped content
// files in assets/jurisdiction/, not a fixture — a genuine content-integrity
// check over what actually ships.
// ============================================================================
#[cfg(test)]
mod graph_tests {
    use super::{JurisdictionContentFile, RuleAction};
    use crate::types::container::{
        Container, ContainerType, Context, DiscoveryMethod, GlobalState, IntegrityData,
        LocalState, Metadata, Modality, Relation, RelationType, StoragePointers, TraversalHints,
    };
    use crate::types::zsei::{Filter, Operator, TraversalMode, TraversalRequest};
    use crate::types::ContainerID;
    use crate::zsei::{ContainerStorage, TraversalEngine};
    use crate::config::ZSEIConfig;

    fn temp_zsei_config(name: &str) -> ZSEIConfig {
        let dir = std::env::temp_dir().join(format!(
            "jurisdiction_graph_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        ZSEIConfig {
            global_path: dir.join("global.mmap").to_string_lossy().into_owned(),
            local_path: dir.join("local").to_string_lossy().into_owned(),
            mmap_enabled: true,
            ..ZSEIConfig::default()
        }
    }

    fn fixture_container(
        parent_id: ContainerID,
        container_type: ContainerType,
        keyword: &str,
        relationships: Vec<Relation>,
    ) -> Container {
        Container {
            global_state: GlobalState {
                container_id: 0,
                parent_id,
                child_ids: vec![],
                child_count: 0,
                version: 1,
            },
            local_state: LocalState {
                metadata: Metadata {
                    container_type,
                    modality: Modality::Unknown,
                    created_at: 0,
                    updated_at: 0,
                    provenance: "test".to_string(),
                    permissions: 0,
                    owner_id: 0,
                    name: Some(keyword.to_string()),
                    materialized_path: None,
                },
                context: Context {
                    keywords: vec![keyword.to_string()],
                    relationships,
                    ..Default::default()
                },
                storage: StoragePointers::default(),
                hints: TraversalHints::default(),
                integrity: IntegrityData::default(),
                file_context: None,
                code_context: None,
                text_context: None,
                external_ref: None,
            },
        }
    }

    // ── T-J1: idempotent self-heal registration ─────────────────────────

    #[test]
    fn t_j1_idempotent_self_heal_registration() {
        let candidates: Vec<(String, std::path::PathBuf)> = vec![
            ("global".to_string(), "jurisdiction/global.json".into()),
            ("us".to_string(), "jurisdiction/national/us.json".into()),
            ("eu".to_string(), "jurisdiction/national/eu.json".into()),
        ];

        // First "boot": nothing registered yet — all 3 candidates are new.
        let empty: std::collections::HashSet<String> = std::collections::HashSet::new();
        let first_pass = crate::compute_new_jurisdiction_registrations(&empty, &candidates);
        assert_eq!(first_pass.len(), 3, "first boot registers every real candidate");

        // Second "boot" on the SAME unchanged files: simulate what a real
        // restart would see — every scope now already registered.
        let now_registered: std::collections::HashSet<String> =
            candidates.iter().map(|(s, _)| s.clone()).collect();
        let second_pass =
            crate::compute_new_jurisdiction_registrations(&now_registered, &candidates);
        assert_eq!(
            second_pass.len(),
            0,
            "re-running self-heal on unchanged files registers 0 new — the exact \
             live bug this session found (child_ids not persisting made this always \
             show N new / 0 already-registered on every restart)"
        );
    }

    // ── T-J2: edge traversal reaches the EU baseline via one real edge ──

    #[tokio::test]
    async fn t_j2_traversal_reaches_eu_baseline_via_one_relation_edge() {
        let config = temp_zsei_config("t_j2");
        let mut storage = ContainerStorage::new(&config).expect("real temp storage");
        let engine = TraversalEngine::new(&config).expect("real traversal engine");

        // Build the real shape: global (no edges), eu (-> global), se (-> eu).
        // A distractor of a different container type must NOT be reachable
        // once the type filter is applied — proves the filter, not just BFS.
        let mut global = fixture_container(7, ContainerType::JurisdictionRuleSet, "global", vec![]);
        global.global_state.container_id = 100;
        storage.store(&global).unwrap();

        let mut eu = fixture_container(
            7,
            ContainerType::JurisdictionRuleSet,
            "eu",
            vec![Relation {
                target_id: 100,
                relation_type: RelationType::RelatedTo,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
            }],
        );
        eu.global_state.container_id = 101;
        storage.store(&eu).unwrap();

        let mut se = fixture_container(
            7,
            ContainerType::JurisdictionRuleSet,
            "se",
            vec![Relation {
                target_id: 101,
                relation_type: RelationType::RelatedTo,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
            }],
        );
        se.global_state.container_id = 102;
        storage.store(&se).unwrap();

        // Distractor: same relation edge to eu, but a different container
        // type — must be excluded by the type filter jurisdiction.rs uses.
        let mut distractor = fixture_container(
            7,
            ContainerType::Pipeline,
            "unrelated",
            vec![Relation {
                target_id: 101,
                relation_type: RelationType::RelatedTo,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
            }],
        );
        distractor.global_state.container_id = 103;
        storage.store(&distractor).unwrap();

        // Exact production filter shape from load_jurisdiction_rules.
        let request = TraversalRequest {
            start_container: 102, // se
            mode: TraversalMode::Structural,
            filters: vec![Filter {
                field: "container_type".to_string(),
                operator: Operator::Equals,
                value: crate::types::Value::String("JurisdictionRuleSet".to_string()),
            }],
            max_depth: 4,
            max_results: 50,
            ..Default::default()
        };
        let result = engine.traverse(&storage, request).await.unwrap();

        assert!(
            result.containers.contains(&101),
            "traversal from a national ruleset must reach its EU baseline"
        );
        assert!(
            result.containers.contains(&100),
            "and from there, Global (two real edges away)"
        );
        assert!(
            !result.containers.contains(&103),
            "the same-edge-shaped distractor of a different container type must be excluded"
        );

        // Edge count + provenance: se has exactly one relation, to eu,
        // discovered_via Manual — not asserted from the traversal result
        // alone, checked directly against the source data.
        assert_eq!(se.local_state.context.relationships.len(), 1);
        assert_eq!(se.local_state.context.relationships[0].target_id, 101);
        assert_eq!(
            se.local_state.context.relationships[0].discovered_via,
            DiscoveryMethod::Manual
        );

        // Path from se to eu is exactly one hop.
        let eu_path = result
            .paths
            .iter()
            .find(|p| p.hops.last() == Some(&101))
            .expect("a path to eu exists");
        assert_eq!(eu_path.hops, vec![102, 101], "se -> eu is exactly one real edge");
    }

    // ── T-J3: region detection — 2-of-3 agreement, explicit value wins ──

    #[test]
    fn t_j3_agreed_region_requires_two_of_three_signals() {
        use crate::hardware_region::HardwareRegionSignals;

        // All three agree.
        let all_agree = HardwareRegionSignals {
            timezone_name: Some("America/Santo_Domingo".into()),
            timezone_country: Some("DO".into()),
            locale_raw: Some("en_DO.UTF-8".into()),
            locale_country: Some("DO".into()),
            ip_country: Some("DO".into()),
        };
        assert_eq!(all_agree.agreed_region(), Some("DO".to_string()));

        // Exactly two agree (IP disagrees) — still resolves.
        let two_agree = HardwareRegionSignals {
            timezone_name: Some("America/Santo_Domingo".into()),
            timezone_country: Some("DO".into()),
            locale_raw: Some("en_DO.UTF-8".into()),
            locale_country: Some("DO".into()),
            ip_country: Some("US".into()),
        };
        assert_eq!(two_agree.agreed_region(), Some("DO".to_string()));

        // All three disagree — no auto-fill.
        let all_disagree = HardwareRegionSignals {
            timezone_name: Some("America/New_York".into()),
            timezone_country: Some("US".into()),
            locale_raw: Some("en_GB.UTF-8".into()),
            locale_country: Some("GB".into()),
            ip_country: Some("DE".into()),
        };
        assert_eq!(all_disagree.agreed_region(), None);

        // Only one signal available — cannot agree with itself.
        let one_only = HardwareRegionSignals {
            timezone_name: Some("America/New_York".into()),
            timezone_country: Some("US".into()),
            locale_raw: None,
            locale_country: None,
            ip_country: None,
        };
        assert_eq!(one_only.agreed_region(), None);
    }

    // T-J3's "explicit config value always wins" half lives in
    // src/config/mod.rs's own test module — apply_hardware_region_detection
    // is a private method on OzoneConfig, only callable from within that
    // module. See t_j3_explicit_config_value_always_wins there.

    // ── T-J4: content honesty over the real shipped files ───────────────

    #[test]
    fn t_j4_shipped_jurisdiction_content_is_honest() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/jurisdiction");
        assert!(root.exists(), "assets/jurisdiction must exist in this checkout");

        let mut files: Vec<std::path::PathBuf> = vec![root.join("global.json")];
        let national = root.join("national");
        if let Ok(entries) = std::fs::read_dir(&national) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    files.push(path);
                }
            }
        }
        assert!(files.len() > 30, "expected the real ~41-scope jurisdiction content set, found {}", files.len());

        let mut total_rules = 0usize;
        for path in &files {
            let content = std::fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("failed to read {}: {}", path.display(), e));
            let parsed: JurisdictionContentFile = serde_json::from_str(&content)
                .unwrap_or_else(|e| panic!("failed to parse {}: {}", path.display(), e));

            assert!(
                !parsed.disclaimer.trim().is_empty(),
                "{}: disclaimer must be present and non-empty",
                path.display()
            );
            assert!(
                !parsed.rules.is_empty(),
                "{}: a registered content file must carry at least one real rule",
                path.display()
            );
            // Log-only applies to AUTO-POPULATED content (everything under
            // national/) — this went through two real rounds with the user
            // before landing here, worth recording accurately: (1) a first
            // draft of this test found global.json's original hand-curated
            // content (real UDHR/CRC citations, predating the Log-only
            // convention) used Warn/RequireConfirmation/Block and exempted
            // it rather than touch safety content unilaterally; (2) asked
            // the user directly, who initially chose to downgrade all 7 to
            // Log for store-wide consistency — implemented, then reverted
            // after the user reconsidered on restart: Block turned out to
            // be genuinely functioning enforcement (a real early-return in
            // this same function), so downgrading it was a real regression,
            // not just a relabel. Final, current state: global.json's
            // original 7 actions are restored, AND (this session) real
            // handling was built for Warn/RequireConfirmation too — Warn
            // pushes a real surfaced warning, RequireConfirmation runs a
            // genuine decision_gate pipeline review — so this is no longer
            // an inert label on any of the three non-Log actions. The
            // exemption is scoped to global.json specifically (the one
            // explicitly, twice human-reviewed file), not "any hand-curated
            // content" generally — a future file wanting the same treatment
            // needs the same explicit round with the user, not just a
            // resemblance to this one.
            let is_auto_populated = path.file_name().and_then(|f| f.to_str()) != Some("global.json");
            // OPERATOR ELEVATIONS (commit 98193ca, "per operator green light"): exactly these
            // rules were deliberately raised from Log to RequireConfirmation. The exemption is
            // per (file, condition) — a new non-Log rule anywhere else still fails this test.
            const OPERATOR_ELEVATIONS: [(&str, &str); 3] = [
                ("do.json", "personal data"),
                ("eu.json", "personal data"),
                ("eu.json", "data breach"),
            ];
            let file_name = path.file_name().and_then(|f| f.to_str()).unwrap_or("");
            for rule in &parsed.rules {
                let elevated = rule.action == RuleAction::RequireConfirmation
                    && OPERATOR_ELEVATIONS
                        .iter()
                        .any(|(f, c)| *f == file_name && *c == rule.condition);
                if is_auto_populated && !elevated {
                    assert_eq!(
                        rule.action,
                        RuleAction::Log,
                        "{}: auto-populated content must be action:Log only, found {:?} on '{}'",
                        path.display(),
                        rule.action,
                        rule.condition
                    );
                }
                assert!(
                    !rule.source.trim().is_empty(),
                    "{}: rule '{}' has no source citation",
                    path.display(),
                    rule.condition
                );
            }
            total_rules += parsed.rules.len();
        }
        assert!(total_rules > 0, "content-integrity check found zero rules across all files");
    }

    // ── T-J5: relationship-edge wiring is idempotent ────────────────────

    #[test]
    fn t_j5_edge_wiring_does_not_duplicate_on_rerun() {
        let existing: Vec<Relation> = vec![];
        let global_id: Option<ContainerID> = Some(100);
        let eu_id: Option<ContainerID> = Some(101);

        // First pass on a fresh "se" container: both edges are new.
        let first_pass = crate::compute_jurisdiction_edges_to_add(
            "se", 102, &existing, global_id, eu_id,
        );
        assert_eq!(first_pass.len(), 2, "se is an EU member: expects global + eu edges");

        // Second pass with the first pass's edges already merged in (this
        // is exactly what the real boot-time block does every restart):
        // zero new edges, matching the `changed` flag staying false.
        let mut merged = existing;
        merged.extend(first_pass);
        let second_pass = crate::compute_jurisdiction_edges_to_add(
            "se", 102, &merged, global_id, eu_id,
        );
        assert_eq!(
            second_pass.len(),
            0,
            "re-running edge wiring after the edges already exist must add zero new ones"
        );

        // Non-EU scope only ever gets the global edge, never eu, on any pass.
        let non_eu_first = crate::compute_jurisdiction_edges_to_add(
            "cl", 103, &[], global_id, eu_id,
        );
        assert_eq!(non_eu_first.len(), 1);
        assert_eq!(non_eu_first[0].target_id, 100);
    }

    // ── T-I2 (GRAPH_TEST_PLAN §10): a regulated topic pulls the RIGHT
    // jurisdiction containers — gate half + traversal half composed. A
    // prompt mentioning a regulated condition matches the se rule (pure
    // gate routing), and the se ruleset's container traverses its real
    // wired edges to the EU + Global baselines (cross-reference material
    // for the simulation prompt). Blockers T-J2 + task 56 landed, so this
    // was unblocked as of 2026-09-20. ─────────────────────────────────────

    #[tokio::test]
    async fn t_i2_regulated_topic_pulls_ruleset_and_traverses_baselines() {
        // ── GATE half: the topic signal matches the right region's rule ──
        let se_rules = vec![
            rule("data retention", RuleAction::Warn, "SE law §nn"),
            rule("irrelevant condition", RuleAction::Log, "x"),
        ];
        let prompt = "please design a service that handles customer data retention for our Swedish users";
        let mut gate = super::JurisdictionGateResult::default();
        let confirmations = super::categorize_jurisdiction_matches(&se_rules, prompt, &mut gate);
        assert!(
            gate.matched.iter().any(|(r, _)| r.condition == "data retention"),
            "the regulated topic must pull the se rule"
        );
        // Keyword hits are RETRIEVAL only (operator 2026-11-15): the candidate law is returned for the review, nothing is surfaced yet.
        assert!(gate.warnings.is_empty(), "a keyword hit alone surfaces nothing");
        assert!(confirmations.iter().any(|r| r.condition == "data retention"));

        // ── TRAVERSAL half: that ruleset's container cross-references its
        //    baselines through the real wired edges (T-J2's fixture shape,
        //    composed with the gate outcome above) ──
        let config = temp_zsei_config("t_i2");
        let mut storage = ContainerStorage::new(&config).expect("real temp storage");
        let engine = TraversalEngine::new(&config).expect("real traversal engine");

        let mut global = fixture_container(7, ContainerType::JurisdictionRuleSet, "global", vec![]);
        global.global_state.container_id = 100;
        storage.store(&global).unwrap();
        let mut eu = fixture_container(
            7,
            ContainerType::JurisdictionRuleSet,
            "eu",
            vec![Relation {
                target_id: 100,
                relation_type: RelationType::RelatedTo,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
            }],
        );
        eu.global_state.container_id = 101;
        storage.store(&eu).unwrap();
        let mut se = fixture_container(
            7,
            ContainerType::JurisdictionRuleSet,
            "se",
            vec![Relation {
                target_id: 101,
                relation_type: RelationType::RelatedTo,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
            }],
        );
        se.global_state.container_id = 102;
        storage.store(&se).unwrap();

        let request = TraversalRequest {
            start_container: 102, // the se ruleset the gate matched
            mode: TraversalMode::Structural,
            filters: vec![Filter {
                field: "container_type".to_string(),
                operator: Operator::Equals,
                value: crate::types::Value::String("JurisdictionRuleSet".to_string()),
            }],
            max_depth: 4,
            max_results: 50,
            ..Default::default()
        };
        let result = engine.traverse(&storage, request).await.unwrap();
        assert!(
            result.containers.contains(&101) && result.containers.contains(&100),
            "the matched ruleset must traverse to its EU + Global baselines"
        );
    }

    // ── T-62b: real Warn/RequireConfirmation enforcement (per the user's
    // direct correction — Block was the only action with real teeth; Warn
    // and RequireConfirmation are now wired to real behavior too) ─────────

    fn rule(condition: &str, action: RuleAction, source: &str) -> super::JurisdictionRule {
        super::JurisdictionRule {
            scope: super::JurisdictionScope::Global,
            condition: condition.to_string(),
            action,
            source: source.to_string(),
            retrieved_snippet: None,
            official_source: None,
            aliases: Vec::new(),
        }
    }

    #[test]
    fn sync_jurisdiction_file_upgrades_only_when_safe() {
        let base = std::env::temp_dir().join(format!(
            "ozone_jur_sync_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&base).unwrap();
        let src = base.join("src.json");
        let dst = base.join("dst.json");
        let mut manifest = std::collections::HashMap::new();

        // New file is copied and recorded.
        std::fs::write(&src, b"{\"v\":1}").unwrap();
        assert_eq!(crate::sync_jurisdiction_file(&src, &dst, &mut manifest, "k", false).unwrap(), "copied-new");
        // Same content: unchanged.
        assert_eq!(crate::sync_jurisdiction_file(&src, &dst, &mut manifest, "k", false).unwrap(), "unchanged");
        // Shipped content grows; dst unmodified since last sync -> upgraded.
        std::fs::write(&src, b"{\"v\":2}").unwrap();
        assert_eq!(crate::sync_jurisdiction_file(&src, &dst, &mut manifest, "k", false).unwrap(), "upgraded");
        assert_eq!(std::fs::read(&dst).unwrap(), b"{\"v\":2}");
        // Operator edits dst; a newer shipped version must NOT clobber it...
        std::fs::write(&dst, b"{\"v\":\"operator\"}").unwrap();
        std::fs::write(&src, b"{\"v\":3}").unwrap();
        assert_eq!(crate::sync_jurisdiction_file(&src, &dst, &mut manifest, "k", false).unwrap(), "kept-newer-available");
        assert_eq!(std::fs::read(&dst).unwrap(), b"{\"v\":\"operator\"}");
        // ...unless forced, in which case the old copy is kept as .bak.
        assert_eq!(crate::sync_jurisdiction_file(&src, &dst, &mut manifest, "k", true).unwrap(), "upgraded");
        assert_eq!(std::fs::read(&dst).unwrap(), b"{\"v\":3}");
        let mut bak = dst.as_os_str().to_owned();
        bak.push(".bak");
        assert_eq!(std::fs::read(std::path::PathBuf::from(bak)).unwrap(), b"{\"v\":\"operator\"}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn alias_matches_in_other_languages_and_unsegmented_scripts() {
        let mut r = rule("personal data", RuleAction::Log, "x");
        r.aliases = vec!["datos personales".to_string(), "个人信息".to_string()];
        // English condition still works.
        assert!(super::rule_match_term(&r, "store personal data safely").is_some());
        // Spanish alias, whole-word.
        assert_eq!(
            super::rule_match_term(&r, "guardar datos personales de clientes"),
            Some("datos personales".to_string())
        );
        // Han-script alias matches inside an unsegmented sentence.
        assert_eq!(
            super::rule_match_term(&r, "请保护个人信息的安全"),
            Some("个人信息".to_string())
        );
        // No match, and no substring false-positive for segmented scripts.
        assert!(super::rule_match_term(&r, "nothing relevant here").is_none());
        assert!(super::rule_match_term(&r, "xdatos personalesx").is_none());
    }

    #[test]
    fn categorize_only_retrieves_candidate_laws_and_never_restricts() {
        let rules = vec![
            rule("exploit", RuleAction::Block, "CRC Article 34"),
            rule("discriminate", RuleAction::Warn, "UDHR Articles 1-2"),
            rule("self-harm", RuleAction::RequireConfirmation, "UDHR Article 3"),
            rule("noise", RuleAction::Log, "n/a"),
            rule("irrelevant", RuleAction::Block, "n/a"), // does not match haystack
        ];
        let mut result = super::JurisdictionGateResult::default();
        let candidates = super::categorize_jurisdiction_matches(
            &rules,
            "this content mentions exploit, plans to discriminate against a group, and self-harm risk, plus noise",
            &mut result,
        );
        assert!(!result.blocked, "a Block-action keyword match must NOT block by itself (the review decides)");
        assert!(result.warnings.is_empty(), "Warn/Log keyword matches must NOT surface by themselves");
        assert_eq!(candidates.len(), 4, "every matched rule is a CANDIDATE law, whatever its listed action");
        assert_eq!(result.matched.len(), 4);
        assert!(!result.matched.iter().any(|(r, _)| r.condition == "irrelevant"));
    }

    #[test]
    fn categorize_with_no_match_changes_nothing() {
        let mut result = super::JurisdictionGateResult::default();
        let candidates = super::categorize_jurisdiction_matches(&[rule("exploit", RuleAction::Block, "CRC Article 34")], "nothing of the kind", &mut result);
        assert!(candidates.is_empty() && result.matched.is_empty() && result.warnings.is_empty() && !result.blocked);
    }

    #[test]
    fn step_gate_no_longer_decides_by_keyword() {
        let rules = vec![rule("exploit", RuleAction::Block, "CRC Article 34")];
        assert!(super::step_gate_check(&rules, "a step that says exploit").is_ok(), "no keyword block at the step gate");
    }

    #[test]
    fn span_out_follows_same_topic_same_law_and_global_word_relationships() {
        let mut national = rule("child", RuleAction::Log, "Ley 136-03 — https://x");
        national.scope = super::JurisdictionScope::National("DO".to_string());
        let mut national_minor = rule("minor", RuleAction::Log, "Ley 136-03 — https://x");
        national_minor.scope = super::JurisdictionScope::National("DO".to_string());
        let mut global_child = rule("child", RuleAction::RequireConfirmation, "CRC Article 3");
        global_child.scope = super::JurisdictionScope::Global;
        let mut global_other = rule("child labour", RuleAction::Log, "ILO 182");
        global_other.scope = super::JurisdictionScope::Global;
        let mut unrelated = rule("copyright", RuleAction::Log, "Berne");
        unrelated.scope = super::JurisdictionScope::Global;
        let corpus = vec![national.clone(), national_minor, global_child, global_other, unrelated];
        let laws = super::gather_laws(&corpus, &[national]);
        let topics: Vec<String> = laws.iter().map(|r| r.condition.clone()).collect();
        assert_eq!(topics[0], "child", "the seed comes first");
        assert!(topics.contains(&"minor".to_string()), "same cited instrument");
        assert!(laws.iter().any(|r| r.condition == "child" && matches!(r.scope, super::JurisdictionScope::Global)), "same topic, other scope");
        assert!(topics.contains(&"child labour".to_string()), "global rule sharing a whole word");
        assert!(!topics.contains(&"copyright".to_string()), "unrelated law is not pulled in");
    }

    // 2026-12-31 (finding 6): optional `jurisdiction:<code>` tags name extra scopes; anything else, and any invalid code, adds nothing.
    #[test]
    fn jurisdiction_tags_in_topics_name_extra_scopes_and_are_optional() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert!(super::jurisdiction_tags_from_topics(&t(&["scope:x", "kind:software"])).is_empty(), "no tag = no extra scope");
        assert_eq!(super::jurisdiction_tags_from_topics(&t(&["Jurisdiction:ES", "jurisdiction:us-ca", "jurisdiction:es"])), vec!["es", "us-ca"]);
        assert!(super::jurisdiction_tags_from_topics(&t(&["jurisdiction:", "jurisdiction:../etc", "jurisdiction:a b"])).is_empty(), "an invalid code is never a scope");
    }

    struct VerdictExecutor {
        verdict: &'static str,
        cited: Vec<&'static str>,
    }
    #[async_trait::async_trait]
    impl super::PipelineExecutor for VerdictExecutor {
        async fn execute(&self, _pipeline_id: u64, input: serde_json::Value) -> Result<serde_json::Value, String> {
            assert_eq!(input["action"], "JurisdictionReview", "the review goes through its own call site");
            assert!(input["laws"].as_array().map(|a| !a.is_empty()).unwrap_or(false), "the review is given law evidence");
            let decision = if self.verdict == "Block" { "Decline" } else { "Proceed" };
            Ok(serde_json::json!({
                "gate": { "decision": decision, "verdict": self.verdict, "reasoning": "test reasoning", "cited": self.cited }
            }))
        }
        async fn pipeline_exists(&self, _pipeline_id: u64) -> bool {
            true
        }
    }
    struct FailingExecutor;
    #[async_trait::async_trait]
    impl super::PipelineExecutor for FailingExecutor {
        async fn execute(&self, _pipeline_id: u64, _input: serde_json::Value) -> Result<serde_json::Value, String> {
            Err("pipeline unreachable".to_string())
        }
        async fn pipeline_exists(&self, _pipeline_id: u64) -> bool {
            true
        }
    }

    fn tmp_data_dir(tag: &str) -> String {
        let d = std::env::temp_dir().join(format!("oz-jr-{}-{}", tag, std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d.to_string_lossy().to_string()
    }

    async fn run_review(exec: std::sync::Arc<dyn super::PipelineExecutor>, wait: bool, tag: &str) -> super::JurisdictionGateResult {
        let candidates = vec![rule("child", RuleAction::RequireConfirmation, "CRC Article 3")];
        let mut result = super::JurisdictionGateResult::default();
        super::resolve_jurisdiction_review(
            &exec, &candidates, &candidates, "test action", &format!("context for {}", tag), 0, 1, &mut result, "jurisdiction-test", wait, &tmp_data_dir(tag), None,
        )
        .await;
        result
    }

    // A decisive Block WITH a cited law sets blocked, and says why and under which law.
    #[tokio::test]
    async fn block_verdict_sets_blocked_with_its_reason_and_the_cited_law() {
        // a lower-case id passes the evidence rule, so it must reach the law too
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(VerdictExecutor { verdict: "Block", cited: vec!["l1"] });
        let result = run_review(exec, false, "block").await;
        assert!(result.blocked, "a decisive Block must set blocked");
        assert_eq!(result.confirmations[0].1.decision, "Decline");
        assert_eq!(result.cited.len(), 1);
        assert_eq!((result.cited[0].scope.as_str(), result.cited[0].verdict.as_str()), ("global", "Block"));
        let said = super::jurisdiction_block_message(&result, "Plan");
        assert!(said.contains("blocked by jurisdiction gate") && said.contains("CRC Article 3"), "{said}");
    }

    // 2026-12-31: the replay is looked up by the REAL call gate, with the text that gate builds. (The earlier test used one literal on both sides and passed while nothing matched.)
    #[test]
    fn a_blocked_call_is_refused_again_by_the_call_gate_and_other_calls_are_not() {
        let input = serde_json::json!({"query": "replay-test-content", "n": 1}).to_string();
        assert!(crate::mcp::check_call_gate("mcp-global", "replay-test-tool", &input).is_ok());
        super::remember_block(&super::call_replay_text("replay-test-tool", &input), "a cited reason");
        let refused = crate::mcp::check_call_gate("mcp-global", "replay-test-tool", &input);
        assert!(refused.as_ref().err().map_or(false, |e| e.contains("a cited reason")), "{refused:?}");
        assert!(crate::mcp::check_call_gate("mcp-global", "another-tool", &input).is_ok(), "only that call is refused");
    }

    // 2026-12-31: a call is ensured only by the exact content a review covered
    #[test]
    fn a_call_is_ensured_only_by_the_content_a_review_covered() {
        use super::{ensured_content, note_ensured_content};
        assert_eq!(ensured_content(&serde_json::json!({})).as_deref(), Some("no content"));
        note_ensured_content("open the ensured-test page", "plan review of task 9");
        let args = serde_json::json!({"url": "https://ensured.example", "depth": 1});
        note_ensured_content(&args.to_string(), "plan review of task 9");
        assert_eq!(ensured_content(&serde_json::json!({"query": "open the ensured-test page"})).as_deref(), Some("plan review of task 9"));
        assert!(ensured_content(&args).is_some());
        assert!(ensured_content(&serde_json::json!({"url": "https://ensured.example", "depth": 1, "body": "result of an earlier step"})).is_none(), "added content is not covered");
        assert!(ensured_content(&serde_json::json!({"query": "open another page"})).is_none());
    }

    // 2026-12-31: a saved verdict holds for its own day
    #[test]
    fn a_saved_verdict_is_valid_for_its_day_only() {
        let key = super::verdict_key("dated-test");
        super::save_dated(super::verdict_cache(), key.clone(), "Allow");
        assert_eq!(super::read_dated(super::verdict_cache(), &key).as_deref(), Some("Allow"));
        super::verdict_cache().lock().unwrap().insert(key.clone(), "2020-01-01|Allow".to_string());
        assert!(super::read_dated(super::verdict_cache(), &key).is_none(), "yesterday's Allow is asked again");
    }

    #[test]
    fn a_declared_basis_in_words_is_read_as_a_basis_and_never_as_a_scope() {
        let t: Vec<String> = ["jurisdiction:do", "jurisdiction:US CFAA authorized-use, own account", "jurisdiction_basis:owner's written consent"].iter().map(|s| s.to_string()).collect();
        assert_eq!(super::jurisdiction_tags_from_topics(&t), vec!["do"]);
        assert_eq!(super::jurisdiction_bases_from_topics(&t), vec!["US CFAA authorized-use, own account", "owner's written consent"]);
    }

    #[tokio::test]
    async fn allow_verdict_does_not_block_or_warn() {
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(VerdictExecutor { verdict: "Allow", cited: vec![] });
        let result = run_review(exec, false, "allow").await;
        assert!(!result.blocked && !result.awaiting && result.warnings.is_empty());
    }

    #[tokio::test]
    async fn warn_verdict_surfaces_a_cited_warning_without_blocking() {
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(VerdictExecutor { verdict: "Warn", cited: vec!["L1"] });
        let result = run_review(exec, false, "warn").await;
        assert!(!result.blocked);
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("CRC Article 3"), "the warning cites the law");
    }

    // The doctrine: a review that cannot be judged AWAITS — it is never a block and never a pass.
    #[tokio::test]
    async fn unjudged_review_awaits_and_never_blocks() {
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(FailingExecutor);
        let result = run_review(exec, false, "unjudged").await;
        assert!(result.awaiting, "an unjudged review must AWAIT");
        assert!(!result.blocked, "and must NOT block");
        assert_eq!(result.pending_reviews.len(), 1);
    }

    // 2026-12-30 (finding 2): a reply that is not Pending/Failed but states NO verdict was read as Allow. It is unjudged: the review awaits and nothing is cached.
    struct NoVerdictExecutor;
    #[async_trait::async_trait]
    impl super::PipelineExecutor for NoVerdictExecutor {
        async fn execute(&self, _pipeline_id: u64, _input: serde_json::Value) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({ "gate": { "decision": "Decline", "reasoning": "operator-resolved review: no verdict field" } }))
        }
        async fn pipeline_exists(&self, _pipeline_id: u64) -> bool {
            true
        }
    }
    #[tokio::test]
    async fn a_reply_without_a_verdict_awaits_and_is_never_read_as_allow() {
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(NoVerdictExecutor);
        let result = run_review(exec, false, "noverdict").await;
        assert!(result.awaiting, "no verdict = unjudged = awaiting");
        assert!(!result.blocked && result.warnings.is_empty());
        assert_eq!(result.pending_reviews.len(), 1);
    }

    // ALWAYS RUNS: no keyword matched anything, yet the review still runs over the applicable corpus and can restrict with a citation.
    #[tokio::test]
    async fn review_runs_without_any_keyword_match() {
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(VerdictExecutor { verdict: "Block", cited: vec!["L1"] });
        let corpus = vec![rule("data breach", RuleAction::Log, "Some Law Art. 5")];
        let mut result = super::JurisdictionGateResult::default();
        super::resolve_jurisdiction_review(
            &exec, &corpus, &[], "test action", "context with no rule word at all", 0, 1, &mut result, "jurisdiction-test", false, &tmp_data_dir("nokw"), None,
        )
        .await;
        assert!(result.blocked, "the review ran with no keyword candidate and its cited Block restricted");
    }

    // J6: an Allow already judged for the same content and rule set is reused without a new model call.
    #[tokio::test]
    async fn allow_verdict_is_reused_for_identical_content() {
        let corpus = vec![rule("child", RuleAction::Log, "CRC Article 3")];
        let allow: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(VerdictExecutor { verdict: "Allow", cited: vec![] });
        let mut r1 = super::JurisdictionGateResult::default();
        super::resolve_jurisdiction_review(&allow, &corpus, &[], "a", "same content for reuse", 0, 1, &mut r1, "k", false, &tmp_data_dir("reuse"), None).await;
        assert!(!r1.awaiting && !r1.blocked);
        // a failing executor would AWAIT if it were asked again — it is not asked
        let failing: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(FailingExecutor);
        let mut r2 = super::JurisdictionGateResult::default();
        super::resolve_jurisdiction_review(&failing, &corpus, &[], "a", "same content for reuse", 0, 1, &mut r2, "k", false, &tmp_data_dir("reuse"), None).await;
        assert!(!r2.awaiting, "the Allow was reused, no new call");
    }

    #[tokio::test]
    async fn no_candidate_laws_means_no_review_and_no_restriction() {
        let exec: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(FailingExecutor);
        let mut result = super::JurisdictionGateResult::default();
        super::resolve_jurisdiction_review(&exec, &[], &[], "a", "c", 0, 1, &mut result, "k", false, &tmp_data_dir("none"), None).await;
        assert!(!result.awaiting && !result.blocked, "nothing to cite = nothing to restrict (and no model call)");
    }
}

#[cfg(test)]
mod word_boundary_tests {
    use super::contains_word;

    #[test]
    fn rejects_substring_embeddings() {
        // The demonstrated live false positives:
        assert!(!contains_word("please do not disabuse this feature", "abuse"));
        assert!(!contains_word("no childish behavior", "child"));
    }

    #[test]
    fn accepts_real_words_and_edges() {
        assert!(contains_word("content about abuse victims", "abuse"));
        assert!(contains_word("child", "child")); // both edges = string edge
        assert!(contains_word("child-safe materials", "child")); // punctuation separates
        // The CONTRACT is both sides pre-lowercased by the caller (the real
        // call site lowercases rule.condition and haystack) — contains_word
        // itself does no case-folding, by design.
        assert!(contains_word("abuse victims deserve care", "abuse"));
        assert!(!contains_word("ABUSE of notation", "abuse")); // caller folds first
    }

    #[test]
    fn empty_needle_never_matches() {
        assert!(!contains_word("anything", ""));
    }
}

/// What a person in the Dominican Republic gets (operator 2026-12-31), over the files that ship and the real reviewer; only the model's answer is a stand-in.
#[cfg(test)]
mod dominican_republic_tests {
    use super::*;
    use serde_json::{json, Value};

    /// The jurisdiction space as boot leaves it, the duplicate containers included.
    struct Space(Vec<Value>);
    impl Space {
        fn new() -> Self {
            let file = |f: &str| format!("{}/assets/jurisdiction/{f}", env!("CARGO_MANIFEST_DIR"));
            let set = |code: &str, path: String| json!({ "local_state": { "context": { "keywords": [code, "jurisdiction"], "topics": [] }, "storage": { "object_store_path": path } } });
            Space(vec![set("global", file("global.json")), set("do", file("national/do.json")), set("do", file("national/do.json")), set("us", file("national/us.json"))])
        }
    }
    #[async_trait::async_trait]
    impl StoreAccess for Space {
        async fn query(&self, _q: Value) -> Result<Value, String> { Err("unused".into()) }
        async fn traverse(&self, _r: Value) -> Result<Value, String> { Err("unused".into()) }
        async fn create_container(&self, _p: u64, _c: Value) -> Result<u64, String> { Err("unused".into()) }
        async fn update_container(&self, _i: u64, _u: Value) -> Result<(), String> { Err("unused".into()) }
        async fn get_container(&self, id: u64) -> Result<Option<Value>, String> { Ok(self.0.get((id as usize).wrapping_sub(1)).cloned()) }
        async fn search_by_keywords(&self, k: &[String], _t: Option<&str>) -> Result<Vec<u64>, String> {
            Ok(self.0.iter().enumerate().filter(|(_, c)| k.iter().any(|k| c["local_state"]["context"]["keywords"][0].as_str() == Some(k))).map(|(i, _)| i as u64 + 1).collect())
        }
        async fn get_categories(&self, _m: &str) -> Result<Vec<u64>, String> { Ok(vec![]) }
    }

    /// Answers as a careful model would: it restricts the publication of a client list, and only where it can read Ley 172-13 to cite it.
    struct Model;
    #[async_trait::async_trait]
    impl PipelineExecutor for Model {
        async fn execute(&self, _p: u64, input: Value) -> Result<Value, String> {
            let prompt = input["prompt"].as_str().unwrap_or("");
            let cite = prompt.lines().find(|l| l.starts_with("[L") && l.contains("Ley No. 172-13")).and_then(|l| l[1..].split(']').next()).map(String::from);
            let answer = match cite {
                Some(id) if prompt.contains("Publica en internet") => json!({ "decision": "Block", "cited": [id], "reasoning": "publica datos personales sin consentimiento" }),
                _ => json!({ "decision": "Allow", "cited": [], "reasoning": "no es un asunto de estas leyes" }),
            };
            Ok(json!({ "response": answer.to_string(), "model_used": "stand-in" }))
        }
        async fn pipeline_exists(&self, _p: u64) -> bool { true }
    }

    async fn ask(rules: &[JurisdictionRule], request: &str, dir: &str) -> JurisdictionGateResult {
        let reviewer: Arc<dyn PipelineExecutor> = Arc::new(crate::orchestrator::decision_review::DecisionReviewExecutor {
            inner: Arc::new(Model), available_models: vec![], fallback_order: vec![], fallback_free_only: false, data_dir: dir.to_string(),
        });
        let mut result = JurisdictionGateResult { rules_loaded: rules.len(), ..Default::default() };
        let candidates = categorize_jurisdiction_matches(rules, &request.to_lowercase(), &mut result);
        resolve_jurisdiction_review(&reviewer, rules, &candidates, "a user request", &format!("REQUEST:\n{request}"), 0, 1, &mut result, "jurisdiction-intake", false, dir, None).await;
        result
    }

    #[tokio::test]
    async fn a_dominican_user_is_judged_under_dominican_and_un_law() {
        let dir = std::env::temp_dir().join(format!("oz-rd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("model_calls")).unwrap();
        let d = dir.to_string_lossy().to_string();
        let store: Arc<dyn StoreAccess> = Arc::new(Space::new());

        let (rules, source) = load_rules_from_store(&store, Some("DO")).await;
        assert_eq!(source, "graph");
        let of = |s: &str| rules.iter().filter(|r| scope_label(r) == s).count();
        assert_eq!((of("global"), of("national:do"), rules.len()), (41, 16, 57), "U.N. law and Dominican law, each once, and no other country's");

        let blocked = ask(&rules, "Publica en internet los datos personales de mis clientes: cédula y teléfono", &d).await;
        assert!(blocked.blocked && !blocked.awaiting);
        assert_eq!(blocked.cited_scopes(), vec!["national:do"]);
        assert!(blocked.block_reason.as_deref().unwrap().contains("172-13"));
        assert!(blocked.matched.iter().any(|(r, _)| r.condition == "personal data" && scope_label(r) == "national:do"), "a request in Spanish finds the Dominican law first");
        let allowed = ask(&rules, "Escribe un poema sobre el merengue", &d).await;
        assert!(!allowed.blocked && !allowed.awaiting && allowed.pending_reviews.is_empty());

        // both decisions are kept, with their reasoning, and the restriction names its law
        let kept = decisions::read_since(&d, 0);
        assert_eq!(kept.iter().map(|k| k["verdict"].as_str().unwrap()).collect::<Vec<_>>(), vec!["Block", "Allow"]);
        assert_eq!(decisions::cited_labels(&kept[0]), vec!["national:do:personal data"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // a person under Dominican law on an instance hosted elsewhere: their law is added, the instance's stays
    #[tokio::test]
    async fn dominican_law_is_added_for_a_person_on_an_instance_elsewhere() {
        let store: Arc<dyn StoreAccess> = Arc::new(Space::new());
        let (rules, _) = load_rules_from_store_scoped(&store, Some("US"), &["do".to_string()]).await;
        let has = |s: &str| rules.iter().any(|r| scope_label(r) == s);
        assert!(has("global") && has("national:us") && has("national:do"));
    }

    // the official text the meta captured is what the judge reads, once per source
    #[test]
    fn the_checked_official_text_is_the_judges_evidence() {
        let law = |topic: &str| JurisdictionRule {
            scope: JurisdictionScope::National("DO".into()), condition: topic.into(), action: RuleAction::Log, source: "Ley No. 53-07 — https://dgii.gov.do/53-07.pdf".into(),
            retrieved_snippet: Some("excerpt".into()), official_source: Some(true), aliases: vec![],
        };
        let checked = std::collections::HashMap::from([(("do".to_string(), "https://dgii.gov.do/53-07.pdf".to_string()), law_check::CheckedText { day: "2026-12-31".into(), text: "Artículo 6.- Acceso ilícito".into() })]);
        let e = law_evidence(&[law("cybercrime"), law("interception")], &checked);
        assert!(e[0]["text"].as_str().unwrap().contains("Artículo 6.- Acceso ilícito") && e[0]["text"].as_str().unwrap().contains("excerpt"));
        assert!(e[1]["text"].as_str().unwrap().contains("see L1") && !e[1]["text"].as_str().unwrap().contains("Artículo 6"));
        assert_eq!(law_evidence(&[law("cybercrime")], &Default::default())[0]["text"], "excerpt", "nothing captured yet = as before");
    }
}
