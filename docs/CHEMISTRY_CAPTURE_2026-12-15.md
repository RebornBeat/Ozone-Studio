# CHEMISTRY: everything captured, one place (2026-12-15)
PURPOSE: the complete state of the chemistry modality after this stretch: what is built and measured, every judge site that applies, relations, node types, what is open and why, how each open item is settled, and what was learned that other modalities should reuse. Supersedes nothing (the per-topic records stay); read by: the passes (master prompt 3b), the fundamentals ledger, the judges' known-answer sets. Rule behind it: be RIGHT, not match a reference (master prompt 2b).

## Built and measured (real data: the 4,999 NCI structures that ship with RDKit, RDKit as cross-check only)
- Structure: all 118 elements, valence, hypervalent S / P not aromatic, SDF partial charges, rings, ring systems (fused / spiro / bridged), conjugated systems, scaffold, functional groups as nodes and edges (graph native), Hueckel aromaticity as a NOMINATION with the `judge` flag on CreateGraph (call site 171).
- TPSA (Ertl polar fragments): 4,993 / 4,999 equal to RDKit; 3 contested rings (the aromaticity judge's), 3 environments the table does not hold (listed, never zero).
- Crippen logP and molar refractivity (NEW this stretch): native SMARTS subset (chemistry/smarts.rs: atoms, bonds, branches, `#Z`, `a` / `A`, `H`, `D`, `X`, charge, `! & , ;`; ring closures / recursion / chirality are listed, never ignored) + the 110-pattern Wildman-Crippen table (crippen_table.rs). Sweep: 4,837 -> **4,971 / 4,999 equal (99.4 %, logP and MR together)**, 0 absent, 0 unparsed, 8 structures RDKit cannot parse. The step from 4,837 to 4,971 was ONE finding: RDKit's data file and its compiled table disagree on the two H2 rows (aromatic-blind `!C;!N;!O`), so an aromatic N-H hydrogen was typed as alcohol H. An atom no pattern types is NAMED in the molecule's notes.
- Tests: 45 crate tests pass (incl. 6 RDKit reference molecules, every table pattern parses).

## Judge sites that apply to chemistry (host needed to measure them; none measured yet)
| site | where | what it decides | known-answer set | status |
|---|---|---|---|---|
| ring aromaticity (call site 171) | chemistry `judge` flag; CALL_SITE_EXPANSION_REVIEW row 171 | does a ring that leans on an assumption (charged / hypervalent atom, exocyclic C=O) count as aromatic; the 11 quinoid dyes and the 3 TPSA-contested rings | tools/calibration/known_answers/aromaticity.json (14 cases, electron-counted, convention marked) | BUILT, NOT YET MEASURED |
| isomer_review | host JUDGE_SITES; review_evidence_flags.py (rows 33, 37) | do two notations name the same molecule when the native isomorphism search ran out of budget; cis/trans mark on a ring closure undecided | to build from the fundamentals (canonical-form equal pairs, stereo-different pairs) | BUILT, NOT YET MEASURED |
| reaction_balance | same | is an atom imbalance explained only by missing coefficients | to build (balanced / unbalanced reactions by element count) | BUILT, NOT YET MEASURED |
| identity_equivalence | host JUDGE_SITES; review_identity_candidates.py (I8) and graph_crosslink (call site 174) | do two records (SMILES, names, ids) name the same compound / gene / protein | to build (same-InChI / different-isotope pairs) | BUILT, NOT YET MEASURED |
| borderline bond (chemistry:borderline_bond; row 45) | XYZ bond inference 1.2 x covalent radii | is a 1.1-1.3 x distance a bond | to build from known molecules' distances | registered, check on host |
| cross-modal link chemistry <-> proteomics / biology (row 169, call site 174) | graph_crosslink judge | is this ligand / metabolite the same one the protein or pathway names | pairs with stated shared identifiers | EDITED, NOT RUN |
| NEW 175: Crippen atom no pattern types (metals, charged, hypervalent: ferrocene, Cu complex, FeCl4-, S+ thiazine, HClO4) | crippen.rs `unmatched` | KEEP ABSENT and NAMED; a type is assigned only by a site whose known-answer set passes, never by default | to build | registered 2026-12-15 |
| NEW 176: a data file and a compiled table of the SAME source disagree (Crippen H2 rows) | crippen_table.rs | NOT a judge: decided by the paper (Table 1) and recorded; KEEP STATIC with the ledger | the paper | OPEN (paper not reachable) |
| NEW 177: SMARTS functional groups / MACCS keys | planned | a SMARTS pattern NOMINATES a group; a judge only where the pattern leans on an assumption | per group | NOT BUILT |

## Relations and node types
- Edge types declared 16; never emitted: SimilarTo (judged: nominate_similar.py fingerprint nominates, relationship_judgement decides), DescribedBy (graph_crosslink typed rule, now with the judge), ImplementedBy (no writer: a cross-modal pass; ledgered). Node types never built: `Bond` (bonds are EDGES in the graph: the declared type is a duplicate to decide in pass 2), `Property` (properties are node attributes: same decision).

## Open, each with how it is settled (OPEN_ITEMS_RESOLUTION 4 and 5)
1. 11 quinoid-ring aromaticity differences (+0.048 logP): the aromaticity judge on the known-answer set, then ring by ring from the pi-electron count; never copy RDKit's perception.
2. Two H2 rows vs the paper's Table 1: needs the operator's copy of Wildman and Crippen 1999 (doi 10.1021/ci990307l); Open Babel's table folds hydrogen into heavy-atom types and cannot settle it.
3. 9 organometallic / charged / hypervalent structures (perchlorate 3.9 logP away first): decide per case from the definitions; metals have no Crippen types, so their atoms stay named-and-absent until a verified site assigns one.
4. SMARTS functional groups / MACCS (177), TPSA's 3 contested + 3 absent environments, the `Bond` / `Property` declared types.

## What chemistry taught that every modality reuses
- Measure the SMALLEST differing molecules and their per-atom contributions: the cause (0.482 = H3 - H2 per aromatic N-H) was visible in the arithmetic, not in the summary.
- Emulate the reference's algorithm independently (Python first-match with RDKit's matcher) to test a hypothesis before touching the code: it showed the file as written reproduces 4,851 / 4,991 and the corrected rows 4,991 / 4,991.
- A reference implementation is not the source: its own data file and its compiled table disagreed; record which side was followed and what was NOT verified.
- The prediction (4,991 / 4,991) was higher than the real result (4,971): the emulation did not test our Rust parser or molar refractivity. A predicted number is a hypothesis; report the measured one.

