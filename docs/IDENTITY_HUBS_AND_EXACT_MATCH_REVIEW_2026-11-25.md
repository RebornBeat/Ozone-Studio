# Identity hubs (the Lexicon pattern for every domain) + review of every exact-match rule introduced in K17 — 2026-11-25
Operator question: "what is SMILES and is exact matching a rule? what can we take from the Lexicon on the graph … does this limit us from real unidentified scenarios and leave them unvalidated from the start — shouldn't this be smarter, on the graph if possible? your call."

## 1. Answer
- **SMILES** = a line notation for a molecule's atoms and bonds. One molecule has many valid spellings (ethanol: `CCO`, `OCC`, `C(O)C`). Exact STRING equality is therefore a static rule standing in for an IDENTITY judgement — it silently misses real matches. **Yes, it was a limiting rule.**
- **Done (EDITED, uncompiled):** identity is now decided ON THE GRAPH: the chemistry pipeline already parses SMILES/molfile/XYZ/PDB/InChI into atom–bond graphs (`molparse`); `molparse::identity_key` (Weisfeiler–Lehman refinement, order-independent) indexes candidates and `molparse::same_molecule` CONFIRMS by exact graph isomorphism (budgeted; out of budget = UNDECIDED, never yes/no). Constitution identity; stereo is not distinguished yet (stated). Every reaction component now ends in one recorded outcome: matched · unresolved (a real compound this graph has not seen) · undecided · unparsed (with the parser's error).
- **The Lexicon lesson, generalised:** the Lexicon worked because surface forms resolve to ONE hub entity (Lexeme) with ALTERNATES preserved, unknowns are captured natively as GAPS (never guessed), and everything links to the hub, so all modalities meet there. The same structure is needed per identity domain.

## 2. Identity hubs to build (graph entities, like Lexeme containers)
| hub | canonical identity (deterministic, computed or authoritative) | alternates kept | who links to it |
|---|---|---|---|
| **Compound** | molecular-graph identity (constitution key + isomorphism; later InChI-style stereo layer) | every SMILES/name/formula/ChEBI/PubChem/ChEMBL/DrugBank id seen | chemistry molecules + reaction components, biology drugs, proteomics ligands, hyperspectral `identified_chemicals`, text mentions (via Lexicon words that name a compound) |
| **Taxon** | accepted scientific name in a taxonomic backbone + its id | synonyms, common names (Lexemes), misspellings captured as alternates | biology species detections, habitats' keystone species, sound/animal-call profiles, EEG/animal datasets |
| **Gene / Protein** | approved symbol + stable id (HGNC/Ensembl; UniProt accession for proteins) | previous symbols, aliases | biology diseases/drug targets, DNA genes, proteomics proteins (DerivedFromGene) |
| **Drug** | DrugBank id (or Compound identity when only a structure is known) | brand/generic names | biology drug targets, proteomics ligands, text |
| **Network address** | canonical CIDR (normalised prefix, address family) | every textual form | network subnets/routers |
| **Code symbol** | fully-qualified symbol in the file/project scope | aliases/re-exports | code exports/types, cross-file sidecar |

Resolution rule for every hub (same as the Lexicon): (1) deterministic identity → link; (2) no identity → the mention is captured as an **Unresolved** entity with its evidence (a GAP, visible, never dropped) — not merged, not guessed; (3) where equivalence is a JUDGEMENT (tautomers, salts, synonym ambiguity, a species name valid in two taxa), a candidate pair goes to the **yes/no strength-N review** (call-site expansion), and only a yes writes the equivalence edge with its review record; (4) a later resolution UPDATES the graph (unresolved → resolved) instead of starting validated by assumption.

## 3. Every exact-match rule introduced in K17, reviewed (my call per rule)
| where | rule | verdict | action |
|---|---|---|---|
| chemistry reaction participants | SMILES string equality | **WRONG as identity** | REPLACED by molecular-graph identity (done, edited) |
| chemistry pathways | reaction name/SMILES string equality to Reaction nodes | weak | move to Compound/Reaction hub identity (reaction = participants' identities) |
| proteomics ligands | ChEMBL id, else PubChem CID, else lower-cased name | ids OK; name fallback weak | ligand → Compound hub; names become alternates |
| biology drugs | DrugBank id, else name | id OK; name weak | Drug hub |
| biology disease → drug target | gene-symbol string equality | weak (aliases) | Gene hub |
| biology habitat → keystone species | scientific-name string equality | weak (synonyms) | Taxon hub |
| network router → subnet | CIDR string equality | weak (formatting) | canonical CIDR (deterministic normalisation — an easy, exact fix) |
| code TypeOf / Exports | exact symbol name | acceptable within one file; weak across files | Code-symbol hub via the cross-file sidecar |
| math UsesVariable | exact identifier token in the statement | acceptable for formal statements; misses bound-variable shadowing | scope-aware use from the scope tree when present |
| ids (CAD faces/edges, kinematics joints/links, EM emitter id, control loop ids, DNA positions, proteomics protein ids) | exact ids from the same analysis | **correct** (an id IS identity inside one analysis) | keep |
| Lexeme-hub crosslink (J14) | equal Lexeme container id | **correct** (hub identity) | keep — this is the model for all hubs |

## 4. Edit ledger (I1–I8) — to do
I1 Compound hub (graph container per identity; alternates; Unresolved compounds; links from chemistry/biology/proteomics/hyperspectral/text) · I2 stereo layer for compound identity · I3 Taxon hub (backbone import through quarantine/download_check; synonyms as alternates) · I4 Gene/Protein hub · I5 Drug hub · I6 canonical CIDR (normalise in the network builder now; trivial) · I7 code-symbol hub via the cross-file sidecar · I8 the yes/no review call site for equivalence candidates (call-site expansion; strength-N; review record on the edge) + the unresolved → resolved update path.

## STATUS 2026-11-25
I1 EDITED: chemistry `IdentityKeys` (groups confirmed by graph isomorphism; undecided + unparsable reported) + extractor `identity_hub` (IdentityHub > Compound with every notation kept as an alternate > MemberRef; Unresolved; UndecidedPair) + `build_identity_hub.py` (every SMILES-bearing node of every recorded graph, no cap; hub recorded; source graphs linked Mentions / ReferencedBy). Names are kept as alternates and are never an identity on their own. I6 done earlier (canonical CIDR). Next: I2 stereo layer, I3 Taxon, I4 Gene/Protein, I5 Drug, I7 code symbols, I8 the review call site for equivalence candidates.
I3/I4/I5 EDITED: `build_name_hub.py <taxon|gene|protein|drug>` — one identity only per equal AUTHORITATIVE id (taxid / HGNC / UniProt / DrugBank, taken as given until the backbones are imported through quarantine — a recorded gap); everything weaker becomes a review candidate. I8 EDITED: host judgement site `identity_equivalence` (src/grpc JUDGE_SITES), `review_identity_candidates.py` (strength-N yes/no per candidate through graph-mcp judge_yes_no; errors are rows, never silent NO; Run record), and the builder merges ONLY YES answers (`--accepted`, provenance `merged_by_review`). Remaining: I2 stereo layer, I7 code-symbol hub.
I7 EDITED (2026-11-25): `code_symbols` extractor — native ParseRust over every .rs file; symbols = fully qualified crate paths; DefinedIn / UsedBy (use paths made absolute from the using module: crate / self / super); unresolved uses kept as Unresolved nodes (external crates / re-exports), never guessed.
I2 EDITED (2026-11-25): SMILES chirality (@ / @@) and SMILES-order neighbour frames recorded per atom (ring-closure digits placed at their position, implicit H slot); `same_molecule_stereo` accepts a mapping only if every tetrahedral centre agrees (permutation parity), searching other mappings otherwise; IdentityKeys reports stereo_subgroups inside each constitution group. Double-bond / \ geometry recorded but not interpreted yet (stated). The SMILES 5000-character refusal was removed.

**State capture 2026-11-25:** the open items of this ledger are consolidated, with every gap, in docs/FULL_STATE_CAPTURE_AND_ALL_GAPS_2026-11-25.md (identity §5.2 · CAD §5.4 · feedback §4 + §5.3 · parsers §5.5 · relationships §3 + §5.8 · runs §6).
