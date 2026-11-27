# Capless handling review (2026-11-26)

> **Operator:** "when removing caps we need to ensure we handle capless properly".

No caps means every item is processed, so it is not enough to delete a limit. Each uncapped path must stay bounded in **memory** (stream or chunk) and sensible in **time** (an exact algorithm with the right complexity). This file reviews every cap removed on 2026-11-26.

## Status meanings
- **OK:** linear or bounded memory, exact result.
- **FIXED:** the uncapped path needed a change, and it has been made.
- **OPEN:** handled correctly but not yet streamed or chunked. It is an EDIT.

| removed cap / refusal | where | complexity now | memory now | status |
|---|---|---|---|---|
| dna.py 50-record cap, 2 Mbp refusal, 20 kb origin-wrap scan | graph-mcp extractor | ORF scan linear per record; the wrap scan is 2× the record | the extractor holds one record and builds the whole graph (500 bp windows → nodes) | OK for genomes; the **graph** of a very large genome is big: graph-mcp sharded recording (`shard`) is the chunk path. **OPEN:** use shards for dna |
| protein.py 200-record cap, 2000-residue sequence cut | extractor | linear | linear in the FASTA | OK |
| audio.py 2000-onset cap | extractor | linear in frames | linear | OK |
| geo.py 3000-feature cap, 200-vertex Within sample | extractor | Within is O(pairs × vertices) | linear | OK for normal files. **OPEN:** spatial index (bbox grid) for very large collections; the bbox prefilter already prunes |
| expr_graph top-2000-variance genes | extractor | sample–sample correlation over all genes: O(samples² × genes) | samples × genes (already loaded) | OK (samples ≪ genes) |
| sigseries 400 correlations | extractor | O(ch²) pairs | O(ch²) | OK |
| text.py 2000 sections, 5000 paragraphs, 500 co-occurrences, cut content | extractor | linear; co-occurrence O(Σ entities² per sentence) | linear | OK |
| grid.py 64 zones | extractor | linear in tiles | linear | OK |
| mathdoc 300-char statements; speech_corpus 200-char transcripts | extractors | — | — | OK |
| net.py 20 000 edges | extractor | linear | linear | OK; **OPEN:** shards for huge graphs |
| grn_graph 500 motifs | extractor | feed-forward search O(Σ out-degree²) | one node per motif | OK; **OPEN:** shards for dense networks |
| chem.py ≤ 8-atom rings | extractor | BFS per (atom, neighbour) O(n·d·(n + e)) | linear | OK for molecules; crystal-size inputs belong to the native molparse SSSR (convergence) |
| craft expr top-10 genes → every \|t\| > 3 | study | linear | linear | OK |
| haptic 20 pressure maps; EM 50 snapshots; hyperspectral 200 signatures | pipelines (graph nodes) | linear | linear | OK |
| BCI waveform over first 100 spikes | pipeline | linear in spikes | O(waveform length) accumulators | OK |
| CAD 50 joint edges; geospatial 20 nearest; uidocument 20 declarations | pipelines | linear | linear | OK |
| intelligibility_wer 10 speakers → every utterance | eval tool | linear in utterances (ASR time) | per utterance | OK (long run, stated) |
| proteomics structure.rs: contacts skipped > 8000 CA, 5000-contact and 5000-CA truncation | engine | contacts via a **cell grid**: O(n) expected | O(contacts) | FIXED (grid replaced O(n²)) |
| structure.rs "first MODEL only" | engine | every model as chains | linear | OK |
| NW alignment refusal > 3000 residues | engine | O(n·m) time; **Hirschberg** above 50 M cells | O(n + m) | FIXED |
| IMU real.rs 2000-point decimation, 1000-point path | engine | linear | output ∝ input (the samples arrive inline) | OK |
| hyperspectral real.rs RX first 24 bands; 500 hits | engine | covariance O(px·b²), inverse O(b³) | O(b²) + the cube | OK; the cube itself → next row |
| ReadEnviCube 64 M-cell refusal | engine | linear | **the whole cube in memory** | **OPEN:** band-by-band / line-by-line streaming (BSQ / BIL / BIP offsets are computable) |
| ReadMatCube (.mat) | engine | linear | the whole MAT file (matfile.rs reads it whole; miCOMPRESSED needs inflate) | **OPEN:** a streaming element reader for uncompressed variables |
| radar real.rs 200 detections; thermal 2000 regions | engine | linear in detections / regions | linear | OK |
| EDF reader (new) | engine | linear | was the WHOLE file × 4 (f64) | **FIXED:** streaming record reader; spans read only their records; whole-recording powers in 60 s chunks |
| EEGLAB .set whole-recording powers | engine | linear | was the whole span | **FIXED:** 60 s chunks from the .fdt. **OPEN:** data embedded in the .set (not .fdt) is still read whole by matfile |
| depth ICP exhaustive nearest neighbour | engine | was O(n·m) per iteration | O(m) grid | **FIXED:** exact cell-grid search |
| point-cloud spacing | engine | cell grid, exact | O(points) | OK. **OPEN:** LAS / PCD files load whole (`std::fs::read`) → stream point records |
| similarity.rs all pairs | engine | O(n²) time, exact | O(n) per item while ranking | OK. Huge collections: exact blocking by shared identifiers (an inverted index over set elements) is the scalable exact path. **OPEN** |
| CFAR / RX / regions → graph nodes for every detection | engines | linear | linear graph | OK; very large outputs → sharded recording |
| text graph and protein_structure graph (every contact) | graph-mcp | linear | one graph JSON | **OPEN:** recording through `shard` when large (graph_record supports shards for some modalities; extend to all) |

