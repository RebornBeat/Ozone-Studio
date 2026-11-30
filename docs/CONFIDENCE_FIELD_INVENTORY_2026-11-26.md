# Confidence-field inventory (generated 2026-11-26)

**Why:** doctrine "no self-reported confidence: remove, don't default" (H-conf-fleet in FULL_STATE_CAPTURE §11).
**How it was made:** a static scan of every pipeline .rs file. Comments are excluded; lines after `#[cfg(test)]` are counted as tests.
**Kinds:**
- `init 0/1/None`: placeholder values.
- `init OTHER CONSTANT`: invented values.
- `init computed/propagated`: copied from a detector/model output, or computed from a measure. Each needs a per-site look: a real detector probability can stay as a **named measured output** (for example `detector_score`); a heuristic dressed as confidence is renamed to what it measures, or removed.

**Already done (H-conf):** dna, chemistry, and consciousness/emotional_state, experience_playback, reflection, relationship.

**Deliberately not "confidence" in the epistemic sense:** consciousness/self_model `ToneProfile.confidence`, a voice style dimension (assertiveness), not a score of being right. It should be renamed `assertiveness` with the voice crates.

**Needs design, not deletion:** consciousness/self_awareness `confidence_in_self_model`. It feeds `get_awareness_level()`, a weighted formula of constants (0.3/0.3/0.4, 0.4/0.7, recency steps). The whole awareness level is a constant-driven score and needs a measured replacement (observation counts / recency as raw values).

| file | counts by kind |
|---|---|
| assets/pipelines/consciousness/decision_gate/main.rs | field 1, other 4 |
| assets/pipelines/consciousness/emotional_response/main.rs | other 1 |
| assets/pipelines/consciousness/emotional_state/main.rs |  |
| assets/pipelines/consciousness/experience_memory/main.rs | field 2 |
| assets/pipelines/consciousness/experience_playback/main.rs |  |
| assets/pipelines/consciousness/reflection/main.rs |  |
| assets/pipelines/consciousness/relationship/main.rs |  |
| assets/pipelines/consciousness/self_awareness/main.rs | field 1, init OTHER CONSTANT 1, other 2, read 2 |
| assets/pipelines/consciousness/self_model/main.rs | field 2, init OTHER CONSTANT 1 |
| assets/pipelines/general/file_link/main.rs | json key 1 |
| assets/pipelines/general/methodology_create/main.rs | field 1 |
| assets/pipelines/general/methodology_fetch/main.rs | field 1 |
| assets/pipelines/general/package_link/main.rs | json key 1 |
| assets/pipelines/general/prompt/main.rs |  |
| assets/pipelines/general/task_recommendation/main.rs | field 1, init 0/1/None 1 |
| assets/pipelines/general/url_link/main.rs | json key 1 |
| assets/pipelines/general/voice/main.rs | field 2, init 0/1/None 17 |
| assets/pipelines/general/web_search/main.rs |  |
| assets/pipelines/general/zero_shot_simulation/main.rs | field 1, init 0/1/None 3 |
| assets/pipelines/general/zsei_write/main.rs | field 1, init computed/propagated 3, other 2 |
| assets/pipelines/modalities/3D/glue.rs | json key 1 |
| assets/pipelines/modalities/3D/main.rs | json key 1 |
| assets/pipelines/modalities/3D/spatial.rs | other 1 |
| assets/pipelines/modalities/BCI/main.rs | field 1 |
| assets/pipelines/modalities/CAD/main.rs | json key 1 |
| assets/pipelines/modalities/IMU/real.rs | json key 1 |
| assets/pipelines/modalities/audio/main.rs | field 18, init 0/1/None 8, init computed/propagated 7, json key 1, read 6, test: read 1 |
| assets/pipelines/modalities/biology/main.rs | field 1, init computed/propagated 1 |
| assets/pipelines/modalities/chemistry/main.rs |  |
| assets/pipelines/modalities/code/main.rs | json key 2, other 1 |
| assets/pipelines/modalities/depth/main.rs | field 1 |
| assets/pipelines/modalities/dna/main.rs |  |
| assets/pipelines/modalities/eeg/main.rs | field 6, init 0/1/None 5, init computed/propagated 4, json key 1, read 4 |
| assets/pipelines/modalities/electromagnetic/main.rs | field 1 |
| assets/pipelines/modalities/geospatial/geometry.rs | field 1, init computed/propagated 9 |
| assets/pipelines/modalities/image/main.rs | field 11, init 0/1/None 3, init computed/propagated 6, json key 1, read 11, test: init OTHER CONSTANT 2, test: read 1 |
| assets/pipelines/modalities/kinematics/main.rs | json key 1 |
| assets/pipelines/modalities/math/main.rs | field 10, init 0/1/None 6, init computed/propagated 2, json key 3, other 8, read 1, test: init 0/1/None 1, test: init OTHER CONSTANT 4 |
| assets/pipelines/modalities/proteomics/main.rs | init computed/propagated 3, other 2 |
| assets/pipelines/modalities/radar/main.rs | field 1 |
| assets/pipelines/modalities/sonar/main.rs | field 1 |
| assets/pipelines/modalities/sound/main.rs |  |
| assets/pipelines/modalities/text/main.rs | field 5, init 0/1/None 2, init computed/propagated 3, json key 5, other 1, read 2, test: init OTHER CONSTANT 1, test: json key 1 |
| assets/pipelines/modalities/thermal/real.rs | json key 1 |
| assets/pipelines/modalities/video/main.rs | field 11, init 0/1/None 2, init computed/propagated 5, json key 1, other 2, read 5 |
| assets/pipelines/shared/link_handler.rs | json key 1 |
| assets/pipelines/shared/recognize.rs |  |
| assets/pipelines/shared/semantic_relations.rs | json key 1, other 1, test: json key 2 |