## ADDENDUM 2026-12-16: "did we capture all judge sites for chemistry?" NO: measured gap
Checked by grepping the chemistry crate (not from memory). The table above lists the sites that were BUILT or registered. Section 4 of the master prompt lists structures every modality must treat as nomination + judge; for chemistry these are NOT BUILT and were not in the table: **stereocentres (0 mentions), tautomer / resonance candidates (0), pharmacophores (0), salts / mixtures / protonation state (0)**; donors / acceptors (8 / 6 mentions) and reaction centres (3) need checking whether they are nodes or only counts. Registered as call-site rows 181-185 in CALL_SITE_EXPANSION_REVIEW with the definition each rests on and the known-answer set it needs. Also declared node types never built for chemistry: `Bond` (duplicate: bonds are edges) and `Property` (attributes). Nothing here is built yet: edit + test is the next step, then the judge measurement on a host.

## ADDENDUM 2 (2026-12-16): the gap above is BUILT (edited, tests queued)
chemistry/structure.rs: stereocentres + stereo double bonds (call 181), tautomer sites with a degenerate check (182), pharmacophore features with measured distances (183), fragments with a nominated parent (184), reaction centres from stated atom maps (185). Node types added: Stereocentre, StereoBond, TautomerSite, Fragment, PharmacophoreFeature; edge DistanceTo. Stated limits: CIP R/S not computed; aromatic tautomers and resonance forms not enumerated (the ConjugatedSystem is the resonance structure); no MCS atom mapping (stated maps only); hydrophobic features not listed; relevance of a feature set to a target is a judgement that needs a target. Still open for chemistry: SMARTS functional groups / MACCS (177), the host measurement of every site, the Crippen / aromaticity items above.
