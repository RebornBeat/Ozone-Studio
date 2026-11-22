# Edits made 2026-11-22 in the EDIT PHASE — nothing below is built, run or tested yet (operator: "no tests no builds until all edits in")

Level of every item: PARSE-ONLY (node --check / python ast) — not compiled, not run.

| # | Edit | Files | To verify (build/test phase) |
|---|------|-------|------------------------------|
| E1 | Download/install gate `download_check` + `download_audit_dir` (hash, magic-vs-extension, executable/active markers, zip/tar listing without extraction, size caps, HTTPS-only quarantine fetch with HTTP>=400 = not saved, optional local ClamAV, yes/no checks, no confidence). NOT done yet: pip `--require-hashes`/flatpak install recording, DownloadCheck graph container, SecurityFinding routing, hash-only reputation lookup (needs operator approval), sandboxed-run path | tools/security-mcp/download_check.mjs, server.mjs (dispatch `download_*`), tools/register-browser-tools.mjs | node tests with a fake zip-slip zip, an ELF named .csv, a 14-byte "404: Not Found", a good CSV + checksum; re-register security family; retro-audit ~/ozone-data/real |
| E2 | Review-verdict cache: clean-allow only, key = tool+entry+rules fingerprint+redacted input, TTL 600 s, 2048 entries, in-memory | src/grpc/mod.rs (`review_cache_hit/put`, `jurisdiction_review_for_call`) | cargo build; unit test: same call twice → one review; a warn/block/awaiting is never cached; rules change → miss |
| E3 | `cad_tessellate` (CAD B-rep → OBJ at stated deflection, optional mesh_study of each) | tools/cad-mcp/freecad_tessellate.py, server.mjs, register-browser-tools.mjs | run on the real CAD sample(s) through FreeCAD AppImage; compare volume vs mesh volume |

Remaining edit candidates (not yet written): reviewer description from image graph; sub-sheet schematic nets; Gerber/ODB++/Eagle importers; graph panels → selection bus; CAD↔mesh↔PCB cross-link edges; domain graphs; LaTeX parsing; coreference/claim classification; Lexicon class API; Ears UI/trainer; chat response-content analysis; Stage 3 gather noise; vault-mcp. Voice Box and Roblox stay docs-only/parked.
Order afterwards (operator): build + test → live surgery continues → test campaign with Claude as agent-provider first (one or two runs) then OpenRouter, covering every modality.