**Totals:** field 81, init 0/1/None 47, init OTHER CONSTANT 2, init computed/propagated 43, json key 25, other 25, read 31, test: init 0/1/None 1, test: init OTHER CONSTANT 7, test: json key 3, test: read 2

## Scanner gap found 2026-11-27
The scan above read only each crate's `main.rs`. `assets/pipelines/modalities/uidocument/src/*.rs` (a library crate) was MISSED.
- **Found there:** `graph.rs` `conf_number` turned rule classes into INVENTED numbers (certain 1.0, derived 0.8, else 0.5) on every edge.
- **FIXED:** the numbers are removed and the rule class is emitted as `basis` (nodes and edges). The host's default relation weight is 1.0 = present.
- **OPEN:** the `confidence` STRING fields in `rules.rs` / `svg.rs` structs (rule-provenance classes) should be renamed `basis` with their readers.
- **OPEN:** re-run the inventory over every `.rs` file of every crate (`src/`, `shared/`), not only `main.rs`.
- **2026-11-27 sweep of the non-`main.rs` files:**
  - `shared/semantic_relations.rs`: an invented confidence (structural 0.5 / verbatim 1.0) was written into the relation JSON. The host retired that field, so the number was discarded. It is REMOVED, and the class is stated as `verification`.
  - **Host (FIXED, same day):** `Relation.verification: Option<String>` added (serde default, skipped when None), and the 13 struct-literal sites set `verification: None`. Before this, the class was stripped on every UpdateContainer round-trip, the same class of bug as `graph_hops`.
  - `shared/link_handler.rs`: `confidence: 1.0` removed.
  - **Rule-provenance CLASSES stay as they are, to be renamed `basis` with their readers:** geospatial `geometry.rs` `DerivedRel.confidence` ("certain" / "derived"), 3D `glue.rs` / `spatial.rs` ("derived"), uidocument `a11y_json.rs` / `rules.rs` / `svg.rs`. These are classes, not numbers.
- **2026-11-27, relation JSON sweep:** every relation the pipelines write was checked against the host `Relation` fields (`target_id`, `relation_type`, `discovered_via`, `graph_hops`, `verification`). No other key is being stripped.
  - `"confidence"` is REMOVED from all 18 relation-JSON sites in 13 crates (kinematics, image, CAD, audio, video, math, 3D, code, eeg, text, file_link, url_link, package_link). The host discarded every one of them.
  - The INVENTED formula `(0.3 + 0.15 × shared_count).min(0.9)` is removed from text / code / math.
  - **math (DONE, same day):** every confidence field is REMOVED: ParseResult, MathProperty, ProofAnalysis, ProofStep, VerificationResult (the invented 0.90 / 0.40), MathAnalysisResult, MathGraphNode, SemanticAnnotation, GraphMetadata.verification_confidence, and the unread query `min_confidence`. Their values were placeholders (1.0 / 0.0) or invented (0.9 / 0.95 in tests); none was read except to copy it into another confidence field. The dead resolver tuple lost its constant 1.0.
