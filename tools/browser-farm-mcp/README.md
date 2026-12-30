# browser-farm-mcp: renamed to `tools/farm-mcp/`
Renamed 2026-12-30. The real server, its README, tests and the Command Center bridge are in **`tools/farm-mcp/`**. This directory keeps ONE file, `server.mjs`, that forwards to it, because the Ozone host's
supervisor starts a tool server by directory name (`src/mcp_supervisor.rs`, port 3281 -> `browser-farm-mcp/server.mjs`) and that table is host code. Tool names (`farm_*`), the port (3281) and the registry rows are unchanged.
