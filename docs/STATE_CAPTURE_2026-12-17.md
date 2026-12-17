# STATE CAPTURE 2026-12-17 (full; read first when resuming)

PURPOSE: everything a fresh session needs to continue without this conversation. Supersedes docs/STATE_CAPTURE_2026-12-16.md for current state (that file stays as history). Read with docs/MASTER_PROMPT_2026-12-15.md (section 0 is the short form of this file) and docs/FULL_REMAINING_PLAN_2026-12-16.md (the running list).

## READ THIS FIRST (added at the end of 2026-12-17)
The entry point is docs/MASTER_PROMPT_2026-12-15.md section 0. A review after this file was written found twelve defects in the day's work (master prompt 0.7). Three change what section 6 below claims: source-graph registration (row 139) does NOT work yet; "every pair in a walk" covers one graph per modality; the stored CSP features leak into `CalibrateDecoder`.

## 1. Regime now (operator's standing orders)
- EDITS ONLY. No builds, no tests, **no parse checks either** (`rustfmt --check` was stopped by the operator: "did I tell you to run parses?"), until the operator says to rebuild. Then ONE guarded `-j1` rebuild and test of everything, the operator launches the host from the repo root, then measurement.
- NO FORKS unless the operator tells you to launch them.
- BUILD EVERYTHING NEEDED AS IT IS FOUND. Do not note a gap and move on, do not defer, do not label something a "build item". If something truly needs a file, a specification or a running host, say exactly which.
- NEVER REMOVE OR SHRINK WORK BECAUSE IT MIGHT NOT COMPILE. Tests and code stay; the final rebuild finds the errors.
- WORK THE LIST WITHOUT STOPPING TO SUMMARISE. One report when the work is done.
- ORDER OF PRIORITY (2026-12-17): intelligence expansion and semantic capture first (cross-modal nominators first), then the rest of the editable list. Weekly usage is nearly out: capture before working.
- ACCURACY FIRST, SPEED LAST. Text cost is explicitly accepted (section 2 below says why).

## 2. Insights from 2026-12-17 that change how to build
1. **Text semantics are the evidence for every other modality's links.** The text modality walks relationships and judges them; what it captures is what lets a judge decide that an image, a CAD file and a sound belong together. This is why the operator does not care about the cost of adding everything on the text side: it pays for itself in every other modality's graph. Design consequence: text links are made first, and the judge for a non-text pair is shown what text already established about both graphs.
2. **A nominator must never be an entry ticket where the question is semantic.** I gated cross-modal judging on the two graphs sharing a keyword. That is wrong: different words for the same thing (gearbox / transmission_housing) would never reach the judge, and graph search, span-out and fan-out can only traverse edges that exist. Correct shape: every pair in a walk reaches the judge; nominators (shared keywords, stated identifiers, same source, shared text neighbour) ADD EVIDENCE; a NO is recorded with its evidence and re-asked when the evidence grows. Status of the fix: see section 6.
3. **A rule may be an entry condition only where it is the definition** (time overlap for a causal nomination between measured events, identical stated coordinates for ContactLocatedAt, a critical band for masking). Where the question is meaning, identity or relevance, it is evidence.
4. **Facts are never judged.** A conservation status, a device model, a port's protocol, an experimental method is read, computed or looked up. A vote on a model's own pick of a fact rubber-stamps a fabrication. (`FACT_FIELDS` in tools/wire_unknown_fills.py.)
5. **"Not stated" is the last step for an Unknown, not the first.** Read, compute, judge (`judge::pick_declared`, `judge::fill_unknown_field`), and only then absent and said.
6. **A vantage point is not a structure.** One switch's neighbour table always looks like a star; traffic flows are conversations, not links. Compute a whole-structure type only from complete evidence.

## 3. What is built (all committed locally on main, nothing pushed, NOTHING compiled, run or tested since the no-build order)
The registry of judge sites is docs/ZERO_SHOT_CALL_REGISTRY.md. Commit messages carry the detail; `git log 58cde04..HEAD`.