- **audio (DONE 2026-11-27):**
  - **Removed:** every confidence placeholder (1.0 / 0.0), the invented segment mapping `|dB − threshold| / 20` and the noise-spike `excess / 30` (`excess_db` stays as the measured property). Also `language_confidence` and both unread or unneeded `min_confidence` query filters. Node / edge weights are now 1.0 (present).
  - **Measured values renamed to what they are:** `tempo_autocorr_ratio` (was tempo_confidence), `key_profile_r` (was key_confidence), `ChordEvent.template_r` and `MusicSection.boundary_novelty` (my chords / sections port earlier today had put them in `confidence`).
- **Remaining crates:** video (field 11), image (`min_confidence` filters node confidence), and the consciousness rows (LAST, per the operator).
- **video (DONE 2026-11-27):**
  - `Scene.confidence` becomes `cut_score: Option<f32>`: the MEASURED ffmpeg scene score of the opening cut; None for scene 1, where the old 1.0 was not a score. It is carried into the node properties.
  - The keyframe score moves to the node property `keyframe_score`.
  - **Removed:** every other confidence (Shot, DetectedObject, ObjectTrack.avg_confidence, ObjectAppearance, TimestampedBox, AudioSegment, VideoGraphNode, SemanticAnnotation), the silence segment's 1.0, and both `min_confidence` query filters. Weights are 1.0 (present).
- **image (DONE 2026-11-27):**
  - Every confidence field is removed: DetectedObject, ImageRegion, TextRegion, WordBox, DetectedFace, FaceLandmark, ImageGraphNode, SemanticAnnotation. There is no detector in the crate; these were only set in tests or as 1.0.
  - The `(conf: …)` content strings and both `min_confidence` filters are removed. Weights are 1.0.
  - **Found:** the test `assert_eq!(a.confidence, 0.5)` referenced the analysis field removed on 2026-11-26, so it would not have compiled. Removed.

## Host inventory (2026-11-27): 84 non-consciousness lines. Deferred to the coordinated HOST + UI pass (UI last, per the operator)
| struct | where | note |
|---|---|---|
| CrossModalPair.confidence | src/cross_modal_index.rs:39 | copied from `rel.confidence` (retired, reads 0.0): remove |
| AMTBranchSummary / AMTRelationSummary / AMTNode / AMTRelation | src/orchestrator/mod.rs:609–719 | AMT node confidence = `verified ? 1 : 0` duplicates `verified`: remove; UI graphViewTypes / graphViewData / NodeDetailPanel read it |
| ExtractedEntity / OrchKnowledgeRef | src/orchestrator/mod.rs:826 / 865 | the mirror of the text crate fields removed today: remove |
| TaskRecommendation.confidence | src/types/ui.rs:277 | UI type: decide with the task-recommendation review |
| PatternInfo.confidence | src/types/container.rs:1143 | read the writers first |
| ToneProfile.confidence | src/types/container.rs:1521 | CONSCIOUSNESS (last): rename to `assertiveness` |
| task GateDecision.confidence | src/task/mod.rs:148 | read first: gates are yes / no |
- **eeg (DONE 2026-11-30, `c1ffb93`):** removed RecordingQuality / QualityIssue (overall / good-data / artifact scores), ChannelInfo.quality_score, EEGEvent / SleepStage / graph-node / annotation confidence, both min_confidence filters, and the invented depth → quality table (0.70 – 0.95).
  - They were NaN, constants or invented.
  - NaN serialised as null made CreateGraph FAIL for every native EEG reader (EDF / BDF / GDF / BrainVision / EEGLAB). Fixed by removing the fields; a deserializer that kept them was NOT adopted.
