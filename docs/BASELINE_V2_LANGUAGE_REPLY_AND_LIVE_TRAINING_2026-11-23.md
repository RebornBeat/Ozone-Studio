# Baseline v2: all languages, reply profile + language settings, live training categories, insights — captured 2026-11-23 (operator directions during the presentation work; docs only)

## 1. What was measured (from FILES, not a live microphone — background noise was on; no mic capture was used)
Eleven real single-speaker clips (9 languages from Wikimedia Commons spoken articles + the 2 English recordings of the Nov 19 study), all measured with tools/ears-mcp/speech_study.py (sha1 of each download verified against Commons' listing + Ogg magic + `download_check` pass; files under ~/ozone-data/real/speech_lang, quarantine copies under ~/ozone-data/quarantine/lang; resolved picks + licences in tools/voicebox-presentation/lang_picks.json).
| voice | F0 Hz | range st | tilt dB/oct | syll/s | pause |
|---|---|---|---|---|---|
| Russian | 98 | 8.3 | −7.1 | 6.7 | 5% |
| Arabic | 100 | 30.9* | −9.4 | 5.3 | 0% |
| English B (m105) | 113 | 16.4 | −6.4 | 4.4 | 13% |
| Chinese | 114 | 26.5* | −8.4 | 3.1 | 32% |
| French | 124 | 6.7 | −9.1 | 5.2 | 10% |
| German | 127 | 24.7* | −10.6 | 4.4 | 11% |
| Japanese | 141 | 12.7 | −8.1 | 3.7 | 21% |
| Portuguese | 187 | 8.9 | −3.8 | 3.4 | 0% |
| English A (Fabroni) | 242 | 13.7 | −10.3 | 2.3 | 0% |
| Hindi | 254 | 9.2 | −5.0 | 6.6 | 0% |
| Spanish | 276 | 9.6 | −7.6 | 3.4 | 27% |
\* above 20 st: probably F0-tracker octave errors (no continuity limit; octave-jump shares 0.7–5.9%); treat as unreliable until the ruler gets continuity-constrained F0.
**Seed baseline (DERIVED: median of the 11; single speakers, not a population):** F0 127 Hz, range 12.7 st, tilt −8.1 dB/oct, rate 4.4 syll/s. **Engine default (measured same ruler):** F0 126, range 3.9, tilt −12.0 → the default already has the right CENTRE PITCH and misses range and tilt. **Baseline-informed profile (intonation 2.0, brightness 0.2):** range 8.9, tilt −11.2 (first step; intonation moves range, brightness moves tilt the wrong way above 0.5).
Presentation (private artifact): https://claude.ai/artifact/R3qvjPD2U4xymXAPX1Ajgo — 3:29 narrated by the Voice Box itself with the baseline-informed profile, plus the real clips; sources in tools/voicebox-presentation/.

## 2. Operator directions captured this session
1. **Update the baseline "from four to all"** (the pitch-range 4 st default → all voices): every baseline update takes into account the Lexicons and languages; capture and expand as we review, like walks.
2. **Profile selection when Ozone replies:** a reply goes to a human, so the reply voice selects the HUMAN profile (voice_profile_select stays per response; the human baseline is the default for human-directed replies; other profiles — species, instruments, environment — for other contexts).
3. **Settings: language.** Default English; allow other languages. Settings needed: reply language, prompt-language handling, per-profile language.
4. **Prompt language handling (decision pending, to be a SETTINGS option):** the Lexicon is the dictionary per language, so a prompt in language X can be (a) UNDERSTOOD NATIVELY — tokenised, classed and resolved with X's Lexicon through the existing text modality; (b) PIVOTED — translated to English for internal processing and the reply produced in X; (c) BOTH — original kept as the source of truth in the graph, English pivot stored as a derived view, reply language per setting. Recommendation (not decided): (c), because the original text must never be lost (doctrine: capture everything) and the pivot is only a view; translation itself is a judgment/model call site with a registry row, never a silent rewrite. Open: where translation sits (prompt normalisation Stage 2 vs reply only), cost of a model call per prompt, languages the model handles poorly.
5. **Language identification (self-trained) first, then mammals, then EEG** (docs/LANGUAGES_LEXICON_AND_LANGID_2026-11-23.md).
6. **Live training is categorised** (what trains, how, with which gate):
| Category | What updates live | Gate / record |
|---|---|---|
| Lexicon | learned/corrected/heard pronunciations (outrank rules), new Lexemes on hit, per-language shards | strength-N votes or operator correction; `/lexicon/learn`; hits |
| Sound labels | SoundEvent labels (class, speaker profile, language) | detector + strength-N votes; novelty judgment |
| Baselines | running distributions per class/profile/language (counts + measured values, provenance) | recomputable from provenance; no confidence scores |
| Detectors | language-ID, sound-event, speaker-profile classifiers | held-out gate: replaces the working detector only if it beats it on held-out data; versioned graph entity |
| Voice profile choice | preference hits for voice_profile_select | hits only, "trust stored hotness" |
| Live microphone | any of the above from the mic | operator consent gate + jurisdiction (biometric) — not built; none used so far |

## 3. Insights from the work done (all recorded; where noted, in docs/EDITS_PENDING_BUILD_TEST_2026-11-22.md)
- Edits E1–E10 built/tested; the tests found 2 real bugs (zip listing parse, Gerber arc sweep under the y flip); retro-audit of 235 data files found only the exec-bit/nested-zip items.
- Walk B4 findings 1–11 (walk model not honoured at one call site, no circuit breaker on missing key, paragraph cursor, stale agent queue, SecurityFinding churn from an expected "needs root" answer, 61 relevance votes vs 6 with sweeps off, a plan branch asking for confidence scores, background loops spend the 20 rpm OpenRouter window).
- Key location: key only in the EU config inline, not in a local vault; vault→pipeline env path built (6c70b28), operator can `vault set ApiKey OPENROUTER_API_KEY` and unlock.
- Voice: playback works end-to-end (engine → aplay → ears self-hear "Speech"); robotic sound is the narrow pitch range and steep tilt, not a fallback voice; fallback code still present (removal is a later, approved step).
- Commons API rate limit (HTTP 429 after bursts) — pace requests.
- `ozone_agent_requests` returns every stale request (~3 MB); parse it from the saved file (tools/walk-scorecard/pending_agent_requests.py).
- During this session two tool calls were rejected by the operator by accident; the work was resumed, nothing lost.

## 4. Next (in order)
(1) finish B4 and the walk campaign (running); (2) F0 continuity + labelled formants in the ruler so ranges >20 st stop being suspect; (3) per-language shard import (WikiPron adapter) and shard schema for tone/pitch accent/script; (4) language-ID trainer + held-out gate + `language_identify` call site; (5) Baseline record + `ozone-default` derived from the baseline (replaces the static vector); (6) settings: reply language / prompt-language handling / reply-profile; (7) mammals, environment, music baselines; (8) EEG ↔ language.
