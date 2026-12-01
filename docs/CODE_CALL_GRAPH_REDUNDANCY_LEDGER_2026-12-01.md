# Code / call-graph redundancy ledger (2026-12-01) — nothing is dropped; every capability is listed with where it lives

Operator ask: remove redundancy WITHOUT dropping anything; decide whether the git tool / the Python call-graph tool is needed, belongs in the modality, or should merge; code is essential. Rule in force: **legacy stays until its replacement is built, run and gated** (`feedback_legacy_until_transferred`). So this ledger DECIDES the merge targets and lists the capability checklist; it REMOVES NOTHING. My earlier note "Python cross-file → route through code-graph-mcp" is WITHDRAWN as a replacement (it would have dropped the pipeline's own cross-file layer); it is an ADDITION candidate only.

## 1. The four things called "call graph" / code tooling — what each really is
| Piece | Subject | What it does (verified in source) | Redundant with |
|---|---|---|---|
| **Code pipeline 101** (`assets/pipelines/modalities/code`) | the USER's code | per-file graph (File / Class / Function / Method / Variable / Type / Import nodes; Contains, Imports, Exports, Extends, Implements, DependsOn, Calls, References, Tests edges); Rust parsed exactly (`rustsyn`/syn), python / js / ts / others by regex; entry points + call order; fan-in / out / recursion; **structural cross-file call resolution** (sidecar `graphs/code_xfile_<project>.json`; rust, python, js / ts; unresolved listed with reasons); build-log diagnostics; SimilarTo nominator; judged relations; persists a ModalityGraph container | — (this IS the modality) |
| **code-mcp** (:3230) | the same pipeline | thin `/mcp/call` wrapper around pipeline 101 (`code_callgraph`): metered, gated, rippled, reviewed | NOT redundant logic — the guarded surface; keep |
| **code-graph-mcp** (:3279, `code_worker.py`) | the USER's Python | stateless directory scan with Python's own `ast` (exact for Python): Module / Class / Function nodes, ImportsFrom + CallsTo, relative imports, class-method qualification, conservative uniqueness, `unresolved_imports` / `unresolved_calls` / `parse_errors` listed | **overlaps the pipeline's Python path**: same facts (imports, calls, cross-file resolution) but exact where the pipeline's Python extractor is regex |
| **tools/call-graph + `src/orchestrator/call_graph.rs` + MCP `ozone_callgraph_*`** | OZONE ITSELF (walk stages, loops, routes, live runs) | static extraction of the host's own call graphs; live run join by trace id | NOT redundant: a different subject (the system, not user code); only code is, in this repo, a modality whose graph IS a call graph — other modalities carry their own domain edges (I have not found a per-modality call graph elsewhere; if one exists it was not seen in this review) |
| **git-mcp** (:3235) + `src/history` | file / container VERSION history | content-defined chunks, Myers diff, history / diff / read_version / restore | NOT redundant with anything in the pipeline (the pipeline has no diff); the `Refactors` nomination uses it (no new diff code) |

## 2. The one real overlap and the decision
**code-graph-mcp ↔ the pipeline's Python path.** Capability checklist (each must exist in the merge target before the tool can be retired — until then BOTH stay):
- [ ] exact Python parse (`ast`): nested / decorated / multi-line defs, async, lambdas, class bodies — pipeline today: regex (`def`/`class` patterns)
- [ ] relative-import resolution (`from . import x`, `..pkg`) — pipeline: sibling-first + unique path suffix
- [ ] class-method qualification (`Class.method` keys) — pipeline: Method nodes under the class
- [ ] conservative uniqueness (an ambiguous callee is NOT linked) — both do it
- [ ] unresolved imports / calls listed with reason — both do it
- [ ] parse errors reported per file, never swallowed — pipeline: reports per call
- [ ] directory-level scan in one call — pipeline: per file + the xfile sidecar over the project
**Decision (the operator can overrule):** the merge target is the PIPELINE (code is the modality; one graph, one writer). The way to get Python exactness in is to give the pipeline an exact Python path the way `rustsyn` gave it Rust (a native Python-syntax parser crate, e.g. a Rust Python parser, mirrored on `rustsyn.rs`), checked for parity against `code_worker.py` on the repo's own Python. Until that exists, parity-checked, run and gated: **code-graph-mcp stays** (LEGACY / reference + the only exact Python source), the pipeline's regex path stays, nothing is removed. Retire code-graph-mcp only after the checklist above is all ticked.
**Not built yet (open, in MASTER_OPEN_ITEMS §H2):** the native Python parser path in the pipeline; the parity comparison.

## 3. Cross-file REFERENCES (identifiers / types, not calls) — what is covered and what is not
- Calls across files: covered for rust / python / js / ts by the pipeline's xfile layer (and for python also by code-graph-mcp).
- Types / identifiers across files (`TypeDependency`, `References`): covered by NEITHER (the pipeline does same-file; code-graph-mcp does calls and imports only). Open: extend the xfile layer's index (it already has per-file external nodes and module-path rules) with exported type / class names — the same resolution rules, no new tool.

## 4. Other redundancy checks done in this review
- `similarity.rs` (SimilarTo nominator) is shared by chemistry / DNA / code: one implementation — fine.
- `Refactors` diff: git-mcp / history diff (no pipeline diff).
- `ozone_callgraph_*` MCP tools and `code_callgraph`: different subjects; both stay.
- Nothing was deleted, renamed or re-routed in this review.
