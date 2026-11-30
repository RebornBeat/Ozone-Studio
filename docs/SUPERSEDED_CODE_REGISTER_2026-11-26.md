# Superseded code register: one place, past and current (2026-11-26)

> **Operator:** "in past and current and all work superseded, so we don't maintain a confusion … we will use Ozone-Studio to follow the codebase (its MCP indexes it) … have we cleanly removed properly?"

**What each state means** (states corrected 2026-11-26 after the operator's ruling below):
- **LEGACY (RETAINED):** superseded in design, but the replacement is not yet built, run or gated. Kept for TRAINING / COMPARISON ONLY; nothing new is built on it; everything it does is being transferred to the graph path; retired only after the replacement has run on the same data and passed its gate, with the comparison recorded.
- **REMOVED:** gone from the tree; its features were ported or captured first; recoverable from git at the commit named.
- **PARITY REFERENCE:** kept on purpose and LABELLED in the file and in any tool that exposes it. The native engine is the measurement of record.
- **PORT PENDING:** partly superseded; the still-unique part is named and ported before the rest goes.

Nothing here is a silent deletion. Each entry names its replacement.

## 1. Voice / speech (this pass)
| item | superseded by | state | recovery / note |
|---|---|---|---|
| `tools/voicebox-presentation/align_phones.py` (Whisper word timestamps + PROPORTIONAL split of each word among its phones + Python LPC) | the NATIVE graph-based aligner: `shared/align.rs` (audio `Align`, own MAS-style EM) driven by `mas_align_run.py` → `build_aligned_manifest.py` → speech_corpus graph | LEGACY (RETAINED; restored 2026-11-26) | header states the rule; it produced real data (`~/ozone-data/voicebox/tables_dtw`, `phone_tables_*.json`) |
| `tools/voicebox-presentation/dtw_align.py` (DTW of real audio against Ozone's own render) | the same native aligner | LEGACY (RETAINED; restored 2026-11-26) | header states the rule; it produced real data (`~/ozone-data/voicebox/tables_dtw`, `phone_tables_*.json`) |
| `tools/voicebox-presentation/fit_phone_tables.py` (tables from align_phones / dtw rows, Python LPC) | `fit_phone_acoustics.py`: the same `phone_tables_<profile>.json` format, from the graph, native `Measure`, Lexicon stress | LEGACY (RETAINED; restored 2026-11-26) | header states the rule; it produced real data (`~/ozone-data/voicebox/tables_dtw`, `phone_tables_*.json`) |
| `tools/voicebox-presentation/word_table.py` (read align_phones rows; schwa test with fixed constants) | REWRITTEN onto the graph + native Measure. Its unique feature (heard-variant Lexicon candidates) is KEPT, with a data-derived schwa centre | REWRITTEN (graph) + LEGACY copy `word_table_legacy_rows.py` (row input, comparison only) | — |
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


## Operator ruling 2026-11-26: legacy = training / comparison only until fully transferred
> "these are legacy for training or comparisons only until all fully transferred, and we aren't building more on it, and we are transferring all we can from it onto the graph."

- `align_phones.py`, `dtw_align.py` and `fit_phone_tables.py` were REMOVED earlier this day before the graph replacement had been built or run. They are RESTORED as LEGACY (with headers). The old row-based `word_table` is restored as `word_table_legacy_rows.py`.
- **Retirement gate for each:** the graph path (native aligner → speech_corpus graph → fit_phone_acoustics / word_table) has run on the same corpora, and its tables / candidates are compared with the legacy outputs (recorded), and pass the voice gates (Y11 group gate, WER ladder).
- **Unchanged by this ruling:** the speech_study parity-reference label stays; the `register_builtin_into` removal stays (dead host code, no data path; restorable from git if wanted).

## Same ruling applied to the converged extractors (2026-11-26)
| item | replacement | state |
|---|---|---|
| `tools/graph-mcp/extractors/chem_legacy.py` (the pre-convergence Python XYZ parse) | `chem.py` → native chemistry `AnalyzeMolecule` (not yet built) | LEGACY (RETAINED): explicit modality `chemistry_legacy` only (`auto: false`, never auto-picked) |
| `tools/graph-mcp/extractors/kin_legacy.py` (the pre-convergence Python URDF parse) | `kin.py` → native kinematics URDF reader (not yet built) | LEGACY (RETAINED): explicit modality `kinematics_legacy` only |

**Retirement gate:** the native binaries are built and both extractors run on the same files; the graphs are compared (node / edge counts by type + bond / joint values) and recorded. Every later convergence (geo, dna, protein, text, audio, sigseries, grid) follows the same rule: the Python version becomes `<name>_legacy.py`, it is never deleted on convergence day.

**Also found:** `graph_build` refuses files over 512 MB ("over the 512 MB cap"). That is a size refusal, against "chunk, never refuse by size": an EDIT, streaming / sharded recording.


## corpus_baseline split (2026-11-26, EDITED)
- The native helpers (`engine_rows`, `aggregate`, `q`, `dist`, `DESC`, `NONSPEECH_DESC`, `svg_strip`, `draw`) moved to `tools/ears-mcp/baseline_native.py`.
- `remeasure_baselines.py` imports ONLY that module now.
- `corpus_baseline.py` keeps its CLI (re-imports the helpers) and is LEGACY for its Python measurement (`window_row` / `sound_window_row` via speech_study).
- `paired_set.py` still uses that legacy measurement (Piper / engine comparison rows): LEGACY consumer, retired with corpus_baseline after the native comparison run.

| `tools/graph-mcp/extractors/dna_legacy.py` | `dna.py` → native dna `AnalyzeSequence`, one record per call. Ported natively first: GC per 500 bp window, origin-wrapping ORFs on circular genomes (forward strand; reverse = stated gap), soft-masking | LEGACY (RETAINED): explicit `dna_legacy` only |

**Also fixed (same bug class):** the native dna engine CONCATENATED every record of a multi-record FASTA into one chimera sequence. It now refuses a multi-record call with the count; the extractor sends one record per call.
| `tools/graph-mcp/extractors/protein_legacy.py` | `protein.py` → native proteomics `SequenceProperties`. Ported natively first: GRAVY per 50-residue window + tryptic digest with monoisotopic masses (U / O masses included; other non-standard letters → no mass, never 0 Da) | LEGACY (RETAINED): explicit `protein_legacy` only. The legacy's two known faults (zero-valued unknown residues; `prot_nodes.append` commented out → no entry points) are fixed in the converged extractor |
| `tools/graph-mcp/extractors/geo_legacy.py` | `geo.py` → native geospatial `Analyze` + `CreateGraph {structural_only}` (new flag: no model hook, no save). Ported natively first: exact point-in-polygon with holes, NearTo | LEGACY (RETAINED): explicit `geospatial_legacy` only. Its known fault (holes ignored) is fixed natively |
| `tools/graph-mcp/extractors/text_legacy.py` | `text.py` → native text `StructureDocument` (structure.rs, a faithful port: sections / paragraphs / sentences / cues / definitions / citations / entities / co-occurrence / readability) | LEGACY (RETAINED): explicit `text_legacy` only |
| `tools/ears-mcp/music_study.py` `chords()` / `sections()` (Python chroma) | native audio `AnalyzeMusic`: `chords_from_chroma` / `sections_from_chroma` (port, same rules: 24 triad templates with r > 0.6, chroma novelty > 0.25 with 4 s windows) | PARITY REFERENCE: `study()` reports native as the value and the Python result under `parity_reference_python`. Frame grid differs (engine ~32 ms / 60–5000 Hz vs 4096 samples / 55–2000 Hz), so the comparison run is recorded before retirement |
| `tools/graph-mcp/extractors/sigseries_legacy.py` | `sigseries.py` → native EEG `SignalWindows` (signal_windows.rs, a faithful port: channel stats, per-window power, per-band peak channel, power correlations \|r\| >= 0.5) | LEGACY (RETAINED): explicit `signal_legacy` only. Its `load()` array reader is still used by the converged extractor (reading only; native .npz / .npy / .csv readers are OPEN) |
| `tools/graph-mcp/extractors/grid_legacy.py` | `grid.py` → native thermal `ComputeTileZones` (real.rs, a faithful port: tercile tile zones, adjacency + direction, detail PartOf) | LEGACY (RETAINED): explicit `grid_legacy` only. Known legacy fault fixed natively: single-tile zones were only COUNTED (`unlisted_tiles`), now every zone is a node. ComputeGridRegions (hot / cold sigma components) is a DIFFERENT analysis, kept beside it |
| `tools/graph-mcp/extractors/net_legacy.py` | `net.py` → native network `ReadEdgeList` (edgelist.rs: GML / JSON / text) | LEGACY (RETAINED): explicit `network_legacy` only. Faults fixed natively: self-loops and repeated pairs were SILENTLY dropped; GML edges with attributes before source / target were missed |
| `tools/graph-mcp/extractors/phylo_graph_legacy.py` | `phylo_graph.py` → native dna `ReadNewick` (newick.rs, iterative) | LEGACY (RETAINED): explicit `phylogeny_legacy` only. Faults fixed natively: `[..]` annotations (NHX / BEAST) were deleted; multi-tree files were refused; unparseable lengths became None silently; single-tip genera were skipped. **Still Python (OPEN port):** craft-mcp `studies/phylo.py` (the phylogeny STUDY: topology stats, ultrametricity, root-to-tip regression), which has the same comment-stripping / single-tree parser |
| `tools/graph-mcp/extractors/grn_graph_legacy.py` | `grn_graph.py` → native biology `ReadRegulatoryNetwork` (grn.rs) | LEGACY (RETAINED): explicit `regulatory_legacy` only. Faults fixed natively: autoregulation dropped; a non-numeric sign became +1 (invented); repeated edges overwritten; an all-one-sign network kept no sign. **Still Python (OPEN port):** craft-mcp `studies/grn.py` (the GRN STUDY: bi-fans, degree-preserving randomisation, power-law vs exponential), which uses the same lossy `read_edges` |
| `tools/graph-mcp/extractors/pcb_legacy.py` | `pcb.py` → native CAD `ReadKicadPcb` (kicad.rs) | LEGACY (RETAINED): explicit `pcb_legacy` only. Faults fixed natively: KiCad 5 `module` boards gave ZERO components; KiCad 7+ arcs were ignored (track length undercounted); unparseable numbers became 0.0. **Still Python (OPEN port):** ee-mcp `pcb_study.py` (the PCB STUDY: IPC-2221 current, clearances …), which has the same `module` / arc / `num(…, 0.0)` faults |

## Graph-path divergence (operator ruling 2026-11-30, GRAPH_PATH_DIVERGENCE_REVIEW §8): one graph per file = the host modality Analyze graph
| item | state |
|---|---|
| graph-mcp `graph_build` for host-owned formats (text, code, code_symbols .rs, lines, hue, audio, video, mesh, dna, protein, chemistry, kinematics, geospatial, math, protein_structure non-.cif) | **NOW returns the HOST graph** of the linked file (POST /graph/file → graph_on_link). The tool builds no second graph. `legacy: true` runs the ORIGINAL Python `<name>_legacy` (or the tool extractor when none exists) inline, as a labelled comparison, not recorded unless `record: true` |
| converged wrappers `text.py` (→ StructureDocument), `geo.py` (→ structural_only), `dna.py`, `protein.py`, `chem.py`, `kin.py` (2026-11-26 / 27) | SUPERSEDED: no path runs them (legacy runs use `<name>_legacy`). Kept on disk for the record; retire with their legacy pair |
| text `StructureDocument` / `structure.rs` | LEGACY, comparison only (labelled in the code) |
| text `Readability` action / `readability::measure` | LEGACY static splitter path. The formulas are now used by the HOST analysis via `measure_sentences` over the call-site sentences (Document node `readability`) |
| geospatial `CreateGraph.structural_only` | REMOVED (code); was a hook-less second graph |
| eeg SignalWindows, thermal ComputeTileZones, network ReadEdgeList, dna ReadNewick, biology ReadRegulatoryNetwork, CAD ReadKicadPcb | PORT PENDING (§8.2 step 2): readers stay; each is to be wired into its pipeline's Analyze → CreateGraph, the host routing the formats there; the tool's graph-building `.py` for them then becomes legacy |
