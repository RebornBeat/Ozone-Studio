# All languages: live Lexicon per language, multilingual speech to hear first, language identification (self-trained), later mammals and EEG — captured 2026-11-23 (operator direction; research + capture, nothing built yet)

## 0. Operator direction
The Lexicon is per language (only English exists today: `zsei_data/lexicon/en`, CMUdict, class list). Capture ALL languages (Spanish, Japanese, Chinese, and every other), keep updating the LIVE Lexicon graph. First let the operator HEAR different languages spoken; expand the dataset on languages; then work on identifying languages (self-trained). Later: language per mammal (species/profile "languages" if a language is present), and later tie language to EEG.

## 1. What exists (docs/LEXICON_AND_EARS_ARCHITECTURE_2026-11-17.md §2, src/lexicon.rs)
One SHARD per language (`zsei_data/lexicon/<lang>/entries.tsv` + `languages.json`), a `LanguageProfile` (phoneme inventory, number words, abbreviations, letter-to-sound rules) as graph data, `Lexeme` containers materialised on hit, hits recorded, `/lexicon/resolve|languages|learn`. A language with no pack is an HONEST error — never English rules on Spanish. Class API for function/content words added 2026-11-22 (`lexicon::is_function_word/function_words`) works for any installed shard.

## 2. Pronunciation lexicons for other languages (found by search; licences to re-verify on source pages)
| Source | Finding |
|---|---|
| WikiPron (CUNY-CL/wikipron; Wiktionary mining) | IPA, space-segmented; one release reports >5 million word–pronunciation pairs from 348 languages (the 2020 paper: 1.7 M); CODE Apache-2.0, the Wiktionary-derived DATA has its own terms (Wiktionary is generally CC BY-SA — NOT confirmed in the results) |
| Wiki-pronunciation-dict (danielswolf) | MIT licence listed for the code; dictionary data separately — check |
| CC-CEDICT (Chinese), JMdict (Japanese), Montreal Forced Aligner dictionaries | NOT covered by the searches — next lookups (readings: pinyin/kana; tone and pitch-accent need their own fields in the shard schema) |
Schema consequences to capture: `notation` already allows non-ARPAbet (IPA); needed per-language extras — tone (Mandarin/Cantonese), pitch accent and mora (Japanese), lexical stress differences, script (Hanzi/kana/Arabic/Devanagari/Cyrillic), segmentation (no spaces in zh/ja), right-to-left text, normalisation (numbers, units) per `LanguageProfile`.

## 3. Multilingual speech corpora (hear + train + language identification)
| Corpus | Finding |
|---|---|
| FLEURS (Google) | 102 languages, 2,009 n-way parallel sentences (FLoRes), CC BY 4.0 |
| VoxLingua107 (TalTech) | 107 languages, 6,628 h training (avg 62 h per language, very uneven), 1,609 verified eval utterances; CC BY 4.0, copyright remains with the original YouTube owners |
| VoxPopuli | 1.8k h transcribed speech, 16 European languages; ONE source says CC-BY-NC 4.0 — unconfirmed |
| Mozilla Common Voice | language count / hours / licence NOT confirmed by search — look it up |
| Multilingual LibriSpeech, Tatoeba audio | no results — look up |
| Wikimedia Commons "Spoken Wikipedia" (what we use to HEAR languages now) | real human recordings per language category: es 500+ (listing capped at 500), de 500+, ru 477, fr 343, zh 318 (mixed Chinese varieties: filenames starting `Zh-` are Mandarin, `zh-yue` Cantonese, `Cdo` Min Dong), pt 194, ar 58, hi 6, ja 4. Licences read per file via the Commons API: CC BY-SA 3.0/4.0 |
Rate limit found live: the Commons API answers HTTP 429 after a burst of calls — pace at several seconds per call and back off.

## 4. Language identification (self-trained) — design
- A `language_identify` call site (already in the Lexicon call-site list; "only when script + lexicon hit-rate are ambiguous") plus a TRAINED detector: log-mel/embedding classifier over VoxLingua107/FLEURS clips, stored as a versioned graph entity, gated by the held-out rule used for the keyword ML (replaces the working detector only if it beats it on held-out data). Text LID from script + Lexicon hit-rate first (mechanical, review-before-judge).
- Labels are DATA (per-language nodes + examples), so adding a language needs no code. Absent = "language unknown", never a guessed default.
- Ears `SoundEvent` carries `language` once identified; the Lexicon shard of that language resolves words; the Voice Box picks the language's phoneme inventory (S-plan renderer targets).

## 5. Later (recorded)
- **Mammal "languages":** when a species' vocal repertoire has structure worth treating as a language (e.g. bottlenose dolphin signature whistles — OpenWhistle dataset), give it a `LanguageProfile`-like entry (units, contexts) fed by the same SoundEvent baseline; identification per species/profile reuses the LID machinery.
- **EEG ↔ language:** tie language (heard, spoken, imagined) to the EEG modality (KaraOne imagined-speech data + Sentdex/Cerebrix recordings already in the real-data set): language label on EEG windows; cross-modal edges EEG window ↔ SoundEvent ↔ Lexeme. Not started.

## 6. Order
(1) HEAR: download one real recording per language from Commons (resolve from the API listing, `curl -f`, verify Commons' own sha1 + Ogg magic, `download_check`, manifest entry) and play them for the operator — done below in the session log; (2) language shards: import adapters (WikiPron TSV → shard, IPA) starting with es/ja/zh/fr/de/ru/pt/ar/hi, extend the shard schema for tone/pitch accent/script; (3) FLEURS/VoxLingua107 subsets for LID training + the held-out gate; (4) `language_identify` call site + registry row + drift test; (5) per-language Voice Box targets; (6) mammals, then EEG.
