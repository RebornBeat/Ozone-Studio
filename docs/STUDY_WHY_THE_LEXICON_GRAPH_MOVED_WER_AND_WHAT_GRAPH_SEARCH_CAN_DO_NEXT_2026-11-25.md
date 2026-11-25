# Study (capture only, no edits): why switching to the graph Lexicon moved WER from ~90–100 % to ~50 %, why the rest of the work did not, and how full graph search can close the remaining gap toward 10–20 %

Operator question (2026-11-25): "why we weren't working on graph data in full and what we worked on prior — when we switched the Lexicon to the graph is where we got the jump from 90 to 40–50 — study to correlate how graph search, capturing it all, can bring it to 10–20." Everything below is taken from the repo record (git log + docs); numbers are the recorded ones, nothing is projected as a measured result.

## 1. The recorded WER trajectory (Whisper base.en, 61 sentences / 918 words unless noted)
| date | what changed | WER | source |
|---|---|---|---|
| 11-23 | engine rendered with the **letter-to-sound fallback** (no host token ⇒ Lexicon unavailable, silently) | ~94–102 % | commits efe5256, 6f35194; VOICE_INTELLIGIBILITY_DIAGNOSIS §5 |
| 11-23 | **same engine, real Lexicon pronunciations from the graph/Lexicon**, no acoustic stages | 66.7 % | 6f35194 |
| 11-23 | + acoustic stages (vot/locus/poles/nasal/fric) | **52.6 %** | 6f35194 |
| 11-23 | tables learned from crude proportional/DTW alignment | 98.7–102.6 % (rejected by the gate) | 89853f8 |
| 11-24 | Klatt duration rules on | 49.5 % | 5bda37f |
| 11-24 | durations fitted from 125,305 aligned human phone tokens, variation off | 48.0 % | 5061040, 3087b98 |
| 11-24 | + human baseline (variation) on | 53.6 % (55.8 % unfitted) | same |
| 11-25 | fitted steady-state formant table | 79.6 % (rejected; 45.8 % reference) | 4ff4137 |
| 11-25 | durations from quantised medians | 55.3 % vs 45.8 % (rejected) | X ledger |
| ref | real human recordings 4.5 %, Piper 6.1 % (same Whisper ruler) | — | 0cd9b63 |
So the "jump" you remember is real and has one cause: **pronunciation**. The engine's WER fell by ~40 points the moment each word's phone sequence came from the graph Lexicon (a relationship: Word —realised-as→ phone sequence, per language, with alternates) instead of a guess. Every later change (rules, fitted durations, variation, formants) moved the number by 1–5 points, or made it worse, and the gate rejected the worse ones.

## 2. What we worked on, and why it did not use the graph in full
1. **Hand-set acoustic targets** (one steady formant target per vowel, hand noise settings per consonant) — then *scalar* fits of them: durations (−1.5 pt), steady formants (worse), medians. A measurement collapsed to one number per phone throws away the relationships (context, neighbours, speaker class, position) that the graph holds.
2. **Alignment quality** — proportional/DTW alignment contaminated every fit; the own aligner (flat-start EM, Viterbi, refinement) only became trustworthy on 11-24 (19 ms mean, 92.6 % ≤ 50 ms). Until then "fit from the graph" fitted noise.
3. **Data volume** — the 61-sentence test set, one 5.4 h corpus; 357 speakers / 36,962 utterances were only graphed on 11-24/25 (V3 "redo on full graphed data"). Earlier fits were on subsets.
4. **Reader machinery** — fitters scanned graph FILES linearly in one process; no node-level query, no index, no mergeable fan-out (review of 11-25). That is why "graph search" was not yet usable for training: H1–H24 (graph_index, /graph/query, sketches, context cells, class profiles) were only edited 11-25 and the host library compiles only now.
5. **Container-level reach** — audit C: the recorder linked a graph only to its file and identical-subject siblings, so span-out from one shard could not reach its corpus siblings, the aligned set, the cells, or the Lexeme containers (J8 edits close this; not yet run).
6. **Engine/rendering levers** unrelated to the graph (vocoder, SPSS core, own aligner, bias audit) — needed, but not where the 40-point lever was.
Net: the one place we used the graph **as a per-token queried truth** (Lexicon) was the one place WER fell by 40 points; everywhere else we used it as a bulk table source for hand-built scalars.