### Intelligence / judging
- Every model-proposed relation and label in the typed pipelines takes the strength-N vote (`shared/judge.rs`: `vote_relations`, `vote_labels`), a NO recorded in `model_calls/confetti_catch.jsonl`.
- `judge::pick_declared` (pick one declared type, check it is on the list, vote) and `judge::fill_unknown_field` (judged fill of Unknown type fields through serde), wired into `create_graph` of 14 crates by `tools/wire_unknown_fills.py` (sites `<crate>:<field>_fill`).
- Text: 158 grammar types with written definitions; per-sentence grammar tree through pipeline 9 (`grammar_tree_zero_shot`; 900 has no implementation; spans located in code, never taken from the model; `OZONE_TEXT_GRAMMAR_TREE=0` switches it off); every type voted; constituents become `GrammarConstituent` nodes.
- Call-site rows 127 (sonar signature vs reference library), 133 (unmixing preprocessing), 136 (propagation environment), 138 (affected parts of a source edit, `Edit { judge }`), 142 (I-loop question category), 143 (attention measured, no level), 156 (IMU steps calibrated on the recording).
- Decision gate (pipeline 39 standalone): ethics voted per principle; no model reachable = Pause; emotion / identity scores absent. The host already routes 39 through its own review.
- Self-awareness efficiency and capability strengths absent until measured; self-model values count once.
- Cross-modal: host reference pass judges a pair before linking (`src/orchestrator/graphs.rs::cross_modal_pair_confirmed`, phases A, B, C); see section 6 for the correction.
- Other voted sites added: audio segment kind, video shot type, video camera movement, thermal anomaly type, network segment type, chemistry reaction class, hyperspectral material class, haptic causes_slip / causes_vibration, sound masking_of.

### Relations from written definitions
sound `MaskingOf` (ERB nominator + judge), haptic `CausesVibration` (stated slip-onset trigger + containment, judge when ambiguous), haptic `ContactLocatedAt` (identical stated coordinates), haptic `CausesSlip` (time overlap + judge; was every force x every slip), IMU `ExperiencesForce` (F = m a, only with a stated mass), sonar stripe `GeoreferencedAt`.

### Readers
BCI `Analyze` (EDF / EDF+ / BDF / GDF / BrainVision): motor imagery epochs, band power, leave-one-out decode, ERSP against a stated baseline, P300 and SSVEP through the existing actions. XTF side-scan stripes and attitude. SEG-Y trace decode. E57 cartesian point decode. LLDP / CDP / traceroute (`network/links.rs`). Antenna pattern files (Measured_CSV, MSI Planet). WAV bext / GUANO. IMU body model and haptic sensor geometry from a JSON file.

### Measurements and reads
Image composition from pixels incl. straight leading lines. Video subject scale and frame-to-frame camera motion. EM interference sources from events. Reads: nmap service name -> protocol + TLS, PDB / mmCIF stated assembly -> oligomerization, OSM highway / surface / maxspeed, math stated number sets, UniProt active-site role, IUCN category, benchmark IMU model, control plant and PID type. Code control-flow blocks for JS / TS / Java / Go / Kotlin. Math `ProofGap` nodes. Haptic grip values on nodes (slip margin and friction utilisation had been stored as `friction_coefficient`). Graph containers name their modality.

## 4. Behaviour changes the operator was told about
1. The standalone decision gate pauses a task when no model can be reached.
2. Cross-modal links are judged before they are made (they were unconditional).
3. The host `Modality` enum gained 22 variants: an older host binary will not read graph containers written after this.
4. `reflection` and `decision_gate` Cargo.toml gained `chrono` (shared/judge.rs needs it); lockfiles change on first build.

## 5. What is NOT established (read before trusting anything above)
- None of it has compiled. Since the parse checks stopped, not even syntax is checked. Earlier "parses" claims in the 2026-12-16 session used a grep that coloured rustfmt output could defeat: they are not proof.
- New definition tests are written and have never run.
- No judge site has been measured. New sites have no known-answer sets.
- Layouts checked against real bytes with Python (not with our Rust): XTF ping / channel / attitude packets on Demowreck.xtf; E57 point streams on bunnyDouble / bunnyInt32.
- Written from knowledge and NOT verified against their source document: ERB formula (Glasberg and Moore 1990), GDF event codes 768-772 / 783 / 1023, MSI Planet antenna layout, P.1546 representative clutter heights, EuRoC / TUM VI IMU models, the 158 grammar-type definitions.
- Conventions that need calibration: IMU step detector (0.25-2 s period window, 4/sqrt(n), 0.6 spacing), video shift search (6 px), image Canny / Hough settings.
- The 62+ generated `_fill` sites were generated by a script and checked in aggregate, not read one by one, and are not individually registered.
- Host `JUDGED_ACTIONS` now switches judging on for some `Analyze` actions (audio 103: a vote per active segment; video 104: a full shot measurement and votes per shot): heavy on long files, accepted under accuracy-first, unmeasured.
- Source-edit judging (row 138) runs only when a caller sends `judge: true`; no caller does yet. Text and code include `source_graph` and are not wired to it.
- Decision gate `QuickCheck` still decides by complexity thresholds.

