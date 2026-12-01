# Text: windows, paths, votes: original intent vs what runs (review, 2026-12-01)

> **STATE NOTE 2026-12-01 (later):** the findings below were true at the time; since then: **4a** (bytes outside accepted paragraphs) → built (E1; Path 3 covers every byte with a verbatim guard + gap re-listing); **4b** (model-class routing not wired) → closed by design: Path 3 is the default for ALL models and the host's Auto no longer splits by model class; **4d** (resume) → built (E2 per-chunk checkpoints); **4c** (one-utterance lines) → Path 3 has no per-line coherence vote. "Every linked text file runs Path 1" is no longer true (default = Path 3).

The operator asked (2026-12-01): "if it rejects … the window moves … is it captured properly … are we using windows appropriately to identify, or with graph, or both … what has been superseded from the original intentions — review all."

This is a review, not a decision. Every statement below names its source: the guide (`text_modality_guide.md`), the code (`assets/pipelines/modalities/text/main.rs` line numbers as of 7428342), or the live data.

## 1. Original intent (text_modality_guide.md)
- **Windows (chunks) are used ONCE, at intake** ("The Chunking Boundary"):
  - to fit any model's context;
  - for parallel work;
  - to anchor byte positions.
- **"Once chunking produces a ChunkGraph, the system always works on the graph — never reconstructs back to chunks for processing."**
- **Phase 1, per chunk:** clean, detect paragraphs, detect sentences, section state machine across chunks, Paragraph / Sentence nodes with positions, ChunkGraph.
- **Phase 2, across chunks:** link sentences → paragraphs → sections / documents; resolve paragraphs that continue across chunks.
- **Phases 3–4, graph-native:** grammar extraction on the full graph; embedded-modality detection with a 5× stable loop.
- **Two Phase-1 routes, chosen by the model class serving the request** (code comment, main.rs:611):
  - **Path 1 "Deconstructor" (LLM):** top-down. Paragraphs 1×1 in a window that moves through the chunk (carry-aware across chunks), then sentences listed inside each paragraph.
  - **Path 2 "Constructor" (SLM):** bottom-up. Sentences 1×1 first; paragraphs are CONSTRUCTED LATER FROM THE SENTENCE GRAPH (Phase 4, main.rs:5287).
  - **OMEX:** one native forward pass.
- This is the operator's recollection: "a window for paragraph detection first, then on the graph".

## 2. What actually runs (code + live)
- **Path selection:** only `processing_path` decides (main.rs:4918–4920). `executor_model` only selects OMEX; `Slm` does NOT route to Path 2 anywhere.
  - The graph-on-link job sets no path, so EVERY linked text file runs **Path 1**, whichever model serves it (agent, OpenRouter, BitNet). The model-class routing in the guide / comment is **NOT WIRED** (a gap, not a decision).
- **Path 1 paragraph window** (`detect_paragraphs_ordered`, main.rs:3724):
  1. The detection call proposes the next paragraph after `last_end`.
  2. `validate_paragraph` runs two strength-N checks:
     - (a) order: "is this the next paragraph boundary after offset X?";
     - (b) coherence: "is this ONE coherent paragraph … nothing extraneous, nothing missing?".
  3. **Accepted:** the node is kept and `last_end = end`: the window moves to the paragraph's end.
  4. **Rejected:** `last_end = start + 1`: the window moves just past the proposed start, so the same span is not proposed again and the next detection proposes the next one. The window ALWAYS moves forward on a rejection.
- **What a rejection costs (main.rs:5606):**
  - Sentences are listed per ACCEPTED paragraph.
  - If NO paragraph in the chunk was accepted, sentences are listed over the WHOLE chunk, so nothing is lost.
  - If SOME were accepted, the text of the REJECTED ones gets no sentences: **it is missing from the text graph** (now kept as a review row by T2, but not as graph content).
  - So the loss is in the mixed case, not in the window.
- **Live, today (777-126732.trans.txt, one utterance per line, 66 lines):**
  - **Before T2:** rejected lines were skipped silently.
  - **W4:**
    - every line's votes FAILED (OpenRouter 429 / daily limit; a tool-only model);
    - with S2 a failure counted as "no", so every line was rejected; the window moved line by line;
    - the rejections went to the review store (21+ rows);
    - since NO paragraph was accepted, the chunk's sentences would be listed whole (no loss at sentence level), but the paragraph layer was empty for reasons unrelated to the text.
  - **Earlier (W3):** one line (8) was accepted after the coherence check came to the agent; the others were rejected, which is the mixed case where rejected lines' sentences are lost.