## 3. The correlation (what the record supports, and what it does not)
- Supported: WER responds to **per-token truth looked up by relationship** (word → phones). The remaining distance is the acoustic/prosodic side, which is still **not looked up per token** — it is a handful of fitted constants per phone class.
- The analogous lookup for acoustics is **per (phone, context) truth**: for each phone in the word being rendered, the graph already holds thousands of real aligned tokens with the same left/right phone, stress, word position, speaker class — their formant trajectories (onset/mid/offset), duration, level, F0 contour, source tilt. That is exactly what H10 `context_cells` + `/graph/query` group-by compute, and what SPSS (context features → decision trees → per-state Gaussians → MLPG) consumes.
- NOT supported by any measurement yet: that this reaches 10–20 %. The real/Piper rows (4.5 % / 6.1 %) show the ruler allows it; whether OUR renderer gets there is decided only by the gate. No predicted figure is claimed here.

## 4. Lever → graph query → relationships it needs → status
| lever | graph search that supplies it | relationships/entities required | status |
|---|---|---|---|
| L1 context-dependent trajectories (the single largest remaining gap) | `group_by (phone, left, right, stress, position, class)` over aligned Phone nodes → onset/mid/offset formants, duration | Phone —Precedes→ Phone, Phone —InContext→ cell, Recording —SpokenBy→ Speaker(class) | H10 edited; needs run on streamed aligned shards |
| L2 consonant spectra/bursts/nasal zeros per phone | per-phone, per-context spectral moments from `Measure` moments | Phone —MeasuredIn→ Measure | Measure edited+built; needs full re-measure at validated 10 kHz |
| L3 source: tilt/breathiness/F0 contour by class | class-level `Measure` tilt/HNR/F0 tracks | Speaker —InClass→ Class; X11a–d captured in full | X11 captured; needs Measure run per class |
| L4 realised vs Lexicon pronunciation (reductions, function words) | Word nodes: realised phones vs Lexeme phones, per position/rate | Word —Mentions→ Lexeme, Word —Realises→ phones (speech_links, Lexicon **alternates** now preserved) | edited; needs Lexicon resolve for the new corpora (the `lexall.sh` loop was killed by the crash) |
| L5 unit/segment retrieval by span-out | span_out from the word's Lexeme container → aligned tokens of that word across speakers (same-word cross-speaker) | container-level lineage Lexeme ⇄ Recording ⇄ Corpus (J8 `graph_link`, hub, inverses) | edited; not run |
| L6 prosody (rate, pauses, phrase-final lengthening) | hazard/duration group-by by position and phrase boundary | Word/Phrase Precedes/Follows | pause hazard written; fit pending |
| L7 scale | more corpora, per-language Lexicons, no caps | fan-out over all shards (sketch/fanout.py) | machinery edited; run is operator-controlled |
| L8 renderer | SPSS (own HTS-style) trained from the above cells | SPSS Train/Speak/Describe pipeline | built (spss crate); real-speech round trip not yet run |

## 5. How to MEASURE the correlation instead of asserting it (the plan, all gate-decided)
1. Ladder: start from the current best (≈46–48 % held-out), add ONE lever at a time resolved from the graph per token (L1 first), render the same held-out sentences, report WER with the paired-bootstrap interval and per-sex split. Record the slope per lever as a graph Run node (ValidatedBy the gate).
2. Two rulers: add a second ASR ruler (Whisper base.en hallucinates on synthetic audio; real-speech calibration 4.5 % shows it is usable but blunt), and the acoustic distance to real/Piper.
3. Graph-resolved fraction: log, per render, what share of phones had ≥ N real tokens in their context cell (backoff to a coarser cell when below N, recorded) — so a gain can be attributed to graph coverage, and thin cells (ZH, single-sex cells) are visible rather than hidden.
4. Held-out whole corpora (test-clean/test-other, dev-*), never speakers seen in training; reject any lever that regresses the pooled WER, exactly like the phone tables were rejected.
5. Stop rule: only a gate pass moves a number into a doc as "result"; projections stay out.

## 6. What this changes about the next steps
- The 10–20 % attempt is a **graph-search project first** (L1, L4, L5 need container-level reach and the node index) and a renderer project second (SPSS consuming the cells). That ordering matches where the 40-point jump actually came from.
- The edits that matter most are the ones just made and now compiling: `graph_index` + `/graph/query` (H1–H3), `context_cells` (H10), `speech_links` + Lexicon alternates (H15), lineage + hub + `graph_link` (J8), class profiles resolved by the host from the graph (X7).
- Run order when the operator says: Lexicon resolve for new corpora → align streaming → re-measure at 10 kHz → context cells → class profiles registered → SPSS Train → ladder.
