//! SoundReconstructionPipeline — Pipeline #110
//!
//! Species vocalization reconstruction, sound source modeling, acoustic scene
//! analysis, and bioacoustic event identification from passive audio recordings.
//!
//! DISTINCT FROM:
//!   - Audio (103): raw audio reconstruction (speech, music, environments).
//!     Sound Reconstruction (110) specializes in BIOACOUSTICS:
//!     - Species-specific call identification (birds, cetaceans, bats, insects)
//!     - Vocalization unit decomposition (syllables, notes, call types)
//!     - Cross-species acoustic signature libraries
//!     - Echolocation pulse analysis
//!     - Active acoustic scene reconstruction from multiple sources
//!   - Active Sonar (125): active ranging; 110 is passive species-focused.
//!
//! CROSS-LINKS:
//!   103 (Audio)    → raw waveform feeds into vocalization extraction
//!   111 (Bio)      → species identification validates biology nodes
//!   117 (Geo)      → call recordings placed on geographic map
//!   125 (Sonar)    → marine vocalization feeds sonar bio detection
//!   114 (Thermal)  → thermal activity correlated with acoustic activity
//!
//! STORAGE: ZSEI containers under /Modalities/SoundReconstruction/

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
mod modulation; // 2026-12-03: envelope modulation measurement
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

