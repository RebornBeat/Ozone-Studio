# Voice v3 — redo everything on the FULL graphed data, through our own audio handling (captured 2026-11-24)

Operator direction (verbatim intent): v2 page content (nine languages / nine human voices from Commons, the first baseline from 11 voices, a Lexicon per language, LID → mammals → brain, replies pick the human profile) is the starting content; v3 EXPANDS it. Everything is handled by our own from-scratch audio engine (shared/acoustics.rs, audio/sound engines, own aligner), every number re-measured, nothing omitted, NO caps, all graphed data. Training and retraining happen once everything is captured; ALL prior training is redone on the full set, including the Piper comparison, and ALL of it is graphed (work from the graph where possible). Pauses etc. are captured in the Lexicon with their relationships.

## Rulings
1. **No caps, no subsets.** Fit on every utterance/speaker/clip in the graph and on disk. A held-out evaluation split is allowed only when declared with its size. (Correction made 2026-11-24: a 6-per-speaker/300 cap in the human-alignment manifest was replaced by all 2,703 dev-clean utterances / 40 speakers. Memory: feedback_never_cap_training_data.)
2. **No stage dropped on an unfitted ablation.** Stages dur/pause/range/vary/tone/nasal stay ON; ablations are measurements to guide fitting, not verdicts. Results so far (61 sentences, 918 words, Whisper base.en; ledger has the table): all on 49.5 %; with the baseline file active (variation/pause/range now drive) 55.8 %; vary off 49.5 %; pause off 51.0 % — i.e. sampled variation is the stage that currently costs intelligibility; to be fitted (rate/range/pause draws conditioned on content, per-speaker coherence, clamp tighter than p10–p90 where the measured WER says so), not removed.
3. **Everything re-measured through the engine.** v2 numbers (11-voice baseline, nine-language clips, tilt/range/rate/pause) are re-run via `audio/sound Describe` + speech_study on ALL available recordings, not the 11-voice seed.
4. **Piper comparison redone on graphed data.** Piper renders (reference only, insights not dependency) of the same texts as the human utterances are ingested as graph entities (Recording → per-phone alignment → descriptor rows) next to the human and engine renders, so the comparison is a graph query, not a script's JSON. Applies to all voices/profiles compared earlier.
5. **Lexicon carries prosodic/timing facts with relationships.** Per language, per entry and per context: aligned phone durations (distribution), pause-before/after statistics (probability, length), phrase-boundary evidence, stress/tone realisation, nasal-vowel flag, speaker/profile provenance and the Recording each was measured from (relationship edges: Entry —measured_in→ Recording, Entry —follows/precedes→ Entry with gap distribution, Phone —realised_as→ duration distribution, Boundary —before→ Entry). Lexicon shards stay per-language; no cross-language rule borrowing; language rules only after LID.
6. **Call sites / statics** registered: CALL_SITE_EXPANSION_REVIEW rows 26–32; STATIC_LOGIC_REGISTRY entry 2026-11-24.

## Work list (all items captured; status as of this note)
| # | Item | Status |
|---|---|---|
| A | Human alignment on ALL 2,703 dev-clean utterances with own aligner (8 EM iterations) → per-phone durations, pauses | RUNNING (host lexicon_phones reviews being answered) |
| B | Fit duration constants + pause rules + range/rate draws from A (per phone class, per language) → fitted table through the WER+distance gate | after A |
| C | More human corpora (only dev-clean is local): LibriSpeech train-clean/other, VCTK, Common Voice/FLEURS/VoxLingua107 per language — acquire (quarantine + download_check, licence line verified), align, include | to do (needs download approval path) |
| D | Nine-language Commons voices + all Commons spoken articles per language (harvest resumes) re-measured via engine; per-language baselines AFTER LID | to do |
| E | Piper/other voices as graph entities (reference measurements only) — redo comparison on graph | to do |
| F | Lexicon timing/pause/boundary relationships (item 5) — writer in host + graph-mcp extractor | to do |
| G | LID trained on VoxLingua107 + FLEURS (held-out gate) → per-language rules | to do |
| H | Mammals (species baselines, harvest running/resumable), EEG language-linked labels | to do |
| I | v3 presentation: keeps all v1 + v2 content, adds this; hear progression per stage | to do |

## Update 2026-11-24 — human alignment result and a ruling
- Own aligner on ALL 2,703 dev-clean utterances (stdin, no cap): 8 EM iterations, log-likelihood/frame non-decreasing (-52.05 → -49.91), 2,010 utterances aligned (all words have real Lexicon entries), 0 skipped.
- **693 utterances (710 distinct words, mostly names) have words with no real Lexicon entry.** RULING (operator): they are NOT filled with the engine's letter-to-sound ("we will not corrupt"); training uses real data only. They are recorded as a named gap (`~/ozone-data/voicebox/align/human_all/lexicon_gap_words.json`) and closed by acquiring REAL pronunciation data (larger dictionaries, real recordings of the names). A letter-to-sound helper started for this was deleted before use.
- Graph-first: new extractor `tools/graph-mcp/extractors/speech_corpus.py` (Corpus › Speaker › Recording › Word › Phone with Precedes/Contains/OccursDuring); the alignment output is to be written back through it so durations and pauses live on the graph. Registration of graph-mcp in the running host is still to be done (tool server not up after restart).

## Audit 2026-11-24 — is anything trained on non-human/engine-made data? (human data only going forward)
| item | what it is | verdict |
|---|---|---|
| Lexicon shards (10 languages) | CMUdict / WikiPron entries only; `learned.tsv` empty everywhere | real dictionary data; nothing engine-made |
| Gap words (710, 693 utterances) | already captured NATIVELY by `resolve_words` → `zsei_data/lexicon/en/captures.jsonl` ("not in the lexicon", context `ears-mcp:lexicon_phones`) — 710 of 710 present; they resolve when real entries arrive (import / `/lexicon/learn`) | gap, never pre-filled |
| Learned phone tables (`~/ozone-data/voicebox/tables*`) | measured on human audio BUT boundaries came from DTW against ENGINE renders (engine timing leaks into the human measurement); opt-in only (`OZONE_AVB_TABLES`), rejected by the gate | SUPERSEDED by the own aligner on human audio; not to be used |
| Aligner self-test model | trained on engine renders | test-only; the human run starts flat |
| Piper / engine renders (paired set) | reference measurements and WER tests | never training input; Piper comparison to be redone from graphed rows |
| `zsei_data/voice/self_heard` (4 wavs) | Ozone hearing its own voice | not in any manifest; excluded from training |
| Whisper | WER ruler | measurement only |
| Baselines (`ozone-default`, LibriSpeech 40 speakers / 104 windows) | human, but a sampled window set | to be re-measured on every window, all corpora |
