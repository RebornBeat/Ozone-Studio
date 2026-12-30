//! //! Modality-graph creation and maintenance — root modality aggregation,
//! file-graph classification, initial graph creation (structural → semantic →
//! cross-modal until stable), and the modality-name pipeline mapping.

use super::*;

// the ONE file reader (text as whole text; every other modality as the typed input its pipeline takes) — shared with graph_on_link.rs
#[path = "file_reader.rs"]
pub(crate) mod file_reader;

/// Modalities with a real `LinkToModality` action handler today — including
/// fabricated stubs and one-sided local-only implementations, since those
/// still deserialize and execute without error, just without doing real
/// cross-container work. PASS 3's cross-modal reference pass skips
/// dispatching to any modality NOT on this list: the action variant doesn't
/// exist in that modality's enum, so the call is guaranteed to fail
/// deserialization and be silently swallowed by `if let Ok(result) = ...`
/// downstream — a wasted subprocess spawn with zero possible benefit, on
/// every single pass. Update this list as more modalities gain a real
/// handler; see docs/SEMANTIC_GRAPH_REALITY_GUIDE.md for the full per-modality
/// cross-modal-link taxonomy (verified 2026-10-12).
/// The `LinkToModality` payload the EXECUTING pipeline (`src_mod`) accepts (2026-12-01, found in the currency review). The host used to send ONE
/// shape — `{source_graph_id, target_graph_id, target_modality, relationship: "ReferencesModality" | "ReferencedBy" | "RelatesTo"}` — to every
/// pipeline: (a) the typed `CrossModalityRelation` enums of text / image / audio / video / math / chemistry / dna / eeg have no such variants, so
/// the action failed to deserialize and the link was never made; (b) 3D / CAD / kinematics take a completely different action (`graph_id`,
/// `target_modality`, `target_graph_id`, a DOMAIN-typed `link_type`). Now: the typed-enum pipelines get `{"Custom": <name>}` (every one of those
/// enums has `Custom(String)`; the Value-typed shared-handler pipelines accept it too); 3D / CAD / kinematics get their own typed link, chosen by
/// the target modality, and when no typed link exists for that pair NO link is made (a link is never invented). `None` = skip the pair.
pub(crate) fn link_action_for(src_mod: &str, src_gid: u64, tgt_mod: &str, tgt_gid: u64, generic: &str) -> Option<serde_json::Value> {
    let typed = |link_type: &str| {
        Some(serde_json::json!({ "action": { "type": "LinkToModality", "graph_id": src_gid, "target_modality": tgt_mod, "target_graph_id": tgt_gid, "link_type": link_type } }))
    };
    let control = |m: &str| m == "control_systems" || m == "control";
    match src_mod {
        "3d" => match tgt_mod {
            "text" => typed("DescribedByText"),
            "code" => typed("ImplementedInCode"),
            "image" => typed("VisualizedAsImage"),
            "parametric_cad" => typed("ParametricGeneratesMesh"),
            "kinematics" => typed("KinematicChainOf"),
            m if control(m) => typed("ControlledBy"),
            "radar" => typed("FusedFromRadar"),
            "sonar" => typed("FusedFromSonar"),
            "thermal" => typed("ThermalSurface"),
            "haptic" => typed("HapticContact"),
            "geospatial" => typed("GeoReferenced"),
            "depth" => typed("DepthFused"),
            _ => None,
        },
        "parametric_cad" => match tgt_mod {
            "3d" => typed("GeneratesMeshIn3D"),
            "kinematics" => typed("ProvidesJointGeometry"),
            m if control(m) => typed("ProvidesActuatorSpec"),
            "chemistry" => typed("MaterialFrom106"),
            "hyperspectral" => typed("MaterialIdentifiedBy126"),
            _ => None,
        },
        "kinematics" => match tgt_mod {
            "3d" => typed("MapsToArmatureIn3D"),
            "parametric_cad" => typed("JointGeometryFromCAD"),
            m if control(m) => typed("FeedsControlSystem"),
            "bci" => typed("MotorImageryFromBCI"),
            "imu" => typed("JointAngleFromIMU"),
            "biology" => typed("BiomechanicalContext"),
            _ => None,
        },
        _ => Some(serde_json::json!({ "action": { "type": "LinkToModality", "source_graph_id": src_gid, "target_graph_id": tgt_gid, "target_modality": tgt_mod, "relationship": { "Custom": generic } } })),
    }
}

pub(crate) const MODALITIES_WITH_LINK_HANDLER: &[&str] = &[
    "text", "image", "audio", "video", "chemistry", "dna", "eeg", "math", "3d",
    "parametric_cad", "kinematics",
    // 2026-11-02 edit fork 10: shared/link_handler.rs `LinkToModality` added to these 15.
    // (uidocument is a lib crate with no main.rs — intentionally absent.)
    "biology", "proteomics", "depth", "electromagnetic", "geospatial", "thermal",
    "imu", "radar", "sonar", "hyperspectral", "haptic", "sound", "bci", "network",
    "control",
];

/// How a modality handles a span of PROMPT TEXT in stage 4b (see the note at the call site).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PromptSpanHandling {
    /// text (100) / code (101) take prose through `Analyze`; math (105) through `AnalyzeContent` (its `ParseExpression`, plus a proof reading of a text with more than one line, since 2026-12-26).
    AnalyzeText,
    /// every other modality: the span is a reference, nothing to analyse from prose.
    ReferenceOnly,
}
pub(crate) fn prompt_span_handling(pipeline_id: u64) -> PromptSpanHandling {
    if matches!(pipeline_id, 100 | 101 | 105) { PromptSpanHandling::AnalyzeText } else { PromptSpanHandling::ReferenceOnly }
}

impl PromptOrchestrator {

    /// Aggregate modality detections from all processed chunk graphs into the root modality list.
    /// Verifies each modality has a registered pipeline handler.
    pub(crate) async fn aggregate_root_modalities(&self, state: &mut OrchestrationState) {
        let mut modality_evidence: HashMap<String, Vec<ModalityEvidence>> = HashMap::new();

        for chunk in &state.processed_chunks {
            for detection in &chunk.detected_modalities {
                // true_text / unknown are never emitted anymore — the text
                // pipeline guarantees it (prose is covered by sentence
                // extraction; only non-prose spans are reported).
                modality_evidence
                    .entry(detection.modality.clone())
                    .or_default()
                    .push(ModalityEvidence {
                        chunk_index: chunk.index,
                        span_start: detection.span_start,
                        span_end: detection.span_end,
                        intent_reference: detection.intent_reference.clone(),
                    });
            }
        }

        // Also include modalities from file graphs
        for classified in &state.classified_file_graphs {
            modality_evidence
                .entry(classified.modality.clone())
                .or_default()
                .push(ModalityEvidence {
                    chunk_index: u32::MAX, // sentinel: from file, not chunk
                    span_start: 0,
                    span_end: 0,
                    intent_reference: format!("file:{}", classified.file_path),
                });
        }

        // Always include text
        if !modality_evidence.contains_key("text") {
            modality_evidence.insert("text".to_string(), vec![]);
        }

        let mut verified = Vec::new();
        let mut unhandled = Vec::new();

        for (modality, evidence) in modality_evidence {
            let pipeline_id = self.modality_name_to_pipeline_id(&modality);
            if pipeline_id > 0 {
                verified.push(VerifiedModality {
                    modality,
                    pipeline_id,
                    evidence,
                });
            } else {
                unhandled.push(UnhandledModality { modality, evidence });
            }
        }

        state.root_modality_list = RootModalityList {
            verified_modalities: verified,
            unhandled_modalities: unhandled,
            total_chunk_count: state.processed_chunks.len() as u32,
        };
    }

