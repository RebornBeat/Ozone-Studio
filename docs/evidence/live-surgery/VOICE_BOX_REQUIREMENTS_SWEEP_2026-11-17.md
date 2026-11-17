# Voice Box — full requirements sweep, gap analysis and correction (2026-11-17)

Triggered by the operator: "is Piper what we had in the guide … we were recreating vocal sound from scratch … did you truly read the full voice box guide, or look everywhere it talks about the voice box?" **Honest answer: no — I had read `VOICE_BOX_GUIDE.md` and one companion; I had not swept the other places.** This is that sweep.

## 1. Where the Voice Box / voice is specified (searched case-insensitively across docs, spec, source, pipelines, UI, checklist)
| Source | What it says | Read |
|---|---|---|
| `docs/VOICE_BOX_GUIDE.md` | The Artificial Voice Box (AVB): a general-purpose, from-scratch sound-production system — Intent Interpreter, Source Generator (HUMAN_VOCAL / MECHANICAL / IMPACT / … / CUSTOM), Physical/Acoustic Parameter Engine, Temporal Dynamics Engine, Resonance/Filter Engine, Nonlinear/Noise Engine, **Neural Vocoder**, Spatial Output, Parallel Voice Manager. Core representation VOICE_STATE(t) (every parameter a function of time; CONTROL vs ACOUSTIC representations kept apart). Voice Identity = a manifold (region), Voice Policy = "I choose to sound like this", self-hearing closes the loop. Whisper = optional ASR input only; codecs / speaker encoders / generative audio models plug in AROUND the AVB — "the new thing is the architecture around them". §8: the piper → espeak-ng → festival chain is the honest interim `Speak` engine. | in full |
| `docs/CONSCIOUSNESS_RESPONSE_INTEGRATION.md` | Staged map V1 (consciousness speech as text) · V2 single-voice TTS "through the chain-ordered model pattern" + Voice Policy config · V3 **VOICE_STATE(t)** parameter-trajectory layer (F0(t), intensity(t), expression(t)) · V4 **self-hearing** (ASR over own output, compare with intention, adjust policy) · V5+ multiple instances / universal sources (Hearth/games). Record schema (audio_ref, voice_identity_id, voice_policy_snapshot, graph_context, self_heard). | in full |
| `OZONE_STUDIO_SPECIFICATION.md` §45 (+ §41 identity, §44 internal language) | **Voice Identity (linguistic)**: ToneProfile (warmth, formality, confidence, directness, enthusiasm, patience, humor, emotional_responsiveness), StyleProfile, VocabularyProfile, patterns, contextual adaptations, authenticity markers, evolution history. NOT acoustic. | §45 head read now; §41/§44 not yet |
| `assets/pipelines/consciousness/self_model` + `src/orchestrator/response.rs` | Persist/produce the linguistic `voice_identity.json`; stage 13 applies it to the Response Graph render ("voice properties guide register and word choice, never facts"). | grep + lines read |
| `assets/pipelines/modalities/audio` | Raw-audio modality: `Analyze` (spectrogram grid, avg_pitch_hz, pitch_range), `Transcribe`, `Diarize`, `AnalyzeMusic`, `DetectEvents` — the system's existing **ears**. `sound` = bioacoustics, `sonar` = echo. | action list read |
| `CHECKLIST.md` (2904–2917 design capture; 4734; 7067 "Voice box (fork): ASR real; TTS stub … minimal V2 slice = piper in a venv; tests VB1–VB8") | History; the V2 plan was explicitly piper-in-a-venv as the MINIMAL slice. | read |
| `docs/REVIEW_E2E_STATE_2026-11-01.md`, `MASTER_TEST_GUIDE.md` | Test rows VB1–VB8. | read |
| `docs/PERSONAL_ASSISTANT_GUIDE.md` §8, `UNIVERSAL_ORDER_GUIDE.md` | referenced by the guide (overlay is mobile-side) | **not yet read** |
| The operator's ORIGINAL pasted AVB exploration | The guide says it was "captured from the operator's pasted exploration"; the original text is NOT in the repo — the guide is a summary. | **not available — operator: please re-paste if you want details beyond the guide** |

## 2. Two different "voices" — they must be joined, not confused
1. **Linguistic Voice Identity** (spec §45; `VoiceIdentity {tone, formality, warmth, directness, humor_level, vocabulary_style}`; conditions how responses are WORDED). Exists and is applied to the Response Graph render.
2. **Acoustic Voice Box** (guide; how it SOUNDS). The guide's chain is *self-model → Voice Policy → Voice Box*: the linguistic identity and emotion are inputs to the acoustic policy. **Gap: my `voice_profile_select` call site does not receive the linguistic VoiceIdentity at all.**

