# Sound corpora (people, mammals, instruments, music, environment) and the LIVING-BASELINE default voice — captured 2026-11-23 (operator direction; DOCS ONLY, nothing built, nothing downloaded)

## 0. Operator direction (2026-11-23, after hearing the default voice: "sounds robotic")
The default voice must not be a preset. Sound is a full-state environment capture, so the default is **per profile** and each profile's default is a **living baseline** of everything heard for that class of sound (human speech across many speakers, each animal species, instrument families, environments), maintained continuously — the Voice Box starts from the baseline of what real speakers sound like, not from a fixed parameter vector. Same data also lets the system hear music and learn to create it from how it sounds. Find datasets with 100+ speakers, mammals, instruments, music and environmental sound.

## 1. Why the current default sounds robotic (measured, not guessed)
docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md §9 (speech_study on two real recordings, ruler validated): the engine's default has a pitch range of 3.5 semitones against 12.9 in real speech, and a source tilt of -13.4 dB/oct against -7…-9 for real speakers (two earlier suspicions were WITHDRAWN: micro-variation and pause share are fine). `ozone-default` is a static vector (f0 130, intonation 1.0, rate 1.0, breathiness 0.08 …). A baseline built from many real speakers replaces that vector with distributions.

## 2. Candidate corpora (licences as SEARCHED 2026-11-23 — every licence must be re-read on the source page before use; nothing here is downloaded; never guess URLs, resolve from the dataset's own listing, gate every download with security-mcp `download_check`, record in REAL_DATA_MANIFEST)
| Class | Corpus | Scale | Licence (as found) | Notes |
|---|---|---|---|---|
| Speech, 100+ speakers | CSTR VCTK (Edinburgh DataShare doi 10.7488/ds/2645) | 110 English speakers, ~44 h, accents | Hugging Face card says CC BY 4.0; a York catalogue record says ODC-BY 1.0 — CONFLICT, read the DataShare record | card forbids attempting to identify speakers; ~11–15 GB depending on copy; first choice for the speech baseline |
| Speech, 1000+ speakers | LibriSpeech / Mozilla Common Voice | (from general knowledge, NOT yet searched or verified: LibriSpeech ~1,000+ speakers CC BY 4.0; Common Voice many thousands, CC0) | verify | needed for languages beyond English and for sex/age/accent spread |
| Instruments | NSynth (Magenta) | 1,006 instruments, 305,979 notes, 4 s 16 kHz mono, pitch 21–108 × 5 velocities, tagged acoustic/electronic/synthetic | CC BY 4.0 (code Apache-2.0) | instrument timbre baseline; train/valid/test instruments do not overlap |
| Mammals / animals | AnimalCLAP (aggregates ~4,225 h, 6,823 species, CC-licensed recordings only, per-recording URLs) | large | per recording (CC) | filter to mammals |
| | OpenWhistle (bottlenose dolphin) | longitudinal | CC BY 4.0 | |
| | Giant otter vocal repertoire | — | CC BY 4.0 | |
| | alp-data (Earth Species Project shared data layer) | several animal-communication sets | per upstream set | access layer; licences stay with each set |
| | iNatSounds (~230,000 files, 5,500+ species) | | NOT found in the search — check | |
| | AnuraSet (frogs) | | CC BY 1.0 generic (audio) | not mammals; amphibian reference |
| | Watkins Marine Mammal DB, Animal Sound Archive, Xeno-canto | | NOT found / not verified | check directly |
| Environment | FSD50K (Freesound) | ~50k human-labelled clips | per-clip CC; dev set includes CC BY-NC clips; annotations CC BY 4.0 | commercial use depends on the clip |
| | ESC-50 | 2,000 clips | CC BY-NC 3.0 (non-commercial) | |
| | AudioSet | YouTube ids + time segments only (no audio) | labels CC BY 4.0, ontology CC BY-SA 4.0 | audio stays under each video's own copyright — do not mirror |
| | UrbanSound8K | | NOT found — check | |
| Music (multimodal: hear it, then create it) | previously resolved leads (Wikimedia Commons, annotated CC/PD tracks) — the Music ground-truth queue row | | verify per track | add FMA / MedleyDB / MUSDB18 only after their licences are read; "(from general knowledge, unverified)" |
Rule from the 2026 unification paper (found in the search): when mixing datasets respect the MOST RESTRICTIVE term (ESC-50 is non-commercial) — keep each item's licence as a property so a non-commercial item can be excluded later.

