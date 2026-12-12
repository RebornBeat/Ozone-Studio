# 06 — Voice, animals, languages and the living baseline (the earlier presentation work, folded in)

Sources read: the operator's earlier presentation `tools/voicebox-presentation/baseline-voice-v2.3.html`, `tools/voicebox-presentation/sound_taxonomy.json`, `docs/SOUND_CORPORA_AND_LIVING_BASELINE_2026-11-23.md`, `docs/VOICE_AND_ALL_MODALITIES_FULL_STATE_2026-11-24.md`, `docs/VOICE_LIVE_CAPTURE_STATE_2026-11-30.md`, and the operator's recorded rulings. Everything stated as measured is quoted from those; nothing was re-measured today.

## What the earlier voice presentation (v2.3) already shows — honestly
- **Progression, one sentence heard through five configurations** (base engine, rules on, durations off, everything on, human baseline active) beside a real human recording (LibriSpeech dev-clean, CC BY 4.0).
- **Measured, not claimed:** Whisper word-error rate on 61 sentences / 918 words: base 52.6 %; rules on, durations off 48.3 %; everything on without a baseline file 49.5 %; with the human baseline active 55.8 %. Later: fitted durations with variation off 48.0 %; fitted plus human baseline 53.6 %. Reading: the human spread currently *costs* intelligibility; the constants are unfitted and the baseline is a 40-speaker / 104-window seed.
- **Its own caveat:** "I cannot judge how these sound." The measured stages are shown; the last voice is a real person for reference.
- **Built and checked then:** an own aligner (flat-start EM, monotone Viterbi: 19.0 ms mean boundary error, 92.6 % within 50 ms on engine renders), any-format decode in the engine (WAV, FLAC, MP3, Ogg, AAC, ALAC, AIFF, CAF, MKV; Opus by fallback), nine Lexicon languages rendering IPA, CJK segmentation, tone contours, nasal vowels; 18 + 29 tests passing at that time.
- **Two operator corrections kept in the story:** *no caps* (all 2,703 utterances / 40 speakers, not 6 per speaker) and *work from the graph* (a speech-corpus extractor makes Corpus › Speaker › Recording › Word › Phone with Precedes / Contains / OccursDuring edges).

## What this means for the world presentation (an honest recommendation)
Ozone's own voice is **not yet intelligible enough to narrate a public show** (about half the words wrong on the measured ruler). So:
- Use a **human narrator** (the operator, or a person chosen for accessibility) for the main narration.
- Show **Ozone's own voice as its own scene** — "this is how far a from-scratch voice has come, measured honestly" — with the progression and the real human beside it. That is a positive, true story about open work.
- If the operator wants Ozone's voice to narrate, run the intelligibility gate again after Z.ai's build and decide then.

## The sound domains already captured (the living baseline)
`sound_taxonomy.json` classes (each class gets its own measured profile; human speech is the template):
| Domain | Classes |
|---|---|
| human speech | read speech, spontaneous speech, singing |
| mammal | canid, felid, equid, bovid, cetacean, pinniped, primate, chiropteran (bats), elephantid, ursid, mustelid, rodent, other mammal |
| bird | songbird, corvid, raptor, owl, waterfowl, other bird |
| other animal | amphibian, insect, reptile, fish |
| instrument | keyboard, string, wind, brass, percussion, voice-like, synth |
| music | track, stem, loop |
| environment | rain, thunder, wind, water, fire, traffic, crowd, urban, indoor, nature |
| machine | engine, alarm, appliance, tool |

Operator rulings that shape every idea here: **sound is full-state environment capture**; the default voice is a **living baseline per profile** of everything heard (many speakers, species, instruments, environments), not a preset; **music is learned to be created from how it sounds**; **species rules are measured per-class baselines** with human as the template; the engine must **not inherit speech-era limits** (audible, ultrasonic and infrasonic bands, native sample rate, call-level descriptors, open class tree); language fields are human-speech only and stay **null until a language is identified**; **no forced aligner is installed** (still studying); a heard voice is **never adopted as identity**; **the microphone stays off** and live-mic voices need the consent gate.

