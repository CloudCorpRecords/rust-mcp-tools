# agent-chassis

The shared core for every tool in rust-mcp-tools.

- `ToolRegistry`: a registry of MCP tools (name, description, JSON Schema,
  handler) with a pure, unit-tested JSON-RPC dispatch for `initialize`,
  `tools/list`, and `tools/call`.
- `serve_stdio`: newline-delimited JSON-RPC over stdio, the MCP stdio
  transport. A tool binary's `--mcp` mode is one call to this.
- `env_token`: credential loading from the environment with an actionable
  error. The chassis never persists credentials.
- `arg_str` / `arg_opt_str`: argument extraction with agent-readable errors.

Tool binaries register their verbs once and get the MCP surface from the
chassis; their CLI dispatches the same core functions, so CLI, MCP, and
(future) GUI behavior cannot drift apart.