## 6. Open, in order (updated at the end of 2026-12-17, commit e4c587b)
**Closed after this capture was first written** (edited and committed, not compiled or run):
- Cross-modal: every pair reaches the judge; nominators are evidence (`src/orchestrator/cross_modal_nominate.rs`: shared source / identifier / value, mention inside running text, overlapping coordinates and time, same duration / volume / extent, shared port, ORF translating to a stored protein, keywords, topics, neighbours); a NO is re-asked when the evidence changes; linked files' graphs get the same pass when they complete; a confirmed link is stored on both containers by the host.
- Call sites: 4 AMT branch prune judged, 5 plan reuse judged, 6 tool failures no longer dropped on a word, 7 model output type read from the catalog, 10 short methodology names judged, 13 orchestrator substring sweep (3 fixes), 19 reviewer sees base64 text decoded, 132 tolerance stated, 139 source graphs registered in the store, 161 link length judged, 164 multi-part feature node, 179 stoplist no longer filters. Every section B row has a disposition (worklist section E).
- Readers and measurements: BrainVision ASCII, BCI CSP (refitted per fold), KMALL `#MRZ` soundings (offsets verified on the four held files), CAD joint geometry from assembly mates.

**Editable, still open**
1. UI / walk animations / deployment guides.
2. Row 19 remainder: show the reviewer a media payload's modality-graph digest.

**Needs a file or a specification from the operator**
JSF, CST, GRASP, HFSS, NEC2 sample files; the XTF bathymetry record specification; the Crippen paper (doi 10.1021/ci990307l); a real BrainVision ASCII export (the reader is written from the format description only).

**Needs the rebuild or the running host**
The guarded -j1 rebuild + tests; all of docs/CALIBRATION_PLAN_ACCURACY_FIRST_2026-12-16.md (now including the new cross-modal, plan-reuse and branch-prune sites, and CSP against a known dataset); node-type value review on real graphs; 11 quinoid and 9 organometallic chemistry cases; passes 2 and 3. Cost to watch on the first run: cross-modal asks about every pair of different-modality graphs in a project.

**Kept on purpose**
Unreachable fabricated bodies in eeg/main.rs stay until their replacement has been built, run and gated (legacy-until-transferred).

**Operator-only**
Launch the host, push, EU sync, pairing, restart, vault, bootstrap_peers, absolute data_dir.

## 7. Incident worth knowing (2026-12-17 01:40)
Backgrounding the terminal session left a FORKED COPY of the same conversation running in the background. Two sessions then worked the same list in the same files for about three minutes and committed on top of each other. The copy was stopped by pid, its four commits were read and reconciled (6651459). If commits appear that this session did not make, check `ListAgents` and `ps` for a second session before editing.

## 8. References
- Master prompt: docs/MASTER_PROMPT_2026-12-15.md
- Running plan: docs/FULL_REMAINING_PLAN_2026-12-16.md
- Judge registry: docs/ZERO_SHOT_CALL_REGISTRY.md
- Call-site review and worklist: docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md, docs/CALL_SITE_DISPOSITION_WORKLIST_2026-12-15.md
- Cross-modal design: docs/CROSS_MODAL_EDGE_LINKS_AND_AUTO_RUN_2026-12-15.md, docs/GENERATION_AND_CROSS_MODAL_PLAN_2026-12-14.md
- Fundamentals ledger: docs/FUNDAMENTALS_LEDGER_2026-12-15.md
- Calibration plan: docs/CALIBRATION_PLAN_ACCURACY_FIRST_2026-12-16.md
- Edited-not-compiled register: docs/EDITED_NOT_COMPILED_REGISTER_2026-12-15.md
- Held real test data: ~/ozone-data/real (outside the repo)