## Languages
- A **Lexicon per language**, hear languages first, then **language identification** (self-trained), then per-mammal "language" research, then **tie language to EEG** (operator direction).
- **Reply language** is a setting (default English); a reply to a human selects the human profile; **prompt-language handling** (native / English pivot / both) is a settings decision.
- Nine Lexicon languages render IPA today (per the v2.3 page); the rest are to be captured from real corpora.

## Voice-and-animal presentation scenes (proposals, each gated on a real run)
| Scene | What the audience sees and hears | Gate |
|---|---|---|
| V1 | **The progression** — the same sentence in five engine stages beside a real person (LibriSpeech, CC BY 4.0), with the error rate on screen | exists (v2.3 page); re-run after build |
| V2 | **Every voice is measured** — pitch range, speaking rate, pauses of 40 speakers as a map; "who is in the data" | needs graph read-back |
| V3 | **What a language sounds like** — vowels, tones, nasalisation for several languages with their IPA | needs LID / corpora (Common Voice, FLEURS, VoxLingua107) |
| V4 | **The animal kingdom as profiles** — a whale, a wolf, a songbird, an elephant, a bee, a frog, each shown as call, spectrogram, measured profile and range map | needs animal files (see 07) |
| V5 | **Who is calling? (biodiversity census)** — a night of forest recordings → species list and map | needs field recordings |
| V6 | **Individual voices in the wild** — the same whale or bird recognised across seasons | needs labelled long-term recordings |
| V7 | **Instruments and music** — each instrument's measured character; a piece's structure; music built from how it sounds | needs NSynth / FSD50K (licence-checked) |
| V8 | **The environment as sound** — rain, wind, traffic, crowd, fire, water; a place's soundscape as a baseline | HAVE partially (ESC-50 NC licence caution) |
| V9 | **Language and brain** — the same word in different languages and the EEG that follows (research) | HAVE EEG KaraOne; needs aligned task data |
| V10 | **Giving a voice back** — a voice bank made with consent, never adopted as identity; consent screen shown | needs a consenting volunteer |
| V11 | **Hear data** — a genome, a protein or an EEG turned into sound (sonification) | needs build; any real graph |
| V12 | **Honesty slide** — the word-error numbers, the thin margins, what is not yet good | exists |

## Ideas specific to voice, animals and living baselines (beyond files 01 and 04)
- VA-01 **Voice atlas of the world** — measured speech baselines per language and region, owned by the speakers' communities.
- VA-02 **Hearing-loss simulation** — play any recording as a person with a given audiogram would hear it, to teach designers.
- VA-03 **Voice and ageing research** — measured changes across a life, with consent.
- VA-04 **Vocal-health screening research** — measures like jitter, shimmer and spectral tilt over weeks for voice teachers and clinicians.
- VA-05 **Cross-species rhythm comparison** — how pause and call timing compares across birds, bats, whales and human speech; report differences and similarities without ranking.
- VA-06 **Calf and pup vocal development** — when young animals learn their calls (whales, bats, songbirds).
- VA-07 **Dialects of animals** — the same species' calls differing by population, a conservation signal.
- VA-08 **Bioacoustic deep-time** — old recordings versus today: what has gone quiet.
- VA-09 **Sound of extinct and rare species** — preserved recordings made searchable and linked to specimen scans.
- VA-10 **Instrument building** — an instrument-maker's wood, shape (3D / CAD) and measured tone together.
- VA-11 **Acoustic ecology of festivals and cities** — what a place sounds like across a year.
- VA-12 **Child-safe voice of an assistant** — one profile chosen, no cloning of real people.
- VA-13 **Translation of intent between species is NOT claimed** — the show states plainly that only measured structure and reproducible context are recorded.
- VA-14 **Noise as a pollutant, measured per species** — what level disturbs which class.

## Files needed (summary; the full table is 07)
Animal calls by class (xeno-canto, BirdCLEF, Watkins marine mammal database, DCLDE, Orcasound, bat and insect sets), more languages (Common Voice, FLEURS, VoxLingua107, Commons spoken articles), instruments and environment (NSynth, FSD50K, ESC-50, AudioSet ids only), long-term soundscapes, and a consenting volunteer for voice banking. Every licence re-read on the source page; every download through `download_check`; Ozone's own web path used for finding and linking sources.