## 3. T4 and the window: what changed, what to decide
- **T4:** a FAILED / unparseable vote is asked again with backoff; it never counts as "no".
- **On the window:** while a vote is failing, the window WAITS at that proposal (it does not move); once a real answer comes, YES → accept (move to end), NO → reject (move past start). A real "no" still moves the window exactly as before.
- **T4 does NOT force a paragraph:** it repeats the SAME yes/no question; it never re-detects or insists on a paragraph.
- **The operator's point:** in a moving window, "fail and retry" may be too strong. When the provider is down, the window stalls instead of moving on. Before T4 a failure moved the window but rejected the span; with T4 a failure holds the window.
- **Options (operator decision):**
  - **(a) T4 everywhere (current):** correctness first; a provider outage pauses the text job.
  - **(b) Window-aware:**
    - for in-window structural votes (paragraph order / coherence), a failed vote lets the window move on, the span stays as an UNJUDGED candidate (a review row marked "votes failed", not "rejected"), and its text is still covered by sentences (see 4a);
    - gates that act (removal, jurisdiction, voice confirm) keep T4.
  - **(c)** (a) plus re-judging the review store when a model is available.

## 4. Gaps found by this review (to capture, not yet fixed)
- **4a. Path 1 gap coverage:**
  - Text between accepted paragraphs (rejected spans) gets no sentences.
  - On the guide's principle ("the system works on the graph"), every byte of a chunk should end up under SOME sentence node.
  - Rejected / unjudged spans should be listed as sentences too (paragraph = none), to be tied later in Phase 2, as Path 2 already does for out-of-paragraph sentences (main.rs:4099).
- **4b. Model-class routing not wired:**
  - SLM → Path 2 is described but never selected.
  - For line-oriented text (transcripts, one utterance per line) and for a small voter (BitNet), Path 2 (sentences first, paragraphs FROM THE GRAPH) fits the guide better than Path 1's coherence judgement on single lines.
  - Wiring it = graph-on-link passes `processing_path` (or the text pipeline resolves `executor_model`).
- **4c. "Paragraph" on line-record text:** a one-sentence utterance record fails "one coherent paragraph developing one local point" for some models (NO) and passes for others (YES).
  - The same text got opposite verdicts depending on who answered (S9).
  - This is a format question (transcript lines are records, not prose paragraphs) that the section / format tracker could carry, not a per-line coherence vote.
- **4d. T1b:** a host restart stops the text job and it restarts from line 1 (no resume from completed chunks / paragraphs).

## 5. The call graph's pipeline picture: correct but incomplete
- **The presentation:** "text makes most of the model calls (15 sites); 19 other pipelines have one each (llm_zero_shot)". That is correct FOR THE 20 PIPELINES THAT MAKE MODEL CALLS (verified in code).
- **NOT said, and true:**
  - 7 modalities have NO model-call site at all: audio, chemistry, code, DNA, EEG, image, video. They are measurement-only pipelines (static readers / measures), so the call graph correctly lists none.
  - Their judgements, where any are needed, are the designed-not-built call sites of register §Q: chemistry borderline bond (Q45), audio chord (Q62), audio section boundary (Q64), EDF annotation → EventType (Q51), signal channel relation (Q60).
  - Image, video, DNA and code have no designed site.
- **Windows in other modalities:**
  - audio / EEG / signal use sliding measurement windows (deterministic: SignalWindows, band powers), not model windows.
  - Only text (and math via its one site) moves a MODEL window through content.
- **Whether each modality's analysis is complete on real data is the per-modality content check** (MASTER_TEST_GUIDE §29a "content check NOT RUN"), still to do with tests.

## 6. Superseded vs original (summary)
| Original intent | Now | Status |
|---|---|---|
| chunk once, then graph only | chunk once; Path 1 works per chunk, then graph phases | KEPT |
| LLM → Path 1, SLM → Path 2 | always Path 1 unless the caller names a path | NOT WIRED (4b) |
| every chunk byte under a sentence | only inside accepted paragraphs (whole chunk if none) | GAP (4a) |
| paragraph carry across chunks | carried (ParagraphCarryState) | KEPT |
| a failed judgement awaits | T4 (built today) | KEPT for gates; window votes = decision (§3) |
| a rejected candidate never silently dropped | T2 review rows (built today) | KEPT |
