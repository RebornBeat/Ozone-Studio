# ZSEI STORE MERGE: findings and the safe plan (2026-12-15)
PURPOSE: the two data stores that exist after the host ran from two directories, what each holds, why they cannot be merged by copying, and the merge that is safe. Written from READ-ONLY measurements; nothing in either store was changed. Supersedes nothing; read by: the operator's merge decision, the register, master prompt section 8.

## The two stores (measured 2026-12-15 ~18:10)
| | main: ./zsei_data (repo root) | second: target/release/zsei_data |
|---|---|---|
| size / files | 5.2 GB / 351,209 | 1.0 GB / 65,278 |
| used by | the host started from the repo root (pid 307894 at the time) | the host the operator ran from target/release for weeks |
| containers (local/*.json) | 14,956 | 8,995 |
| Projects / Workspaces | **0 / 0** | **37 / 34** |
| ModalityGraphs / FileReferences | 194 / 18 | 357 / 168 |
| ChatSession / ChatTurn | 2 / 150 | 5 / 81 |
| McpEntity / McpResult | 0 / 0 | 30 / 7 |
| Lexemes / SoundEvents / VoiceProfiles | 9,051 / 38 / 6 | 0 / 0 / 0 |
| Methodologies / JurisdictionRuleSets / Pipelines / tools | 465 / 132 / 55 / 129 | 693 / 159 / 59 / 250 |
| only here (top level) | voice (35 MB), vault, ears, blueprints_created, confetti_*, method_graph_repair_ledger | file_history (17 MB), paired_peers.json, pairing_pending, bridges, contracts, mcp_graph, workspace_tab_data, detection_models |
So the operator's WORK (projects, workspaces, graphs, files, pairing) is in the SECOND store, and the host now running from the repo root shows none of it. The main store holds the lexicon (9,051 lexemes), the voice data and the vault.

## Why it cannot be merged by copying files
Of the 8,200 container files whose name (id) exists in both stores, 1 is byte-identical and **8,199 have the same id but different content** (id 47392 is Lexeme "lexeme:en:gaping" in the main store and an "MCP tool call" CoordinationEvent in the second; id range 0..54,621 vs 0..48,022). Ids were handed out independently, so a container's parent ids, child ids, edges, context.relationships and object-store paths mean different things in each store. Copying files, or overwriting by id, would silently corrupt references. The repo's own tools say the same (tools/sync/store_diff.py: "identity is by NAME + BODY HASH, never by container id (ids are per store and collide)").

## What the existing tools can do (all additive, by name, never overwrite)
- tools/sync/merge_methodologies.py: second -> main would add 540 methodologies (the 230 only the second store has, plus the 350 same-name ones with a different body added beside as "<name> (repo store)"); dry run only so far. The 350 differing bodies are mostly the refinement loop's later versions: add beside, never choose by name; the meta / refinement loop and the judges decide later.
- tools/sync/merge_tool_registry.py: second -> main would add 121 tools (0 same-name conflicts); needs the host STOPPED to write.
- The host's own peer import (src/orchestrator/peer_import.rs) handles methodologies (by hash, same name + different hash kept under a distinct name) and jurisdiction rule sets (staged only, never auto-active); tools and pipelines are approval-only, never fetched. It does NOT move Projects, Workspaces, graphs, files or chats.
- No tool exists that merges Projects / Workspaces / ModalityGraphs / FileReferences / chats / McpEntities / lexemes between stores. They need an id-remapping import.

## The safe plan (nothing is written until the operator chooses the direction)
0. BACKUP both stores first, outside the repo's tracked paths (cp -a, host stopped for the copy, verify counts), so every step below is reversible. Never merge into a store a running host is writing to.
1. DECIDE the base store (operator): (A) base = the second store (it holds the work: 37 projects, 34 workspaces, 357 graphs, pairing), and import the main store's unique data (9,051 lexemes keyed by name, voice, vault by the operator's hand, ears, SoundEvents, VoiceProfiles) into it; or (B) base = main (repo root, the intended long-term home) and import the second store's work (projects, workspaces, graphs, files, chats, McpEntities, file_history, bridges, contracts, mcp_graph) into it. The data_dir must be ABSOLUTE in config.toml so it can never fork again (a relative data_dir is what made the second store).
2. BUILD the id-remapping importer once, additive and dry-run first (tools/sync/import_with_remap.py or a host endpoint so Ozone does it natively and graphs it): read each source container; give it a fresh id in the base through the normal create path (write-time keyword gate and validation apply); rewrite every reference (parent_ids, child_ids, edge targets, context.relationships, object_store_path, project / workspace ids) through the old-id -> new-id map; identity for dedupe by NAME + BODY HASH where a name exists (lexemes, methodologies, tools), by (type, name, parent) for projects / workspaces; keep an import ledger (old id, new id, type, name) so the merge is auditable and reversible; anything it cannot map is KEPT in a staging area and listed, never dropped. Test on COPIES with a round-trip check (counts per type, every reference resolves, graphs open) before the real run.
3. ADD the by-name items with the existing tools (methodologies 540, tools 121) into the base, host stopped, backups made by the tools themselves, then the remaining types with the new importer; start the host (operator) and verify: counts per type equal base + imported, the UI lists the 37 projects and 34 workspaces, /health paired_count restored only by the operator's own pairing approval.
4. NOT merged by any script (operator-only): paired_peers.json / pairing_pending (device pairing: the operator re-approves pairing), the vault (secrets: vault init / set by the operator's hand), keys.
5. Pass 2's judge measurements and the call sites run AFTER the merge so they see the real projects.