    /// Phase 2: Create all initial modality graphs before AMT building.
    /// Three passes: structural (parallel) → semantic enrichment (text-first) →
    /// cross-modal reference (iterative 5x stable).
    pub(crate) async fn create_initial_modality_graphs(
        &self,
        state: &mut OrchestrationState,
    ) -> Result<(), String> {
        // PASS 1: Structural creation
        let verified = state.root_modality_list.verified_modalities.clone();
        tracing::info!(stage = "4b", "[4b.0] create_initial_modality_graphs enter: {} verified modalities: {:?}", verified.len(), verified.iter().map(|v| (v.modality.clone(), v.pipeline_id)).collect::<Vec<_>>());

        for vm in &verified {
            tracing::info!(stage = "4b", "[4b.1] modality '{}' (pipeline {}): building graph input", vm.modality, vm.pipeline_id);
            let modality = vm.modality.clone();
            let pipeline_id = vm.pipeline_id;
            let project_id = state.request.project_id.unwrap_or(0);

            let modality_text: String = state
                .processed_chunks
                .iter()
                .flat_map(|chunk| {
                    chunk
                        .detected_modalities
                        .iter()
                        .filter(|d| d.modality == modality)
                        .map(|d| {
                            let end = d.span_end.min(chunk.cleaned_text.len());
                            chunk.cleaned_text[d.span_start.min(end)..end].to_string()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
                .join("\n");

            // PER-MODALITY HANDLING of a prompt span (operator 2026-11-23: "we analyze the modality, so it uses per-modality handling here"; defect found live on walk B4 — a prompt that
            // named a CAD file paused the whole walk with `modality 'parametric_cad' Analyze failed: missing field type`). A pipeline's `Analyze` takes TYPED DATA (`data: XSource`,
            // `image_data`, `audio_data`, `eeg_data` …); only text (100) and code (101) take prose, and math (105) has its own ParseExpression branch below. For every other modality the
            // span is a REFERENCE (a path, a name, a mention) with nothing to analyse: calling a generic text Analyze on it can only fail, and inventing an analysis is forbidden. So the
            // reference stays PROSE: the span is already part of the TEXT graph built from the prompt and is noted in the walk log. The modality's graph is EXPANDED later by its tool/MCP (docs/MODALITY_EXPANSION_GUIDE.md §1: tools expand the graph, modalities define it; a tool output with a `graph` block becomes containers through src/mcp_graph.rs and links back through References/RelatedTo and the post-walk link pass), on a real file or data (attached files take the typed file route
            // in STEP 0 / graph_on_link; a path found in prose is NEVER auto-read — it came from untrusted text). This is not a skip of a failure: there is nothing to graph yet.
            if prompt_span_handling(pipeline_id) == PromptSpanHandling::ReferenceOnly {
                tracing::info!(stage = "4b", "[4b.1] modality '{}' (pipeline {}): prompt span is a reference only (the pipeline's Analyze takes typed data) — recorded, no generic Analyze", modality, pipeline_id);
                state.thinking_log.push(ThinkingEntry {
                    stage: "4b.modality_reference".to_string(),
                    raw_response: format!("modality '{}' is referenced in the prompt (span: {:?}); its pipeline analyses typed data, so no graph is built from prose — a tool or an attached file does the real work", modality, modality_text.chars().take(200).collect::<String>()),
                    tokens_used: None,
                    model_used: None,
                    eval_tokens_per_sec: None,
                    prompt_eval_tokens_per_sec: None,
                    load_time_ms: None,
                });
                continue;
            }

            // Math (105) has no "Analyze" action at all (real MathAction
            // vocabulary is ParseExpression/AnalyzeProof/etc, confirmed
            // live 2026-09-21 — see process_modality's own math branch
            // below, and the identical fix in mod.rs's STEP 0 attached-file
            // loop) and its CreateGraph needs a field literally named
            // `analysis` (typed MathAnalysisResult), not `analysis_result`
            // copied from a generic text/code-shaped Analyze response. This
            // path (stage 4b, prompt-driven modality graphs) mirrors that
            // same fix rather than reusing process_modality directly, since
            // it operates over aggregated modality text, not a single file.
            let graph_input = if pipeline_id == 105 {
                // 2026-12-26 (master prompt 0.14, W1.3e): the math content is read BOTH ways the pipeline can read it (`AnalyzeContent`): as one expression, and —
                // when it holds more than one line — as a proof, with its steps, assumptions, variables and scopes. This path sent it as ONE `ParseExpression`
                // and built every graph with `proof_analysis: null`, so a proof's steps never reached a math graph from the host.
                let parse_action = serde_json::json!({
                    "action": {
                        "type": "AnalyzeContent",
                        "content": if modality == "text" {
                            state.cleaned_prompt.clone()
                        } else {
                            modality_text.clone()
                        },
                        "format": "LaTeX"
                    }
                });
                let parse_out = {
                    tracing::info!(stage = "4b", "[4b.math] AnalyzeContent execute start");
                    let r = self.executor.execute(pipeline_id, parse_action).await;
                    tracing::info!(stage = "4b", "[4b.math] AnalyzeContent execute done");
                    // NO SKIP (operator 2026-11-11): a failed analysis is a failure — the walk pauses and retries, it never builds a graph from an empty one
                    r.map_err(|e| format!("modality '{modality}' AnalyzeContent failed: {e}"))?
                };
                let parse_result = parse_out.get("result").cloned();
                // 2026-11-27: no `confidence` (MathAnalysisResult no longer declares it)
                serde_json::json!({
                    "action": {
                        "type": "CreateGraph",
                        // the pipeline's own `analysis` (both readings). An output without one (an older pipeline binary) is graphed from its one parse result, as before
                        "analysis": parse_out.get("analysis").cloned().unwrap_or_else(|| serde_json::json!({
                            "analysis_type": "Expression",
                            "parse_result": parse_result,
                            "proof_analysis": null
                        })),
                        "project_id": project_id,
                        // INTENTIONALLY false (2026-11-01): stage-4b graphs are built from
                        // aggregated prompt-span text of THIS request; their edges come from
                        // PASS 3 (cross-modal) and the post-walk [13.link] pass. Attached-file
                        // graphs (STEP 0 in mod.rs) pass true because each is a durable
                        // per-file container that should link at creation.
                        "link_to_existing": false
                    }
                })
            } else {
                let analyze_input = serde_json::json!({
                    "action": {
                        "type": "Analyze",
                        "text": if modality == "text" {
                            state.cleaned_prompt.clone()
                        } else {
                            modality_text.clone()
                        },
                        "depth": "Standard",
                        "extract_entities": true,
                        "extract_topics": true,
                        "extract_structure": false
                    }
                });

                tracing::info!(stage = "4b", "[4b.2] modality Analyze execute start (pipeline {})", pipeline_id);
                let analysis = {
                    let r = self.executor.execute(pipeline_id, analyze_input).await;
                    tracing::info!(stage = "4b", "[4b.2] modality Analyze execute done");
                    // NO SKIP: a failed Analyze pauses and retries; it never feeds an empty analysis to CreateGraph
                    r.map_err(|e| format!("modality '{modality}' Analyze failed: {e}"))?
                };

                serde_json::json!({
                    "action": {
                        "type": "CreateGraph",
                        "analysis_result": analysis.get("analysis").cloned().unwrap_or_default(),
                        // 2026-12-18 (master prompt 0.13 A): the chunks this same `Analyze` returned go with its analysis, so the prompt's graph holds its sentences, grammar tree,
                        // paragraphs and coreference chains (the same pass-through the file reader and the chat store use)
                        "chunks": file_reader::text_chunks_of(&analysis),
                        "project_id": project_id,
                        // INTENTIONALLY false (2026-11-01): stage-4b graphs are built from
                        // aggregated prompt-span text of THIS request; their edges come from
                        // PASS 3 (cross-modal) and the post-walk [13.link] pass. Attached-file
                        // graphs (STEP 0 in mod.rs) pass true because each is a durable
                        // per-file container that should link at creation.
                        "link_to_existing": false
                    }
                })
            };

            // NO SKIP, NO MINTED IDS (operator 2026-11-11: "we don't record failures and move on — all failures are to be fixed … or paused and
            // retried"): a CreateGraph that errors, or returns no real graph id, is a FAILURE. It is returned here, so the walk PAUSES and the resume
            // retries this stage until the graph exists; nothing proceeds on a made-up id or without the graph.
            let graph_result = self
                .executor
                .execute(pipeline_id, graph_input)
                .await
                .map_err(|e| format!("modality '{modality}' CreateGraph failed (pipeline {pipeline_id}): {e}"))?;
            tracing::info!(stage = "4b", "[4b.3] CreateGraph execute done (pipeline {})", pipeline_id);

            // top-level-vs-nested graph_id split: math's CreateGraph result nests graph_id under "result" (MathResult is #[serde(untagged)]),
            // unlike code/text's CodeModalityOutput-style shape which puts it at the top level.
            let found_id = if pipeline_id == 105 {
                graph_result.get("result").and_then(|r| r.get("graph_id")).and_then(|g| g.as_u64())
            } else {
                graph_result.get("graph_id").and_then(|g| g.as_u64())
            };
            let Some(graph_id) = found_id else {
                let reason = graph_result.get("error").and_then(|e| e.as_str()).unwrap_or("the pipeline returned no graph_id").to_string();
                return Err(format!("modality '{modality}' CreateGraph returned no graph id ({reason}) — the walk pauses and retries; no id is minted"));
            };

            state.modality_graphs.insert(modality.clone(), graph_id);
            // E6 (2026-12-15, EDITED, not compiled): the new graph's nodes and edges go out as node events (host-side, every modality), off the walk's path
            {
                let (dd, m, pid, tr) = (self.data_dir.clone(), modality.clone(), state.request.project_id, crate::trace::current_trace());
                tokio::spawn(async move {
                    let run = super::graph_fanout::emit_graph_construction(&dd, &m, graph_id, pid);
                    let res = match tr { Some(c) => crate::trace::with_trace(c, run).await, None => run.await };
                    if let Err(e) = res { tracing::debug!(modality = %m, graph_id, "graph construction events not sent: {e}"); }
                });
            }
            state.graph_states.insert(
                graph_id,
                SessionGraphState {
                    graph_id,
                    modality: modality.clone(),
                    pipeline_id,
                    state: ModalityGraphState::Created,
                    cross_modal_edge_count: 0,
                    consecutive_stable_passes: 0,
                },
            );
        }

        tracing::info!(stage = "4b", "[4b.4] PASS 1 complete — entering PASS 2 semantic enrichment");
        // PASS 2: Semantic enrichment (text-first)
        if let Some(&text_graph_id) = state.modality_graphs.get("text") {
            let text_pipeline_id = self.modality_name_to_pipeline_id("text");
            let hook_input = serde_json::json!({
                "action": {
                    "type": "TriggerSemanticHook",
                    "graph_id": text_graph_id,
                    // 2026-12-30 (R2): both keys, one value. The action's field is `hook_type` in 9 pipelines (text, code, image, audio, video, math, chemistry, dna, EEG) and `hook` in
                    // the other 18; a pipeline reads its action with a plain serde parse (no alias), so a payload with one key failed in the crates that read the other ("missing
                    // field"). A serde struct ignores the key it does not name (no pipeline denies unknown fields).
                    "hook_type": "OnInferRelationships",
                    "hook": "OnInferRelationships"
                }
            });
            // 2026-11-27: the hook's result was IGNORED and the graph marked SemanticEnriched regardless (most hooks did nothing). Now only a
            // hook that reports success (top-level or result.success) advances the state; otherwise the reason is logged and the state stays.
            let hook_out = self.executor.execute(text_pipeline_id, hook_input).await;
            let ok = hook_out.as_ref().map(|v| v.get("success").and_then(|x| x.as_bool()).unwrap_or(false)
                && v.get("result").and_then(|r| r.get("success")).and_then(|x| x.as_bool()).unwrap_or(true)).unwrap_or(false);
            if ok {
                if let Some(gs) = state.graph_states.get_mut(&text_graph_id) { gs.state = ModalityGraphState::SemanticEnriched; }
            } else {
                tracing::warn!(stage = "4b", graph_id = *&text_graph_id, "semantic hook did not enrich this graph (state not advanced): {:?}", hook_out.as_ref().map(|v| v.get("result").and_then(|r| r.get("errors")).cloned().or_else(|| v.get("error").cloned())).unwrap_or_else(|e| Some(serde_json::json!(e.to_string()))));
            }
        }

        let other_graphs: Vec<(String, u64)> = state
            .modality_graphs
            .iter()
            .filter(|(k, _)| *k != "text")
            .map(|(k, v)| (k.clone(), *v))
            .collect();

        for (modality, graph_id) in &other_graphs {
            let pipeline_id = self.modality_name_to_pipeline_id(modality);
            let hook_input = serde_json::json!({
                "action": {
                    "type": "TriggerSemanticHook",
                    "graph_id": graph_id,
                    // 2026-12-30 (R2): both keys, as in the text hook above.
                    "hook_type": "OnInferRelationships",
                    "hook": "OnInferRelationships"
                }
            });
            // 2026-11-27: the hook's result was IGNORED and the graph marked SemanticEnriched regardless (most hooks did nothing). Now only a
            // hook that reports success (top-level or result.success) advances the state; otherwise the reason is logged and the state stays.
            let hook_out = self.executor.execute(pipeline_id, hook_input).await;
            let ok = hook_out.as_ref().map(|v| v.get("success").and_then(|x| x.as_bool()).unwrap_or(false)
                && v.get("result").and_then(|r| r.get("success")).and_then(|x| x.as_bool()).unwrap_or(true)).unwrap_or(false);
            if ok {
                if let Some(gs) = state.graph_states.get_mut(graph_id) { gs.state = ModalityGraphState::SemanticEnriched; }
            } else {
                tracing::warn!(stage = "4b", graph_id = *graph_id, "semantic hook did not enrich this graph (state not advanced): {:?}", hook_out.as_ref().map(|v| v.get("result").and_then(|r| r.get("errors")).cloned().or_else(|| v.get("error").cloned())).unwrap_or_else(|e| Some(serde_json::json!(e.to_string()))));
            }
        }

        tracing::info!(stage = "4b", "[4b.5] PASS 2 complete — entering PASS 3 cross-modal references");
        // PASS 3: Cross-modal references
        self.build_cross_modal_references_until_stable(state)
            .await?;

        state.initial_graphs_created = true;

        // Register in task store
        if let Some(task_id) = state.task_id {
            let register_input = serde_json::json!({
                "action": "RegisterGraphs",
                "task_id": task_id,
                "modality_graph_ids": state.modality_graphs,
            });
            let _ = self.executor.execute(5, register_input).await;
        }

        tracing::info!(stage = "4b", "[4b.6] create_initial_modality_graphs complete");
        Ok(())
    }

    /// Iterative cross-modal reference building with 5x consecutive stable termination.
    async fn build_cross_modal_references_until_stable(
        &self,
        state: &mut OrchestrationState,
    ) -> Result<(), String> {
        let mut stable_count = 0u32;
        let mut pass = 0u32;

        loop {
            pass += 1;
            let new_edges = self.run_cross_modal_reference_pass(state, pass).await;

            if new_edges == 0 {
                stable_count += 1;
                if stable_count >= 5 {
                    break;
                }
            } else {
                stable_count = 0;
            }

            if pass > 30 {
                break;
            } // safety ceiling
        }

        // Mark all graphs CrossLinked → Stable
        for gs in state.graph_states.values_mut() {
            gs.state = ModalityGraphState::Stable;
            gs.consecutive_stable_passes = 5;
        }

        Ok(())
    }

    /// Cross-modal steps A and B for two graphs. EVERY pair reaches the judge, with the nominators' evidence and both graphs' own nodes (cross_modal_nominate.rs). The verdict is kept with a fingerprint of what the judge saw:
    /// the same material is not asked twice, and a NO is asked again as soon as it grows (text links are made first, so later pairs see them). A NO is written to the review store.
    async fn cross_modal_pair_confirmed(&self, state: &mut OrchestrationState, a_mod: &str, a_gid: u64, b_mod: &str, b_gid: u64) -> bool {
        use super::cross_modal_nominate::{gather, questions, record_no};
        let ((a_mod, a_gid), (b_mod, b_gid)) = if a_gid <= b_gid { ((a_mod, a_gid), (b_mod, b_gid)) } else { ((b_mod, b_gid), (a_mod, a_gid)) };
        let data_dir = std::path::PathBuf::from(&self.data_dir);
        let Some(found) = gather(&*self.store, &data_dir, a_mod, a_gid, b_mod, b_gid).await else {
            tracing::warn!(a_gid, b_gid, "cross-modal pair not judged: a graph container could not be read");
            return false;
        };
        if let Some(&(seen, verdict)) = state.cross_modal_judged.get(&(a_gid, b_gid)) {
            if seen == found.fingerprint || verdict {
                return verdict;
            }
        }
        let asked_in = questions(&found, state.model_context_limit as usize);
        let (mut yes, mut prompt) = (false, String::new());
        for q in asked_in {
            prompt = q.clone();
            yes = self.confirm_yes_no_orch(state, q, crate::shared_contracts::k_validation::configured_strength()).await;
            if yes {
                break;
            }
        }
        state.cross_modal_judged.insert((a_gid, b_gid), (found.fingerprint, yes));
        tracing::info!(a_gid, b_gid, a_mod, b_mod, nominators = ?found.nominators, confirmed = yes, "cross-modal pair judged");
        if !yes {
            record_no(&data_dir, a_mod, a_gid, b_mod, b_gid, &prompt);
        }
        yes
    }

    /// Step C for a pair the judge confirmed: each side's typed link where its modality has a handler, then the edge on both containers, then the pair is queued for node-to-node linking. True when a link was made.
    /// The pair is marked done for this walk only once the edge is stored.
    async fn store_confirmed_link(&self, state: &mut OrchestrationState, key: (u64, u64, u8), mods: (String, String), actions: Vec<(u64, serde_json::Value)>) -> bool {
        let mut made = false;
        for (pipeline, input) in actions {
            match self.executor.execute(pipeline, input).await {
                Ok(result) => made |= result.get("link_result").is_some(),
                Err(e) => tracing::warn!(pipeline, error = %e, "cross-modal link: the pipeline call failed"),
            }
        }
        match super::cross_modal_nominate::ensure_link(&*self.store, key.0, key.1, "ZeroShot", None).await {
            Ok(added) => {
                state.cross_modal_linked.insert(key);
                // 2026-12-30 (C4 steps 1 and 2): the typed question, before the pair is queued for node links so that they can carry the kind (`mods` are the modalities of `key.0` and `key.1`)
                self.typed_link_step(state, key.0, &mods.0, key.1, &mods.1).await;
                super::cross_modal_nodes::request_pair(std::path::Path::new(&self.data_dir), key.0, key.1);
                made || added
            }
            Err(e) => {
                tracing::warn!(a = key.0, b = key.1, error = %e, "cross-modal link confirmed but not stored; retried on the next pass");
                made
            }
        }
    }

    /// 2026-12-30 (C4 steps 1 and 2, docs/FIX_PLAN_AND_CODE_MODIFICATIONS_2026-12-30.md section 4): the typed question for a pair whose generic link is stored. Graph A is the lower id,
    /// as in `cross_modal_pair_confirmed`. The nominators that fired name the kind (or none), the judge is asked at the configured strength with the pair's own evidence, and a YES writes
    /// the kind on both containers beside the generic edge; a NO leaves the generic link as it is and is kept for review (site `cross_modal:kind`). A pair whose container already holds
    /// the typed relation is not asked again.
    async fn typed_link_step(&self, state: &mut OrchestrationState, a_id: u64, a_mod: &str, b_id: u64, b_mod: &str) {
        use super::cross_modal_nominate::{ensure_link, gather, record_kind_no, typed_link_exists, typed_plan};
        let data_dir = std::path::PathBuf::from(&self.data_dir);
        let Some(found) = gather(&*self.store, &data_dir, a_mod, a_id, b_mod, b_id).await else { return };
        let Some((kind, qs)) = typed_plan(&found, a_mod, b_mod, state.model_context_limit as usize) else { return };
        if typed_link_exists(&*self.store, a_id, b_id, kind).await {
            return;
        }
        let (mut confirmed, mut shown) = (false, String::new());
        for q in qs {
            confirmed = self.confirm_yes_no_orch(state, q.clone(), crate::shared_contracts::k_validation::configured_strength()).await;
            shown = q;
            if confirmed {
                break;
            }
        }
        if confirmed {
            match ensure_link(&*self.store, a_id, b_id, "ZeroShot", Some(kind)).await {
                Ok(_) => tracing::info!(a_id, b_id, kind, "cross-modal link: the typed kind was confirmed and stored"),
                Err(e) => tracing::warn!(a_id, b_id, kind, error = %e, "cross-modal typed link confirmed but not stored; the generic link stands"),
            }
        } else {
            record_kind_no(&data_dir, a_mod, a_id, kind, b_mod, b_id, &shown);
        }
    }

    /// Every graph this walk built, with its modality: the prompt's modality graphs AND one per attached file. `modality_graphs` alone holds one id per modality,
    /// so a walk with three images would pair only one of them.
    fn walk_graphs(&self, state: &OrchestrationState) -> Vec<(String, u64)> {
        let mut out: Vec<(String, u64)> = state.modality_graphs.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let rows = super::graph_on_link::ledger_rows(None);
        for (path, id) in &state.file_graphs {
            if out.iter().any(|(_, g)| g == id) {
                continue;
            }
            let modality = state
                .classified_file_graphs
                .iter()
                .find(|c| c.graph_id == *id)
                .map(|c| c.modality.clone())
                .or_else(|| rows.iter().find(|r| r["graph_id"].as_u64() == Some(*id)).and_then(|r| r["modality"].as_str().map(String::from)))
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| format!("file {path}"));
            out.push((modality, *id));
        }
        out.sort_by(|a, b| (a.0 != "text", a.1).cmp(&(b.0 != "text", b.1)));
        out
    }

    /// Single cross-modal reference pass over every pair of the walk's graphs, same modality included. Pairs with a text graph come first, so what text
    /// establishes is in front of the judge for the rest. Returns count of new edges.
    async fn run_cross_modal_reference_pass(
        &self,
        state: &mut OrchestrationState,
        _pass_number: u32,
    ) -> usize {
        let mut new_edges = 0usize;
        let all_graphs = self.walk_graphs(state);
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for i in 0..all_graphs.len() {
            for j in (i + 1)..all_graphs.len() {
                pairs.push((i, j));
            }
        }
        pairs.sort_by_key(|&(i, j)| all_graphs[i].0 != "text" && all_graphs[j].0 != "text");
        for (i, j) in pairs {
            let ((a_mod, a_gid), (b_mod, b_gid)) = (all_graphs[i].clone(), all_graphs[j].clone());
            let key = (a_gid.min(b_gid), a_gid.max(b_gid), 0u8);
            if state.cross_modal_linked.contains(&key) {
                continue;
            }
            if !self.cross_modal_pair_confirmed(state, &a_mod, a_gid, &b_mod, b_gid).await {
                continue;
            }
            let mut actions = Vec::new();
            for (src, src_gid, tgt, tgt_gid) in [(&a_mod, a_gid, &b_mod, b_gid), (&b_mod, b_gid, &a_mod, a_gid)] {
                if src != "text" && !MODALITIES_WITH_LINK_HANDLER.contains(&src.as_str()) {
                    continue;
                }
                let generic = if src == "text" { "ReferencesModality" } else if tgt == "text" { "ReferencedBy" } else { "RelatesTo" };
                if let Some(input) = link_action_for(src, src_gid, tgt, tgt_gid, generic) {
                    actions.push((self.modality_name_to_pipeline_id(src), input));
                }
            }
            let mods = if a_gid <= b_gid { (a_mod.clone(), b_mod.clone()) } else { (b_mod.clone(), a_mod.clone()) };
            if self.store_confirmed_link(state, key, mods, actions).await {
                new_edges += 1;
                for id in [a_gid, b_gid] {
                    if let Some(gs) = state.graph_states.get_mut(&id) {
                        gs.cross_modal_edge_count += 1;
                    }
                }
            }
        }
        new_edges
    }

    /// Classify file graphs as primary / supplementary / raw_data.
    ///
    /// CRITICAL: This is called AFTER file graphs AND the text graph already exist.
    /// It operates on GRAPH METADATA only — never on raw file content.
    /// This eliminates the chunk-size assumption entirely.
    pub(crate) async fn classify_file_graphs_post_creation(
        &self,
        state: &mut OrchestrationState,
    ) -> Result<(), String> {
        if state.file_graphs.is_empty() {
            return Ok(());
        }

        // 1. Extract text graph intent summary from metadata (keywords + topics, never raw text)
        let text_intent_summary = format!(
            "Prompt keywords: [{}]. Topics: [{}]. AMT intent: {}",
            state
                .keywords
                .iter()
                .cloned() // ALL keywords (no-cap doctrine, audit #17)
                .collect::<Vec<_>>()
                .join(", "),
            state
                .topics
                .iter()
                .cloned() // ALL topics (audit #17)
                .collect::<Vec<_>>()
                .join(", "),
            state
                .amt
                .as_ref()
                .map(|a| a.content.as_str())
                .unwrap_or("not yet built"),
        );

        // 2. Collect file graph summaries — metadata only, NOT raw file content
        let file_summaries: Vec<serde_json::Value> = state.file_graphs.iter().map(|(path, &graph_id)| {
            let modality = self.detect_file_modality(path);
            serde_json::json!({
                "file_path": path,
                "graph_id": graph_id,
                "modality": modality,
                "graph_summary": format!("File graph {} for {} file: {}", graph_id, modality, path)
            })
        }).collect();

        // 3. LLM: compare file graph metadata against prompt intent
        let prompt = format!(
            r#"Given the prompt's intent summary and a set of file graph metadata,
    classify each file graph's role relative to the prompt.

    Prompt intent:
    {}

    File graphs (metadata only — no raw file content):
    {}

    For each file, classify as:
    - "primary"       — this file IS the main thing being worked on
    - "supplementary" — this file provides reference context or background
    - "raw_data"      — this file is raw data to be processed as pipeline input

    Return ONLY valid JSON array:
    [{{
      "file_path": "...",
      "graph_id": 0,
      "role": "primary|supplementary|raw_data",
      "reasoning": "brief"
    }}]"#,
            text_intent_summary,
            serde_json::to_string_pretty(&file_summaries).unwrap_or_default()
        );

        let input = serde_json::json!({
            "prompt": prompt,
            "max_tokens": 500,
            "temperature": 0.1,
            "system_prompt": "File role classification. Return only valid JSON array."
        });

        // Completeness check, not just emptiness: confirmed real gap (audit
        // 2026-09-22) — metered_execute_resilient already retries/falls
        // back on an EMPTY response, but a model can return a real,
        // non-empty, parseable array that's simply short (classified 2 of 3
        // attached files) or has individual malformed entries silently
        // dropped by the filter_map below — neither case was previously
        // detected, so classified_file_graphs quietly ended up partial with
        // no warning and no retry. Bounded retry (same "few attempts, then
        // proceed with what's real" posture used elsewhere in this
        // codebase) on incompleteness specifically, distinct from the
        // transport-level retry metered_execute_resilient already does.
        let mut missing_before = usize::MAX;
        let mut attempt = 0;
        let mut classifications: Vec<ClassifiedFileGraph> = Vec::new();
        loop {
            attempt += 1;
            let result = match self
                .metered_execute_resilient(state, input.clone(), "file_role_classification")
                .await
            {
                Ok(v) => v,
                // a call that fails after retries and fallback pauses the walk: an empty classification would be a silent loss
                Err(e) => return Err(format!("file role classification: the model call failed ({e}). The task pauses and resumes.")),
            };
            self.record_thinking(state, "File Role Classification", &result);
            let raw = result
                .get("response")
                .and_then(|r| r.as_str())
                .unwrap_or(""); // missing => unparseable (warned below), never a valid "[]"
            let json_str = Self::extract_json_from_response(raw, '[', ']');

            let parsed: Vec<serde_json::Value> =
                match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    Ok(arr) => arr,
                    Err(e) => {
                        tracing::warn!(
                            error = %e,
                            raw = %raw,
                            attempt,
                            "File role classification returned unparseable JSON"
                        );
                        Vec::new()
                    }
                };
            let dropped_entries = parsed.len();
            classifications = parsed
                .into_iter()
                .filter_map(|v| {
                    Some(ClassifiedFileGraph {
                        file_path: v["file_path"].as_str()?.to_string(),
                        graph_id: v["graph_id"].as_u64().or_else(|| {
                            state
                                .file_graphs
                                .get(v["file_path"].as_str().unwrap_or(""))
                                .copied()
                        })?,
                        modality: self.detect_file_modality(v["file_path"].as_str().unwrap_or("")),
                        role: match v["role"].as_str().unwrap_or("raw_data") {
                            "primary" => FileGraphRole::Primary,
                            "supplementary" => FileGraphRole::Supplementary,
                            _ => FileGraphRole::RawData,
                        },
                        reasoning: v["reasoning"].as_str().unwrap_or("").to_string(),
                    })
                })
                .collect();
            let dropped_entries = dropped_entries.saturating_sub(classifications.len());

            let classified_paths: std::collections::HashSet<&str> =
                classifications.iter().map(|c| c.file_path.as_str()).collect();
            let missing: Vec<&str> = state
                .file_graphs
                .keys()
                .map(|p| p.as_str())
                .filter(|p| !classified_paths.contains(p))
                .collect();

            if missing.is_empty() && dropped_entries == 0 {
                break;
            }
            tracing::warn!(
                attempt,
                missing_files = ?missing,
                malformed_entries_dropped = dropped_entries,
                classified_count = classifications.len(),
                total_files = state.file_graphs.len(),
                "File role classification incomplete — model classified fewer files than attached, or dropped malformed entries"
            );
            // ask again while each round leaves fewer unclassified; a round that gains nothing pauses the walk (never a partial pass)
            let left = missing.len() + dropped_entries;
            if left >= missing_before {
                return Err(format!("file role classification stopped advancing after {attempt} rounds; still unclassified: {missing:?} ({dropped_entries} unreadable entries). The task pauses; nothing is discarded."));
            }
            missing_before = left;
        }

        // the walk's intelligence about each file graph is recorded on the graph-on-link ledger row (append-only `semantic_layers`); the structural graph is untouched
        for c in &classifications {
            super::graph_on_link::record_semantic_layer(
                c.graph_id,
                "file_role",
                serde_json::json!({"role": format!("{:?}", c.role), "reasoning": c.reasoning, "trace_id": state.trace_id, "task_id": state.task_id}),
            );
        }
        state.classified_file_graphs = classifications;
        Ok(())
    }

    /// File graphs are created FIRST, before any classification.
    /// MUST be called before classify_file_graphs_post_creation.
    /// Analyze text via a modality pipeline. Returns the analysis result.
    /// Callers handle graph creation and storage separately.
    pub(crate) async fn process_modality(
        &self,
        text: &str,
        pipeline_id: u64,
        available_modalities: &[String],
        processing_path: Option<ProcessingPathPref>,
        executor_model: Option<ExecutorModelKind>,
        max_chunk_tokens: Option<u32>,
        source_file_path: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        // Each modality pipeline's Analyze variant names its content field
        // differently — confirmed live: code modality (101) requires "code",
        // not "text", and panicked with "missing field `code`" when it
        // received the generic text-shaped payload every call here used
        // unconditionally (this pipeline had never actually been exercised
        // before). Real bug found live 2026-09-21: math modality (105, built
        // since this comment was written) has NO "Analyze" action at all —
        // its real MathAction enum is ParseExpression/AnalyzeProof/VerifyStep/
        // etc., a genuinely different action vocabulary, not just a
        // differently-named content field within the same "Analyze" shape.
        // Sending it the generic Analyze action failed outright ("unknown
        // variant `Analyze`"), aborting the whole attached-file flow for any
        // .tex/.latex/.nb attachment. Math gets its own real branch below
        // (ParseExpression, the real closest equivalent to "analyze this raw
        // content"). Only text (100), code (101), and now math (105) are
        // built right now — every other modality still defaults to the
        // generic "text"-shaped Analyze as a best guess until it's built and
        // its real contract is verified (same honest caveat as before,
        // narrowed to what's actually still true). Unrecognized extra keys
        // (extract_entities etc., which code's/math's actions don't declare)
        // are silently ignored by serde, harmless either way.
        if pipeline_id == 105 {
            // 2026-12-26 (master prompt 0.14, W1.3e): `AnalyzeContent`, the pipeline's own analysis of raw content — the whole text as one expression, and a text
            // with more than one line also as a proof. This branch sent the whole text as ONE `ParseExpression`, so a proof's steps never reached a math graph.
            let action = serde_json::json!({
                "type": "AnalyzeContent",
                "content": text,
                "format": "LaTeX"
            });
            return self
                .executor
                .execute(pipeline_id, serde_json::json!({ "action": action }))
                .await;
        }
        let content_field = match pipeline_id {
            101 => "code",
            _ => "text",
        };
        let mut action = serde_json::json!({
            "type": "Analyze",
            "depth": "Standard",
            "extract_entities": true,
            "extract_topics": true,
            "extract_structure": false,
            "available_modalities": available_modalities
        });
        action[content_field] = serde_json::json!(text);
        if pipeline_id == 101 {
            // CodeModalityAction::Analyze's language/file_path fields are
            // Option<String> but have no #[serde(default)] — serde still
            // requires the key present (a JSON null deserializes to None;
            // a missing key does not) even for Option fields lacking that
            // attribute. Confirmed live via a second panic ("missing field
            // `language`") right after fixing the "code" field alone.
            // file_path is passed through for real when known — code's own
            // detect_language checks the extension first, which is more
            // reliable than guessing from content alone.
            action["language"] = serde_json::Value::Null;
            action["file_path"] = match source_file_path {
                Some(p) => serde_json::json!(p),
                None => serde_json::Value::Null,
            };
        }
        if let Some(p) = processing_path {
            action["processing_path"] = serde_json::json!(path_str(p));
        }
        if let Some(e) = executor_model {
            action["executor_model"] = serde_json::json!(executor_model_str(e));
        }
        if let Some(m) = max_chunk_tokens {
            action["max_chunk_tokens"] = serde_json::json!(m);
        }
        self.executor
            .execute(pipeline_id, serde_json::json!({ "action": action }))
            .await
    }

    /// The walk's attached-file step: analyse the file with its modality pipeline and create its graph, through the shared reader (`file_reader`).
    ///   * text / code / math — `file_content` (the whole file, or the inline preview) goes through `process_modality`; a CreateGraph that returns no real
    ///     graph id is an `Err` (2026-11-11: no id is ever minted, and the walk PAUSES and retries — no skip).
    ///   * every other modality — the pipeline takes the file BY PATH (or the typed source its reader builds), so nothing is read here; a missing graph id is an
    ///     error (never a minted stand-in). Every HOST-routed extension has a reader (graph-tool and no-extractor-yet files are handled by graph_on_link's route, 2026-11-26), so there is no "no graph" case for a file.
    /// Returns the file graph id, or `None` when the file has no graph.
    pub(crate) async fn graph_attached_file(
        &self,
        file_spec: &AttachedFileSpec,
        file_content: &str,
        pipeline_id: u64,
        available_modalities: &[String],
        project_id: u64,
    ) -> Result<Option<u64>, String> {
        // LINK ↔ WALK (graph_on_link.rs header): file link runs first and captures the structural graph; the walk REUSES it when one exists for this exact
        // content, AWAITS a link job that is mid-run on this file (the shared path lock — never a parallel second graph, never fail-open), and builds + records
        // the graph itself only when none exists (the link worker later finds it in the ledger). The walk's own intelligence about the graph (its file role)
        // is appended to the ledger row's `semantic_layers` in `classify_file_graphs_post_creation` — it never edits the structural graph.
        let claim = if file_spec.is_inline { None } else { super::graph_on_link::claim_for_file(&*self.store, &file_spec.file_path).await };
        if let Some(c) = &claim {
            if let Some(gid) = c.existing_graph() {
                tracing::info!(file_path = %file_spec.file_path, graph_id = gid, created_by = c.prev()["created_by"].as_str().unwrap_or("link"), "attached file: reusing the structural graph already built for this content (graph-on-link ledger)");
                return Ok(Some(gid));
            }
        }
        let outcome = self.graph_attached_file_build(file_spec, file_content, pipeline_id, available_modalities, project_id).await;
        // 2026-12-03: a binary structured file (a packet capture …) can make the ordinary build fail while its specialist reader reads it. The specialist still runs, as long as
        // the ledger can record it against THIS content; the build's error is returned unchanged afterwards (the walk pauses and retries exactly as before).
        let failed_but_recordable = outcome.is_err() && claim.as_ref().map_or(false, |c| c.row_is_for_this_content());
        if outcome.is_err() && !failed_but_recordable {
            return outcome;
        }
        let built = outcome.as_ref().ok().copied().flatten();
        if let (Some(c), Some(gid)) = (&claim, built) {
            let modality = crate::types::modality::ModalityType::from_path(&file_spec.file_path).path_name().to_string();
            c.record_created(gid, &modality, pipeline_id, project_id);
        }
        // SPECIALIST READERS (2026-12-02, additive): the native structured reader's graph of the same file, cross-referenced to the one above (an inline attachment has no file to read)
        if !file_spec.is_inline {
            let modality = crate::types::modality::ModalityType::from_path(&file_spec.file_path).path_name().to_string();
            let done = claim.as_ref().map(|c| c.done_specialists()).unwrap_or(serde_json::Value::Null);
            let rows = super::specialist_readers::run(&*self.executor, &file_spec.file_path, project_id, built.map(|g| (modality.as_str(), g)), &done).await;
            if let (Some(c), false) = (&claim, rows.is_empty()) {
                c.record_specialists(serde_json::Value::Array(rows));
            }
        }
        outcome
    }

    /// The pipeline calls themselves (the earlier body of `graph_attached_file`, unchanged): analyse + CreateGraph for one attached file.
    async fn graph_attached_file_build(
        &self,
        file_spec: &AttachedFileSpec,
        file_content: &str,
        pipeline_id: u64,
        available_modalities: &[String],
        project_id: u64,
    ) -> Result<Option<u64>, String> {
        use file_reader::{Prepared, Shape};
        match file_reader::shape_of(pipeline_id) {
            Shape::TextLike | Shape::Math => {
                let analysis = self
                    .process_modality(file_content, pipeline_id, available_modalities, None, None, None, Some(&file_spec.file_path))
                    .await?;
                // 2026-11-30: the same rule as the typed arm below (walk B4) — a reported failure surfaces with its own message
                if let Some(err) = file_reader::analysis_failure(&analysis) {
                    if file_reader::is_missing_capability(&err) {
                        tracing::warn!(file_path = %file_spec.file_path, pipeline_id, "attached file: no real analysis for this file ({err}) — MISSING CAPABILITY, no graph");
                        return Ok(None);
                    }
                    return Err(format!("{}: pipeline {pipeline_id} Analyze failed: {err}", file_spec.file_path));
                }
                let graph_input = file_reader::create_graph_input(pipeline_id, &analysis, project_id);
                let graph_input = if file_spec.is_inline { graph_input } else { file_reader::with_source_file(pipeline_id, graph_input, &file_spec.file_path) };
                let graph_result = self
                    .executor
                    .execute(pipeline_id, graph_input)
                    .await?;
                file_reader::graph_id_of(pipeline_id, &graph_result)
                    .map(Some)
                    .ok_or_else(|| format!("CreateGraph returned no graph_id for {} (no id is minted)", file_spec.file_path))
            }
            Shape::Wrapped | Shape::Bare => {
                if file_spec.is_inline {
                    tracing::warn!(file_path = %file_spec.file_path, "inline content has no file for a binary modality pipeline — no graph");
                    return Ok(None);
                }
                match file_reader::prepare(&file_spec.file_path, pipeline_id).await? {
                    Prepared::Action(input) => {
                        let analysis = self.executor.execute(pipeline_id, input).await?;
                        // A typed Analyze that REPORTS FAILURE must surface here with its own message (found live on walk B4: the CAD pipeline's honest stub answered
                        // `success:false, analysis:null, "CAD analysis is not implemented …"`, the old code went on to CreateGraph with a null analysis and the walk paused on a
                        // misleading `invalid type: null, expected struct CADAnalysisResult`). An honest "not implemented" stub is a MISSING CAPABILITY, not a retryable fault: no
                        // graph is built or invented (Stubs Fail and Never Fabricate), the file stays available to tool steps (cad_study / cad_graph), and the walk goes on.
                        // Any other reported failure is returned so the walk pauses and retries with the real reason.
                        if analysis.get("success").and_then(|v| v.as_bool()) == Some(false) {
                            let err = analysis.get("error").and_then(|e| e.as_str()).unwrap_or("the pipeline reported failure without a reason").to_string();
                            if err.contains("not implemented") {
                                tracing::warn!(file_path = %file_spec.file_path, pipeline_id, "attached file: the modality pipeline has no real analysis for this file ({err}) — MISSING CAPABILITY; no graph is built or invented, the file stays available to tool steps");
                                return Ok(None);
                            }
                            return Err(format!("{}: pipeline {pipeline_id} Analyze failed: {err}", file_spec.file_path));
                        }
                        let created = self
                            .executor
                            .execute(pipeline_id, file_reader::create_graph_input(pipeline_id, &analysis, project_id))
                            .await?;
                        file_reader::graph_id_of(pipeline_id, &created)
                            .map(Some)
                            .ok_or_else(|| format!("CreateGraph returned no graph_id for {}", file_spec.file_path))
                    }
                    // a text-shaped file never reaches this arm (Shape::TextLike | Math above); a Text here is a pipeline/shape mismatch — a real defect, surfaced
                    Prepared::Text(_) => Err(format!("{}: reader produced text for a non-text pipeline {pipeline_id}", file_spec.file_path)),
                }
            }
        }
    }

    /// Detect modality string from a file path using extension and path hints.
    ///
    /// 2026-11-01: delegates to the ONE shared table
    /// (assets/pipelines/shared/modality_ext.rs, also included by file_link).
    /// Path hints are WORD-BOUNDARY token matches now — the old
    /// `path.contains("sar")` / `contains("imu")` classified any path with
    /// "research" or "simulation" in it as radar / IMU. Metadata-only buckets
    /// (data/config/archive/document) answer "unknown": they have no pipeline.
    pub(crate) fn detect_file_modality(&self, file_path: &str) -> String {
        crate::types::modality::ModalityType::from_path(file_path)
            .path_name()
            .to_string()
    }

    /// Map modality name string to pipeline ID.
    pub(crate) fn modality_name_to_pipeline_id(&self, modality: &str) -> u64 {
        pipeline_id_for_modality(modality)
    }

    /// EDGE SUPPLY — the orchestrator-level post-walk linking pass (2026-10-13,
    /// option (b) of the recorded edge-supply design decision). The acceptance
    /// walk found the binding constraint: walk-created content (modality
    /// graphs, blueprints) is edge-less because the SimilarTo linking runs
    /// only inside the text pipeline's create_graph, so seed→hop had nothing
    /// to traverse for walk content. This pass wires RelatedTo edges between
    /// the containers THIS walk created/touched, using the same proven
    /// contract as the pipeline linkers: keyword-overlap scoring with a
    /// conservative floor (2 shared terms), idempotent bidirectional writes
    /// (skip a direction when that target already exists on that side),
    /// discovered_via=Traversal (the orchestrator's own relationship work).
    /// Cross-walk payoff: the NEXT walk's seed→hop can traverse these edges
    /// into zero-keyword-reach content.
    ///
    /// No skip (operator 2026-11-11): a failed partner search, container load or edge write is RETRIED until it succeeds
    /// (`durable_write::retry_until_ok` — the pass pauses, visibly, and resumes); nothing is skipped. The edge writes are idempotent
    /// (an existing target is not re-added).
    /// The owned inputs of the stage-13 link pass: the durable container ids this walk made, the vocabulary to find prior partners with, and
    /// whether a blueprint was assigned (for the honest empty-case log). Owned so the pass can run AFTER delivery, in a background task.
    fn link_pass_inputs(&self, state: &OrchestrationState) -> (Vec<u64>, Vec<String>, bool) {
        let mut ids: Vec<u64> = state.modality_graphs.values().copied().collect();
        if let Some(bp) = state.blueprint_id {
            ids.push(bp);
        }
        ids.sort_unstable();
        ids.dedup();
        // PRIOR-CONTENT PARTNERS (v3, found live on walk A'' — modern direct-
        // answer walks have blueprint_assigned=false and often a single
        // modality graph, so same-walk pairing alone never reaches the 2-
        // container floor). The cross-walk point is linking this walk's
        // durable containers to the PRIOR content they are keyword-adjacent
        // to: derive terms from the cleaned prompt, take ≤6 untyped keyword
        // hits as additional partners, and let the shared-terms floor do the
        // gating. Idempotent + floor-checked exactly like the same-walk pairs.
        // REFINEMENT (2026-10-14): prefer enrich's retained layer keywords
        // (state.last_enrich_keywords) — the SAME refined vocabulary enrich
        // searched with — and fall back to raw prompt terms only when enrich
        // never ran (empty). Live run showed raw prompt terms narrowed
        // new↔old pairing.
        let prompt_terms: Vec<String> = if !state.last_enrich_keywords.is_empty() {
            state.last_enrich_keywords.clone()
        } else {
            state
                .cleaned_prompt
                .split_whitespace()
                .map(|w| {
                    w.chars()
                        .filter(|c| c.is_alphanumeric())
                        .collect::<String>()
                        .to_lowercase()
                })
                .filter(|w| w.len() > 3)
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect() // ALL prompt terms (audit #17)
        };
        (ids, prompt_terms, state.blueprint_id.is_some())
    }

    /// Run the link pass inline and mark the stage (the resume path and walks with no task use this).
    pub(crate) async fn link_walk_content(&self, state: &mut OrchestrationState) {
        let (ids, prompt_terms, blueprint_assigned) = self.link_pass_inputs(state);
        let (wired, n) = run_link_pass(self.store.clone(), ids, prompt_terms, blueprint_assigned).await;
        if wired > 0 {
            self.emit_marker(state, "[13.link]", &format!("edge supply: {} walk-content edges wired across {} containers", wired, n));
        }
    }

    /// STAGE 13 (operator 2026-11-11): DELIVER THE ANSWER FIRST. The link pass is bookkeeping for the NEXT walk, so a persistently failing
    /// edge write must not hold this walk's answer. Before delivery a `wo_link` child item is opened under the walk's task (the completion
    /// gate waits on it: the walk is not COMPLETED until the pass has run — completed is final); delivery runs; then the pass runs in a
    /// background task that retries every store call until it succeeds (no skip) and ticks the item when done. A walk with no task runs the pass
    /// inline after delivery.
    pub(crate) async fn deliver_then_link(&self, state: &mut OrchestrationState) -> Result<(), String> {
        let (ids, prompt_terms, blueprint_assigned) = self.link_pass_inputs(state);
        let child = match state.task_id {
            Some(t) => {
                let tm = self.task_manager.read().await;
                tm.create_work_task(
                    Some(t),
                    "wo_link",
                    "13.link",
                    "walk-content link pass (edge supply)",
                    &[("link".to_string(), "the walk-content edge-supply pass ran to completion".to_string())],
                    None,
                    Some(t),
                )
                .await
            }
            None => None,
        };
        self.stage_11_response_delivery(state).await?;
        match child {
            Some(child_id) => {
                // DURABLE (operator 2026-11-12, "lost link pass on process death"): the pass inputs are journaled BEFORE the background task
                // starts, and a `done` row is appended after the item is ticked. `resume_link_passes` (boot) re-runs every opened-but-not-done
                // pass, so a restart mid-pass no longer parks the walk forever. The edge writes are idempotent, so a re-run is safe.
                link_journal_open(child_id, &ids, &prompt_terms, blueprint_assigned);
                let (store, tm) = (self.store.clone(), self.task_manager.clone());
                tokio::spawn(async move {
                    let (wired, n) = run_link_pass(store, ids, prompt_terms, blueprint_assigned).await;
                    tm.read().await.complete_item(child_id, "link", &format!("{wired} edges wired across {n} containers"), "walk-link").await;
                    link_journal_done(child_id);
                });
            }
            None => {
                let (wired, n) = run_link_pass(self.store.clone(), ids, prompt_terms, blueprint_assigned).await;
                if wired > 0 {
                    self.emit_marker(state, "[13.link]", &format!("edge supply: {} walk-content edges wired across {} containers", wired, n));
                }
            }
        }
        Ok(())
    }
}

const LINK_JOURNAL: &str = "link_pass_pending.jsonl";

fn link_journal_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join(LINK_JOURNAL)
}

/// Journal one background link pass (append-only, durable, ordered): its `wo_link` child id and the inputs needed to re-run it.
fn link_journal_open(child_id: u64, ids: &[u64], prompt_terms: &[String], blueprint_assigned: bool) {
    crate::durable_write::append_json(
        link_journal_path(),
        &serde_json::json!({ "op": "open", "child": child_id, "ids": ids, "terms": prompt_terms, "blueprint": blueprint_assigned }),
    );
}

fn link_journal_done(child_id: u64) {
    crate::durable_write::append_json(link_journal_path(), &serde_json::json!({ "op": "done", "child": child_id }));
}

/// Boot: re-run every journaled link pass that was opened but never finished (the process died mid-pass), then tick its `wo_link` item.
/// A child whose task no longer exists is closed in the journal without running. Operator cancel is unaffected: a cancelled/settled child
/// simply ignores the tick (`complete_item` is idempotent and never reopens anything).
pub(crate) async fn resume_link_passes(
    store: std::sync::Arc<dyn crate::orchestrator::StoreAccess>,
    task_manager: std::sync::Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
) {
    let Ok(text) = std::fs::read_to_string(link_journal_path()) else { return };
    let mut open: std::collections::BTreeMap<u64, (Vec<u64>, Vec<String>, bool)> = std::collections::BTreeMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let Some(child) = v["child"].as_u64() else { continue };
        match v["op"].as_str() {
            Some("open") => {
                let ids = v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
                let terms = v["terms"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                open.insert(child, (ids, terms, v["blueprint"].as_bool().unwrap_or(false)));
            }
            Some("done") => {
                open.remove(&child);
            }
            _ => {}
        }
    }
    for (child, (ids, terms, bp)) in open {
        tracing::info!(child, "resuming an interrupted walk-content link pass");
        let exists = task_manager.read().await.get_task(child).await.is_some();
        if exists {
            let (wired, n) = run_link_pass(store.clone(), ids, terms, bp).await;
            task_manager.read().await.complete_item(child, "link", &format!("{wired} edges wired across {n} containers (resumed after restart)"), "walk-link").await;
        }
        link_journal_done(child);
    }
}

/// The stage-13 edge-supply pass as a free function over owned inputs (see `deliver_then_link`). Returns `(edges_wired, containers_loaded)`.
/// Every store call is retried until it succeeds (`durable_write::retry_until_ok`) — nothing is skipped; the edge writes are idempotent
/// (an existing target is not re-added).
pub(crate) async fn run_link_pass(
    store: std::sync::Arc<dyn crate::orchestrator::StoreAccess>,
    mut ids: Vec<u64>,
    prompt_terms: Vec<String>,
    blueprint_assigned: bool,
) -> (usize, usize) {
        if !prompt_terms.is_empty() {
            { // ranked + token-aware (2026-11-08); retried until it succeeds (no skip)
                let hits = crate::durable_write::retry_until_ok("walk-content partner search (13.link)", || store.search_ranked(&prompt_terms, None)).await;
                {
                    let before = ids.len();
                    for id in hits.into_iter() { // every hit (audit #17)
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                    if ids.len() > before {
                        tracing::info!(
                            stage = "13.link",
                            prior_partners = ids.len() - before,
                            "prior-content containers joined the link pass (cross-walk pairing)"
                        );
                    }
                }
            }
        }
        if ids.len() < 2 {
            // SILENT-EARLY-RETURN FIX (2026-10-13, found on walk A'): a
            // direct-answer walk (blueprint=None, single modality graph)
            // returned with NO log line at all — an honesty gap in this very
            // pass. The empty case is now recorded with real counts like
            // every other outcome.
            tracing::info!(
                stage = "13.link",
                containers = ids.len(),
                blueprint_assigned,
                "walk-content link pass: fewer than 2 durable containers — nothing to link (real counts)"
            );
            return (0, ids.len());
        }

        // Load once: id → (terms set, container JSON, existing target ids).
        let mut loaded: Vec<(u64, std::collections::HashSet<String>, serde_json::Value, Vec<u64>)> =
            Vec::with_capacity(ids.len());
        for id in &ids {
            let fetched = crate::durable_write::retry_until_ok("walk-content container load (13.link)", || store.get_container(*id)).await;
            match fetched {
                Some(container) => {
                    let terms: std::collections::HashSet<String> = container
                        .pointer("/local_state/context/keywords")
                        .and_then(|k| k.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_str())
                                .map(|s| s.to_lowercase())
                                .collect()
                        })
                        .unwrap_or_default();
                    let existing: Vec<u64> = container
                        .pointer("/local_state/context/relationships")
                        .and_then(|r| r.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|r| r.get("target_id"))
                                .filter_map(|t| t.as_u64())
                                .collect()
                        })
                        .unwrap_or_default();
                    loaded.push((*id, terms, container, existing));
                }
                None => {}
            }
        }

        let floor = 2usize;
        let mut wired = 0usize;
        let mut already_linked = 0usize;
        for a in 0..loaded.len() {
            for b in (a + 1)..loaded.len() {
                let shared = loaded[a].1.intersection(&loaded[b].1).count();
                if shared < floor {
                    continue;
                }
                let mut wrote_this_pair = false;
                for src in [loaded[a].0, loaded[b].0] {
                    let dst = if src == loaded[a].0 { loaded[b].0 } else { loaded[a].0 };
                    let existing_ok = loaded
                        .iter()
                        .find(|(id, _, _, _)| *id == src)
                        .map(|(_, _, _, ex)| ex.contains(&dst))
                        .unwrap_or(true);
                    if existing_ok {
                        already_linked += 1;
                        continue;
                    }
                    let Some(entry) = loaded.iter_mut().find(|(id, _, _, _)| *id == src) else {
                        continue;
                    };
                    let container = entry.2.clone();
                    let Some(ctx) = container
                        .get("local_state")
                        .and_then(|l| l.get("context"))
                        .and_then(|c| c.as_object())
                        .cloned()
                    else {
                        continue;
                    };
                    let mut ctx = ctx;
                    let rels = ctx
                        .entry("relationships".to_string())
                        .or_insert_with(|| serde_json::Value::Array(vec![]));
                    if let Some(arr) = rels.as_array_mut() {
                        arr.push(serde_json::json!({
                            "target_id": dst,
                            "relation_type": "RelatedTo",
                            "discovered_via": "Traversal",
                            "shared_terms": shared,
                        }));
                        crate::durable_write::retry_until_ok("walk-content edge write (13.link)", || {
                            store.update_container(src, serde_json::json!({ "context": ctx.clone() }))
                        })
                        .await;
                        wired += 1;
                        wrote_this_pair = true;
                        entry.3.push(dst);
                    }
                }
                if wrote_this_pair {
                    tracing::info!(
                        stage = "13.link",
                        a = loaded[a].0,
                        b = loaded[b].0,
                        shared,
                        "walk-content pair linked (bidirectional, idempotent)"
                    );
                }
            }
        }
        tracing::info!(
            stage = "13.link",
            containers = loaded.len(),
            edges_wired = wired,
            already_linked,
            "walk-content link pass complete (all counts real)"
        );
        (wired, loaded.len())
}

