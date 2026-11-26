# Superseded code register: one place, past and current (2026-11-26)

> **Operator:** "in past and current and all work superseded, so we don't maintain a confusion … we will use Ozone-Studio to follow the codebase (its MCP indexes it) … have we cleanly removed properly?"

**What each state means:**
- **REMOVED:** gone from the tree; its features were ported or captured first; recoverable from git at the commit named.
- **PARITY REFERENCE:** kept on purpose and LABELLED in the file and in any tool that exposes it. The native engine is the measurement of record.
- **PORT PENDING:** partly superseded; the still-unique part is named and ported before the rest goes.

Nothing here is a silent deletion. Each entry names its replacement.

## 1. Voice / speech (this pass)
| item | superseded by | state | recovery / note |
|---|---|---|---|
| `tools/voicebox-presentation/align_phones.py` (Whisper word timestamps + PROPORTIONAL split of each word among its phones + Python LPC) | the NATIVE graph-based aligner: `shared/align.rs` (audio `Align`, own MAS-style EM) driven by `mas_align_run.py` → `build_aligned_manifest.py` → speech_corpus graph | REMOVED | `git show bd61ba7:tools/voicebox-presentation/align_phones.py` |
| `tools/voicebox-presentation/dtw_align.py` (DTW of real audio against Ozone's own render) | the same native aligner | REMOVED | `git show bd61ba7:…/dtw_align.py` |
| `tools/voicebox-presentation/fit_phone_tables.py` (tables from align_phones / dtw rows, Python LPC) | `fit_phone_acoustics.py`: the same `phone_tables_<profile>.json` format, from the graph, native `Measure`, Lexicon stress | REMOVED | `git show bd61ba7:…/fit_phone_tables.py` |
| `tools/voicebox-presentation/word_table.py` (read align_phones rows; schwa test with fixed constants) | REWRITTEN onto the graph + native Measure. Its unique feature (heard-variant Lexicon candidates) is KEPT, with a data-derived schwa centre | REWRITTEN | old body `git show 8d80b76:…/word_table.py` |
| `tools/ears-mcp/speech_study.py` (Python numpy measurement; its 16 kHz order-12 formants are NOT validated, F1 up to 184 % off on the Y17 grid) | native audio `Measure` / `Describe` (shared/acoustics.rs) | PARITY REFERENCE | the header says so; the ears-mcp `speech_study` result carries `measurement_status` = PARITY REFERENCE ONLY. Used by `test_engine_parity.py` and `corpus_baseline.py` helpers |
| `tools/ears-mcp/corpus_baseline.py` (baselines measured by speech_study) | `remeasure_baselines.py` (native `Describe`, every window, no cap) | PORT PENDING | remeasure_baselines imports its manifest / window helpers. Next: move those helpers into a small shared module, then retire the speech_study measurement path inside corpus_baseline. **DATA:** baseline files measured by the old path must be RE-MEASURED before being cited (Y ledger §8) |
| craft-mcp `studies/video.py` + numpy + music_study path | the native video `Cinema` / audio engine (autotool.py) | PARITY REFERENCE (already labelled "retired, kept on disk as the parity reference") | — |
| `export_recognizer_lexicon.py` strips stress | — (recogniser acoustic models are stress-independent: a choice, not superseded) | KEPT (recorded) | — |

## 2. General pipelines (removed earlier today; full detail in PIPELINE_USAGE_AND_SUPERSESSION_REVIEW §3, §7, §9 and SUPERSESSION_SURGERY_AND_CONTEXT_REVIEW §2)
- **Pipelines 1, 2, 3, 4, 11, 13, 15, 16, 18, 19, 20, 22–29, 33, 34, 37, 38, 55** + rows 35 / 36: REMOVED.
- Recovery: `git show d1eb0db:assets/pipelines/general/<crate>/main.rs`; 15 / 19 / 22 / 23 / 37 from `6f0f1a9^` / `6a723f9^`.
- Ports into the host / engines are listed per crate. ContextAggregation (21) is KEPT (the operator's ruling).

## 3. Host code
| item | superseded by | state | recovery |
|---|---|---|---|
| `PipelineManager::register_builtin_into` (`#[deprecated]`, no caller) | the registry loop building builtin blueprints from `registry::PIPELINE_INFO` (just above it) | REMOVED | `git show bd61ba7:src/pipeline/mod.rs` |
| `acceptance == readability` rule text (file_reader.rs) | linking ≠ extraction (the operator's model) | KEPT AS LABELLED HISTORY ("RETIRED" paragraph) | — |

## 4. Modality fake arms (made real or honest today; nothing left that claims success without doing the work)
- StreamToUI ×18, HeadlessProcess (all 18 crates), 3D / depth / geospatial / sound / CAD arms: see HEADLESS_PROCESS_AUDIT and ALL_REMAINING_WORK §9–§10.
- The 51 blocks: salvaged per block (SALVAGE_LEDGER), not removed.

## 5. Python raw-file extractors: NOT superseded YET (convergence in progress)
- **Converged** (the extractor calls the native engine): code_symbols, protein_structure, kin, **chem (today)**, video, mathdoc, lines, hue, mesh (partly), codegraph (partly).
- **Still parse raw files in Python** (current, not superseded until ported): geo, dna, protein, text, audio, sigseries, grid, and pcb / phylo / net / expr / grn (no native reader yet). EXTRACTOR_CONVERGENCE_PORT_LIST.
- Each loses its raw parse only after its measures are ported (port-first rule).

## 6. For the live surgery: Ozone follows the codebase through its own MCP
Ozone indexes the repo as a CODE workspace (`ozone_link` / graph_on_link, `code_symbols`, the call-graph tools). After removals:
1. **Re-index:** re-link the repo folders (or let the file beacon catch the changes) so the code workspace graph drops / marks the removed files. A FileReference of a deleted file must show as missing, not current. **CHECK at the surgery:** what the beacon does on a deleted file. If it keeps a stale node, that is an EDIT (mark `missing`, never silently delete the node).
2. **Parity references** are labelled in their headers, so Ozone's code reading sees "PARITY REFERENCE ONLY", not a second measurement path.
3. **This register** is the document to give the surgery walk when it asks "which code is current?". Every removed item's replacement is named.

## 7. Done for §6 (2026-11-26, EDITED)
- **`file_beacon`:** a linked file that disappears was a silent `continue`. It is now recorded in `zsei_data/file_missing.jsonl` (container, path, missing or unreadable) and the container is rippled, so the code / file graph no longer looks current for removed files. Nothing is deleted.
- **Still recorded for the surgery:** the beacon walks only `KNOWN_USER_IDS` (0 and 1) to discover file references. A workspace under another user id is not watched: an EDIT (enumerate users from the store, like `/devices` now does from auth).