## Principles applied
1. **Exact algorithms, better complexity:** grids, Hirschberg and streaming are used instead of sampling or cutting.
2. **Processing granularity is not a cap:** 60 s chunks and 500 bp windows are fine, because every sample is still used.
3. **Output size proportional to input is fine.** When a result is large, it is **recorded in shards**, never cut.
4. **A caller-set limit stays allowed:** e.g. `max_cells` passed explicitly. A **default** refusal is not.

## Added 2026-11-26 (later)
| removed cap / refusal | where | status |
|---|---|---|
| `graph_build` 512 MB file refusal | graph-mcp server.mjs | **REMOVED.** Large files now reach the extractors; those that load whole files (dna / protein / text / geo / net / chem_legacy / sigseries) are the OPEN streaming rows above |
| chemistry `infer_bonds` "more than 5000 atoms: skipped" + O(n²) | native molparse | **FIXED:** exact cell grid, every atom |
| chem.py 400-atom refusal | graph-mcp extractor | **FIXED:** converged onto native (chem_legacy keeps the old behaviour for comparison only) |
| security-mcp `process_top` default 15 / clamp 100 | security-mcp | **FIXED:** a caller limit only |
| voice GetTranscripts / GetArchived default 50 | voice pipeline | **FIXED** |

## Size-refusal sweep (2026-11-27): rule = STREAM FIRST, then drop the limit; until then a DATA-DERIVED guard, never an invented number
On this machine, removing a limit from a tool that loads a file WHOLE replaces a refusal with an out-of-memory crash (that happened live). So a fixed size cap is replaced by: (a) streaming, when the tool can stream; or (b) until then, a guard that refuses only when the file cannot fit in the AVAILABLE memory (`/proc/meminfo` MemAvailable) and names streaming as the fix.