## 3. What is built vs the guide (honest)
| Guide component | State |
|---|---|
| Intent Interpreter | partial: the zero-shot `voice_profile_select` (#23) chooses/adjusts/proposes a profile from the response, emotion, experiences, history, graph reach |
| Source Generator | floor only: raised-cosine glottal pulse + noise; HUMAN_VOCAL only |
| Physical/Acoustic Parameter Engine | NOT built (profiles are flat numbers; no physiology/tract model) |
| Temporal Dynamics Engine | crude: 5 ms frames, declination + word accent contour |
| Resonance/Filter | 3 formant resonators |
| Nonlinear/Noise | minimal (jitter, shimmer, aspiration) |
| **Neural Vocoder** | **NOT built.** The Piper adapter is an interim TEXT→speech renderer; it cannot take F0(t)/formant trajectories, so it is not the guide's vocoder |
| Spatial output / Parallel manager | NOT built |
| VOICE_STATE(t) as a separate, persisted CONTROL representation | partial (`Frame` exists inside the renderer; not exposed or stored) |
| Identity manifold (allowed_variation, identity_strength, stability, adaptation policy) | partial: profiles + choice; no persisted identity state |
| Self-hearing | NOT built — but the audio modality's `Analyze` (pitch, spectrogram) is the existing ear to use |
| Quality | the formant floor is intelligible but robotic (operator: "just a tad understandable"); Piper is natural but is only a plug-in |

## 4. Correction of what I did and said
- I added a speech-dispatcher fallback (wrong — removed), built the formant floor and forced it for every utterance (so no better renderer could ever be used), and today added a Piper adapter. **Piper is not "what the guide describes"**; the guide describes the AVB, with piper only as the guide's own interim chain entry. The adapter is OFF unless `[voice] piper_path/piper_model` are set (not set in config.toml); it is a plug-in renderer under the same profile control.
- Piper (user-space venv `~/ozone-models/piper-venv`, voice `~/ozone-models/piper-voices/en_US-lessac-medium.onnx`, 63 MB, downloaded from the public piper-voices repo) was installed 2026-11-17 for the A/B listening test; no root, removable by deleting those two folders.

## 5. Ordered plan (each step built + tested before the next; nothing design-only)
1. **Context**: feed the linguistic VoiceIdentity and the emotional state into `voice_profile_select` (a context expansion of call site #23; registry/context rows updated).
2. **VOICE_STATE(t) as a first-class artifact**: split the pipeline into `Plan` (text/intent → VOICE_STATE trajectories, persisted with the utterance) and `Render`; renderers consume the trajectory.
3. **The real renderer** — OPERATOR DECISION NEEDED (guide-faithful options): (a) deepen the from-scratch parametric engine (LF glottal model, proper bandwidths/tilt/aspiration, formant transitions, a vendored G2P, prosody model) — most faithful, slowest to reach natural quality; (b) a parametric/neural **vocoder** driven by OUR VOICE_STATE(t) (e.g. WORLD analysis-synthesis or a HiFi-GAN-class ONNX vocoder in user space) — natural sound while the control layer stays ours; (c) keep Piper as an interim plug-in only. My recommendation: (b) on top of step 2, with (a)'s floor kept.
4. **Self-hearing**: render → audio modality `Analyze` (pitch/spectrogram) → compare with the VOICE_STATE target → adjust policy; record `self_heard`.
5. Remaining guide items: record fields (`audio_ref`, `voice_identity_id`, `voice_policy_snapshot`, `graph_context`, `self_heard`), UI play, multi-instance, universal sources.

## 6. Ears — first build (2026-11-17)
FACT CHECK: the audio modality's `DetectEvents` is a signal-QUALITY detector (clipping, dropout, noise spike) — the system had NO sound classifier. BUILT: (1) detector tool `tools/ears/yamnet_detect.py` (YAMNet, 521 AudioSet classes, user-space venv `~/ozone-models/ears/ears-venv` + `yamnet.tflite` + class map; model file is a community mirror of Google's Apache-2.0 model, verified BY BEHAVIOUR: sine → "Sine wave", white noise → "Static/Noise/White noise", Piper speech → "Speech", the formant Voice Box's own speech → "Speech"); (2) audio modality action `Identify` (presence spans per class; local files only; honest error when not configured); (3) `[ears]` config → `OZONE_EARS_*`; (4) `src/ears.rs`: `SoundClass` (materialised on first hearing, hit per hearing) + `SoundEvent` (audio ref, span, labels with provenance; edges to its class) containers (`ContainerType::SoundEvent` 111, `SoundClass` 112), local only; (5) route `/ears/identify` (operator session or internal token); (6) SELF-HEARING first step in the voice loop: each rendered utterance is identified, recorded as SoundEvents (source `self-hearing`), heard labels kept on the spoken row. NOT built: trainer for the system's own detector (held-out gated), human-voice prints / speaker match, phoneme-aligned exemplars → Lexeme audio exemplars, novelty judgment, sound-label call sites, the microphone/listening loop and its jurisdiction/consent gate, animals/bioacoustics classes beyond what YAMNet knows.
