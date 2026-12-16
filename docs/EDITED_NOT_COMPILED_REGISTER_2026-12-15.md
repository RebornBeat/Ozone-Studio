# Edited, not compiled: the rebuild list (2026-12-15)

Operator rule: no build until everything is captured; then rebuild once and merge. Everything below is committed locally (nothing pushed) and was read for compile errors but not compiled. The pipelines and the host last compiled and passed their tests BEFORE these edits, except where noted.

## A. Pipelines (my edits) - rebuild with `OZONE_BUILD_ALL=1 scripts/build-pipelines.sh` (or tools/build_guarded.sh per crate, -j1, 2.5 GB cap) then `cargo test` per crate
| crate | edit | what to check after the build |
|---|---|---|
| shared/supplied_records.rs (compiled into 25+ crates) | `typed()` declares a list's own node type; number lists / number-pair lists are one record; `draw_regions` | every crate's tests; new tests `a_declared_list_becomes_nodes_of_its_own_type`, `a_list_of_plain_numbers_is_one_record` |
| shared/electrodes.rs (new) | 10-20 / 10-10 electrode name -> area and side | its 2 tests |
| proteomics | mzIdentML reader (mzid.rs, `MassSpecFormat::MzIdentML`, `mzid_analysis`), PeptideNode with PartOf protein, glycosylation / ubiquitination / cleavage / isoform nodes, unknown numbers read back (31 fields) | tests in mzid.rs (3); run AnalyzeMassSpec on ~/ozone-data/real/formats/mzid/**/*.mzid and compare counts of Peptide / SpectrumIdentificationItem / PeptideEvidence / DBSequence / Modification with pyteomics (refenv) |
| eeg | BrainRegion nodes + LocatedIn edges from electrode names; typed epochs / connectivity | pass_graph eeg: regions occipital / central ...; top-alpha channels still O1, Oz, Iz |
| BCI | ElectrodeNode and BrainRegionNode from neural signals | pass_graph BCI |
| chemistry | NEW smarts.rs (SMARTS subset parser + matcher with explicit hydrogens), crippen.rs + crippen_table.rs (110 Wildman-Crippen types generated from RDKit's Data/Crippen.txt), `log_p` and `molar_refractivity` in the properties; earlier, compiled: rings, TPSA | tests in smarts.rs (4) and crippen.rs (2, incl. RDKit reference values for methane, ethanol, benzene, acetic acid, water, pyridine); then `~/ozone-data/refenv/bin/python tools/calibration/sweep_crippen.py` against RDKit on 4,999 NCI structures; unmatched atoms are listed in the notes |
| cross-modal (tools) | `tools/graph-mcp/crosslink.mjs`: exact-handle matches only NOMINATE; host `/judge/yes_no` (site identity_equivalence, or relationship_judgement when a typed rule applies) sees both nodes' content; NO = no edge (listed in `rejected_by_judge`), unjudged = kept and marked `judged:false`, typed container edge only after >=1 YES; more stated identifiers (accession, gene, identifier, inchikey, cid) as handles; affinity table 29 rows (13 added, existing tools only, 11 tool entries listed-not-run) | needs the host: run `graph_crosslink` on two real recorded graphs (e.g. a proteomics and a chemistry graph sharing an identifier) and read `judged_yes` / `rejected_by_judge` |
| proteomics (pepXML) | NEW pepxml.rs fills the mzid::Mzid structure (queries, hits, placements with alternatives, modifications with shift matched to the search summary, scores, m/z from neutral mass); MassSpecFormat::PepXML; mzid_analysis picks the reader by the root element; 3 tests incl. the real OpenMS file (18 hits) | per-crate test; then run a PepXML AnalyzeMassSpec on ~/ozone-data/real/proteomics/PepXMLFile_test.pepxml and read peptide nodes / modification nodes; host route table: add the `.pepxml` / `.pep.xml` extension to the proteomics route (not done) |
| BCI / 3D | every CSP and ERP component is a node (tied or not; ERPComponentNode, CspFilterNode); 3D compositor trees + ID properties typed | per-crate tests |
| control | a feedback loop's STATED reference signal becomes a SetPointNode + SetPointFor edge (absent when the loop states none); built and tested at 53 before this edit, so it needs a re-test | control per-crate tests; then a control graph with a stated reference and read SetPointFor |
| geospatial | a region-path perimeter = exterior + every interior ring (consistency with GeoStudy; NOT the cause of the sweep's 0.111, see OPEN_ITEMS 3); compiled, 57 tests pass | cargo test geospatial, then tools/calibration/sweep_geo.py: the perimeter worst case must fall to about 1e-5 |
| chemistry | Crippen H2 rows aromatic-aware (tested: 45 pass, sweep 4,971 / 4,999) | done; paper check open |
| math | `\to` and `|` readings nominated and marked `ambiguous`, judged in judge_fragments (call site 168) | math tests (the structure tests assert no gaps: annotations are not gaps) |
| 3D, CAD, audio, control, dna, electromagnetic, geospatial, hyperspectral, kinematics, radar, sonar, sound, eeg | `supplied_records::typed(...)` declarations (list -> own node type) and the missing field names added to their supplied lists | tools/calibration/flat_records.py and node_type_catalogue.py: the 197 never-built count should fall further as these lists are populated (they are populated only by actions that fill them) |
Already built and tested before this register (for reference, not pending): math structure parser + tree graph, hyperspectral band nodes, sonar echo tracks (583), audio beats, haptic sample chain, geospatial topology groups, EEG band nodes, chemistry rings and TPSA, electromagnetic measures, radar rocking gate, whistle band, KML ground overlays.
Compile-risk spots I checked by reading: no exhaustive `match` over the enums I extended (EEGNodeType, EEGEdgeType, HapticNodeType); `match map.get() { Some(&n) => n, None => { map.insert } }` (NLL-safe) in BCI; every typed variant exists in its crate's node enum (checked by script).

## B. Release / deployment (now the fork's: see docs/UI_ENGINES_FULLSPACE_AND_WALK_ANIMATIONS_2026-12-15.md when it lands)
scripts/build-pipelines.sh (OZONE_BUILD_ALL, OZONE_BUILD_JOBS), scripts/package-release.sh (one staged layout), scripts/release-check.sh (new), ui/package.json (extraResources, publish), ui/electron/main.js (packaged launch with absolute config / data folder / OZONE_TOOLS_DIR), config.example.toml (absolute data_dir note, sharing defaults, bootstrap_peers placeholder), .github/workflows (fork).

## C. Host (src/): the fork's UI / walk-frame emitters. Rebuild the host only after the fork reports.

## D. Rebuild order and commands (when the operator says go)
1. `OZONE_BUILD_ALL=1 OZONE_BUILD_JOBS=1 scripts/build-pipelines.sh` (or per crate with tools/build_guarded.sh .. build --release --offline), then `test --release --offline` per crate.
2. `OZONE_BUILD_MAX_MB=5000 CARGO_TARGET_DIR=$PWD/target tools/build_guarded.sh . build --release --offline` (host), `... --lib` tests.
3. `ui`: `npm ci && npm run typecheck && npm run electron:build:linux` (after `scripts/package-release.sh` has made dist/stage).
4. `scripts/package-release.sh` then `scripts/release-check.sh dist/ozone-studio-<ver>-linux-x64.tar.gz`.
5. Restart the operator's host from the REPO ROOT (`./target/release/ozone-studio`), never from target/release (second data store).
6. Re-run the audits: pass_graph.py, flat_records.py, graph_coverage.py, node_type_catalogue.py and the sweeps listed in FINDINGS_AND_PASS_METHOD_2026-12-14.md.

| 2026-12-16 | chemistry/structure.rs (new), molparse.rs (atom_classes, `map:n` label), main.rs (structure field, 5 node types, DistanceTo edge, graph block, reaction centres) | call sites 181-185 | cargo test chemistry via tools/calibration/rebuild_modalities.sh chemistry (17 new definition tests); then known-answer judge measurement is NOT applicable (definition-based nominations) except identity of tautomer records (identity_equivalence) |

| 2026-12-16 | fork + follow-up: see docs/FORK_CAPTURE_2026-12-16.md (readers kmall / xtf / segy / e57 / conll / c3d / netcdf; math proof nodes; haptic torque; EM interference; kinematics COM; eeg HomologousTo; video appearances; unread fields in 9 crates) | call sites 190-195 (docs/FORK_CALL_SITES_2026-12-16.md) | NO build was run: operator said no builds; re-test list at the end of FORK_CAPTURE |