/// The one modality-name → modality-pipeline-id table (the walk's `modality_name_to_pipeline_id` delegates here; `graph_on_link` uses it
/// directly). 0 = no pipeline for that name.
pub(crate) fn pipeline_id_for_modality(modality: &str) -> u64 {
    match modality {
        "text" => 100,
        "code" => 101,
        "image" => 102,
        "audio" => 103,
        "video" => 104,
        "math" => 105,
        "chemistry" => 106,
        "dna" => 107,
        "eeg" => 108,
        "3d" => 109,
        "sound" => 110,
        "biology" => 111,
        "proteomics" => 112,
        "haptic" => 113,
        "thermal" => 114,
        "depth" => 115,
        "imu" => 116,
        "geospatial" => 117,
        "electromagnetic" => 118,
        "bci" => 119,
        "parametric_cad" => 120,
        "kinematics" => 121,
        "control_systems" => 122,
        "network_topology" => 123,
        "radar" => 124,
        "sonar" => 125,
        "hyperspectral" => 126,
        "uidocument" => 127,
        _ => 0,
    }
}

#[cfg(test)]
mod prompt_span_handling_tests {
    use super::*;
    #[test]
    fn only_text_code_and_math_take_prose_every_other_modality_is_a_reference() {
        for id in [100u64, 101, 105] { assert_eq!(prompt_span_handling(id), PromptSpanHandling::AnalyzeText, "pipeline {id}"); }
        // image 102?, audio, video, EEG, CAD 120, 3D 109, DNA 107, chemistry 106, kinematics 121 ... all typed-data pipelines
        for id in [102u64, 103, 104, 106, 107, 108, 109, 110, 111, 112, 120, 121, 0] { assert_eq!(prompt_span_handling(id), PromptSpanHandling::ReferenceOnly, "pipeline {id}"); }
    }
}