## 2b. Second research pass (2026-11-23, same day; licences as SEARCHED, still to be re-read on each source page)
| Class | Item | Finding |
|---|---|---|
| Speech | LibriSpeech (OpenSLR SLR12) | CC BY 4.0; ~1,000 h read English; 2,484 speakers (1,201 female / 1,283 male); derivative LibriTTS (SLR60) also CC BY 4.0 |
| Speech | Mozilla Common Voice | NOT found by the search (hours, speaker count, CC0 status all unverified) — search its release notes directly |
| Animals | Xeno-canto | Creative Commons, chosen per recordist per recording (CC BY, BY-SA, BY-NC-SA, BY-NC-ND seen; new uploads 4.0) — must record each recording's own licence; one aggregator's "all public domain" claim contradicts the site and is NOT to be trusted |
| Animals | Macaulay Library (Cornell) | proprietary terms / research access agreements, attribution "contributor + Macaulay Library at the Cornell Lab of Ornithology + ML number" — NOT an open CC source |
| Animals | Watkins Marine Mammal Sound Database | licence NOT found |
| Music | MedleyDB | 122 multitracks with melody-f0 and instrument-activation annotations; licence tag differs by source (CC BY-NC-SA 4.0 vs BY-SA) — read the official page |
| Music | MUSDB18 | 150 tracks with stems; educational use; 46 tracks are MedleyDB (CC BY-NC-SA 4.0), 2 from Native Instruments |
| Music | FMA (Free Music Archive) | fma_full 106,574 untrimmed songs / 161 genres; fma_small 8,000 30 s clips / 8 genres; an FMA Keys annotation set tagged CC BY-SA 4.0 |
| Music | MAESTRO | ~172–200 h piano audio aligned to MIDI (velocity, pedal); an NC-SA tag in one listing |
| Music | GiantSteps key (500 tracks, 24 classes) and tempo (664 tracks) | CC BY-SA 4.0 badge in some mirdata versions, different in others — the key/tempo GROUND TRUTH the music-truth queue row needs |
Best single index for annotation types + licence tags: the mirdata "Supported Datasets and Annotations" quick-reference (its tags changed between versions — confirm on each dataset's official site).
**Speaker identity (operator 2026-11-23):** we characterise speakers only as PROFILES (distribution of measured descriptors per class/partition), never as individuals; the corpora's own rule (VCTK: do not attempt to determine the identity of speakers) is kept — baseline rows store no speaker identity beyond the corpus's own anonymous speaker id used for provenance/removal.

## 3. The living baseline (design, nothing built)
- **Entity:** per `SoundClass` (speech, each species, each instrument family, each environment class) a `Baseline` record in the graph: for each measured descriptor, a running distribution (count, mean, spread, quantiles — counts and measured values only, NO confidence scores, doctrine), updated by every `SoundEvent` the ears label (corpus items and live listening alike). Provenance on every contribution (corpus/item/licence or live capture) so it can be recomputed and a source removed.
- **Descriptors for speech (already measured by tools/ears-mcp speech_study):** F0 median/range (semitones), intonation range, F1–F3 (continuity-constrained, an open ruler item), spectral/source tilt (dB/oct), rate (syllables/s), pause share/length, breathiness proxy. Instruments/animals/environment get their own sets (NSynth already gives pitch/velocity/timbre labels; music_study gives tempo/key/loudness).
- **Default per profile:** the Voice Box default for a profile = the baseline of that profile's class (e.g. adult speech, then per-accent/age/sex partitions the corpora label), sampled/centred from the distribution — so `ozone-default` stops being a preset. Profile deltas (calm, bright, whisper, emotion) are expressed as DEVIATIONS from the baseline (z-distance), which is what the voice_profile_select call site and the mood layer need.
- **Living:** the baseline keeps updating from everything heard; the hits program already counts observed use. A heard voice can shift the baseline's distribution but never becomes the default identity (understanding or reproducing a voice is not adopting it — guide §4).
- **Closing the loop (analysis-by-synthesis):** render → the ears hear it (self-hearing already works: `self_heard` rows) → compare the measured descriptors to the baseline distribution → adjust. The same loop is how music is learned to be created: hear a corpus → baseline per instrument/genre descriptors → render → hear → compare.
- **Mammals:** a baseline per species also feeds S8 of the Voice Box plan (mammal profiles from vocal anatomy); real recordings are the check on any anatomical model.

## 4. Constraints to keep
- **Privacy/jurisdiction (Ley 172-13, biometric):** corpus speakers consented under their licences (VCTK forbids re-identification); LIVE microphone voices are never added to a baseline without the operator's consent gate (the mic-loop consent gate is an open Ears item) and are never published or announced to peers.
- **No fabricated numbers:** a descriptor no tool measured stays absent; a baseline built from N items states N and the sources; derived figures say they are derived.
- **Licence hygiene:** per-item licence recorded; non-commercial items flagged; AudioSet audio never mirrored.
- **Downloads:** `curl -f`, sizes/hash verified, `download_check` before use, manifest entry (rules from the 2026-11-19 incidents).

## 5. Build order (proposed; the Voice Box is docs-only by the 2026-11-19 ruling until the operator says go)
S0 resolve the VCTK listing (read the licence on the DataShare page), download a subset to quarantine, run `download_check`, run speech_study per speaker (the ruler is validated; fix the open F0-continuity/formant-labelling limits first or report them) → population distributions. S1 write the Baseline record + recompute-from-provenance. S2 derive `ozone-default` from the speech baseline (replace the static vector; keep the old vector as the measured comparison). S3 hear it back through the ears and compare to the corpus (the ruler). S4 NSynth instruments baseline + music_study. S5 animals/environment by licence. S6 per-profile partitions (accent/age/sex as labelled by the corpora). S7 live updating with the consent gate.