#[path = "../../shared/acoustics.rs"]
mod acoustics;
mod wav_meta; // 2026-12-16: recording time / position a WAV states (bext, GUANO)
mod tonal;   // 2026-12-14: tonal contours (whistles) that the energy detector cannot see

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SoundReconstructionAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// MEASURE a WAV recording (written 2026-11-24): native, real descriptors per window (level, centroid, flatness, tilt, onset rate, harmonic ratio, F0) — the same record fields the baseline/taxonomy
    /// uses, spec-versioned. No species/class claim is made here (that needs a trained detector or a confirmed label); each window gets only a MEASURED descriptor domain hint. `max_windows` evenly spread.
    Describe { file_path: String, #[serde(default)] window_s: Option<f32>, #[serde(default)] max_windows: Option<usize>, #[serde(default)] speech: Option<bool>, #[serde(default)] bands: Option<Vec<String>> },
    /// Full analysis of an audio recording for bioacoustic content
    Analyze {
        data: SoundDataSource,
        detect_vocalizations: bool,
        identify_species: bool,
        decompose_units: bool,
        reconstruct_scene: bool,
        extract_signatures: bool,
        /// whistle tracker thresholds: dB above each bin's own median, and the shortest contour kept (seconds). Absent = the defaults the tracker started from.
        #[serde(default)]
        tonal_snr_db: Option<f64>,
        #[serde(default)]
        tonal_min_duration_s: Option<f64>,
        /// frequencies the tracker looks in, Hz (lowest, highest): the band of the sound sought (a bottlenose whistle lies below about 30 kHz; the recording's Nyquist is far higher). Absent = every bin.
        #[serde(default)]
        tonal_band_hz: Option<(f64, f64)>,
    },
    /// Create graph from analysis result
    CreateGraph {
        analysis: SoundAnalysisResult,
        project_id: u64,
        /// 2026-12-03: judge measured amplitude modulations (strength-N yes/no); the host sets it
        #[serde(default)]
        judge: bool,
    },
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass rebuilds the graph with the
    /// judge on under the same id and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph {
        graph_id: u64,
        #[serde(default)]
        judge: bool,
    },
    /// Update graph with new detections
    UpdateGraph {
        graph_id: u64,
        new_events: Vec<SoundEventUpdate>,
        project_id: u64,
    },
    /// Detect all sound events in a waveform
    DetectSoundEvents {
        waveform: Vec<f32>,
        sample_rate_hz: u32,
        detector: SoundEventDetector,
        threshold_db: f32,
        min_duration_ms: f32,
        max_duration_ms: f32,
    },
    /// Identify species from a detected vocalization
    IdentifySpecies {
        vocalization: VocalizationData,
        context: BioacousticContext,
        reference_library: Option<String>,
    },
    /// Decompose a call sequence into individual vocalization units
    DecomposeCall {
        recording_segment: Vec<f32>,
        sample_rate_hz: u32,
        species_hint: Option<String>,
        decomposition_method: DecompositionMethod,
    },
    /// Reconstruct the acoustic scene: source positions, propagation paths
    ReconstructScene {
        graph_id: u64,
        array_data: Option<MicrophoneArrayData>,
        environment: AcousticEnvironment,
    },
    /// Extract and characterize acoustic signatures per species/source
    ExtractSignatures {
        graph_id: u64,
        target_classes: Vec<String>,
    },
    /// Classify echolocation pulses (bats, toothed whales)
    ClassifyEcholocation {
        pulse_waveform: Vec<f32>,
        sample_rate_hz: u32,
        taxon_group: EcholocationGroup,
    },
    /// Analyze song / call repertoire for a detected individual
    AnalyzeRepertoire {
        graph_id: u64,
        individual_id: u64,
        method: RepertoireMethod,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: SoundGraphQuery,
    },
    /// Get full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: SoundSemanticHook,
    },
    /// Export products
    ExportProduct {
        graph_id: u64,
        format: SoundExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: SoundDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<SoundHeadlessOp>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SoundDataSource {
    /// Single audio file (WAV, FLAC, MP3, AIFF, OGG)
    AudioFile {
        file_path: String,
        channel: ChannelSelection,
    },
    /// Multiple synchronized recordings (microphone array or distributed sensors)
    ArrayFiles {
        files: Vec<String>,
        microphone_positions_m: Vec<[f32; 3]>,
        sync_offset_samples: Vec<i64>,
    },
    /// Audio with attached metadata (species, location, date, recorder model)
    AnnotatedFile {
        file_path: String,
        metadata: RecordingMetadata,
    },
    /// Ultrasonic recording (bats, rodents — high sample rates)
    UltrasonicFile {
        file_path: String,
        sample_rate_hz: u32,
        time_expansion_factor: f32,    // if time-expanded recording
    },
    /// Hydrophone recording (underwater)
    HydrophoneFile {
        file_path: String,
        depth_m: f32,
        hydrophone_sensitivity_dbv_upa: f32,
    },
    /// Pre-extracted spectrogram (PNG/NPZ from another system)
    SpectrogramFile {
        file_path: String,
        freq_min_hz: f32,
        freq_max_hz: f32,
        time_start_sec: f32,
        duration_sec: f32,
        db_range: (f32, f32),
    },
    /// Live stream from recording hardware
    LiveStream {
        endpoint: String,
        sample_rate_hz: u32,
        channel_count: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChannelSelection { #[default] Mono, Left, Right, Mix }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecordingMetadata {
    pub location: Option<[f64; 3]>,         // lat, lon, alt
    pub recorded_at_utc: Option<String>,
    pub recorder_model: Option<String>,
    pub microphone_type: Option<String>,
    pub habitat_type: Option<String>,
    pub weather_conditions: Option<String>,
    pub observer_notes: Option<String>,
    pub species_present_hint: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MicrophoneArrayData {
    pub element_count: u32,
    pub element_positions_m: Vec<[f32; 3]>,
    pub inter_element_data: Vec<Vec<f32>>,   // IQ or real audio per element
    pub sample_rate_hz: u32,
}

// ─────────────────────────────────────────────────────────────────────────────
// DETECTION / ANALYSIS PARAMETERS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SoundEventDetector {
    #[default] EnergyThreshold,
    SpectralEntropy,
    BandpassEnergy { low_hz: f32, high_hz: f32 },
    MatchedFilter { template: Vec<f32> },
    NeuralDetector { model_name: String },
    CFAR,                           // constant false alarm rate (bioacoustics)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BioacousticContext {
    #[default] General,
    Avian,                          // birds
    MarineMammal,                   // cetaceans, seals, manatees
    Bat,
    Frog,
    Insect,
    Primate,
    Domestic,
    Urban,
    Coral_Reef,
    Freshwater,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DecompositionMethod {
    #[default] Praat,               // acoustic analysis tool approach
    OnsetsAndOffsets,
    SyllableSegmentation,
    PhraseSegmentation,
    NoteLevelDecomposition,
    WaveletDecomposition,
    HMM_Based,
    Neural,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AcousticEnvironment {
    #[default] Unknown,
    OpenGrassland, Forest, CoastalOcean, DeepOcean, CoralReef,
    River, Lake, Urban, Cave, Wetland, Arctic, Tropical, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EcholocationGroup { #[default] Bat, OdontoceteWhale, Dolphin, Porpoise, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RepertoireMethod { #[default] TemplateClustering, DTW, MFCC_Similarity, Spectral, Neural }

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A measured envelope modulation of one event (a measurement; whether the sound IS modulated is judged)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EventModulation {
    pub event_id: u64,
    /// strongest envelope frequency, true time base
    pub rate_hz: f64,
    pub depth: f64,
}

/// The recording an analysis was made from
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RawWaveform {
    pub path: String,
    pub sample_rate_hz: u32,
    pub channels: u32,
    pub duration_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,
    /// 2026-12-16: when the recording was made, as the source states it (never the file's modification time)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_at: Option<String>,
    /// 2026-12-16: where it was made, [latitude, longitude], as the source states it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_position: Option<[f64; 2]>,
    pub recording_duration_sec: f32,
    pub sample_rate_hz: u32,
    pub channel_count: u32,

    // SOUND EVENTS
    pub sound_events: Vec<SoundEvent>,
    /// tonal contours (time, frequency points), computed when vocalization detection is asked for; no call type or species is claimed
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tonal_contours: Vec<tonal::Contour>,
    pub background_events: Vec<BackgroundSoundEvent>,

    // VOCALIZATIONS
    pub vocalizations: Vec<Vocalization>,
    pub vocalization_units: Vec<VocalizationUnit>,

    // SPECIES
    pub species_detections: Vec<SpeciesDetection>,
    pub individual_identifications: Vec<IndividualID>,

    // ACOUSTIC SIGNATURES
    pub acoustic_signatures: Vec<AcousticSignature>,

    // ECHOLOCATION
    pub echolocation_pulses: Vec<EcholocationPulse>,
    pub echolocation_sequences: Vec<EcholocationSequence>,

    // SCENE RECONSTRUCTION
    pub source_localizations: Vec<SourceLocalization>,
    pub propagation_paths: Vec<AcousticPropagationPath>,
    pub acoustic_scene: Option<AcousticScene>,

    // AMBIENT / ENVIRONMENT
    pub ambient_noise_profile: Option<AmbientNoiseProfile>,
    pub soundscape_indices: Vec<SoundscapeIndex>,

    // METADATA
    pub recording_metadata: RecordingMetadata,
    pub processing_notes: Vec<String>,
    /// 2026-12-03: the recording this analysis was made from (set by the native file path)
    #[serde(default)]
    pub recording: Option<RawWaveform>,
    /// 2026-12-03: envelope modulation measured per event by the native file path
    #[serde(default)]
    pub modulations: Vec<EventModulation>,
}

// ─────────────────────────────────────────────────────────────────────────────
// CORE DATA TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundEvent {
    pub event_id: u64,
    pub start_sec: f32,
    pub end_sec: f32,
    pub duration_ms: f32,
    pub freq_min_hz: f32,
    pub freq_max_hz: f32,
    pub peak_freq_hz: f32,
    pub peak_amplitude_db: f32,
    pub rms_amplitude_db: f32,
    pub event_type: SoundEventType,
    #[serde(default)]
    pub biotic: Option<bool>,       // biotic vs abiotic source; absent = not determined (nothing here can tell)
    pub source_direction_deg: Option<f32>,  // if array available
    pub channel: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SoundEventType {
    #[default] Unknown,
    Vocalization, Echolocation, Impact, Rustling, Wind,
    Rain, Water, Machinery, Vehicle, Anthropogenic, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BackgroundSoundEvent {
    pub event_id: u64,
    pub start_sec: f32,
    pub end_sec: f32,
    pub source_type: String,        // "wind", "rain", "traffic", "river", etc.
    pub amplitude_db: f32,
    pub dominant_freq_hz: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Vocalization {
    pub vocalization_id: u64,
    pub species_id: Option<u64>,
    pub individual_id: Option<u64>,
    pub start_sec: f32,
    pub end_sec: f32,
    pub duration_ms: f32,
    pub call_type: CallType,
    pub call_subtype: Option<String>,   // species-specific call designation
    pub freq_min_hz: f32,
    pub freq_max_hz: f32,
    pub peak_freq_hz: f32,
    pub amplitude_db: f32,
    pub snr_db: f32,
    pub unit_ids: Vec<u64>,            // component vocalization units
    pub behavioral_context: BehavioralContext,
    pub response_to_id: Option<u64>,   // id of vocalization this is a response to
    pub source_direction_deg: Option<f32>,
    pub source_distance_m: Option<f32>,
    pub acoustic_signature_id: Option<u64>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CallType {
    #[default] Unknown,
    // Universal
    Contact, Alarm, Distress, Aggressive, Social,
    Territorial, Mating_Advertisement, Solicitation,
    Begging, Food_Call, Warning, Play,
    // Avian-specific
    Song, Call, Subsong, Flight_Call, Dawn_Song,
    // Cetacean-specific
    Click, Whistle, Burst_Pulse, Song_Cetacean,
    // Bat-specific
    Echolocation_Pulse, Social_Call, Feeding_Buzz,
    // Amphibian
    Advertisement_Call, Release_Call, Satellite_Call,
    // Insect
    Stridulation, Substrate_Vibration,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BehavioralContext {
    #[default] Unknown, Foraging, Roosting, Traveling, Socializing,
    Mating, Nesting, Vigilance, Fleeing, Resting, Feeding, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VocalizationUnit {
    pub unit_id: u64,
    pub vocalization_id: u64,
    pub unit_type: VocalizationUnitType,
    pub start_sec: f32,
    pub end_sec: f32,
    pub duration_ms: f32,
    pub freq_start_hz: f32,
    pub freq_end_hz: f32,
    pub peak_freq_hz: f32,
    pub freq_modulation_hz_per_ms: Option<f32>,  // sweep rate (+ up, - down)
    pub amplitude_db: f32,
    pub inter_unit_gap_ms: Option<f32>,           // gap to next unit
    pub unit_index: u32,                          // position within call sequence
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VocalizationUnitType {
    #[default] Unknown,
    Syllable, Note, Phrase, Pulse, Element,
    // Spectral shapes
    Upswept, Downswept, Sinusoidal, Harmonic,
    Noisy, Tonal, Broadband, Narrowband,
    FrequencyModulated, AmplitudeModulated,
    // Echolocation
    FM_Pulse, CF_Pulse, FM_CF_Pulse, QCFM_Pulse,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpeciesDetection {
    pub detection_id: u64,
    pub common_name: String,
    pub scientific_name: String,
    pub taxonomic_group: TaxonomicGroup,
    pub first_detection_sec: f32,
    pub last_detection_sec: f32,
    pub detection_count: u32,
    pub vocalization_ids: Vec<u64>,
    pub detection_method: DetectionMethod,
    pub detection_note: String,             // replaces confidence
    pub geographic_range_note: Option<String>,
    pub conservation_status: Option<String>,  // IUCN status
    pub acoustic_signature_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TaxonomicGroup {
    #[default] Unknown,
    Aves, Mammalia, Reptilia, Amphibia, Insecta,
    Cetacea, Chiroptera, Rodentia, Primate,
    Pisces, Arthropoda, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DetectionMethod {
    #[default] TemplateMatching, SpectralAnalysis, MFCC_Matching,
    NeuralClassifier, HumanAnnotation, DTW, PCA_Clustering, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IndividualID {
    pub individual_id: u64,
    pub species_id: u64,
    pub vocalization_ids: Vec<u64>,
    pub estimated_age_class: Option<String>,    // "juvenile", "adult", "subadult"
    pub estimated_sex: Option<String>,          // "male", "female", "unknown"
    pub identity_note: String,
    pub first_heard_sec: f32,
    pub last_heard_sec: f32,
    pub total_call_count: u32,
    pub home_bearing_deg: Option<f32>,          // direction to individual if localized
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AcousticSignature {
    pub signature_id: u64,
    pub species_name: Option<String>,
    pub call_type: Option<CallType>,
    pub source_class: Option<String>,           // "bird", "bat", "cetacean", etc.; None when no source is stated (2026-12-16: was a made-up "unknown")
    pub characteristic_frequencies_hz: Vec<f32>,
    pub freq_min_hz: Option<f32>,
    pub freq_max_hz: Option<f32>,
    pub typical_duration_ms: Option<f32>,
    pub typical_unit_count: Option<u32>,
    pub inter_call_interval_ms: Option<f32>,
    pub mfcc_vector: Vec<f32>,                  // 13-39 MFCC coefficients for matching
    pub spectrogram_template: Vec<Vec<f32>>,    // time × freq template (compact)
    pub library_name: Option<String>,
    pub library_match_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EcholocationPulse {
    pub pulse_id: u64,
    pub sequence_id: Option<u64>,
    pub start_sec: f32,
    pub duration_ms: f32,
    pub pulse_type: EcholocationPulseType,
    pub freq_start_hz: f32,
    pub freq_end_hz: f32,
    pub peak_freq_hz: f32,
    pub characteristic_freq_hz: Option<f32>,  // CF component if present
    pub sweep_rate_khz_ms: Option<f32>,
    pub pulse_interval_ms: Option<f32>,        // IPP to previous pulse
    pub amplitude_db: f32,
    pub harmonics: Vec<f32>,                   // fundamental + overtones in Hz
    pub species_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EcholocationPulseType {
    #[default] Unknown,
    FM,             // frequency modulated
    CF,             // constant frequency
    FM_CF,          // FM-CF compound
    QCFM,           // quasi-constant frequency modulated
    Click,          // broadband click (dolphins/sperm whales)
    MultiHarmonic,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EcholocationSequence {
    pub sequence_id: u64,
    pub species_id: Option<u64>,
    pub start_sec: f32,
    pub end_sec: f32,
    pub pulse_ids: Vec<u64>,
    pub sequence_type: EcholocationSequenceType,
    pub pulse_interval_mean_ms: f32,
    pub pulse_interval_trend: PulseIntervalTrend,
    pub target_detected: bool,
    pub call_rate_per_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EcholocationSequenceType {
    #[default] Search, Approach, FeedingBuzz, Social, Unknown
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PulseIntervalTrend {
    #[default] Stable, Decreasing, Increasing, Variable
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SourceLocalization {
    pub localization_id: u64,
    pub vocalization_id: Option<u64>,
    pub sound_event_id: Option<u64>,
    pub estimated_position_m: [f32; 3],        // x, y, z in sensor-centric coords
    pub geo_location: Option<[f64; 3]>,         // lat, lon, alt if georeferenced
    pub position_uncertainty_m: f32,
    pub bearing_deg: f32,
    pub elevation_deg: f32,
    pub estimated_distance_m: f32,
    pub method: LocalizationMethod,
    pub timestamp_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LocalizationMethod {
    #[default] TDOA, Beamforming, Inverse_Square_Amplitude, Triangulation, Single_Sensor_Estimate
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AcousticPropagationPath {
    pub path_id: u64,
    pub source_id: Option<u64>,
    pub source_position_m: [f32; 3],
    pub receiver_position_m: [f32; 3],
    pub distance_m: f32,
    pub propagation_loss_db: f32,
    pub delay_ms: f32,
    pub medium: PropagationMedium,
    pub reflections: Vec<ReflectionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PropagationMedium { #[default] Air, Water, Substrate }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReflectionInfo {
    pub surface_type: String,       // "ground", "water_surface", "vegetation", "building"
    pub reflection_loss_db: f32,
    pub delay_offset_ms: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AcousticScene {
    pub scene_id: u64,
    pub active_sources: Vec<String>,    // species or source types present
    pub dominant_source: Option<String>,
    pub acoustic_complexity_index: Option<f32>, // ACI
    pub bioacoustic_index: Option<f32>,  // BI
    pub normalized_difference_soundscape_index: Option<f32>, // NDSI
    pub soundscape_description: String,
    pub source_count: u32,
    pub overlap_events_count: u32,      // simultaneously overlapping calls
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AmbientNoiseProfile {
    pub profile_id: u64,
    pub noise_floor_db: f32,
    pub spectral_noise_profile: Vec<(f32, f32)>,   // (freq_hz, level_db)
    pub dominant_noise_source: String,
    pub anthropogenic_fraction: f32,                // 0.0–1.0
    pub frequency_range_usable_hz: (f32, f32),     // frequencies above noise floor
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundscapeIndex {
    pub index_id: u64,
    pub index_name: String,             // "ACI", "BI", "NDSI", "ADI", "H", etc.
    pub value: f32,
    pub time_window_sec: f32,
    pub frequency_range_hz: (f32, f32),
    pub interpretation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VocalizationData {
    pub waveform: Vec<f32>,
    pub sample_rate_hz: u32,
    pub start_time_sec: f32,
    pub spectral_features: Option<SpectralFeatures>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectralFeatures {
    pub mfcc: Vec<f32>,            // 13 coefficients
    pub spectral_centroid_hz: f32,
    pub spectral_bandwidth_hz: f32,
    pub spectral_rolloff_hz: f32,
    pub zero_crossing_rate: f32,
    pub chroma_vector: Vec<f32>,   // 12 chroma bins
    pub mel_spectrogram: Vec<Vec<f32>>,  // time × mel_bands
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundEventUpdate {
    pub event_type: String,
    pub vocalization: Option<Vocalization>,
    pub species_detection: Option<SpeciesDetection>,
    pub timestamp_sec: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SoundNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] SoundScene,              // root: entire recording/analysis
    SoundEventNode,                     // detected sound event (generic)
    VocalizationNode,                   // characterized vocalization
    VocalizationUnitNode,               // syllable / note / pulse
    SpeciesNode,                        // detected species
    IndividualNode,                     // identified individual
    AcousticSignatureNode,              // reference or extracted signature
    EcholocationPulseNode,              // single echolocation pulse
    EcholocationSequenceNode,           // pulse train / buzz
    SourceLocalizationNode,             // 3D position of sound source
    PropagationPathNode,                // acoustic propagation path
    AcousticSceneNode,                  // scene-level characterization
    AmbientNoiseNode,                   // background noise profile
    SoundscapeIndexNode,                // ecological index (ACI, BI, etc.)
    BackgroundEventNode,                // non-biotic sound
    TemporalContextNode,                // dawn chorus, dusk activity, etc.
    GeographicLocationNode,             // geo-referenced sensor position
    RecordingMetadataNode,              // recorder / site metadata
    /// 2026-12-03: a measured and judged amplitude modulation
    ModulationNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundGraphNode {
    pub node_id: u64,
    pub node_type: SoundNodeType,
    pub content: String,

    // SOUND-SPECIFIC PAYLOAD
    pub start_sec: Option<f32>,
    pub end_sec: Option<f32>,
    pub duration_ms: Option<f32>,
    pub freq_min_hz: Option<f32>,
    pub freq_max_hz: Option<f32>,
    pub peak_freq_hz: Option<f32>,
    pub amplitude_db: Option<f32>,
    pub snr_db: Option<f32>,
    pub species_name: Option<String>,
    pub call_type: Option<String>,
    pub geo_location: Option<[f64; 3]>,
    pub bearing_deg: Option<f32>,
    pub distance_m: Option<f32>,

    // UNIVERSAL NODE FIELDS (Section B.2)
    pub provisional: bool,
    pub provisional_status: ProvisionalStatus,
    pub materialized_path: Option<String>,
    pub created_by_step: Option<u32>,
    pub updated_by_step: Option<u32>,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    pub keywords: Vec<String>,
    pub embedding_hint: Option<String>,
    pub hotness_score: f32,
    pub source_chunk_index: Option<u32>,
    pub source_start_char: Option<usize>,
    pub source_end_char: Option<usize>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH EDGE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SoundEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── SOUND-SPECIFIC ──
    ProducedBy,                     // vocalization produced by species/individual
    ConsistsOf,                     // call consists of units
    ReconstructsTo,                 // raw waveform reconstructs to vocalization
    DerivedFromRawWaveform,         // spectrogram / feature derived from waveform
    SpeciesSpecific,                // call is species-specific signature
    ExpressesState,                 // vocalization expresses behavioral state
    ResponseTo,                     // this call is a response to another
    SameIndividualAs,               // two vocalizations from same individual
    OverlapsWith,                   // temporal overlap with another call
    PrecedesInSequence,             // next in call sequence
    PartOfEcholocationSequence,     // pulse is part of sequence
    LocalizedAt,                    // sound source localized at position
    PropagatesVia,                  // sound propagates via this path
    MaskingOf,                      // noise masks this signal
    AmplitudeModulatedBy,           // carrier modulated by envelope
    HarmonicOf,                     // harmonic relationship
    MatchesSignature,               // vocalization matches this signature

    // ── CROSS-MODAL ──
    /// Vocalization linked to species biology node (111)
    LinksToSpeciesBiology,
    /// Source position on geospatial map (117)
    PlottedOnGeoMap,
    /// Marine vocalization → sonar bio detection (125)
    MarineVocalizationToSonar,
    /// Acoustic activity correlated with thermal (114)
    CorrelatesWithThermal,
    /// Raw audio feeds from audio pipeline (103)
    FedByAudioPipeline,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: SoundEdgeType,
    pub weight: f32,
    pub provenance: EdgeProvenance,
    pub created_by_step: Option<u32>,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    pub properties: HashMap<String, serde_json::Value>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH STRUCTURE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<SoundGraphNode>,
    pub edges: Vec<SoundGraphEdge>,
    pub root_node_id: u64,
    pub state: GraphStateType,
    pub state_history: Vec<GraphStateTransition>,
    pub created_at: String, pub updated_at: String,
    pub version: u32, pub version_notes: Vec<VersionNote>,
    #[serde(default)]
    pub zero_shot_relations: Vec<semantic_relations::AcceptedRelation>,
    #[serde(default)]
    pub zero_shot_rejected: Vec<semantic_relations::RejectedRelation>,
}

// ─────────────────────────────────────────────────────────────────────────────
// QUERY / HOOKS / EXPORT / DISPLAY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SoundGraphQuery {
    NodeDetail { node_id: u64 },
    VocalizationsBySpecies { species_name: String },
    EcholocationSequences,
    SpeciesDetections,
    IndividualIdentifications,
    AcousticSignatures,
    SoundscapeIndices,
    PropagationPaths,
    CrossModalLinks { node_id: u64 },
    CallsInTimeWindow { start_sec: f32, end_sec: f32 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SoundSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SoundExportFormat {
    Raven_Selection_Table,      // Cornell Lab Raven format
    Audacity_Labels,            // Audacity label track
    GeoJSON,                    // species detections with locations
    BatLogger_CSV,              // bat call analysis format
    ARBIMON_CSV,                // Arbimon bioacoustic monitoring format
    BirdNET_CSV,                // BirdNET output format
    OBIS,                       // Ocean biodiversity format (cetaceans)
    CSV,                        // generic table
    HDF5,                       // scientific arrays
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SoundDisplayMode {
    Spectrogram,                // time-freq view
    Waveform,                   // amplitude vs time
    EventTimeline,              // call events on timeline
    SpeciesOccurrence,          // species activity chart
    EcholocationWaterfall,      // bat call display
    SoundscapeIndexChart,       // ecological indices over time
    SourceMap,                  // localized sources on spatial map
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SoundHeadlessOp {
    ReRunSpeciesID,
    ExtractAllSignatures,
    ComputeSoundscapeIndices,
    LocalizeSources { array_data: MicrophoneArrayData },
    CrossLinkToBiology { bio_graph_id: u64 },
    CrossLinkToGeo { geo_graph_id: u64 },
    ExportSelectionTable { format: SoundExportFormat },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundReconstructionOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub success: bool,
    pub graph_id: Option<u64>,
    pub graph: Option<SoundGraph>,
    pub analysis: Option<SoundAnalysisResult>,
    pub detected_events: Option<Vec<SoundEvent>>,
    pub species_identification: Option<SpeciesDetection>,
    pub decomposed_units: Option<Vec<VocalizationUnit>>,
    pub scene: Option<AcousticScene>,
    pub signatures: Option<Vec<AcousticSignature>>,
    pub echolocation_classification: Option<EcholocationPulse>,
    pub repertoire: Option<Vec<AcousticSignature>>,
    pub query_result: Option<serde_json::Value>,
    pub export_path: Option<String>,
    /// Set by the LinkToModality action (shared/link_handler.rs); None for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_result: Option<serde_json::Value>,
    pub error: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SHARED TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ProvisionalStatus { #[default] Planned, Generating, Generated, Validated, Finalized, Failed, RolledBack }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionNote {
    pub version: u32, pub note: String,
    pub step_index: Option<u32>, pub timestamp: String, pub change_type: ChangeType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType { #[default] Created, Updated, CrossLinked, EnrichedBySemantic, EnrichedByHook, RolledBack, Finalized }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeProvenance {
    #[default] Unknown,
    DerivedFromPrompt, DerivedFromChunk(u32), DerivedFromChunkGraph(u64),
    DerivedFromModalityGraph(u64), DerivedFromFile(String),
    DerivedFromAMT, DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
    DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType { #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition {
    pub from: GraphStateType, pub to: GraphStateType,
    pub timestamp: String, pub triggered_by_step: Option<u32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// PIPELINE EXECUTOR
// ─────────────────────────────────────────────────────────────────────────────

struct PipelineExecutor { zsei_path: String, prompt_pipeline_path: String }

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({
            "action": "Prompt","call_site":"sound:llm_zero_shot", "prompt": prompt,
            "max_tokens": max_tokens, "temperature": 0.05,
            "system_prompt": "Bioacoustic sound analysis. Return only valid JSON."
        });
        let result: Result<serde_json::Value, String> = (|| {
            let out = std::process::Command::new(&self.prompt_pipeline_path)
                .arg("--input").arg(input.to_string())
                .output().map_err(|e| e.to_string())?;
            serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
        })();
        capture::capture_zero_shot_call("sound", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/sound_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &SoundGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/sound_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/sound_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/sound_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<SoundGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/sound_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/sound_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
    }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

// ─────────────────────────────────────────────────────────────────────────────
// LLM-BASED ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    async fn identify_species_llm(
        &self,
        vocalizations: &[Vocalization],
        context: &BioacousticContext,
    ) -> Vec<(u64, String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.identify_species_llm_proposed(vocalizations, context).await;
        crate::judge::vote_labels("sound:species", proposed, |x| crate::judge::evidence_for(vocalizations, "vocalization_id", x.0).map(|e| (format!("{e}\ncontext: {}", crate::judge::summary_of(context)), format!("species {} ({})", x.1, x.2))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn identify_species_llm_proposed(
        &self,
        vocalizations: &[Vocalization],
        context: &BioacousticContext,
    ) -> Vec<(u64, String, String)> {
        if vocalizations.is_empty() { return vec![]; }

        let voc_list: Vec<serde_json::Value> = vocalizations.iter().map(|v| serde_json::json!({
            "vocalization_id": v.vocalization_id,
            "duration_ms": v.duration_ms,
            "freq_min_hz": v.freq_min_hz,
            "freq_max_hz": v.freq_max_hz,
            "peak_freq_hz": v.peak_freq_hz,
            "call_type": not_stated::shown(&v.call_type),
            "unit_count": v.unit_ids.len(),
            "amplitude_db": v.amplitude_db,
            "snr_db": v.snr_db,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (48 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 72;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Identify the likely species for each vocalization based on its acoustic properties.
Bioacoustic context: {:?}

Vocalizations:
{list_json}

For each vocalization, identify:
- most likely species (common name and scientific name)
- call type confirmation

Consider typical frequency ranges:
- Small passerines: 2000-8000 Hz
- Large birds: 500-3000 Hz
- Bats (insectivorous): 20000-120000 Hz
- Dolphins: 2000-150000 Hz
- Whales (baleen): 10-8000 Hz
- Frogs: 500-5000 Hz
- Crickets/katydids: 2000-20000 Hz

Return ONLY valid JSON array:
[{{
  "vocalization_id": N,
  "common_name": "species common name",
  "scientific_name": "Genus species",
  "detection_note": "brief reasoning based on frequency and duration"
}}]"#,
                        context);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&voc_list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < vocalizations.len() {
            let mut out = Box::pin(self.identify_species_llm_proposed(&vocalizations[..fit], context)).await;
            out.extend(Box::pin(self.identify_species_llm_proposed(&vocalizations[fit..], context)).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&voc_list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(voc_list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || vocalizations.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if vocalizations.len() > 1 => {
                            let mid = vocalizations.len() / 2;
                            let mut both = Box::pin(self.identify_species_llm_proposed(&vocalizations[..mid], context)).await;
                            both.extend(Box::pin(self.identify_species_llm_proposed(&vocalizations[mid..], context)).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let id = v["vocalization_id"].as_u64()?;
                        let common = v["common_name"].as_str()?.to_string();
                        let scientific = v["scientific_name"].as_str().unwrap_or("").to_string();
                        Some((id, common, scientific))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    async fn classify_call_types_llm(&self, vocalizations: &[Vocalization]) -> Vec<(u64, String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_call_types_llm_proposed(vocalizations).await;
        crate::judge::vote_labels("sound:call_type", proposed, |x| crate::judge::evidence_for(vocalizations, "vocalization_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_call_types_llm_proposed(&self, vocalizations: &[Vocalization]) -> Vec<(u64, String, String)> {
        if vocalizations.is_empty() { return vec![]; }

        let voc_list: Vec<serde_json::Value> = vocalizations.iter().map(|v| serde_json::json!({
            "vocalization_id": v.vocalization_id,
            "duration_ms": v.duration_ms,
            "freq_min_hz": v.freq_min_hz,
            "freq_max_hz": v.freq_max_hz,
            "unit_count": v.unit_ids.len(),
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (22 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 40;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify the behavioral context and call type for each vocalization.

Vocalizations:
{list_json}

Call types: Song, Contact, Alarm, Distress, Territorial, Mating_Advertisement,
Flight_Call, Begging, Warning, Whistle, Click, Stridulation, Echolocation_Pulse, Unknown.

Behavioral contexts: Foraging, Roosting, Traveling, Socializing, Mating, Nesting,
Vigilance, Fleeing, Resting, Feeding, Unknown.

Return ONLY valid JSON array:
[{{
  "vocalization_id": N,
  "call_type": "CallTypeName",
  "behavioral_context": "ContextName"
}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&voc_list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < vocalizations.len() {
            let mut out = Box::pin(self.classify_call_types_llm_proposed(&vocalizations[..fit])).await;
            out.extend(Box::pin(self.classify_call_types_llm_proposed(&vocalizations[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&voc_list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(voc_list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || vocalizations.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if vocalizations.len() > 1 => {
                            let mid = vocalizations.len() / 2;
                            let mut both = Box::pin(self.classify_call_types_llm_proposed(&vocalizations[..mid])).await;
                            both.extend(Box::pin(self.classify_call_types_llm_proposed(&vocalizations[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let id = v["vocalization_id"].as_u64()?;
                        let ct = v["call_type"].as_str()?.to_string();
                        let bc = v["behavioral_context"].as_str().filter(|b| !not_stated::is_unknown_label(b)).unwrap_or("not stated").to_string();
                        Some((id, ct, bc))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_semantic_relationships(
        &self,
        nodes: &[SoundGraphNode],
    ) -> Vec<(u64, u64, SoundEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[SoundGraphNode]) -> (Vec<(u64, u64, SoundEdgeType, String)>, semantic_relations::Validated) {
        // EVERY node is covered (doctrine audit #10, 2026-11-04): overlapping windows of 30 instead of "the first 30 nodes at 80 chars each";
        // accepted/rejected sets are merged, duplicate (from,to) legacy pairs removed.
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let mut legacy_all = Vec::new();
        let mut validated_all = semantic_relations::Validated::default();
        for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
            let (legacy, validated) = self.infer_semantic_relationships_window(&nodes[a..b]).await;
            for e in legacy {
                if !legacy_all.iter().any(|x: &_| { let x: &(u64, u64, _, String) = x; x.0 == e.0 && x.1 == e.1 }) { legacy_all.push(e); }
            }
            validated_all.accepted.extend(validated.accepted);
            validated_all.rejected.extend(validated.rejected);
        }
        // NOMINATION -> JUDGE (2026-12-16): these were written as edges after a structural check only. Each is voted on; a NO is no edge, and its accepted record goes with it (the update path persists `accepted`).
        let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
        let (legacy_all, refused) = crate::judge::vote_relations("sound:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(
        &self,
        nodes: &[SoundGraphNode],
    ) -> (Vec<(u64, u64, SoundEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }

        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id,
            "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "start_sec": n.start_sec,
            "species": n.species_name,
            "call_type": n.call_type,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these bioacoustic sound graph nodes.

Nodes:
{}

Available relationship types:
ResponseTo (call answers another), OverlapsWith (temporal overlap),
SameIndividualAs (same animal), HarmonicOf (overtone relationship),
MaskingOf (noise masks signal), MatchesSignature (matches reference),
PrecedesInSequence (sequential calls), ExpressesState (behavioral state),
Affects, CausedBy, Enables, TemporalPrecedes, DerivedFrom, SimilarTo

Also give each item "relation" (one of the relationship types above, exactly as written) and "evidence" (a short reason naming what the two nodes share).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "TypeName", "evidence": "brief"}}]"#,
            serde_json::to_string_pretty(&node_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                let items: Vec<serde_json::Value> = serde_json::from_str(&json_str).unwrap_or_default();
                let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                    "from": v["from_node_id"], "to": v["to_node_id"],
                    "relation": v["relation"], "evidence": v["evidence"],
                })).collect::<Vec<_>>()});
                let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted = Self::accepted_edge_keys(&validated);
                let legacy: Vec<(u64, u64, SoundEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_sound_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    /// E9 (2026-12-01): was "the first 30 vocalizations" (later ones were never grouped — a silent cut). GROUPING spans all items, so plain
    /// batches would split one animal into unrelated groups. Uses the established overlapping relation windows (semantic_relations::windows_for,
    /// ~half overlap, sized to the reading model) and JOINS window groups that share a vocalization (the overlap is the link): union-find over
    /// vocalization ids. Known limit (recorded in the E9 review): two groups of one animal that never share a window stay separate until a
    /// representatives pass compares groups across windows.
    async fn infer_individual_identities(&self, vocalizations: &[Vocalization]) -> Vec<Vec<u64>> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let groups = self.infer_individual_identities_proposed(vocalizations).await;
        let (singles, merged): (Vec<Vec<u64>>, Vec<Vec<u64>>) = groups.into_iter().partition(|g| g.len() < 2);
        let mut kept = crate::judge::vote_labels("sound:same_individual", merged, |g| {
            let members: Vec<String> = g.iter().filter_map(|id| crate::judge::evidence_for(vocalizations, "vocalization_id", *id)).collect();
            (members.len() == g.len()).then(|| (members.join("\n"), "all of these vocalizations come from one individual animal".to_string()))
        }, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        kept.extend(singles);
        kept
    }

    async fn infer_individual_identities_proposed(&self, vocalizations: &[Vocalization]) -> Vec<Vec<u64>> {
        if vocalizations.len() < 2 { return vec![]; }
        let sizes: Vec<usize> = vocalizations.iter().map(|_| 160).collect(); // six numeric / short fields per vocalization
        let windows = semantic_relations::windows_for(&sizes);
        if windows.len() <= 1 {
            return self.infer_individual_identities_window(vocalizations).await;
        }
        let mut parent: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        fn root(p: &mut std::collections::HashMap<u64, u64>, x: u64) -> u64 {
            let mut r = x;
            while let Some(&q) = p.get(&r) { if q == r { break; } r = q; }
            p.insert(x, r);
            r
        }
        for (a, b) in windows {
            for group in self.infer_individual_identities_window(&vocalizations[a..b]).await {
                let mut it = group.into_iter();
                let Some(first) = it.next() else { continue };
                parent.entry(first).or_insert(first);
                for v in it {
                    parent.entry(v).or_insert(v);
                    let (ra, rb) = (root(&mut parent, first), root(&mut parent, v));
                    if ra != rb { parent.insert(rb, ra); }
                }
            }
        }
        let ids: Vec<u64> = parent.keys().copied().collect();
        let mut groups: std::collections::BTreeMap<u64, Vec<u64>> = std::collections::BTreeMap::new();
        for id in ids {
            let r = root(&mut parent, id);
            groups.entry(r).or_default().push(id);
        }
        let groups: Vec<Vec<u64>> = groups.into_values().map(|mut g| { g.sort_unstable(); g }).collect();
        // REPRESENTATIVES PASS (E9 open item, 2026-12-01): groups of one animal that never shared a window are compared as GROUP summaries
        // (member count, measured mean peak frequency / bearing / duration, call types) in overlapping windows over the groups; groups the
        // model names as the same individual are joined. Summaries are measured from the members, never invented.
        if groups.len() < 2 { return groups; }
        self.join_groups_by_representatives(vocalizations, groups).await
    }

    async fn join_groups_by_representatives(&self, vocalizations: &[Vocalization], groups: Vec<Vec<u64>>) -> Vec<Vec<u64>> {
        let by_id: std::collections::HashMap<u64, &Vocalization> = vocalizations.iter().map(|v| (v.vocalization_id, v)).collect();
        let summaries: Vec<serde_json::Value> = groups.iter().enumerate().map(|(gi, g)| {
            let ms: Vec<&Vocalization> = g.iter().filter_map(|id| by_id.get(id).copied()).collect();
            let n = ms.len().max(1) as f64;
            let mean = |f: &dyn Fn(&Vocalization) -> f64| ms.iter().map(|v| f(*v)).sum::<f64>() / n;
            let bearings: Vec<f64> = ms.iter().filter_map(|v| v.source_direction_deg.map(|b| b as f64)).collect();
            let mut types: Vec<String> = ms.iter().map(|v| not_stated::shown(&v.call_type)).collect();
            types.sort();
            types.dedup();
            serde_json::json!({
                "group": gi, "members": ms.len(),
                "mean_peak_freq_hz": mean(&|v: &Vocalization| v.peak_freq_hz as f64),
                "mean_duration_ms": mean(&|v: &Vocalization| v.duration_ms as f64),
                "mean_bearing_deg": if bearings.is_empty() { serde_json::Value::Null } else { serde_json::json!(bearings.iter().sum::<f64>() / bearings.len() as f64) },
                "first_start_sec": ms.iter().map(|v| v.start_sec as f64).fold(f64::INFINITY, f64::min),
                "call_types": types,
            })
        }).collect();
        let mut parent: Vec<usize> = (0..groups.len()).collect();
        fn find(p: &mut Vec<usize>, x: usize) -> usize { let mut r = x; while p[r] != r { r = p[r]; } p[x] = r; r }
        let sizes: Vec<usize> = summaries.iter().map(|s| s.to_string().len()).collect();
        for (a, b) in semantic_relations::windows_for(&sizes) {
            if b <= a + 1 { continue; }
            let prompt = format!(r#"
These are groups of vocalizations, each group already judged to be ONE individual animal. Some groups may be the SAME individual
(recorded at different times). Same individual: consistent peak frequency, bearing, duration and call types.

Groups:
{}

Return ONLY valid JSON array of pairs of group numbers that are the same individual (empty array when none):
[[g1, g2], ...]"#,
                serde_json::to_string_pretty(&summaries[a..b]).unwrap_or_default());
            let Ok(raw) = self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await else { continue };
            let json_str = Self::extract_json_array(&raw);
            for pair in serde_json::from_str::<Vec<Vec<u64>>>(&json_str).unwrap_or_default() {
                let [x, y] = pair[..] else { continue };
                let (x, y) = (x as usize, y as usize);
                // only groups that were in THIS window can be joined by it
                if x < a || x >= b || y < a || y >= b || x == y { continue; }
                let (rx, ry) = (find(&mut parent, x), find(&mut parent, y));
                if rx != ry { parent[ry] = rx; }
            }
        }
        let mut joined: std::collections::BTreeMap<usize, Vec<u64>> = std::collections::BTreeMap::new();
        for gi in 0..groups.len() {
            let r = find(&mut parent, gi);
            joined.entry(r).or_default().extend(groups[gi].iter().copied());
        }
        joined.into_values().map(|mut g| { g.sort_unstable(); g.dedup(); g }).collect()
    }

    async fn infer_individual_identities_window(&self, vocalizations: &[Vocalization]) -> Vec<Vec<u64>> {
        if vocalizations.len() < 2 { return vec![]; }

        let voc_list: Vec<serde_json::Value> = vocalizations.iter().map(|v| serde_json::json!({
            "vocalization_id": v.vocalization_id,
            "start_sec": v.start_sec,
            "peak_freq_hz": v.peak_freq_hz,
            "duration_ms": v.duration_ms,
            "call_type": not_stated::shown(&v.call_type),
            "bearing_deg": v.source_direction_deg,
        })).collect();

        let prompt = format!(r#"
Group these vocalizations by individual animal.
Animals from the same individual tend to:
- Have consistent peak frequencies (same vocal tract)
- Come from the same bearing direction
- Have consistent call durations
- Appear at plausible movement intervals

Vocalizations:
{}

Return ONLY valid JSON array of groups (each group = one individual):
[[vocalization_id_1, vocalization_id_2, ...], [...], ...]"#,
            serde_json::to_string_pretty(&voc_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                serde_json::from_str::<Vec<Vec<u64>>>(&json_str).unwrap_or_default()
            }
            Err(_) => vec![],
        }
    }

    /// MEASURED spectral features (Welch FFT, mel filterbank + DCT) — replaces the earlier helper that indexed the TIME-domain samples as if they were a spectrum (2026-11-24 audit).
    /// An input too short to measure gives all-default values and `mfcc` empty (absent), never a fabricated number.
    fn compute_spectral_features(waveform: &[f32], sample_rate_hz: u32) -> SpectralFeatures {
        match acoustics::spectral_summary(waveform, sample_rate_hz) {
            Some(s) => SpectralFeatures {
                mfcc: s.mfcc.iter().map(|v| *v as f32).collect(),
                spectral_centroid_hz: s.centroid_hz as f32,
                spectral_bandwidth_hz: s.bandwidth_hz as f32,
                spectral_rolloff_hz: s.rolloff85_hz as f32,
                zero_crossing_rate: s.zero_crossing_rate as f32,
                chroma_vector: vec![],   // not computed (no pitch-class analysis in this engine yet) — absent, not zeros
                mel_spectrogram: vec![],
            },
            None => SpectralFeatures::default(),
        }
    }

    fn detect_events_energy(
        waveform: &[f32],
        sample_rate_hz: u32,
        threshold_db: f32,
        min_duration_ms: f32,
        max_duration_ms: f32,
    ) -> Vec<SoundEvent> {
        acoustics::detect_events(waveform, sample_rate_hz, threshold_db as f64, min_duration_ms as f64, max_duration_ms as f64).into_iter().map(Self::event_from_measured).collect()
    }

    /// A SoundEvent from a MEASURED acoustics event (band edges, peak frequency, rms and peak level all measured; `biotic` is NOT determined here, so false = "not claimed").
    fn event_from_measured(e: acoustics::Event) -> SoundEvent {
        let (lo, hi, pk) = e.spectrum.as_ref().map(|s| (s.band_lo_hz as f32, s.band_hi_hz as f32, s.peak_hz as f32)).unwrap_or((0.0, 0.0, 0.0));
        SoundEvent {
            event_id: (e.start_s * 1000.0) as u64 * 1_000_000 + (e.end_s * 1000.0) as u64,
            start_sec: e.start_s as f32, end_sec: e.end_s as f32, duration_ms: ((e.end_s - e.start_s) * 1000.0) as f32,
            freq_min_hz: lo, freq_max_hz: hi, peak_freq_hz: pk,
            peak_amplitude_db: e.peak_db as f32, rms_amplitude_db: e.rms_db as f32,
            event_type: SoundEventType::Unknown, biotic: None, source_direction_deg: None, channel: 0,
        }
    }
}

fn map_sound_edge_str(s: &str) -> SoundEdgeType {
    match s {
        "ProducedBy"                 => SoundEdgeType::ProducedBy,
        "ConsistsOf"                 => SoundEdgeType::ConsistsOf,
        "ReconstructsTo"             => SoundEdgeType::ReconstructsTo,
        "DerivedFromRawWaveform"     => SoundEdgeType::DerivedFromRawWaveform,
        "SpeciesSpecific"            => SoundEdgeType::SpeciesSpecific,
        "ExpressesState"             => SoundEdgeType::ExpressesState,
        "ResponseTo"                 => SoundEdgeType::ResponseTo,
        "SameIndividualAs"           => SoundEdgeType::SameIndividualAs,
        "OverlapsWith"               => SoundEdgeType::OverlapsWith,
        "PrecedesInSequence"         => SoundEdgeType::PrecedesInSequence,
        "PartOfEcholocationSequence" => SoundEdgeType::PartOfEcholocationSequence,
        "LocalizedAt"                => SoundEdgeType::LocalizedAt,
        "PropagatesVia"              => SoundEdgeType::PropagatesVia,
        "MaskingOf"                  => SoundEdgeType::MaskingOf,
        "HarmonicOf"                 => SoundEdgeType::HarmonicOf,
        "MatchesSignature"           => SoundEdgeType::MatchesSignature,
        "LinksToSpeciesBiology"      => SoundEdgeType::LinksToSpeciesBiology,
        "PlottedOnGeoMap"            => SoundEdgeType::PlottedOnGeoMap,
        "MarineVocalizationToSonar"  => SoundEdgeType::MarineVocalizationToSonar,
        "CorrelatesWithThermal"      => SoundEdgeType::CorrelatesWithThermal,
        "Affects"                    => SoundEdgeType::Affects,
        "CausedBy"                   => SoundEdgeType::CausedBy,
        "Enables"                    => SoundEdgeType::Enables,
        "TemporalPrecedes"           => SoundEdgeType::TemporalPrecedes,
        "TemporalFollows"            => SoundEdgeType::TemporalFollows,
        "DerivedFrom"                => SoundEdgeType::DerivedFrom,
        "SimilarTo"                  => SoundEdgeType::SimilarTo,
        "PartOf"                     => SoundEdgeType::PartOf,
        _                            => SoundEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// POST /zsei/query helper — same contract the other modality pipelines use
/// (chemistry/dna/eeg/cad/kinematics/sonar): envelope `{query, session_token}`,
/// success-gated, returns the inner `result`.
async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let client = reqwest::Client::new();
    let body = serde_json::json!({"query": query, "session_token": ""});
    let resp = client
        .post(format!("{host}/zsei/query")).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("ZSEI unreachable: {e}"))?;
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
        Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
    } else {
        Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("zsei query failed").to_string())
    }
}

/// Persist the built graph as a real ModalityGraph container (parent =
/// project) + node/edge payload file — the proven revival pattern.
async fn persist_sound_graph(graph: &mut SoundGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("sound".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Sound graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Sound", "created_at": now,
                "updated_at": now, "provenance": "sound-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["sound"], "relationships": [], "learned_associations": [], "embedding": null},
            "storage": {"db_shard_id": null, "vector_index_ref": null,
                "object_store_path": null, "compression_type": "None"},
            "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
            "integrity": {"content_hash": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
            "file_context": null, "code_context": null, "text_context": null, "external_ref": null
        }
    });
    let result = zsei_query(serde_json::json!({
        "CreateContainer": { "parent_id": graph.project_id, "container": container }
    })).await?;
    let new_id = result.get("ContainerID").and_then(|c| c.as_u64())
        .ok_or("CreateContainer returned no ContainerID")?;
    let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let rel = format!("graphs/sound_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    graph.graph_id = new_id;   // 2026-11-27 (G-EDIT fix): the FULL graph is written under the container id it is returned with, so load_graph / save_graph use this one file
    std::fs::write(&abs, serde_json::to_string_pretty(&*graph).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: SoundAnalysisResult, project_id: u64, run_judge: bool) -> SoundReconstructionOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("sound", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<SoundReconstructionOutput, String> {
    let pending = graph_enrich::read_pending("sound", graph_id)?;
    if !judge {
        return Ok(SoundReconstructionOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let SoundReconstructionAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<SoundReconstructionAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a SoundReconstructionAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("sound", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(
    executor: &PipelineExecutor,
    analysis: SoundAnalysisResult,
    project_id: u64,
    run_judge: bool,
    into_graph_id: Option<u64>,
) -> SoundReconstructionOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("sound:event_type_fill", &mut analysis.sound_events, "event_type", &["Vocalization", "Echolocation", "Impact", "Rustling", "Wind", "Rain", "Water", "Machinery", "Vehicle", "Anthropogenic"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("sound:call_type_fill", &mut analysis.vocalizations, "call_type", &["Contact", "Alarm", "Distress", "Aggressive", "Social", "Territorial", "Mating_Advertisement", "Solicitation", "Begging", "Food_Call", "Warning", "Play", "Song", "Call", "Subsong", "Flight_Call", "Dawn_Song", "Click", "Whistle", "Burst_Pulse", "Song_Cetacean", "Echolocation_Pulse", "Social_Call", "Feeding_Buzz", "Advertisement_Call", "Release_Call", "Satellite_Call", "Stridulation", "Substrate_Vibration"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("sound:behavioral_context_fill", &mut analysis.vocalizations, "behavioral_context", &["Foraging", "Roosting", "Traveling", "Socializing", "Mating", "Nesting", "Vigilance", "Fleeing", "Resting", "Feeding"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("sound:unit_type_fill", &mut analysis.vocalization_units, "unit_type", &["Syllable", "Note", "Phrase", "Pulse", "Element", "Upswept", "Downswept", "Sinusoidal", "Harmonic", "Noisy", "Tonal", "Broadband", "Narrowband", "FrequencyModulated", "AmplitudeModulated", "FM_Pulse", "CF_Pulse", "FM_CF_Pulse", "QCFM_Pulse"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("sound:pulse_type_fill", &mut analysis.echolocation_pulses, "pulse_type", &["FM", "CF", "FM_CF", "QCFM", "Click", "MultiHarmonic"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("temporal_context", "TemporalContextNode"), ("recording_position_record", "GeographicLocationNode"), ("background_events", "BackgroundEventNode")]);
    let mut supplied = supplied_records::records(&analysis, &["background_events", "channel_count", "processing_notes"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    if let Some(t) = analysis.recorded_at.as_ref().filter(|t| !t.trim().is_empty()) { supplied.push(("temporal_context".to_string(), serde_json::json!({ "recorded_at": t }))); }
    if let Some(p) = analysis.recording_position { supplied.push(("recording_position_record".to_string(), serde_json::json!({ "latitude": p[0], "longitude": p[1] }))); }
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<SoundGraphNode> = Vec::new();
    let mut edges: Vec<SoundGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT NODE ──
    let root_id = node_id;
    nodes.push(SoundGraphNode {
        node_id: root_id, node_type: SoundNodeType::SoundScene,
        content: format!(
            "Sound scene: {:.1}s sr={}Hz events={} vocs={} species={} individuals={} echoloc={}",
            analysis.recording_duration_sec, analysis.sample_rate_hz,
            analysis.sound_events.len(), analysis.vocalizations.len(),
            analysis.species_detections.len(), analysis.individual_identifications.len(),
            analysis.echolocation_sequences.len()
        ),
        materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["sound".into(), "bioacoustics".into(), "reconstruction".into()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── RECORDING METADATA NODE ──
    let meta_nid = node_id;
    nodes.push(SoundGraphNode {
        node_id: meta_nid, node_type: SoundNodeType::RecordingMetadataNode,
        content: format!("Metadata: habitat={:?} location={:?} recorder={:?}",
            analysis.recording_metadata.habitat_type,
            analysis.recording_metadata.location,
            analysis.recording_metadata.recorder_model),
        geo_location: analysis.recording_metadata.location.map(|l| [l[0], l[1], l[2]]),
        materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Metadata", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        keywords: { let mut kw = vec!["metadata".into()]; if let Some(ref h) = analysis.recording_metadata.habitat_type { kw.push(h.to_lowercase()); } kw },
        hotness_score: 0.0, ..Default::default()
    });
    edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: meta_nid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
    edge_id += 1; node_id += 1;

    // ── AMBIENT NOISE NODE ──
    if let Some(ref ambient) = analysis.ambient_noise_profile {
        let anid = node_id;
        nodes.push(SoundGraphNode {
            node_id: anid, node_type: SoundNodeType::AmbientNoiseNode,
            content: format!("Ambient: floor={:.1}dB dominant={} anthro={:.0}% usable={}–{}Hz",
                ambient.noise_floor_db, ambient.dominant_noise_source,
                ambient.anthropogenic_fraction * 100.0,
                ambient.frequency_range_usable_hz.0, ambient.frequency_range_usable_hz.1),
            amplitude_db: Some(ambient.noise_floor_db),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Ambient", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["ambient".into(), "noise".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: anid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── ACOUSTIC SCENE NODE ──
    if let Some(ref scene) = analysis.acoustic_scene {
        let snid = node_id;
        nodes.push(SoundGraphNode {
            node_id: snid, node_type: SoundNodeType::AcousticSceneNode,
            content: format!("AcousticScene: sources={} dominant={:?} ACI={:?} BI={:?} NDSI={:?}",
                scene.source_count, scene.dominant_source, scene.acoustic_complexity_index,
                scene.bioacoustic_index, scene.normalized_difference_soundscape_index),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Scene", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["acoustic-scene".into(), "soundscape".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: snid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── SOUNDSCAPE INDICES ──
    for idx in &analysis.soundscape_indices {
        let iid = node_id;
        nodes.push(SoundGraphNode {
            node_id: iid, node_type: SoundNodeType::SoundscapeIndexNode,
            content: format!("Index {}: value={:.3} window={:.0}s freq={}–{}Hz | {}",
                idx.index_name, idx.value, idx.time_window_sec,
                idx.frequency_range_hz.0, idx.frequency_range_hz.1, idx.interpretation),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Index/{}", project_id, graph_id, idx.index_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["soundscape-index".into(), idx.index_name.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: iid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── SPECIES NODES ──
    let mut species_node_ids: HashMap<u64, u64> = HashMap::new();
    for sp in &analysis.species_detections {
        let spid = node_id;
        nodes.push(SoundGraphNode {
            node_id: spid, node_type: SoundNodeType::SpeciesNode,
            content: format!("Species: {} ({}) group={} detections={} calls={}", sp.common_name, sp.scientific_name, not_stated::shown(&sp.taxonomic_group), sp.detection_count, sp.vocalization_ids.len()),
            species_name: Some(format!("{} ({})", sp.common_name, sp.scientific_name)),
            start_sec: Some(sp.first_detection_sec), end_sec: Some(sp.last_detection_sec),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Species/{}", project_id, graph_id, sp.detection_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: {
                let mut kw = vec!["species".into(), sp.common_name.to_lowercase()];
                kw.extend(sp.scientific_name.to_lowercase().split_whitespace().map(String::from));
                kw
            },
            hotness_score: 0.0,
            embedding_hint: Some(format!("species: {} scientific: {} group: {}", sp.common_name, sp.scientific_name, not_stated::shown(&sp.taxonomic_group))),
            ..Default::default()
        });
        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, detached, never slows
        // real graph construction.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let ev_project_id = project_id;
            let ev_graph_id = graph_id;
            let ev_node_id = spid;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "sound",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "SpeciesNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        species_node_ids.insert(sp.detection_id, spid);
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: spid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Species → biology cross-modal
        edges.push(SoundGraphEdge {
            edge_id, from_node: spid, to_node: spid,
            edge_type: SoundEdgeType::LinksToSpeciesBiology, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("biology")); p.insert("scientific_name".into(), serde_json::json!(&sp.scientific_name)); p },
            ..Default::default()
        });
        edge_id += 1;

        // Marine species → sonar cross-modal
        if matches!(sp.taxonomic_group, TaxonomicGroup::Cetacea) {
            edges.push(SoundGraphEdge {
                edge_id, from_node: spid, to_node: spid,
                edge_type: SoundEdgeType::MarineVocalizationToSonar, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("sonar")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── INDIVIDUAL NODES ──
    let mut individual_node_ids: HashMap<u64, u64> = HashMap::new();
    for ind in &analysis.individual_identifications {
        let iid = node_id;
        nodes.push(SoundGraphNode {
            node_id: iid, node_type: SoundNodeType::IndividualNode,
            content: format!("Individual {}: calls={} age={:?} sex={:?} bearing={:?}°",
                ind.individual_id, ind.total_call_count,
                ind.estimated_age_class, ind.estimated_sex, ind.home_bearing_deg),
            start_sec: Some(ind.first_heard_sec), end_sec: Some(ind.last_heard_sec),
            bearing_deg: ind.home_bearing_deg,
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Individual/{}", project_id, graph_id, ind.individual_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["individual".into(), "identity".into()], hotness_score: 0.0, ..Default::default()
        });
        individual_node_ids.insert(ind.individual_id, iid);
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: iid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Individual → species
        for sp in &analysis.species_detections {
            if sp.detection_id == ind.species_id {
                if let Some(&sp_nid) = species_node_ids.get(&sp.detection_id) {
                    edges.push(SoundGraphEdge { edge_id, from_node: iid, to_node: sp_nid, edge_type: SoundEdgeType::SpeciesSpecific, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
        node_id += 1;
    }

    // ── TONAL CONTOURS (2026-12-15) ── the contours the tracker measured were only a field of the analysis and never reached the graph. Each is a SoundEventNode (a measured tonal element:
    // its time span, frequency range and duration), and HarmonicOf is NOMINATED between contours whose frequencies stand in an integer ratio over the time they share (tonal::harmonic_pairs).
    let mut contour_nid: Vec<u64> = Vec::new();
    for (ci, ct) in analysis.tonal_contours.iter().enumerate() {
        let cid = node_id;
        nodes.push(SoundGraphNode {
            node_id: cid, node_type: SoundNodeType::SoundEventNode,
            content: format!("Tonal contour {}: {:.3}-{:.3} s, {:.0}-{:.0} Hz, {} frames", ci, ct.start_s, ct.end_s, ct.low_hz, ct.high_hz, ct.points.len()),
            start_sec: Some(ct.start_s as f32), end_sec: Some(ct.end_s as f32), duration_ms: Some(((ct.end_s - ct.start_s) * 1000.0) as f32),
            freq_min_hz: Some(ct.low_hz as f32), freq_max_hz: Some(ct.high_hz as f32), call_type: Some("tonal contour".to_string()),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Contour/{}", project_id, graph_id, ci)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["tonal".into(), "contour".into(), "whistle".into()], hotness_score: 0.0, ..Default::default()
        });
        contour_nid.push(cid);
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }
    // (2026-12-19; operator: nothing waits on a judge that does not exist) this edge's basis said "a judge confirms (call site 180)" and `judged: false`, and no judge for it was ever
    // written. The structural pass keeps the edge with the pending mark; the judged pass asks each pair and writes the verdict beside it (the edge stays whatever the verdict).
    let mut harmonic_questions: Vec<(usize, String)> = Vec::new();   // (the edge's place in `edges`, the question the judge is asked)
    for (i, j, k, r, frames) in tonal::harmonic_pairs(&analysis.tonal_contours) {
        let mut props = HashMap::new();
        props.insert("basis".to_string(), serde_json::json!({ "multiple": k, "median_ratio": r, "aligned_frames": frames, "rule": "nominated: median ratio within 3 % of an integer >= 2 over the shared time, every aligned frame rounding to the same integer; a judge confirms (call site 180)", "judged": false }));
        props.insert("judgement".to_string(), serde_json::Value::String(graph_enrich::PENDING_LABEL.to_string()));
        let (ca, cb) = (&analysis.tonal_contours[i], &analysis.tonal_contours[j]);
        harmonic_questions.push((edges.len(), format!("Tonal contour A: {:.3}-{:.3} s, {:.0}-{:.0} Hz. Tonal contour B: {:.3}-{:.3} s, {:.0}-{:.0} Hz. Over the {} frames in which the two share time, B's frequency is {} times A's (median ratio {:.3}; every aligned frame rounds to the same whole number).\nIs contour B a HARMONIC of contour A (an overtone of it, A being the fundamental)?", ca.start_s, ca.end_s, ca.low_hz, ca.high_hz, cb.start_s, cb.end_s, cb.low_hz, cb.high_hz, frames, k, r)));
        edges.push(SoundGraphEdge { edge_id, from_node: contour_nid[i], to_node: contour_nid[j], edge_type: SoundEdgeType::HarmonicOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: props, ..Default::default() });
        edge_id += 1;
    }
    if run_judge {
        let asks: Vec<judge::Nomination> = harmonic_questions.iter().enumerate().map(|(n, (_, q))| judge::Nomination { id: n as u64, site: "sound:harmonic_of", nominated_by: "an integer frequency ratio over the shared time (tonal::harmonic_pairs)".to_string(), question: q.clone() }).collect();
        for (n, record, yes) in judge::judge_nominations_in_order(&asks, |_site: &str, p: String| async move { executor.llm_zero_shot(&p, 20).await }).await {
            let Some((place, _)) = harmonic_questions.get(n as usize) else { continue };
            if let Some(e) = edges.get_mut(*place) { e.properties.insert("judged".to_string(), serde_json::json!(yes)); e.properties.insert("judgement".to_string(), record); }
            if !yes { judge::record_unresolved("sound:harmonic_of", &format!("the harmonic edge at place {place}"), "the ratio rule nominated a harmonic; the judge said no"); }
        }
    }

    // ── VOCALIZATION NODES ──
    let mut voc_node_ids: HashMap<u64, u64> = HashMap::new();
    for voc in &analysis.vocalizations {
        let vid = node_id;
        nodes.push(SoundGraphNode {
            node_id: vid, node_type: SoundNodeType::VocalizationNode,
            content: format!("Voc {}: {:.1}–{:.1}s dur={:.0}ms freq={:.0}–{:.0}Hz snr={:.1}dB units={}", shown_type(&voc.call_type, run_judge), voc.start_sec, voc.end_sec, voc.duration_ms, voc.freq_min_hz, voc.freq_max_hz, voc.snr_db, voc.unit_ids.len()),
            start_sec: Some(voc.start_sec), end_sec: Some(voc.end_sec),
            duration_ms: Some(voc.duration_ms),
            freq_min_hz: Some(voc.freq_min_hz), freq_max_hz: Some(voc.freq_max_hz),
            peak_freq_hz: Some(voc.peak_freq_hz),
            amplitude_db: Some(voc.amplitude_db), snr_db: Some(voc.snr_db),
            call_type: (if not_stated::is_stated(&voc.call_type) { Some(format!("{:?}",voc.call_type)) } else { None }),
            bearing_deg: voc.source_direction_deg, distance_m: voc.source_distance_m,
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Voc/{}", project_id, graph_id, voc.vocalization_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: {
                let mut kw: Vec<String> = vec!["vocalization".into()]; if not_stated::is_stated(&voc.call_type) { kw.push(format!("{:?}",voc.call_type).to_lowercase()); };
                kw.push(format!("{:.0}hz", voc.peak_freq_hz));
                kw
            },
            hotness_score: 0.0,
            ..Default::default()
        });
        voc_node_ids.insert(voc.vocalization_id, vid);
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: vid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Vocalization → species
        if let Some(sp_id) = voc.species_id {
            if let Some(&sp_nid) = species_node_ids.get(&sp_id) {
                edges.push(SoundGraphEdge { edge_id, from_node: sp_nid, to_node: vid, edge_type: SoundEdgeType::ProducedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // Vocalization → individual
        if let Some(ind_id) = voc.individual_id {
            if let Some(&ind_nid) = individual_node_ids.get(&ind_id) {
                edges.push(SoundGraphEdge { edge_id, from_node: ind_nid, to_node: vid, edge_type: SoundEdgeType::ProducedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // Response to another vocalization
        if let Some(resp_id) = voc.response_to_id {
            if let Some(&resp_nid) = voc_node_ids.get(&resp_id) {
                edges.push(SoundGraphEdge { edge_id, from_node: vid, to_node: resp_nid, edge_type: SoundEdgeType::ResponseTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // 2026-12-16: model labels (proposed, then voted strength-N) go BESIDE what the source states, never over it; only with judging on. The sound node has no property map, so the label rides in the content and a keyword.
    if run_judge && !analysis.vocalizations.is_empty() {
        for (voc_id, call_type, behaviour) in executor.classify_call_types_llm(&analysis.vocalizations).await {
            let Some(&vnid) = voc_node_ids.get(&voc_id) else { continue };
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == vnid) {
                n.content.push_str(&format!(" | judged call type: {call_type} (behavioural context: {behaviour}); model-proposed and confirmed by the strength-N yes/no (site sound:call_type), the stated call type is unchanged"));
                n.keywords.push(format!("judged-call-type:{}", call_type.to_lowercase()));
            }
        }
        // groups of vocalizations the model proposes to be ONE animal, each group confirmed as a group (site sound:same_individual): one SameIndividualAs edge per pair
        for group in executor.infer_individual_identities(&analysis.vocalizations).await {
            for (i, a) in group.iter().enumerate() {
                for b in group.iter().skip(i + 1) {
                    let (Some(&x), Some(&y)) = (voc_node_ids.get(a), voc_node_ids.get(b)) else { continue };
                    let properties = HashMap::from([("basis".to_string(), serde_json::json!("model-proposed group of vocalizations from one individual, confirmed as a group by the strength-N yes/no (site sound:same_individual)"))]);
                    edges.push(SoundGraphEdge { edge_id, from_node: x, to_node: y, edge_type: SoundEdgeType::SameIndividualAs, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
        // species identification needs a bioacoustic context, which is an INPUT of the IdentifySpecies action and not a field of the analysis: none is stated here, so none is invented and the call is not made
        supplied.push(("processing_notes".to_string(), serde_json::json!("species identification by the model was not run in the graph build: the analysis states no BioacousticContext, and none is invented")));
    }

    // Sequential ordering of vocalizations (time-ordered)
    let mut sorted_vocs: Vec<(&Vocalization, u64)> = analysis.vocalizations.iter()
        .filter_map(|v| voc_node_ids.get(&v.vocalization_id).map(|&nid| (v, nid)))
        .collect();
    sorted_vocs.sort_by(|a, b| a.0.start_sec.partial_cmp(&b.0.start_sec).unwrap_or(std::cmp::Ordering::Equal));
    for pair in sorted_vocs.windows(2) {
        let (voc_a, nid_a) = pair[0];
        let (voc_b, nid_b) = pair[1];
        if voc_b.start_sec - voc_a.end_sec < 5.0 { // within 5 seconds: sequential
            edges.push(SoundGraphEdge {
                edge_id, from_node: nid_a, to_node: nid_b,
                edge_type: SoundEdgeType::PrecedesInSequence, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("gap_sec".into(), serde_json::json!(voc_b.start_sec - voc_a.end_sec)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        // Temporal overlap detection
        if voc_b.start_sec < voc_a.end_sec {
            edges.push(SoundGraphEdge {
                edge_id, from_node: nid_a, to_node: nid_b,
                edge_type: SoundEdgeType::OverlapsWith, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("overlap_sec".into(), serde_json::json!(voc_a.end_sec - voc_b.start_sec)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── VOCALIZATION UNIT NODES ──
    for unit in analysis.vocalization_units.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let uid = node_id;
        nodes.push(SoundGraphNode {
            node_id: uid, node_type: SoundNodeType::VocalizationUnitNode,
            content: format!("Unit {} #{}: {:.0}ms {:.0}–{:.0}Hz sweep={:?}kHz/ms", shown_type(&unit.unit_type, run_judge), unit.unit_index, unit.duration_ms, unit.freq_start_hz, unit.freq_end_hz, unit.freq_modulation_hz_per_ms.map(|r| r / 1000.0)),
            start_sec: Some(unit.start_sec), end_sec: Some(unit.end_sec),
            duration_ms: Some(unit.duration_ms),
            freq_min_hz: Some(unit.freq_start_hz), freq_max_hz: Some(unit.freq_end_hz),
            peak_freq_hz: Some(unit.peak_freq_hz), amplitude_db: Some(unit.amplitude_db),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Unit/{}", project_id, graph_id, unit.unit_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["unit".into()]; if not_stated::is_stated(&unit.unit_type) { __kw.push(format!("{:?}", unit.unit_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        if let Some(&parent_vid) = voc_node_ids.get(&unit.vocalization_id) {
            edges.push(SoundGraphEdge { edge_id, from_node: parent_vid, to_node: uid, edge_type: SoundEdgeType::ConsistsOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── ACOUSTIC SIGNATURES ──
    let mut sig_node_ids: HashMap<u64, u64> = HashMap::new();
    for sig in &analysis.acoustic_signatures {
        let sid = node_id;
        nodes.push(SoundGraphNode {
            node_id: sid, node_type: SoundNodeType::AcousticSignatureNode,
            content: format!("Signature: source={} call={} freq={:?}–{:?}Hz dur={:?}ms units={:?}",
                sig.source_class.as_deref().unwrap_or("not stated"), sig.call_type.as_ref().map(|c| not_stated::shown(c)).unwrap_or_else(|| "not stated".to_string()),
                sig.freq_min_hz, sig.freq_max_hz,
                sig.typical_duration_ms, sig.typical_unit_count),
            species_name: sig.species_name.clone(),
            call_type: sig.call_type.as_ref().map(|c| format!("{:?}", c)),
            freq_min_hz: sig.freq_min_hz, freq_max_hz: sig.freq_max_hz,
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Signature/{}", project_id, graph_id, sig.signature_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: {
                let mut kw: Vec<String> = vec!["signature".into()];
                if let Some(sc) = &sig.source_class { kw.push(sc.to_lowercase()); }
                if let Some(ref sn) = sig.species_name { kw.push(sn.to_lowercase()); }
                kw
            },
            hotness_score: 0.0, ..Default::default()
        });
        sig_node_ids.insert(sig.signature_id, sid);
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Signature → species node
        if let Some(ref sp_name) = sig.species_name {
            for sp in &analysis.species_detections {
                if &sp.common_name == sp_name || sp.scientific_name.contains(sp_name.as_str()) {
                    if let Some(&sp_nid) = species_node_ids.get(&sp.detection_id) {
                        edges.push(SoundGraphEdge { edge_id, from_node: sid, to_node: sp_nid, edge_type: SoundEdgeType::SpeciesSpecific, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        edge_id += 1;
                    }
                }
            }
        }
        node_id += 1;
    }

    // Vocalizations → matching signatures
    for voc in &analysis.vocalizations {
        if let Some(sig_id) = voc.acoustic_signature_id {
            if let (Some(&voc_nid), Some(&sig_nid)) = (voc_node_ids.get(&voc.vocalization_id), sig_node_ids.get(&sig_id)) {
                edges.push(SoundGraphEdge { edge_id, from_node: voc_nid, to_node: sig_nid, edge_type: SoundEdgeType::MatchesSignature, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // ── ECHOLOCATION SEQUENCES ──
    let mut echo_seq_node_ids: HashMap<u64, u64> = HashMap::new();
    for seq in &analysis.echolocation_sequences {
        let esid = node_id;
        nodes.push(SoundGraphNode {
            node_id: esid, node_type: SoundNodeType::EcholocationSequenceNode,
            content: format!("EchoSeq {:?}: {:.1}–{:.1}s pulses={} ippi={:.1}ms rate={:.0}/s target={}",
                seq.sequence_type, seq.start_sec, seq.end_sec,
                seq.pulse_ids.len(), seq.pulse_interval_mean_ms,
                seq.call_rate_per_sec, seq.target_detected),
            start_sec: Some(seq.start_sec), end_sec: Some(seq.end_sec),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/EchoSeq/{}", project_id, graph_id, seq.sequence_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["echolocation".into(), "bat".into(), format!("{:?}", seq.sequence_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        echo_seq_node_ids.insert(seq.sequence_id, esid);
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: esid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Sequence → species
        if let Some(sp_id) = seq.species_id {
            if let Some(&sp_nid) = species_node_ids.get(&sp_id) {
                edges.push(SoundGraphEdge { edge_id, from_node: sp_nid, to_node: esid, edge_type: SoundEdgeType::ProducedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── ECHOLOCATION PULSE NODES ──
    for pulse in analysis.echolocation_pulses.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let pid = node_id;
        nodes.push(SoundGraphNode {
            node_id: pid, node_type: SoundNodeType::EcholocationPulseNode,
            content: format!("EchoPulse {}: {:.1}ms {:.0}–{:.0}kHz peak={:.0}kHz ippi={:?}ms", shown_type(&pulse.pulse_type, run_judge), pulse.duration_ms, pulse.freq_start_hz / 1000.0, pulse.freq_end_hz / 1000.0, pulse.peak_freq_hz / 1000.0, pulse.pulse_interval_ms),
            start_sec: Some(pulse.start_sec), duration_ms: Some(pulse.duration_ms),
            freq_min_hz: Some(pulse.freq_start_hz), freq_max_hz: Some(pulse.freq_end_hz),
            peak_freq_hz: Some(pulse.peak_freq_hz), amplitude_db: Some(pulse.amplitude_db),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Pulse/{}", project_id, graph_id, pulse.pulse_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["echolocation".into(), "pulse".into()]; if not_stated::is_stated(&pulse.pulse_type) { __kw.push(format!("{:?}", pulse.pulse_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        // Pulse → sequence
        if let Some(seq_id) = pulse.sequence_id {
            if let Some(&seq_nid) = echo_seq_node_ids.get(&seq_id) {
                edges.push(SoundGraphEdge { edge_id, from_node: seq_nid, to_node: pid, edge_type: SoundEdgeType::PartOfEcholocationSequence, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── SOURCE LOCALIZATIONS ──
    for loc in &analysis.source_localizations {
        let lid = node_id;
        nodes.push(SoundGraphNode {
            node_id: lid, node_type: SoundNodeType::SourceLocalizationNode,
            content: format!("Localization [{:?}]: bearing={:.1}° el={:.1}° dist={:.1}m err={:.1}m t={:.1}s",
                loc.method, loc.bearing_deg, loc.elevation_deg,
                loc.estimated_distance_m, loc.position_uncertainty_m, loc.timestamp_sec),
            geo_location: loc.geo_location.map(|l| l),
            bearing_deg: Some(loc.bearing_deg), distance_m: Some(loc.estimated_distance_m),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Loc/{}", project_id, graph_id, loc.localization_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["localization".into(), "source".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: lid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Localization → vocalization
        if let Some(voc_id) = loc.vocalization_id {
            if let Some(&voc_nid) = voc_node_ids.get(&voc_id) {
                edges.push(SoundGraphEdge { edge_id, from_node: voc_nid, to_node: lid, edge_type: SoundEdgeType::LocalizedAt, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // Cross-modal: localization → geospatial map
        if loc.geo_location.is_some() {
            edges.push(SoundGraphEdge {
                edge_id, from_node: lid, to_node: lid,
                edge_type: SoundEdgeType::PlottedOnGeoMap, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── PROPAGATION PATH NODES ──
    for path in &analysis.propagation_paths {
        let pid = node_id;
        nodes.push(SoundGraphNode {
            node_id: pid, node_type: SoundNodeType::PropagationPathNode,
            content: format!("AcousticPath [{:?}]: {:.1}m loss={:.1}dB delay={:.1}ms reflections={}",
                path.medium, path.distance_m, path.propagation_loss_db,
                path.delay_ms, path.reflections.len()),
            distance_m: Some(path.distance_m),
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/PropPath/{}", project_id, graph_id, path.path_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["propagation".into(), format!("{:?}", path.medium).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── SOUND EVENT NODES (generic) ──
    for ev in analysis.sound_events.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let eid = node_id;
        nodes.push(SoundGraphNode {
            node_id: eid, node_type: SoundNodeType::SoundEventNode,
            content: format!("SoundEvent {}: {:.1}–{:.1}s {:.0}–{:.0}Hz peak={:.1}dB biotic={:?}", shown_type(&ev.event_type, run_judge), ev.start_sec, ev.end_sec, ev.freq_min_hz, ev.freq_max_hz, ev.peak_amplitude_db, ev.biotic),
            start_sec: Some(ev.start_sec), end_sec: Some(ev.end_sec),
            duration_ms: Some(ev.duration_ms), freq_min_hz: Some(ev.freq_min_hz),
            freq_max_hz: Some(ev.freq_max_hz), amplitude_db: Some(ev.peak_amplitude_db),
            bearing_deg: ev.source_direction_deg,
            materialized_path: Some(format!("/Modalities/SoundReconstruction/Project_{}/Graph_{}/Event/{}", project_id, graph_id, ev.event_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["sound-event".into()]; if not_stated::is_stated(&ev.event_type) { __kw.push(format!("{:?}",ev.event_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: eid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── MASKING OF (2026-12-16; the definition was written BEFORE this build: docs/FUNDAMENTALS_LEDGER_2026-12-15.md, addendum "sound MaskingOf") ──
    // A masks B when they share time, A's frequency range meets B's range widened to the critical band at B's centre (ERB = 24.7 (4.37 f_kHz + 1) Hz, Glasberg and Moore 1990; formula NOT verified against the paper here)
    // and A's stated peak level is above B's. Nominated from stated measurements only; whether the measured level difference MASKS depends on tone / noise / listener, so it is a JUDGEMENT: the edge exists only after the
    // strength-N yes/no says so (site sound:masking_of, the pair's numbers are in the question). Without judging nothing is written; the level difference is carried on the edge as a value, never a score.
    if run_judge {
        let evs: Vec<&SoundEvent> = analysis.sound_events.iter().filter(|e| e.end_sec > e.start_sec && e.freq_max_hz > e.freq_min_hz && e.peak_amplitude_db.is_finite()).collect();
        let node_of = |nodes: &Vec<SoundGraphNode>, id: u64| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Event/{}", id)))).map(|n| n.node_id);
        let mut proposals: Vec<(u64, u64, SoundEdgeType, String)> = Vec::new();
        let mut level_diff: std::collections::HashMap<(u64, u64), f64> = std::collections::HashMap::new();
        for (a_id, b_id, diff, reason) in masking_candidates(&evs) {
            let (Some(an), Some(bn)) = (node_of(&nodes, a_id), node_of(&nodes, b_id)) else { continue };
            level_diff.insert((an, bn), diff);
            proposals.push((an, bn, SoundEdgeType::MaskingOf, reason));
        }
        let ex = executor;
        let (kept, _refused) = {
            let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| n.content.clone());
            judge::vote_relations("sound:masking_of", proposals, describe, |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await
        };
        for (f, tn, k, reason) in kept {
            let mut properties = HashMap::new();
            properties.insert("level_difference_db".to_string(), serde_json::json!(level_diff.get(&(f, tn))));
            properties.insert("basis".to_string(), serde_json::json!(reason));
            properties.insert("judged".to_string(), serde_json::json!(true));
            edges.push(SoundGraphEdge { edge_id, from_node: f, to_node: tn, edge_type: k, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── PROPAGATES VIA (2026-12-02, relationship ledger): a path states its `source_id`; where that id is a vocalization or a sound event of THIS analysis,
    // `source —PropagatesVia→ path` (distance / delay / loss on the edge). No source id, or an id no node carries → no edge. ──
    {
        let by_suffix = |nodes: &Vec<SoundGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        for path in &analysis.propagation_paths {
            let Some(src) = path.source_id else { continue };
            let Some(pn) = by_suffix(&nodes, format!("/PropPath/{}", path.path_id)) else { continue };
            let Some(sn) = voc_node_ids.get(&src).copied().or_else(|| by_suffix(&nodes, format!("/Event/{}", src))) else { continue };
            let mut properties = HashMap::new();
            properties.insert("distance_m".to_string(), serde_json::json!(path.distance_m));
            properties.insert("delay_ms".to_string(), serde_json::json!(path.delay_ms));
            properties.insert("propagation_loss_db".to_string(), serde_json::json!(path.propagation_loss_db));
            edges.push(SoundGraphEdge { edge_id, from_node: sn, to_node: pn, edge_type: SoundEdgeType::PropagatesVia, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // 2026-12-19 (master prompt 0.13 B): the modulation nodes a judged YES makes. They are made in this block, as before (HOOK 2 below is shown them), but under shadow ids
    // (`graph_enrich::SHADOW_BASE`). Numbered inside the build they would take ids before the waveform and stated-link nodes and the supplied records, and so shift their
    // ids in the judged build — the judged pass could then not line its nodes up with the stored graph. At the end of the build they are numbered after every structural
    // node, and every edge that names one follows.
    let mut judged_modulations: Vec<SoundGraphNode> = Vec::new();
    // AmplitudeModulatedBy (2026-12-03, JUDGED): a measured modulation only nominates; the event gets the edge on a strength-N yes
    if run_judge {
        for md in &analysis.modulations {
            let suffix = format!("/Event/{}", md.event_id);
            let Some(en) = nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id) else { continue };
            let Some(ev) = analysis.sound_events.iter().find(|e| e.event_id == md.event_id) else { continue };
            let q = format!(
                "A sound event of {:.0} ms, band {:.0}-{:.0} Hz, peak {:.0} Hz. Its amplitude envelope's strongest periodicity is {:.1} Hz with modulation depth {:.3} (0 = none, 1 = full). \
                 Is this sound amplitude-modulated at that rate (a periodic modulation, not just one rise and fall of a single sound)?",
                ev.duration_ms, ev.freq_min_hz, ev.freq_max_hz, ev.peak_freq_hz, md.rate_hz, md.depth);
            let ex = executor;
            let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
            let record = judge::verdict_record("sound:amplitude_modulated", "measured envelope periodicity", &q, yes);
            if !yes { continue; }
            // 2026-12-19 (master prompt 0.13 B): the node is made under a shadow id (numbered after every structural node at the end of the build), so a YES never shifts
            // the id of a node the structural build makes; its two edges are made here as before and follow it.
            let mn = graph_enrich::SHADOW_BASE + judged_modulations.len() as u64;
            judged_modulations.push(SoundGraphNode { node_id: mn, node_type: SoundNodeType::ModulationNode, content: format!("Amplitude modulation {:.1} Hz depth {:.3}", md.rate_hz, md.depth), materialized_path: Some(format!("/Modalities/Sound/Project_{}/Graph_{}/Modulation/{}", project_id, graph_id, md.event_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["modulation".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(SoundGraphEdge { edge_id, from_node: root_id, to_node: mn, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            let mut properties = HashMap::new();
            properties.insert("judgement".to_string(), record);
            edges.push(SoundGraphEdge { edge_id, from_node: en, to_node: mn, edge_type: SoundEdgeType::AmplitudeModulatedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // RAW WAVEFORM (2026-12-03): when the analysis names its recording, what was computed from it says so
    if let Some(rec) = analysis.recording.as_ref() {
        let by = |nodes: &Vec<SoundGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<SoundGraphNode>, edges: &mut Vec<SoundGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: SoundNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Sound/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(SoundGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(SoundGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<SoundGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: SoundEdgeType, properties: HashMap<String, serde_json::Value>| {
            edges.push(SoundGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        let prop = |k: &str, v: serde_json::Value| -> HashMap<String, serde_json::Value> { [(k.to_string(), v)].into_iter().collect() };
        let wn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, SoundNodeType::RecordingMetadataNode, "Waveform".to_string(), format!("Raw waveform {} ({} Hz, {} ch, {:.2} s)", rec.path, rec.sample_rate_hz, rec.channels, rec.duration_sec));
        // vocalizations are spans of this recording: the waveform reconstructs each of them
        for v in &analysis.vocalizations {
            let Some(vn) = by(&nodes, format!("/Voc/{}", v.vocalization_id)) else { continue };
            let mut properties = prop("start_sec", serde_json::json!(v.start_sec));
            properties.insert("end_sec".to_string(), serde_json::json!(v.end_sec));
            link(&mut edges, &mut edge_id, wn, vn, SoundEdgeType::ReconstructsTo, properties);
        }
        // measurements taken from the samples
        let derived: Vec<u64> = nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::AcousticSignatureNode | SoundNodeType::SoundscapeIndexNode | SoundNodeType::AmbientNoiseNode | SoundNodeType::SoundEventNode)).map(|n| n.node_id).collect();
        for d in derived { link(&mut edges, &mut edge_id, d, wn, SoundEdgeType::DerivedFromRawWaveform, HashMap::new()); }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_error: Option<String> = None;
    let created_save = executor.save_graph(&SoundGraph {
        zero_shot_relations: vec![],
        zero_shot_rejected: vec![],
        graph_id, project_id, source_description: analysis.source_description.clone(),
        nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
        state: GraphStateType::Created,
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
    });
    if let Err(e) = created_save {
        eprintln!("sound create_graph: initial save_graph failed for graph {}: {e}", graph_id);
        save_error.get_or_insert(format!("initial save_graph: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    // 2026-12-19 (master prompt 0.13 B): the modulation nodes made under shadow ids are part of what HOOK 2 is shown, as they were when they were numbered inside the build
    let mut hook_nodes = nodes.clone();
    hook_nodes.extend(judged_modulations.iter().cloned());
    let (inferred, zs) = if run_judge { executor.infer_semantic_relationships_validated(&hook_nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid_ids: std::collections::HashSet<u64> = hook_nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid_ids.contains(&from) && valid_ids.contains(&to) && from != to {
            edges.push(SoundGraphEdge {
                edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes {
        if let Some(&d) = deg.get(&n.node_id) {
            let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.2) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
        }
    }
    // Remove self-loop cross-modal placeholder edges from final graph
    edges.retain(|e| e.from_node != e.to_node ||
        matches!(e.edge_type, SoundEdgeType::LinksToSpeciesBiology | SoundEdgeType::PlottedOnGeoMap | SoundEdgeType::MarineVocalizationToSonar | SoundEdgeType::CorrelatesWithThermal)
    );

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = SoundGraph {
        zero_shot_relations: zs_accepted,
        zero_shot_rejected: zs_rejected,
        graph_id, project_id, source_description: analysis.source_description,
        nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }],
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_error.get_or_insert(format!("supplied records not drawn: {e}"));
    }
    // 2026-12-19 (master prompt 0.13 B): the modulation nodes are numbered HERE, after every structural node (also the supplied records just drawn, which number theirs
    // after the greatest id), so a YES never shifts the id of a node the structural build makes and the judged pass lines its nodes up with the stored graph. Every edge
    // end that named a shadow id follows its node.
    if !judged_modulations.is_empty() {
        let mut next_node = final_graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
        let mut follows: HashMap<u64, u64> = HashMap::new();
        for n in &mut judged_modulations {
            follows.insert(n.node_id, next_node);
            n.node_id = next_node;
            next_node += 1;
        }
        for e in &mut final_graph.edges {
            if let Some(&id) = follows.get(&e.from_node) { e.from_node = id; }
            if let Some(&id) = follows.get(&e.to_node) { e.to_node = id; }
        }
        final_graph.nodes.append(&mut judged_modulations);
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("sound create_graph: final save_graph failed for graph {}: {e}", final_graph.graph_id);
        save_error.get_or_insert(format!("final save_graph: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("sound", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => SoundReconstructionOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error, ..Default::default() },
            Err(e) => SoundReconstructionOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_sound_graph(&mut final_graph).await {
        eprintln!("sound persist: graph built but ZSEI persistence failed: {e}");
        save_error.get_or_insert(format!("zsei persist: {e}"));
    }
    SoundReconstructionOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error, ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: SoundReconstructionAction) -> Result<SoundReconstructionOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: SoundReconstructionOutput) -> SoundReconstructionOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = SoundAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.detected_events.as_ref().filter(|v| !v.is_empty()) { a.sound_events.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.species_identification { a.species_detections.push(v.clone()); any = true; }
    if let Some(v) = out.decomposed_units.as_ref().filter(|v| !v.is_empty()) { a.vocalization_units.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.scene { a.acoustic_scene = Some(v.clone()); any = true; }
    if let Some(v) = out.signatures.as_ref().filter(|v| !v.is_empty()) { a.acoustic_signatures.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.echolocation_classification { a.echolocation_pulses.push(v.clone()); any = true; }
    if let Some(v) = out.repertoire.as_ref().filter(|v| !v.is_empty()) { a.acoustic_signatures.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: SoundReconstructionAction) -> Result<SoundReconstructionOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        SoundReconstructionAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(SoundReconstructionOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(SoundReconstructionOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        SoundReconstructionAction::Describe { file_path, window_s, max_windows, speech, bands } => {
            let bytes = match std::fs::read(&file_path) { Ok(b) => b, Err(e) => return Ok(SoundReconstructionOutput { success: false, error: Some(format!("{file_path}: {e}")), ..Default::default() }) };
            let m = match acoustics::decode(bytes) { Ok(m) => m, Err(e) => return Ok(SoundReconstructionOutput { success: false, error: Some(e), ..Default::default() }) };
            let w = ((window_s.unwrap_or(6.0).clamp(0.2, 60.0) * m.sr as f32) as usize).max(1);
            let total = (m.x.len() / w).max(1);
            // 2026-11-27: default = EVERY window (was 5, and never more than 200 even when asked: "every window" callers were silently capped); a caller states fewer when it wants a sample
            let want = max_windows.unwrap_or(total).max(1).min(total);
            let rows: Vec<serde_json::Value> = (0..want).map(|i| {
                let start = if want == 1 { 0 } else { (i * (total - 1) / (want - 1)) * w };
                let end = (start + w).min(m.x.len());
                // analysis bands: default = every band that exists for this rate/length (audible; + ultrasonic above 40 kHz sampling; + infrasonic for windows ≥ 2 s); explicit names allowed
                let blist: Vec<acoustics::Band> = match &bands { Some(v) if !v.is_empty() => v.iter().filter_map(|n| acoustics::Band::preset(n, m.sr)).collect(), _ => acoustics::Band::applicable(m.sr, (end - start) as f64 / m.sr as f64) };
                let by_band: Vec<acoustics::Descriptors> = blist.iter().map(|b| acoustics::describe_band(&m.x[start..end], m.sr, b)).collect();
                let d = by_band.first().cloned().unwrap_or_else(|| acoustics::describe(&m.x[start..end], m.sr));
                // descriptor domain HINT from measured values only (the taxonomy's three descriptor sets): periodic + wide F0 movement = speech-like; periodic otherwise = tonal; flat/aperiodic = noise-like
                let domain = match (d.f0_median_hz, d.harmonic_ratio, d.spectral_flatness) {
                    (Some(_), _, _) if d.onset_rate_per_s.map_or(false, |o| o >= 2.0) => "speech_like",
                    (Some(_), _, _) => "tonal_non_speech",
                    (None, Some(h), Some(f)) if h < 0.5 && f > 0.02 => "noise_like",
                    _ => "undetermined",
                };
                let sp = if speech.unwrap_or(false) { Some(acoustics::speech_study(&acoustics::resample(&m.x[start..end], m.sr, 16000), 16000)) } else { None };
                serde_json::json!({"start_s": start as f64 / m.sr as f64, "descriptors": d, "by_band": by_band, "call_level": acoustics::event_summary(&m.x[start..end], m.sr), "descriptor_domain_hint": domain, "speech": sp})
            }).collect();
            Ok(SoundReconstructionOutput { success: true, query_result: Some(serde_json::json!({"spec": acoustics::ACOUSTICS_SPEC, "file": file_path, "sample_rate_hz": m.sr, "channels_mixed_to_mono": m.channels, "codec": m.codec, "decode_errors": m.decode_errors, "duration_s": m.x.len() as f64 / m.sr as f64, "windows": rows, "note": "absent fields were not measurable on that window; no class/species is claimed"})), ..Default::default() })
        }
        SoundReconstructionAction::Analyze { data, detect_vocalizations, identify_species, decompose_units, reconstruct_scene, extract_signatures, tonal_snr_db, tonal_min_duration_s, tonal_band_hz } => {
            // NATIVE analysis (2026-11-24): decode any supported container, detect events, MEASURE each. It does NOT guess species/vocalization units/scenes — those need a trained native detector
            // (docs/SOUND_MODALITY_AUDIT_AND_NATIVE_PLAN_2026-11-24.md §5); a request for them is recorded in `processing_notes` as not performed.
            let (path, tef, kind) = match &data {
                SoundDataSource::AudioFile { file_path, .. } => (file_path.clone(), 1.0f64, "audio"),
                SoundDataSource::AnnotatedFile { file_path, .. } => (file_path.clone(), 1.0, "annotated"),
                SoundDataSource::UltrasonicFile { file_path, time_expansion_factor, .. } => (file_path.clone(), (*time_expansion_factor as f64).max(1.0), "ultrasonic"),
                SoundDataSource::HydrophoneFile { file_path, .. } => (file_path.clone(), 1.0, "hydrophone"),
                other => return Ok(SoundReconstructionOutput { success: false, error: Some(format!("source kind not analysed natively yet ({}): array localisation, spectrogram images and live streams are not implemented — NO analysis was performed", match other { SoundDataSource::ArrayFiles { .. } => "array", SoundDataSource::SpectrogramFile { .. } => "spectrogram", _ => "live stream" })), ..Default::default() }),
            };
            let bytes = match std::fs::read(&path) { Ok(b) => b, Err(e) => return Ok(SoundReconstructionOutput { success: false, error: Some(format!("{path}: {e}")), ..Default::default() }) };
            let truncated = acoustics::wav_truncation(&bytes);
            let wav_meta = wav_meta::read(&bytes);
            let m = match acoustics::decode(bytes) { Ok(m) => m, Err(e) => return Ok(SoundReconstructionOutput { success: false, error: Some(e), ..Default::default() }) };
            let sr = (m.sr as f64 * tef).round() as u32;
            let fm = if m.sr > 96000 { 1.0 } else { 10.0 }; // ultrasonic pulses are 1–3 ms: a 10 ms frame cannot see them
            let events: Vec<SoundEvent> = acoustics::detect_events_frame(&m.x, m.sr, 12.0, if fm < 5.0 { fm } else { 20.0 }, 10000.0, fm).into_iter().map(|mut e| {
                // a time-expanded recording plays tef× slower than it was made: true times/frequencies are time ÷ tef and freq × tef
                if tef > 1.0 { if let Some(s) = e.spectrum.as_mut() { s.band_lo_hz *= tef; s.band_hi_hz *= tef; s.peak_hz *= tef; s.centroid_hz *= tef; } e.start_s /= tef; e.end_s /= tef; }
                PipelineExecutor::event_from_measured(e)
            }).collect();
            // amplitude-modulation measurement of each event's own samples (a time-expanded file is tef× slower, so the true rate is rate × tef)
            let modulations: Vec<EventModulation> = events.iter().filter_map(|e| {
                let at = |t: f32| ((t as f64 * tef * m.sr as f64) as usize).min(m.x.len());
                let (a, b) = (at(e.start_sec), at(e.end_sec));
                modulation::envelope_modulation(&m.x[a..b.max(a)], m.sr).map(|(rate, depth)| EventModulation { event_id: e.event_id, rate_hz: rate * tef, depth })
            }).collect();
            let mut notes = vec![format!("decoded {} ({} ch mixed to mono, {} Hz{}, {} decode errors); spec {}", m.codec, m.channels, sr, if tef > 1.0 { format!(", time-expansion ×{tef}") } else { String::new() }, m.decode_errors, acoustics::ACOUSTICS_SPEC), format!("{} events found by energy threshold (floor = 10th percentile of 10 ms frame levels, +12 dB); band edges / peak / rms measured; `biotic` is not determined", events.len())];
            let tonal_contours = if detect_vocalizations {
                let mut c = tonal::contours_with(&m.x, m.sr, tonal_snr_db.unwrap_or(tonal::SNR_DB), tonal_min_duration_s.unwrap_or(tonal::MIN_DURATION_S), tonal_band_hz);
                if tef > 1.0 { for t in &mut c { t.start_s /= tef; t.end_s /= tef; t.low_hz *= tef; t.high_hz *= tef; for p in &mut t.points { p.0 /= tef; p.1 *= tef; } } }
                notes.push(format!("{} tonal contour(s): spectral peaks {} dB above each bin's median, at least {} s; clicks and noise are not contours", c.len(), tonal_snr_db.unwrap_or(tonal::SNR_DB), tonal_min_duration_s.unwrap_or(tonal::MIN_DURATION_S)));
                c
            } else { Vec::new() };
            notes.extend(wav_meta.notes.iter().cloned());
            if let Some((declared, present)) = truncated { notes.push(format!("THE FILE IS TRUNCATED: it declares {declared:.1} s and holds {present:.1} s; only what is there was analysed")); }
            for (asked, what) in [(identify_species, "species identification"), (decompose_units, "unit decomposition"), (reconstruct_scene, "scene reconstruction"), (extract_signatures, "signature extraction")] {
                if asked { notes.push(format!("{what}: requested but NOT performed — no native detector yet (absent, not guessed)")); }
            }
            Ok(SoundReconstructionOutput {
                success: true,
                analysis: Some(SoundAnalysisResult { tonal_contours, analysis_id: executor.generate_id(), source_description: format!("{kind}: {path}"), sample_rate_hz: sr, channel_count: m.channels as u32, recording_duration_sec: (m.x.len() as f64 / sr as f64) as f32, modulations, recording: Some(RawWaveform { path: path.to_string(), sample_rate_hz: sr, channels: m.channels as u32, duration_sec: (m.x.len() as f64 / sr as f64) as f32 }), sound_events: events, processing_notes: notes, recorded_at: wav_meta.recorded_at.clone(), recording_position: wav_meta.position, ..Default::default() }),
                ..Default::default()
            })
        }

        SoundReconstructionAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        SoundReconstructionAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        SoundReconstructionAction::UpdateGraph { graph_id, new_events, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();

            for ev in &new_events {
                if let Some(ref voc) = ev.vocalization {
                    graph.nodes.push(SoundGraphNode {
                        node_id: next_nid, node_type: SoundNodeType::VocalizationNode,
                        content: format!("Updated voc {}: {:.1}–{:.1}s {:.0}Hz", not_stated::shown(&voc.call_type), voc.start_sec, voc.end_sec, voc.peak_freq_hz),
                        start_sec: Some(voc.start_sec), end_sec: Some(voc.end_sec),
                        peak_freq_hz: Some(voc.peak_freq_hz), amplitude_db: Some(voc.amplitude_db),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                        keywords: vec!["vocalization".into(), "updated".into()], hotness_score: 0.0, ..Default::default()
                    });
                    graph.edges.push(SoundGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    next_eid += 1; next_nid += 1;
                }
                if let Some(ref sp) = ev.species_detection {
                    graph.nodes.push(SoundGraphNode {
                        node_id: next_nid, node_type: SoundNodeType::SpeciesNode,
                        content: format!("Updated species: {}", sp.common_name),
                        species_name: Some(sp.common_name.clone()),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                        keywords: vec!["species".into(), sp.common_name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                    });
                    graph.edges.push(SoundGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: SoundEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    next_eid += 1; next_nid += 1;
                }
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} events → {} new nodes", new_events.len(), graph.nodes.len() - initial), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(SoundReconstructionOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        SoundReconstructionAction::DetectSoundEvents { waveform, sample_rate_hz, detector, threshold_db, min_duration_ms, max_duration_ms } => {
            let events = match detector {
                SoundEventDetector::EnergyThreshold |
                SoundEventDetector::BandpassEnergy { .. } => {
                    PipelineExecutor::detect_events_energy(&waveform, sample_rate_hz, threshold_db, min_duration_ms, max_duration_ms)
                }
                SoundEventDetector::CFAR => {
                    // CFAR: sliding window noise estimate
                    let guard_cells = 4usize;
                    let ref_cells = 16usize;
                    let frame_len = (sample_rate_hz as f32 * 0.01) as usize;
                    let powers: Vec<f32> = waveform.chunks(frame_len)
                        .map(|c| c.iter().map(|v| v * v).sum::<f32>() / c.len().max(1) as f32)
                        .collect();
                    let n_frames = powers.len();
                    let mut events = Vec::new();
                    let mut in_ev = false; let mut ev_start = 0usize;
                    for i in ref_cells..(n_frames.saturating_sub(ref_cells)) {
                        let left: f32 = powers[i.saturating_sub(guard_cells + ref_cells)..i.saturating_sub(guard_cells)].iter().sum::<f32>() / ref_cells as f32;
                        let right: f32 = powers[(i + guard_cells + 1).min(n_frames - 1)..(i + guard_cells + ref_cells + 1).min(n_frames)].iter().sum::<f32>() / ref_cells as f32;
                        let noise_est = (left + right) / 2.0;
                        let cell_val = powers[i];
                        let detection = cell_val > noise_est * 10.0f32.powf(threshold_db / 10.0);
                        if detection && !in_ev { in_ev = true; ev_start = i; }
                        else if !detection && in_ev {
                            in_ev = false;
                            let dur_ms = (i - ev_start) as f32 * 10.0;
                            if dur_ms >= min_duration_ms && dur_ms <= max_duration_ms {
                                let peak = powers[ev_start..i].iter().copied().fold(f32::NEG_INFINITY, f32::max);
                                events.push(SoundEvent {
                                    event_id: executor.generate_id(), start_sec: ev_start as f32 * 0.01,
                                    end_sec: i as f32 * 0.01, duration_ms: dur_ms,
                                    freq_min_hz: 0.0, freq_max_hz: sample_rate_hz as f32 / 2.0,
                                    peak_freq_hz: sample_rate_hz as f32 / 4.0,
                                    peak_amplitude_db: 10.0 * peak.max(1e-10).log10(),
                                    rms_amplitude_db: 10.0 * peak.max(1e-10).log10() - 3.0,
                                    event_type: SoundEventType::Unknown, biotic: None,
                                    source_direction_deg: None, channel: 0,
                                });
                            }
                        }
                    }
                    events
                }
                _ => PipelineExecutor::detect_events_energy(&waveform, sample_rate_hz, threshold_db, min_duration_ms, max_duration_ms),
            };
            // MEASURE every event whatever detector found it: band edges, peak frequency and rms come from the samples (no placeholders); `biotic` is not determined here.
            let events: Vec<SoundEvent> = events.into_iter().map(|mut e| {
                let (a, b) = (((e.start_sec * sample_rate_hz as f32) as usize).min(waveform.len()), ((e.end_sec * sample_rate_hz as f32) as usize).min(waveform.len()));
                let seg = &waveform[a..b.max(a)];
                if let Some(sp) = acoustics::spectral_summary(seg, sample_rate_hz) { e.freq_min_hz = sp.band_lo_hz as f32; e.freq_max_hz = sp.band_hi_hz as f32; e.peak_freq_hz = sp.peak_hz as f32; }
                if !seg.is_empty() { e.rms_amplitude_db = 10.0 * (seg.iter().map(|v| v * v).sum::<f32>() / seg.len() as f32).max(1e-12).log10(); }
                e.biotic = None;
                e
            }).collect();
            Ok(SoundReconstructionOutput { success: true, detected_events: Some(events), ..Default::default() })
        }

        SoundReconstructionAction::IdentifySpecies { vocalization, context, reference_library } => {
            let features = PipelineExecutor::compute_spectral_features(&vocalization.waveform, vocalization.sample_rate_hz);
            let peak_freq = features.spectral_centroid_hz;
            let duration_ms = vocalization.waveform.len() as f32 / vocalization.sample_rate_hz as f32 * 1000.0;

            // LLM-based identification
            let prompt = format!(r#"
Identify the species from this vocalization:
- Duration: {:.1}ms
- Peak frequency: {:.0}Hz
- Spectral centroid: {:.0}Hz
- Bandwidth: {:.0}Hz
- Context: {:?}
- Library hint: {:?}

Return ONLY valid JSON:
{{"common_name": "...", "scientific_name": "Genus species", "detection_note": "reasoning", "call_type": "Song|Contact|Alarm|Echolocation_Pulse|Click|Unknown", "taxonomic_group": "Aves|Mammalia|Chiroptera|Cetacea|Amphibia|Insecta|Unknown"}}"#,
                duration_ms, peak_freq, features.spectral_centroid_hz,
                features.spectral_bandwidth_hz, context, reference_library);

            // 2026-12-16: a name is a proposal, voted strength-N; no name (no reply, an unreadable reply, "Unknown", or a NO) is NO identification, said, never a species called "Unknown"
            let proposed: Option<(String, String, String)> = match executor.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
                Ok(raw) => {
                    let json_str = PipelineExecutor::extract_json_object(&raw);
                    serde_json::from_str::<serde_json::Value>(&json_str).ok().and_then(|v| {
                        let name = match v["common_name"].as_str().filter(|n| !not_stated::is_unknown_label(n)) { Some(n) => n.to_string(), None => { judge::record_unresolved("sound:identify_species_no_name", &v.to_string(), "the model named no common name, so there is nothing to vote on; the proposal is kept here for review, not dropped"); return None; } };
                        Some((name, v["scientific_name"].as_str().filter(|n| !not_stated::is_unknown_label(n)).unwrap_or("").to_string(), v["taxonomic_group"].as_str().unwrap_or("").to_string()))
                    })
                }
                Err(_) => None,
            };
            let evidence = format!("a vocalization of {:.1} ms, peak {:.0} Hz, spectral centroid {:.0} Hz, bandwidth {:.0} Hz", duration_ms, peak_freq, features.spectral_centroid_hz, features.spectral_bandwidth_hz);
            let ex = &executor; // borrowed, not moved: the vote closure may run more than once, and `executor` is used again below
            let named = judge::vote_labels("sound:identify_species", proposed.map(|p| vec![p]).unwrap_or_default(),
                |p: &(String, String, String)| Some((evidence.clone(), format!("species {} ({})", p.0, p.1))),
                |q: String| async move { ex.llm_zero_shot(&q, 20).await }).await;
            let Some((common_name, scientific_name, tax_group)) = named.into_iter().next() else {
                return Ok(SoundReconstructionOutput { success: true, species_identification: None, error: Some("species: no name was proposed or none was confirmed by the yes/no vote: not identified (absent, not a species called Unknown)".to_string()), ..Default::default() });
            };

            let tax = match tax_group.as_str() {
                "Aves" => TaxonomicGroup::Aves, "Mammalia" => TaxonomicGroup::Mammalia,
                "Chiroptera" => TaxonomicGroup::Chiroptera, "Cetacea" => TaxonomicGroup::Cetacea,
                "Amphibia" => TaxonomicGroup::Amphibia, "Insecta" => TaxonomicGroup::Insecta,
                _ => TaxonomicGroup::Unknown,
            };

            Ok(SoundReconstructionOutput {
                success: true,
                species_identification: Some(SpeciesDetection {
                    detection_id: executor.generate_id(),
                    common_name, scientific_name,
                    taxonomic_group: tax,
                    first_detection_sec: vocalization.start_time_sec,
                    last_detection_sec: vocalization.start_time_sec + duration_ms / 1000.0,
                    detection_count: 1, vocalization_ids: vec![],
                    detection_method: DetectionMethod::SpectralAnalysis,
                    detection_note: format!("Identified at peak {:.0}Hz, duration {:.0}ms", peak_freq, duration_ms),
                    ..Default::default()
                }),
                ..Default::default()
            })
        }

        SoundReconstructionAction::DecomposeCall { recording_segment, sample_rate_hz, species_hint, decomposition_method } => {
            // Energy-based syllable segmentation
            let events = PipelineExecutor::detect_events_energy(&recording_segment, sample_rate_hz, 6.0, 1.0, 2000.0);
            let units: Vec<VocalizationUnit> = events.iter().enumerate().map(|(i, ev)| {
                let slice_start = (ev.start_sec * sample_rate_hz as f32) as usize;
                let slice_end = (ev.end_sec * sample_rate_hz as f32) as usize;
                let slice = &recording_segment[slice_start.min(recording_segment.len())..slice_end.min(recording_segment.len())];
                let features = PipelineExecutor::compute_spectral_features(slice, sample_rate_hz);
                let gap_ms = if i > 0 { Some((ev.start_sec - events[i-1].end_sec) * 1000.0) } else { None };
                VocalizationUnit {
                    unit_id: executor.generate_id(), vocalization_id: 0,
                    unit_type: if features.spectral_bandwidth_hz > features.spectral_centroid_hz * 0.5 {
                        VocalizationUnitType::FM_Pulse } else { VocalizationUnitType::Tonal },
                    start_sec: ev.start_sec, end_sec: ev.end_sec, duration_ms: ev.duration_ms,
                    freq_start_hz: ev.freq_min_hz, freq_end_hz: ev.freq_max_hz,
                    peak_freq_hz: features.spectral_centroid_hz,
                    freq_modulation_hz_per_ms: None, amplitude_db: ev.peak_amplitude_db,
                    inter_unit_gap_ms: gap_ms, unit_index: i as u32,
                }
            }).collect();

            Ok(SoundReconstructionOutput { success: true, decomposed_units: Some(units), ..Default::default() })
        }

        SoundReconstructionAction::ReconstructScene { graph_id, array_data, environment } => {
            let graph = executor.load_graph(graph_id)?;
            let source_count = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::SpeciesNode)).count();
            let scene = AcousticScene {
                scene_id: executor.generate_id(),
                active_sources: graph.nodes.iter()
                    .filter(|n| matches!(n.node_type, SoundNodeType::SpeciesNode))
                    .filter_map(|n| n.species_name.clone()).collect(),
                dominant_source: None, // which source dominates is a measurement of the audio (use count is not loudness)
                acoustic_complexity_index: None,
                bioacoustic_index: None,
                normalized_difference_soundscape_index: None,
                soundscape_description: format!("Acoustic scene in {:?} environment with {} active sources", environment, source_count),
                source_count: source_count as u32,
                overlap_events_count: graph.edges.iter().filter(|e| matches!(e.edge_type, SoundEdgeType::OverlapsWith)).count() as u32,
            };
            Ok(SoundReconstructionOutput { success: true, scene: Some(scene), ..Default::default() })
        }

        SoundReconstructionAction::ExtractSignatures { graph_id, target_classes } => {
            let graph = executor.load_graph(graph_id)?;
            let sigs: Vec<AcousticSignature> = graph.nodes.iter()
                .filter(|n| matches!(n.node_type, SoundNodeType::VocalizationNode))
                .filter(|n| {
                    if target_classes.is_empty() { return true; }
                    n.species_name.as_ref().map(|s| target_classes.iter().any(|tc| s.to_lowercase().contains(&tc.to_lowercase()))).unwrap_or(false)
                })
                .map(|n| AcousticSignature {
                    signature_id: executor.generate_id(),
                    species_name: n.species_name.clone(),
                    // 2026-12-16: the call type the node STATES is read; a word that is not a CallType stays absent (it was always Unknown)
                    call_type: n.call_type.as_ref().and_then(|c| serde_json::from_value::<CallType>(serde_json::Value::String(c.clone())).ok()).filter(|c| not_stated::is_stated(c)),
                    source_class: n.species_name.clone(),
                    characteristic_frequencies_hz: n.peak_freq_hz.map(|f| vec![f]).unwrap_or_default(),
                    freq_min_hz: n.freq_min_hz,
                    freq_max_hz: n.freq_max_hz,
                    typical_duration_ms: n.duration_ms,
                    typical_unit_count: None,
                    ..Default::default()
                })
                .collect();
            Ok(SoundReconstructionOutput { success: true, signatures: Some(sigs), ..Default::default() })
        }

        SoundReconstructionAction::ClassifyEcholocation { pulse_waveform, sample_rate_hz, taxon_group } => {
            let features = PipelineExecutor::compute_spectral_features(&pulse_waveform, sample_rate_hz);
            let duration_ms = pulse_waveform.len() as f32 / sample_rate_hz as f32 * 1000.0;
            // the sweep is read from the pulse's own first and last quarter
            let quarter = (pulse_waveform.len() / 4).max(1).min(pulse_waveform.len());
            let start_freq = PipelineExecutor::compute_spectral_features(&pulse_waveform[..quarter], sample_rate_hz).spectral_centroid_hz;
            let end_freq = PipelineExecutor::compute_spectral_features(&pulse_waveform[pulse_waveform.len() - quarter..], sample_rate_hz).spectral_centroid_hz;
            let peak_freq = features.spectral_centroid_hz;

            let pulse_type = match taxon_group {
                EcholocationGroup::Bat => {
                    if features.spectral_bandwidth_hz > peak_freq * 0.4 { EcholocationPulseType::FM }
                    else if features.spectral_bandwidth_hz < peak_freq * 0.1 { EcholocationPulseType::CF }
                    else { EcholocationPulseType::FM_CF }
                }
                EcholocationGroup::OdontoceteWhale | EcholocationGroup::Dolphin => EcholocationPulseType::Click,
                EcholocationGroup::Porpoise => EcholocationPulseType::CF,
                _ => EcholocationPulseType::Unknown,
            };

            Ok(SoundReconstructionOutput {
                success: true,
                echolocation_classification: Some(EcholocationPulse {
                    pulse_id: executor.generate_id(), sequence_id: None,
                    start_sec: 0.0, duration_ms, pulse_type,
                    freq_start_hz: start_freq.max(0.0), freq_end_hz: end_freq.max(0.0),
                    peak_freq_hz: peak_freq,
                    characteristic_freq_hz: if matches!(taxon_group, EcholocationGroup::Bat) { Some(peak_freq) } else { None },
                    sweep_rate_khz_ms: Some((start_freq - end_freq).abs() / 1000.0 / duration_ms),
                    pulse_interval_ms: None, amplitude_db: rms_dbfs(&pulse_waveform),
                    harmonics: vec![], // none measured here
                    species_id: None,
                }),
                ..Default::default()
            })
        }

        SoundReconstructionAction::AnalyzeRepertoire { graph_id, individual_id, method } => {
            let graph = executor.load_graph(graph_id)?;
            // Collect all vocalizations for this individual from the graph
            let individual_voc_nids: Vec<u64> = graph.edges.iter()
                .filter(|e| {
                    matches!(e.edge_type, SoundEdgeType::ProducedBy) &&
                    graph.nodes.iter().any(|n| n.node_id == e.from_node && matches!(n.node_type, SoundNodeType::IndividualNode) && n.node_id == individual_id)
                })
                .map(|e| e.to_node)
                .collect();

            let repertoire: Vec<AcousticSignature> = individual_voc_nids.iter()
                .filter_map(|&nid| graph.nodes.iter().find(|n| n.node_id == nid))
                .map(|n| AcousticSignature {
                    signature_id: executor.generate_id(),
                    species_name: n.species_name.clone(),
                    source_class: Some("individual".into()),
                    characteristic_frequencies_hz: n.peak_freq_hz.map(|f| vec![f]).unwrap_or_default(),
                    freq_min_hz: n.freq_min_hz,
                    freq_max_hz: n.freq_max_hz,
                    typical_duration_ms: n.duration_ms,
                    typical_unit_count: None,
                    ..Default::default()
                })
                .collect();

            Ok(SoundReconstructionOutput { success: true, repertoire: Some(repertoire), ..Default::default() })
        }

        SoundReconstructionAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                SoundGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                SoundGraphQuery::VocalizationsBySpecies { species_name } => {
                    let vocs: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, SoundNodeType::VocalizationNode))
                        .filter(|n| n.species_name.as_ref().map(|s| s.to_lowercase().contains(&species_name.to_lowercase())).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "vocalizations": vocs })
                }
                SoundGraphQuery::EcholocationSequences => {
                    let seqs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::EcholocationSequenceNode)).collect();
                    serde_json::json!({ "sequences": seqs })
                }
                SoundGraphQuery::SpeciesDetections => {
                    let sps: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::SpeciesNode)).collect();
                    serde_json::json!({ "species": sps })
                }
                SoundGraphQuery::IndividualIdentifications => {
                    let inds: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::IndividualNode)).collect();
                    serde_json::json!({ "individuals": inds })
                }
                SoundGraphQuery::AcousticSignatures => {
                    let sigs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::AcousticSignatureNode)).collect();
                    serde_json::json!({ "signatures": sigs })
                }
                SoundGraphQuery::SoundscapeIndices => {
                    let idxs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::SoundscapeIndexNode)).collect();
                    serde_json::json!({ "indices": idxs })
                }
                SoundGraphQuery::PropagationPaths => {
                    let paths: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, SoundNodeType::PropagationPathNode)).collect();
                    serde_json::json!({ "paths": paths })
                }
                SoundGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id)
                            && matches!(e.edge_type, SoundEdgeType::LinksToSpeciesBiology | SoundEdgeType::PlottedOnGeoMap | SoundEdgeType::MarineVocalizationToSonar | SoundEdgeType::CorrelatesWithThermal | SoundEdgeType::FedByAudioPipeline))
                        .collect();
                    serde_json::json!({ "links": links })
                }
                SoundGraphQuery::CallsInTimeWindow { start_sec, end_sec } => {
                    let calls: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, SoundNodeType::VocalizationNode | SoundNodeType::SoundEventNode))
                        .filter(|n| n.start_sec.map(|s| s >= start_sec && s <= end_sec).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "calls": calls })
                }
                SoundGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                SoundGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                SoundGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(SoundReconstructionOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        SoundReconstructionAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(SoundReconstructionOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        SoundReconstructionAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                SoundSemanticHook::OnGraphCreated | SoundSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        // no self-loop, and no second copy of an edge already there
                        if from == to || graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) { continue; }
                        if valid.contains(&from) && valid.contains(&to) && from != to {
                            graph.edges.push(SoundGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                SoundSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                SoundSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(SoundReconstructionOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(SoundReconstructionOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        SoundReconstructionAction::ExportProduct { graph_id, format } => {
            // 2026-11-26 (fake-success audit): returned success with an invented /tmp path and wrote NOTHING. Now real writers for the formats
            // the graph can supply, written under the data dir (`<zsei>/exports/`). Events = every node with start_sec and end_sec.
            //   Raven selection table (tab-separated: Selection, View, Channel, Begin Time (s), End Time (s), Low Freq (Hz), High Freq (Hz),
            //   Species, Call Type) · Audacity labels (start\tend\tlabel, plus the spectral "\\\tlow\thigh" line when frequencies exist) ·
            //   CSV (one row per event, every measured field; empty = not measured) · GeoJSON (events with a geo_location).
            // Refused by name (stated): BirdNET_CSV (its schema requires a Confidence column — no self-reported confidence is produced),
            // BatLogger_CSV / ARBIMON_CSV / OBIS (their required fields — device, site, taxon ids — are not in the graph), HDF5 (no native writer).
            let graph = executor.load_graph(graph_id)?;
            let ev: Vec<&SoundGraphNode> = graph.nodes.iter().filter(|n| n.start_sec.is_some() && n.end_sec.is_some()).collect();
            let f = |v: Option<f32>| v.map(|x| x.to_string()).unwrap_or_default();
            let label = |n: &SoundGraphNode| n.species_name.clone().or_else(|| n.call_type.clone()).unwrap_or_else(|| n.content.clone());
            let (ext, body): (&str, String) = match &format {
                SoundExportFormat::Raven_Selection_Table => ("txt", {
                    let mut t = String::from("Selection\tView\tChannel\tBegin Time (s)\tEnd Time (s)\tLow Freq (Hz)\tHigh Freq (Hz)\tSpecies\tCall Type\n");
                    for (k, n) in ev.iter().enumerate() {
                        t.push_str(&format!("{}\tSpectrogram 1\t1\t{}\t{}\t{}\t{}\t{}\t{}\n", k + 1, f(n.start_sec), f(n.end_sec), f(n.freq_min_hz), f(n.freq_max_hz), n.species_name.clone().unwrap_or_default(), n.call_type.clone().unwrap_or_default()));
                    }
                    t
                }),
                SoundExportFormat::Audacity_Labels => ("txt", {
                    let mut t = String::new();
                    for n in &ev {
                        t.push_str(&format!("{}\t{}\t{}\n", f(n.start_sec), f(n.end_sec), label(n).replace(['\t', '\n'], " ")));
                        if let (Some(lo), Some(hi)) = (n.freq_min_hz, n.freq_max_hz) { t.push_str(&format!("\\\t{lo}\t{hi}\n")); }
                    }
                    t
                }),
                SoundExportFormat::CSV => ("csv", {
                    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
                    let mut t = String::from("node_id,start_sec,end_sec,duration_ms,freq_min_hz,freq_max_hz,peak_freq_hz,amplitude_db,snr_db,species_name,call_type,lon,lat,alt,bearing_deg,distance_m\n");
                    for n in &ev {
                        let g = n.geo_location.map(|g| (g[0].to_string(), g[1].to_string(), g[2].to_string())).unwrap_or_default();
                        t.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n", n.node_id, f(n.start_sec), f(n.end_sec), f(n.duration_ms), f(n.freq_min_hz), f(n.freq_max_hz), f(n.peak_freq_hz), f(n.amplitude_db), f(n.snr_db),
                            q(&n.species_name.clone().unwrap_or_default()), q(&n.call_type.clone().unwrap_or_default()), g.0, g.1, g.2, f(n.bearing_deg), f(n.distance_m)));
                    }
                    t
                }),
                SoundExportFormat::GeoJSON => ("geojson", {
                    let feats: Vec<serde_json::Value> = ev.iter().filter_map(|n| n.geo_location.map(|g| serde_json::json!({
                        "type": "Feature", "geometry": {"type": "Point", "coordinates": [g[0], g[1], g[2]]},
                        "properties": {"node_id": n.node_id, "start_sec": n.start_sec, "end_sec": n.end_sec, "species_name": n.species_name, "call_type": n.call_type, "freq_min_hz": n.freq_min_hz, "freq_max_hz": n.freq_max_hz}
                    }))).collect();
                    serde_json::to_string_pretty(&serde_json::json!({"type": "FeatureCollection", "features": feats})).map_err(|e| e.to_string())?
                }),
                other => return Ok(SoundReconstructionOutput { success: false, error: Some(format!("{other:?} export is not written natively: BirdNET needs a Confidence column (no self-reported confidence is produced); BatLogger / ARBIMON / OBIS need device / site / taxon ids the graph does not hold; HDF5 has no native writer. Raven, Audacity, CSV and GeoJSON are written")), ..Default::default() }),
            };
            if ev.is_empty() {
                return Ok(SoundReconstructionOutput { success: false, error: Some(format!("graph {graph_id} has no timed events (nodes with start_sec and end_sec): nothing to export")), ..Default::default() });
            }
            let dir = format!("{}/exports", executor.zsei_path);
            std::fs::create_dir_all(&dir).map_err(|e| format!("{dir}: {e}"))?;
            let export_path = format!("{dir}/sound_{graph_id}_{format:?}.{ext}");
            std::fs::write(&export_path, body).map_err(|e| format!("{export_path}: {e}"))?;
            Ok(SoundReconstructionOutput { success: true, graph_id: Some(graph_id), export_path: Some(export_path), ..Default::default() })
        }

        SoundReconstructionAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("sound", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(SoundReconstructionOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(SoundReconstructionOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        SoundReconstructionAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    SoundHeadlessOp::ReRunSpeciesID => { not_done.push("ReRunSpeciesID: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    SoundHeadlessOp::ExtractAllSignatures => { not_done.push("ExtractAllSignatures: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    SoundHeadlessOp::CrossLinkToBiology { bio_graph_id } => { let _ = (&bio_graph_id,); not_done.push("CrossLinkToBiology: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    SoundHeadlessOp::CrossLinkToGeo { geo_graph_id } => { let _ = (&geo_graph_id,); not_done.push("CrossLinkToGeo: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    other => { not_done.push(format!("{other:?}: not implemented (it was silently ignored by a catch-all arm)")); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(SoundReconstructionOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

/// Root-mean-square level re full scale, in dB; silence is -inf.
fn rms_dbfs(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len().max(1) as f64).log10() as f32
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); i += 2; } else { i += 1; }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() { eprintln!("Usage: sound_reconstruction --input '<json>'"); std::process::exit(1); }
    graph_enrich::remember_input(&input_json); // 2026-12-18: the creation's own input is kept for the judged pass of its graph
    // CONTRACT UNIFICATION (2026-10-14): the host serializes the
    // PipelineInput envelope {"data": {...}, "context": {...}} — unwrap
    // `data` when present (the text/math contract), else parse the payload
    // as-is. Every pipeline now speaks ONE dispatch contract.
    let input_json = {
        let probe: serde_json::Value = match serde_json::from_str(&input_json) {
            Ok(v) => v,
            Err(_) => serde_json::Value::Null,
        };
        match probe.get("data") {
            Some(inner) if probe.get("context").is_some() => inner.to_string(),
            _ => input_json,
        }
    };
    // 2026-11-26: accept the {"action": {...}} wrapper the other crates' …ModalityInput uses (this crate parses the bare action)
    let input_json = match serde_json::from_str::<serde_json::Value>(&input_json) { Ok(v) if v.as_object().map_or(false, |o| o.len() == 1 && o.contains_key("action")) => v["action"].to_string(), _ => input_json };
    // RAW-DATA DESIGN LADDER (2026-10-16): see radar/main.rs for the full
    // rationale — refuse a text-only sound mention (no real data source)
    // cleanly, before the generic parse produces a raw serde error.
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        let is_analyze = probe.get("type").and_then(|t| t.as_str()) == Some("Analyze");
        let has_data = probe.get("data").map(|d| !d.is_null()).unwrap_or(false);
        if is_analyze && !has_data {
            println!(
                "{}",
                serde_json::json!({"success":false,"error":"No raw sound data provided — this call appears to be a text-only mention with no attached data file; real sound analysis requires an actual data file"})
            );
            std::process::exit(1);
        }
    }
    let input: SoundReconstructionAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => { println!("{}", serde_json::json!({"success":false,"error":format!("Parse error: {}",e)})); std::process::exit(1); }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())),
        Err(e) => { println!("{}", serde_json::json!({"success":false,"error":e})); std::process::exit(1); }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(SoundReconstructionOutput { success: true, detected_events: Some(vec![SoundEvent::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.sound_events.len(), 1);
        assert!(results_as_analysis(SoundReconstructionOutput { success: false, detected_events: Some(vec![SoundEvent::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(SoundReconstructionOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod level_tests {
    #[test]
    fn rms_level_of_a_full_scale_square_is_zero_db_and_half_scale_is_minus_six() {
        assert!(super::rms_dbfs(&[1.0, -1.0, 1.0, -1.0]).abs() < 1e-5);
        assert!((super::rms_dbfs(&[0.5, -0.5]) + 6.0206).abs() < 1e-3);
    }
}

/// 2026-12-16: the MaskingOf NOMINATOR (definition: docs/FUNDAMENTALS_LEDGER_2026-12-15.md, addendum "sound MaskingOf"). For every ordered pair (A, B) of distinct events: they share time, A's frequency range meets B's range widened to the
/// critical band at B's centre (ERB = 24.7 (4.37 f_kHz + 1) Hz, Glasberg and Moore 1990; NOT verified against the paper), and A's stated peak level exceeds B's. Returns (A id, B id, level difference in dB, the measured facts as text).
/// It nominates; whether the difference masks is the judge's.
fn masking_candidates(evs: &[&SoundEvent]) -> Vec<(u64, u64, f64, String)> {
    let mut out = Vec::new();
    for a in evs { for b in evs {
        if a.event_id == b.event_id { continue; }
        let shared = a.end_sec.min(b.end_sec) - a.start_sec.max(b.start_sec);
        if shared <= 0.0 { continue; }
        let fc = 0.5 * (b.freq_min_hz as f64 + b.freq_max_hz as f64);
        let erb = 24.7 * (4.37 * fc / 1000.0 + 1.0);
        let (lo, hi) = ((b.freq_min_hz as f64).min(fc - erb / 2.0), (b.freq_max_hz as f64).max(fc + erb / 2.0));
        let (olo, ohi) = ((a.freq_min_hz as f64).max(lo), (a.freq_max_hz as f64).min(hi));
        if ohi <= olo { continue; }
        let diff = (a.peak_amplitude_db - b.peak_amplitude_db) as f64;
        if !(diff > 0.0) { continue; }
        out.push((a.event_id, b.event_id, diff, format!("measured: they share {shared:.3} s; A spans {:.0}-{:.0} Hz and meets B's range widened to the critical band ({lo:.0}-{hi:.0} Hz, ERB {erb:.0} Hz at {fc:.0} Hz) over {:.0} Hz; A's peak level exceeds B's by {diff:.1} dB (A {:.1} dB, B {:.1} dB)", a.freq_min_hz, a.freq_max_hz, ohi - olo, a.peak_amplitude_db, b.peak_amplitude_db)));
    } }
    out
}

#[cfg(test)]
mod masking_tests {
    use super::*;
    fn ev(id: u64, t0: f32, t1: f32, f0: f32, f1: f32, db: f32) -> SoundEvent { SoundEvent { event_id: id, start_sec: t0, end_sec: t1, freq_min_hz: f0, freq_max_hz: f1, peak_amplitude_db: db, ..Default::default() } }
    #[test] fn a_louder_tone_in_the_same_critical_band_at_the_same_time_is_nominated_one_way_only() {
        // 1000 Hz tones, 30 dB apart; the ERB at 1000 Hz is 24.7 x 5.37 = 132.6 Hz, so 1000 and 1040 share a critical band
        let (a, b) = (ev(1, 0.0, 1.0, 990.0, 1010.0, 70.0), ev(2, 0.2, 0.8, 1030.0, 1050.0, 40.0));
        let c = masking_candidates(&[&a, &b]);
        assert_eq!(c.len(), 1); assert_eq!((c[0].0, c[0].1), (1, 2)); assert!((c[0].2 - 30.0).abs() < 1e-9);
    }
    #[test] fn a_different_critical_band_or_a_different_time_is_not_nominated() {
        let (a, b) = (ev(1, 0.0, 1.0, 990.0, 1010.0, 70.0), ev(2, 0.0, 1.0, 4000.0, 4100.0, 40.0));
        assert!(masking_candidates(&[&a, &b]).is_empty());
        let (c, d) = (ev(3, 0.0, 1.0, 990.0, 1010.0, 70.0), ev(4, 2.0, 3.0, 1030.0, 1050.0, 40.0));
        assert!(masking_candidates(&[&c, &d]).is_empty());
        let (e, f) = (ev(5, 0.0, 1.0, 990.0, 1010.0, 50.0), ev(6, 0.0, 1.0, 1030.0, 1050.0, 50.0));
        assert!(masking_candidates(&[&e, &f]).is_empty(), "equal levels: neither is above the other");
    }
}
