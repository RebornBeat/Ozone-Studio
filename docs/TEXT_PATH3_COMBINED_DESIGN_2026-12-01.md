# Text Path 3: one combined default path for all models (design draft, 2026-12-01)

> **STATE NOTE 2026-12-01 (later):** this was a DESIGN DRAFT; it is now BUILT (EDITED, not compiled) as `process_chunk_path3` — see §5 (corrected after the operator's review: the first build was wrong). The status lines "DESIGN DRAFT" and "nothing is edited until the operator confirms" below are historical. Open: Phase 4 graph confirmation, the Path 1 / 2 / 3 comparison runs.

**Operator intent (2026-12-01):** "at first we use [Path 1 / Path 2] to test, and the point was to identify all from Path 1 and Path 2, the pros from each, to make it one combined, the default PATH 3 for all models."

**Status:** DESIGN DRAFT for operator review.
- It is drawn from the code (`assets/pipelines/modalities/text/main.rs`) and today's live evidence.
- The side-by-side test runs of Path 1 vs Path 2 on the same files (§4) are what confirm or change it.
- Nothing is edited until the operator confirms the design.

## 1. Path 1, Deconstructor (top-down; current default; code: process_chunk_path1, detect_paragraphs_ordered)
| Strength | Weakness (evidence) |
|---|---|
| Paragraphs found directly in the window, so the model sees layout cues (blank lines, indentation, headings) | ≥ 7 model calls per paragraph: detection + 5 order votes + coherence check (live: 1 line ≈ 7 calls) |
| Sentences listed with ONE call per paragraph span (cheap for capable models) | Sentences only inside ACCEPTED paragraphs, so a rejected span's text is missing from the graph in the mixed case (S22 4a) |
| Whole-chunk clean in one call | The coherence vote is format-dependent: one-utterance lines got YES from one model and NO from another (S9) |
| Paragraph carry across chunks (ParagraphCarryState) | Relies on a capable model to judge paragraph units in the window; a small model's judgement is weak here |

## 2. Path 2, Constructor (bottom-up; code: process_chunk_path2, extract_sentences_ordered, Phase 4 construct_paragraphs)
| Strength | Weakness (evidence) |
|---|---|
| EVERY sentence is captured first, so no text is lost to a paragraph rejection | Sentences 1×1 with dual 5× validation (order + correction): ~11+ calls per sentence |
| O(1) prompt state, fragment carry across chunks; fits small models | Paragraphs exist only after the full sentence graph (grammar / coreference first), so later |
| Paragraph boundaries from GRAPH EVIDENCE (shared coreference, cross-sentence relationships, shared subjects); a model vote only for weak / ambiguous boundaries | Surface layout cues (blank lines, indentation) are not part of Stage 1's evidence (graph-only) |
| Correction validated on the meaning axis; a failed correction keeps the original | Many calls per short line on line-record text |

## 3. Path 3: the combined default (proposal)
1. **Sentences first, every byte covered** (from Path 2):
   - the unit of capture is the sentence (or, for line-record formats, the record);
   - nothing depends on a paragraph being accepted.
2. **Call shape adapts to the READING MODEL, not a different path:**
   - one listing call per window span when the model's window and capability allow (Path 1's efficiency);
   - 1×1 when it does not (Path 2's O(1) state);
   - the same deterministic span guard + validation either way;
   - chunking stays "to the reading model's window" (doctrine).
3. **Paragraph boundaries = evidence, then judgement where evidence is weak:**
   - **(a) surface evidence from the window** (blank lines, indentation, list / heading markers, the format the section tracker found) NOMINATES boundaries (static, nominate only);
   - **(b) graph evidence** (Path 2 Stage 1: coreference, relationships, shared subjects) confirms or merges;
   - **(c) a strength-N vote ONLY** where (a) and (b) disagree or are weak (Path 2 Stage 2).
   - Far fewer calls than Path 1's 7 per paragraph.
4. **Format-aware units:** the section / format tracker's detected pattern (e.g. "one utterance per line, ID-prefixed") makes each record its own unit. No per-line coherence vote on records (fixes S9 / S22 4c).
5. **Clean / correction:** per-sentence correction validated on the meaning axis, the original always kept (Path 2), with the whole-chunk clean only as a reading aid, never replacing positions.
6. **Votes:** T4 (a failed vote pauses + retries); rejected candidates kept for review (T2); the exclusion of the proposing model (T5).
7. **Resume:** a per-chunk checkpoint (T1b): a resumed run skips completed chunks and validated units.
8. **Carry across chunks:** both carries (paragraph carry from Path 1; sentence-fragment carry from Path 2).

## 4. Test plan that confirms Path 3 (from the operator's intent: test both, take the pros)
- **Files (real):**
  - 777-126732.trans.txt (line records);
  - a prose document with clear paragraphs;
  - a document without blank-line paragraphs;
  - a multi-chunk long text (carry).
- **Run each on Path 1 and on Path 2** (the path is chosen per run for testing). Record, per file:
  - model calls;
  - wall time;
  - paragraphs / sentences captured;
  - bytes not under any sentence;
  - rejections + review rows;
  - agreement with a human reading.
- **Compare; adjust §3 where the evidence says so; then build Path 3 as the default for all models.**
- Paths 1 / 2 stay selectable for testing and comparison (legacy-until-transferred doctrine).

## 5. BUILT (EDITED, not compiled; 2026-12-01, E3 + E4) — CORRECTED after the operator's review
**The first build was wrong** (commit c1dd7b1): it accepted blank-line spans as paragraphs with no judgement (a static rule standing in for a judgement) and took only Path 1's unchecked listing call: the weaknesses of both paths, not their strengths. Replaced by `process_chunk_path3`:

| Design item | What the code does now |
|---|---|
| Sentences first, every byte covered (Path 2) | one listing call per layout span (Path 1's efficiency); `verify_listed` verbatim guard (a sentence not found verbatim goes to the review store, never kept); `uncovered_gaps` re-listed (2 rounds); anything still uncovered becomes its own unit AND a review-store row; a span that lists nothing is re-asked 3× (Path 1 silently returned an empty list) |
| Correction validated on meaning; original always kept (Path 2) | `sentence_correction_validation` strength-N per changed sentence; failed → the ORIGINAL is the content (Path 1 kept the unchecked correction); rejected corrections go to the review store |
| Boundaries: layout NOMINATES | `layout_break_between` (blank line / indented new line): static, nominates only |
| Boundaries: a call site PROPOSES | zero-shot `text_paragraph_boundaries` (sentences marked [n] in the text as written; independent of the nomination; re-asked 3×) |
| Boundaries: vote only on weak / disagreeing evidence | agreement → boundary stands (no vote); disagreement or no proposal → strength-N yes/no "does a new paragraph begin here?" (`confirm_times_yes`, T4 retry) |
| Carry across chunks | same contract as Path 1 (open paragraph: absolute start + tail; `chunk.is_complete_paragraph`) |
| Whole-chunk clean | a reading aid only, positions never replaced |
| Votes T4 / T2 / T5, checkpoint E2 | unchanged and apply |
| Default for all models (E3/E4) | `ProcessingPath::Path3` default; host Auto → Path 3 (model-class split removed); Paths 1 / 2 stay selectable |

**Call cost per chunk (typical):** 1 clean + 1 listing per layout span + 1 boundary proposal + votes only at disagreements + 1 vote-set per CHANGED sentence. Path 1: ≥ 7 per paragraph. Path 2: ≥ 11 per sentence.
**Phase 4 confirm built 2026-12-01 (see MASTER_OPEN_ITEMS 7). Earlier note:** graph-evidence confirm / merge of paragraphs for Path 3 (it runs as for Path 2 where a chunk has no paragraph nodes; confirming nodes that exist is the next refinement); comparison runs Path 1 / 2 / 3 on the same files (design §4).