| where | was | now |
|---|---|---|
| graph-mcp `graph_build` | 512 MB fixed (removed 11-26, which exposed OOM) | **(b)** MemAvailable guard (11-27) |
| `text.py` | 5 MB fixed refusal | REMOVED (the guard above covers memory) |
| `phylo_graph.py` / `grn_graph.py` | 20 000 nodes / edges | REMOVED |
| `tools/shared/graph_record.mjs` | 50 000 nodes / 200 000 edges: the whole recording failed; keywords from the first 400 nodes, cut to 80 | **FIXED (2026-11-27):** generic SHARDED recording (breadth-first from entry points, greedy packing within both limits; shard containers under one parent; EVERY cross-shard edge kept in the parent's file); keywords from every node |
| craft-mcp 512 MB, ee-mcp 64 MB, cad-mcp 256 MB, ears-mcp MAX_BYTES, document-mcp (OZONE_DOCUMENT_MAX_MB) | fixed file-size refusals | **(b) DONE 2026-11-27:** shared `tools/shared/mem_guard.mjs` `assertFitsInMemory` (MemAvailable). **OPEN:** streaming per tool |
| affinity-runner 20 MB base64 | payload size of a base64 argument to another MCP server | **DECIDE:** a protocol / message bound of the receiving server (read its limits) vs a cap |
| browser-mcp download cap | fixed byte cap on downloads | **DECIDE:** a security bound on untrusted downloads (quarantine) or a cap? Read with download_check's own rules |
| browser-farm 32 KB value / command | message-size bounds on a remote control channel | **DECIDE:** protocol / security bound (likely keep, labelled) vs cap |
| geospatial-mcp Overpass radius ≤ 5000 m | respect for a shared free external service | KEEP (an external service's fair-use limit, stated; not a data cap) |
- **Audio engine (2026-11-27):** the 5000-beat cap is removed. **FIXED same day (hop clamped to <= window; every sample read):** `MAX_ANALYSIS_FRAMES` (40 000) widens the hop on long audio. When the hop exceeds the window, samples between frames are NEVER READ (silent skip): an EDIT is needed (chunked feature passes or a frame-summary stream). `energy_curve` at most 600 points: a display resolution, to be labelled or chunked.
- **uidocument graph assembly (2026-11-27): FIXED.**
  - It truncated itself to 5,000 nodes / 20,000 edges for a host limit that NO LONGER EXISTS (src/mcp_graph.rs: never refused or cut by size).
  - It clipped every text and attribute value to 500 characters.
  - It silently skipped edges with no host relation name.
  - Now: every node and edge is kept, text and attributes are kept full, and unmapped relations are reported in `bounds.unmapped_relations`. The test is inverted (a large document is NOT truncated).
- **image decode (2026-11-27):** the fixed 64 MP limit is replaced by a MemAvailable guard (w×h×4 bytes vs memory available now; the reason names tiled decoding). **OPEN:** tiled / streamed decoding for images larger than memory.
- **execFile `maxBuffer` (2026-11-27): FIXED.** Every tool had fixed output limits (8 / 16 / 32 / 64 / 256 MB) that KILLED the child and failed the call when its output was larger. That hit ee, android, cerebrix, craft, code-graph, dna, connectome, ears, threed, security (5 modules), cad, roblox, graph and document. They are now `Infinity`; the output is in memory either way.
  - **Still fixed and kept:** `timeout` values. They guard against hangs. **OPEN:** whether long jobs (studies over large files) need progress-based timeouts instead of fixed ones.
- **Model-prompt slices (2026-11-27): FIXED.** Previously several judgements were made from a slice:
  - classification lists were cut at 20 / 25 / 30;
  - kinematics `joint_types` showed the first 5;
  - CAD `sample_part_names` showed the first 5.

  Now:
  - batches of N for item classification;
  - every PAIR of batches for relationship inference;
  - per-type counts over every joint;
  - every part name.

  **Recorded, not changed:**
  - image `dominant` colours are the top 6 bins (a definitional count; the full histogram is not returned). DECIDE whether to return every populated bin.
  - the 80-character content cut in the geospatial relationship prompt (evidence must come from that text). OPEN: send full content (chunked).
- **Host JSONL readers (2026-11-27): FIXED.** `read_to_string` + silent `filter_map(.ok())` read the capture routes (grpc `read_jsonl`), vault audit, meta_loop refinement actions / flags, history version rows and file history, and `/methodology/refinement`. One invalid-UTF-8 byte made the WHOLE file read as empty, and unparsed lines vanished. All of them now use `durable_write::read_jsonl`: lossy lines that never stop, unparsed lines counted and warned. **Left for the consciousness pass:** `src/consciousness/voice_loop.rs:82` and `chat_signal.rs:63`.
- **Geometry stripped in graph building (class found 2026-11-27 in geospatial; FIXED there).** Graph nodes keeping only a bbox / centroid of a measured shape lose the shape.
  - **To audit per modality:** depth (plane polygons, cluster point sets), thermal ComputeGridRegions (FIXED 2026-11-27: `pixel_runs` row runs = exact shape), hyperspectral regions, CAD faces, sonar / radar contacts and tracks, IMU trajectories, uidocument (geometry kept: checked).
  - **Fix pattern:** keep the full geometry on the node (attributes / properties; sharded recording handles size), then exports become real.
