# Text grammar + relationships: full review against the guide (2026-12-01, CC; EDITED, not compiled)

**Sources reviewed:** `text_modality_guide.md` (Phase 1–4, "Edges in the Text Modality Graph", the per-sentence grammar prompt, the cross-sentence prompt), `docs/GRAPH_RELATIONSHIP_REGISTRY.md` (§3, dated 2026-09-22, stale), the code (`assets/pipelines/modalities/text/main.rs`: `extract_grammar_from_graphs`, `create_graph`, `resolve_text_edge_type`, `apply_zero_shot_relations`).
**Operator point:** each modality has MULTIPLE relationship kinds; cross-references, multiple tools and multiple methodologies per run are normal ("as many as needed to complete the task").

## 1. Class-by-class: guide vs code (before) vs this pass
| Relationship class (guide) | Code BEFORE | This pass (EDITED) | Still open |
|---|---|---|---|
| **Structure: Document → Section → Paragraph → Sentence** (HasSection / HasParagraph / HasSentence / Contains) | Sections flat under the Document; **Paragraph nodes NEVER built** (so Path 1's and Path 3's paragraphs never reached the graph); every sentence attached to the Document | sections nest by LEVEL (nearest earlier lower-level section); paragraph nodes built (one node for a paragraph open across chunk edges); sentence → its paragraph, paragraph → its deepest containing section | an `Has*` edge vocabulary is not used: `Contains` stands for all three (the registry's choice); ContainedBy inverse not built |
| **Order: Follows / Precedes** (sentence order) | variants existed, **never constructed** | `Follows` (next) + `Precedes` (previous) between consecutive sentences (reading order is a measured fact) | paragraph-to-paragraph order |
| **Grammar edges per sentence** (subject / verb / object / modifiers; edge_type Performs / Affects / Implies / CausedBy / …) | built from `ChunkGrammarRelationship` through `resolve_text_edge_type` (any real TextEdgeType); GrammarSubject / GrammarObject nodes under the sentence; zero-shot relations validated verbatim (`apply_zero_shot_relations`) | unchanged | the guide's `SubjectOf` / `ObjectOf` / `ModifiedBy` edges and **modifier nodes** are not built (subject/object only); a sentence's grammar edge is not strength-N judged (verbatim-validated only) |
| **Cross-sentence relations** (11 types) | forward window FIXED at 8 sentences (`PairwisePolicy`) — relations further apart never compared; a missing type defaulted to **"Elaborates"** (invented); evidence never checked; one unvalidated reply became an edge | reach = as many following sentences as fit ¼ of the reading window (count only when the window is unknown); a type outside the offered list → review store (no default); the target must be one the call showed; evidence must be VERBATIM in A or B; then a strength-N yes/no "does this relationship hold?" before the edge exists | far pairs beyond the window: nominate by shared entity / coreference chain / keyword and judge (graph nominates, vote decides) |
| **Coreference chains** | stored as `SimilarTo` (conflates "same entity" with "similar") | new `Coreferences` edge (chain star: anchor → each mention); mentions must be verbatim in the sentence they point at (else review store) | cross-chunk mention merge |
| **Entities / topics / keywords** (guide: "derived BY TRAVERSING the relationship graph, NOT separate extraction") | extracted by separate calls (`extract_entities_from_text`, `extract_topics_*`) | unchanged | the design asks for derivation by traversal of the grammar graph (subject/object/verb nodes + relationship edges); the separate extraction is a divergence to decide (it is the established working path) |
| **Cross-modality (embedded)**: ModalityReferenceNode, `ReferencesModality`, `Describes*` | detected + tied to a parent, **never made into nodes** | one `ModalityReference` node per detection (modality + span, no snippet), `ReferencesModality` from its parent | `Describes*` / `TranscribedFrom` to the OTHER modality's graph: made at link time (graph_on_link / relationship judgement), not in the text pipeline |
| **Cross-document** (References / RelatesTo / SimilarTo between documents) | not in the text pipeline | — (host-side relationship judgement over containers) | confirm the host judgement covers text↔text across files |
| **Chat edges** (registry addendum 2026-11-02) | in the host | — | — |

## 2. Other modalities (multiple relationship kinds each)
`GRAPH_RELATIONSHIP_REGISTRY.md` records code (Contains, Imports, Extends, Implements, Calls …), math (≈20 edge types), image, and the 20+ model-call modalities each with their own set + the shared `semantic_relations` vocabulary (validated: accepted / rejected, evidence verbatim). E9 (windows) gave every relation site the established overlapping windows; E10 added judged relations (PCB decoupling, channel relations, GRN signs / hubs, borderline bonds, …). **Registry rows are stale** (the text row says "all four pass Contains"): corrected in place by this review (§3 below).

## 3. Orchestrator: multiple tools + multiple methodologies per run
- **Methodologies:** a run gathers MANY (graph span-out first, keywords second, edge widening, relevance filter); each step carries `methodology_ids: Vec<u64>` and `rule_refs: Vec<String>` (several rules from several methodologies per step); the rule gate judges every (step, rule) citation. **Verified: not single-methodology.**
- **Tools:** `select_tools` / `choose_provider_tools` return SEVERAL (all nominees the judge keeps; ties kept); a provider step calls every chosen tool; provider steps and tool results coexist per step. **Verified: not single-tool.** (Judge + proposal added this session.)
- **Capabilities missing at run time:** `identify_step_capability_gaps` (new) creates what is missing during the run; the closure creates one methodology + tool PER gap, as many as the plan needs.

## 4. Registry correction (in place)
`GRAPH_RELATIONSHIP_REGISTRY.md` §3 (text) — current state added as a dated note: paragraph / modality-reference nodes, Follows / Precedes, Coreferences, validated cross-sentence relations (see this doc).

## 5. Left (all edits; nothing built)
1. grammar: `SubjectOf` / `ObjectOf` / `ModifiedBy` edges + modifier nodes; strength-N judgement of grammar edges (not only verbatim);
2. far cross-sentence pairs nominated by the graph (shared entity / coreference / keyword) and judged;
3. entities / topics / keywords by traversal (decision: keep separate extraction or derive);
4. paragraph-to-paragraph Follows; ContainedBy inverse;
5. Phase 4 confirm / merge of paragraphs (Path 3) from graph evidence;
6. tests: a file with headings (nesting), paragraphs across a chunk edge (one node), a long text with a far-apart cause/effect, a text with a code block (ModalityReference), sentence Follows/Precedes counts, a coreference chain (Coreferences edge).

## 6. Second pass (same day, EDITED, not compiled)
- **Grammar structure built:** `GrammarVerb` / `GrammarModifier` nodes (the verb and modifiers the extraction already parsed were dropped), `SubjectOf` (subject → verb), `ObjectOf` (object → verb), `ModifiedBy` only where the extraction STATED what a modifier modifies (it was parsed into `modifies` and dropped; now carried in `GrammarProperties.subtype`).
- **Invented default removed:** a missing per-sentence `edge_type` became "Performs" (an invented relationship on every such sentence); now no relationship edge (grammar nodes kept).
- **UI:** `graphRenderers/textNodes.ts` + `textEdges.ts` render Paragraph, GrammarVerb, GrammarModifier, ModalityReference; Coreferences, Follows, Precedes, SubjectOf, ObjectOf, ModifiedBy, ReferencesModality (they were drawn as "not real" or not at all; the file header comment still describes the old state: corrected in place by this note).
- **Still open:** strength-N judgement of grammar edges themselves; far cross-sentence pairs; traversal-derived entities / topics; Phase 4 paragraph confirm; tests (§1 list + a sentence with a modifier: ModifiedBy present; a sentence without edge_type: no relationship edge).

## 7. Third pass (EDITED, not compiled)
- **Grammar-edge judgement built:** every proposed per-sentence relationship gets a strength-N yes/no ("does the sentence state this relationship between A and B?") before it can become an edge; a rejected one is kept in the review store; switch: `OZONE_TEXT_GRAMMAR_EDGE_VOTES=0` (default on; one vote set per relationship, i.e. per sentence).
- **Far cross-sentence pairs built:** sentences sharing an entity (the grammar subject / object texts) with the source but lying beyond its window reach are appended to its candidate list (a second token budget) and validated exactly like near pairs.
- **Cross-modal container links fixed** (register entry "CROSS-MODAL LINK BUG"): not text-specific but found while reviewing the text modality-reference links.
- **Still open:** entities / topics by traversal; Phase 4 paragraph confirmation; ContainedBy inverse; cross-chunk coreference merge; tests (a sentence whose proposed relation is false → no edge + a review row; two sentences 30 apart sharing a subject → a cross-sentence relation can form).

- **Cross-chunk coreference merge (2026-12-01, EDITED):** chains with the same canonical form are nominated, a strength-N yes/no on both anchor sentences decides; confirmed → one chain; rejected → review store row kind `coreference_merge`. Test: the same name in two chunks referring to one entity merges; two different people sharing a name stay apart.

- **Phase 4 paragraph confirmation (2026-12-01, EDITED):** adjacent paragraphs in a chunk tied by a cross-sentence relationship or a shared coreference chain are nominated; a strength-N vote decides merge; rejected → review store kind `paragraph_merge`. Test: two paragraphs with a Causes relation across the boundary and a vote YES → one ParagraphNode with summed sentence_count and all sentences retied.
