// COMPATIBILITY ENTRY (2026-12-30). The server was renamed to tools/farm-mcp/ because it commands any farm environment through the Command Center, not only Browser-Farm.
// The host's MCP supervisor (src/mcp_supervisor.rs, port 3281) still starts `tools/browser-farm-mcp/server.mjs` by directory name, so this file only forwards. When the supervisor's
// port table names `farm-mcp`, this directory can be deleted. Nothing else lives here.
await import("../farm-mcp/server.mjs");
