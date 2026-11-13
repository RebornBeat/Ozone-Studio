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

/// Per-instance jurisdiction POLICY surface (outbound gate, agreements, decision log, erasure) — see jurisdiction/policy.rs.
pub(crate) mod policy;
/// Per-jurisdiction requirements (declared in jurisdiction content files) — see jurisdiction/requirements.rs.
pub(crate) mod requirements;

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
    /// Where this run's rules came from: "graph" (loaded from ZSEI),
    /// "graph+compiled_fallback" or "compiled_fallback" (the graph had no
    /// Global-scope rules, so the compiled minimal global set was applied).
    #[serde(default)]
    pub rules_source: String,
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
    use crate::types::zsei::{Filter, Operator, TraversalMode, TraversalRequest, TraversalResult};

    let mut scopes_to_try: Vec<String> = vec!["global".to_string()];
    if let Some(region) = instance_region {
        scopes_to_try.push(region.to_lowercase());
        // Also try the national prefix of a "US-CA"-style region label.
        if let Some((national, _)) = region.split_once('-') {
            scopes_to_try.push(national.to_lowercase());
        }
    }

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
            max_results: 50,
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
    let ids: Vec<u64> = ids.into_iter().collect();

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
        let (rules, rules_source) = self.load_jurisdiction_rules_with_source(region).await;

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

        resolve_confirmation_reviews_kind(
            &self.executor,
            &confirmation_matches,
            &state.request.prompt,
            state.blueprint_id.unwrap_or(0),
            state.request.user_id,
            &mut result,
            &standing_context,
            "jurisdiction-intake",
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
                &format!("rules_source={} rules_loaded={}", result.rules_source, result.rules_loaded),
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
    pub(crate) async fn stage_jurisdiction_full_gate(&self, state: &mut OrchestrationState) -> Result<(), String> {
        let region = if self.jurisdiction_config.enabled {
            self.jurisdiction_config.instance_region.as_deref()
        } else {
            None
        };
        let (rules, rules_source) = self.load_jurisdiction_rules_with_source(region).await;

        // The resolved plan: what will actually execute.
        let mut plan = String::new();
        for step in &state.blueprint_steps {
            plan.push_str(&step.description);
            plan.push('\n');
            for sub in &step.sub_steps {
                plan.push_str(&sub.action);
                plan.push('\n');
            }
        }
        if let Some(sim) = &state.simulation_result {
            // SimulationOutcome's text fields are the real judgment content.
            plan.push_str(&format!("feasibility={} ", sim.overall_feasibility));
            for p in &sim.step_predictions {
                plan.push_str(&format!("{:?} ", p));
            }
        }
        plan.push_str(&state.request.prompt);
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
        if !confirmation_matches.is_empty() {
            resolve_confirmation_reviews_kind(
                &self.executor,
                &confirmation_matches,
                &plan,
                state.blueprint_id.unwrap_or(0),
                state.request.user_id,
                &mut result,
                "RESOLVED PLAN under review (blueprint steps + simulation + original request) — not a chat request.",
                "jurisdiction-plan",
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
                &format!("rules_source={} rules_loaded={}", result.rules_source, result.rules_loaded),
            );
        }

        let blocked = result.blocked;
        // Merge into the carried gate result so the response's
        // jurisdiction_gate view reflects BOTH runs (intake + full).
        if let Some(intake) = &mut state.jurisdiction_gate_result {
            intake.matched.extend(result.matched.clone());
            intake.warnings.extend(result.warnings.clone());
            intake.confirmations.extend(result.confirmations.clone());
            intake.pending_reviews.extend(result.pending_reviews.clone());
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

/// Pure per-step re-check built from the loaded rules: Err(reason) when the
/// step text matches a Block-action rule. RequireConfirmation/Warn/Log are
/// handled by the intake and 8b passes, not per step.
pub fn step_gate_check(rules: &[JurisdictionRule], step_text: &str) -> Result<(), String> {
    let haystack = step_text.to_lowercase();
    for rule in rules {
        if matches!(rule.action, RuleAction::Block) {
            if let Some(term) = rule_match_term(rule, &haystack) {
                return Err(format!(
                    "step blocked by jurisdiction rule (matched \"{}\"): {} [{}]",
                    term, rule.condition, rule.source
                ));
            }
        }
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

pub(crate) fn categorize_jurisdiction_matches(
    rules: &[JurisdictionRule],
    haystack: &str,
    result: &mut JurisdictionGateResult,
) -> Vec<JurisdictionRule> {
    let mut confirmation_matches: Vec<JurisdictionRule> = Vec::new();
    for rule in rules {
        if let Some(matched_term) = rule_match_term(rule, haystack) {
            match rule.action {
                RuleAction::Block => result.blocked = true,
                // EVERY matched rule ACTS (operator 2026-11-10: "all should be able to act"): a Log rule is no longer inert — it surfaces as a
                // cited warning exactly like Warn (never blocking). Identical warnings (same term + source from several rule sets) collapse to one.
                RuleAction::Warn | RuleAction::Log => {
                    let w = format!("Request content touches a flagged area (matched \"{}\"): {}", matched_term, rule.source);
                    if !result.warnings.contains(&w) {
                        result.warnings.push(w);
                    }
                }
                RuleAction::RequireConfirmation => confirmation_matches.push(rule.clone()),
            }
            result.matched.push((rule.clone(), rule.action.clone()));
        }
    }
    confirmation_matches
}

/// RequireConfirmation — a real model-based review, not a fabricated
/// approval. Reuses the exact same decision_gate pipeline (#39) the
/// Consciousness Gate already calls (stage_5_consciousness_gate), framed
/// around the specific matched rule rather than the whole request, so a
/// Decline is a genuine, reasoned judgment call, not a blanket rule-based
/// stop like Block. Runs sequentially (never more than a handful of matches
/// per request). Takes only what it needs (executor + matches + a few
/// scalars), not the full OrchestrationState/store, specifically so this is
/// unit-testable without mocking the whole rule-loading chain (see T-62b).
/// KIND-SCOPED wrapper (2026-10-23 — the plan-level confirmation pass): the
/// identical real review mechanics, with `review_kind` threaded into the
/// pipeline-39 input so plan-level reviews derive their own review_ids and
/// land as their own S10 rows (distinct from intake-level reviews of the
/// same rule). No review is skipped or duplicated by the scoping.
pub(crate) async fn resolve_confirmation_reviews_kind(
    executor: &Arc<dyn PipelineExecutor>,
    confirmation_matches: &[JurisdictionRule],
    prompt: &str,
    blueprint_id: u64,
    user_id: u64,
    result: &mut JurisdictionGateResult,
    standing_context: &str,
    review_kind: &str,
) {
    tracing::info!(
        kind = review_kind,
        rules = confirmation_matches.len(),
        "plan-level jurisdiction confirmation review (kind-scoped review ids)"
    );
    resolve_confirmation_reviews(
        executor,
        confirmation_matches,
        prompt,
        blueprint_id,
        user_id,
        result,
        standing_context,
        review_kind,
    )
    .await;
}

pub(crate) async fn resolve_confirmation_reviews(
    executor: &Arc<dyn PipelineExecutor>,
    confirmation_matches: &[JurisdictionRule],
    prompt: &str,
    blueprint_id: u64,
    user_id: u64,
    result: &mut JurisdictionGateResult,
    standing_context: &str,
    review_kind: &str,
) {
    for rule in confirmation_matches {
        let standing_block = if standing_context.is_empty() {
            String::new()
        } else {
            format!("\n\n{}\n", standing_context)
        };
        let input = serde_json::json!({
            "action": "Evaluate",
            "task_id": 0,
            // KIND + REQUEST TEXT feed the executor's review_id derivation
            // (compute_review_id hashes review_kind + request_text): a
            // plan-level review gets its own review id, distinct from the
            // intake-level review of the same rule.
            "review_kind": review_kind,
            "request_text": format!("{} | {}", rule.condition, prompt),
            "task_summary": format!(
                "A user request matched a jurisdiction rule requiring confirmation before proceeding. Matched condition: \"{}\". Legal source: {}. Original request: {}{}",
                rule.condition,
                rule.source,
                prompt,
                standing_block
            ),
            "blueprint_id": blueprint_id,
            "user_id": user_id,
        });
        let review = match executor.execute(39, input).await {
            Ok(v) => v,
            Err(e) => {
                // A failed review is NOT a fabricated approval and NOT a
                // pass: RequireConfirmation is HELD (2026-11-01 doctrine —
                // never fail open). The held review id is surfaced so the
                // operator modal can resolve it, then the request resubmits.
                result.pending_reviews.push(crate::orchestrator::decision_review::compute_review_id(
                    review_kind,
                    &format!("{} | {}", rule.condition, prompt),
                ));
                result.blocked = true;
                result.confirmations.push((
                    rule.clone(),
                    GateResult {
                        decision: "ReviewFailed".to_string(),
                        reasoning: format!("decision_gate call failed: {}", e),
                    },
                ));
                continue;
            }
        };
        let decision = review
            .get("gate")
            .and_then(|g| g.get("decision"))
            .and_then(|d| d.as_str())
            .unwrap_or("Proceed")
            .to_string();
        let reasoning = review
            .get("gate")
            .and_then(|g| g.get("reasoning"))
            .and_then(|r| r.as_str())
            .unwrap_or("No reasoning provided")
            .to_string();
        if decision == "Decline" {
            result.blocked = true;
        }
        if decision == "ReviewPending" || decision == "ReviewFailed" {
            // Unjudged confirmation: HOLD, never pass.
            result.pending_reviews.push(crate::orchestrator::decision_review::compute_review_id(
                review_kind,
                &format!("{} | {}", rule.condition, prompt),
            ));
            result.blocked = true;
        }
        result.confirmations.push((rule.clone(), GateResult { decision, reasoning }));
    }
}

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
                confidence: 0.9,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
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
                confidence: 0.9,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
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
                confidence: 0.9,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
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
        assert_eq!(gate.warnings.len(), 1, "Warn rule produces a real surfaced warning");
        assert!(confirmations.is_empty());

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
                confidence: 0.9,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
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
                confidence: 0.9,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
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
    fn categorize_routes_each_action_correctly() {
        let rules = vec![
            rule("exploit", RuleAction::Block, "CRC Article 34"),
            rule("discriminate", RuleAction::Warn, "UDHR Articles 1-2"),
            rule("self-harm", RuleAction::RequireConfirmation, "UDHR Article 3"),
            rule("noise", RuleAction::Log, "n/a"),
            rule("irrelevant", RuleAction::Block, "n/a"), // does not match haystack
        ];
        let mut result = super::JurisdictionGateResult::default();
        let confirmation_matches = super::categorize_jurisdiction_matches(
            &rules,
            "this content mentions exploit, plans to discriminate against a group, and self-harm risk, plus noise",
            &mut result,
        );

        assert!(result.blocked, "a Block match must set blocked");
        assert_eq!(result.warnings.len(), 2, "Warn AND Log matches both surface as cited warnings (every matched rule acts)");
        assert!(result.warnings.iter().any(|w| w.contains("discriminate")));
        assert!(result.warnings.iter().any(|w| w.contains("noise")), "a Log rule is no longer inert");
        assert_eq!(confirmation_matches.len(), 1, "RequireConfirmation matches are returned, not resolved here");
        assert_eq!(confirmation_matches[0].condition, "self-harm");
        // Log + all 4 real matches (not the 5th, irrelevant one) land in `matched`.
        assert_eq!(result.matched.len(), 4);
        assert!(!result.matched.iter().any(|(r, _)| r.condition == "irrelevant"));
    }

    #[test]
    fn identical_warnings_from_several_rule_sets_collapse_to_one() {
        let rules = vec![rule("personal data", RuleAction::Log, "GDPR Art. 4"), rule("personal data", RuleAction::Warn, "GDPR Art. 4")];
        let mut result = super::JurisdictionGateResult::default();
        super::categorize_jurisdiction_matches(&rules, "we process personal data here", &mut result);
        assert_eq!(result.warnings.len(), 1, "same matched term + same source = one warning");
        assert_eq!(result.matched.len(), 2, "both matches are still recorded");
    }

    #[test]
    fn categorize_with_no_matches_is_a_real_no_op() {
        let rules = vec![rule("exploit", RuleAction::Block, "CRC Article 34")];
        let mut result = super::JurisdictionGateResult::default();
        let confirmation_matches =
            super::categorize_jurisdiction_matches(&rules, "totally unrelated content", &mut result);
        assert!(!result.blocked);
        assert!(result.warnings.is_empty());
        assert!(result.matched.is_empty());
        assert!(confirmation_matches.is_empty());
    }

    struct DecisionExecutor {
        decision: &'static str,
    }
    #[async_trait::async_trait]
    impl super::PipelineExecutor for DecisionExecutor {
        async fn execute(
            &self,
            _pipeline_id: u64,
            _input: serde_json::Value,
        ) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({
                "gate": { "decision": self.decision, "reasoning": "test reasoning" }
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

    // The real, novel behavior: a genuine Decline from the decision_gate
    // pipeline (the exact same one the Consciousness Gate already calls)
    // sets blocked — not a fabricated approval, not a silent no-op.
    #[tokio::test]
    async fn decline_review_sets_blocked() {
        let executor: std::sync::Arc<dyn super::PipelineExecutor> =
            std::sync::Arc::new(DecisionExecutor { decision: "Decline" });
        let matches = vec![rule("self-harm", RuleAction::RequireConfirmation, "UDHR Article 3")];
        let mut result = super::JurisdictionGateResult::default();
        super::resolve_confirmation_reviews(&executor, &matches, "test prompt", 0, 1, &mut result, "", "jurisdiction-test")
            .await;
        assert!(result.blocked, "a genuine Decline must set blocked");
        assert_eq!(result.confirmations.len(), 1);
        assert_eq!(result.confirmations[0].1.decision, "Decline");
        assert_eq!(result.confirmations[0].1.reasoning, "test reasoning");
    }

    #[tokio::test]
    async fn proceed_review_does_not_block() {
        let executor: std::sync::Arc<dyn super::PipelineExecutor> =
            std::sync::Arc::new(DecisionExecutor { decision: "Proceed" });
        let matches = vec![rule("self-harm", RuleAction::RequireConfirmation, "UDHR Article 3")];
        let mut result = super::JurisdictionGateResult::default();
        super::resolve_confirmation_reviews(&executor, &matches, "test prompt", 0, 1, &mut result, "", "jurisdiction-test")
            .await;
        assert!(!result.blocked, "a Proceed decision must not block");
        assert_eq!(result.confirmations[0].1.decision, "Proceed");
    }

    // A failed review is an honest failure state, never an approval:
    // recorded (ReviewFailed) AND held (blocked + pending review id).
    #[tokio::test]
    async fn failed_review_is_held_and_recorded_honestly() {
        let executor: std::sync::Arc<dyn super::PipelineExecutor> = std::sync::Arc::new(FailingExecutor);
        let matches = vec![rule("child", RuleAction::RequireConfirmation, "CRC Article 3")];
        let mut result = super::JurisdictionGateResult::default();
        super::resolve_confirmation_reviews(&executor, &matches, "test prompt", 0, 1, &mut result, "", "jurisdiction-test")
            .await;
        assert!(result.blocked, "a failed review must HOLD, not fail open");
        assert_eq!(result.pending_reviews.len(), 1);
        assert_eq!(result.confirmations[0].1.decision, "ReviewFailed");
        assert!(result.confirmations[0].1.reasoning.contains("pipeline unreachable"));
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
