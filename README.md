# rust-mcp-tools

**Rust AI tools for agents: lightweight Rust rewrites of everyday bloated apps, shipped as a native client + CLI + MCP server in one binary.**

Every tool here does three jobs:
1. Replaces a heavy Electron/Chromium app with a lean native Rust app (egui, no browser engine)
2. Works from the terminal as a scriptable CLI with JSON output
3. Works with AI agents as an MCP (Model Context Protocol) server

One core, three mouths. Same logic, verified the same way.

## Why separate from the main fleet?

People searching GitHub, crates.io, and the MCP Registry for "rust ai tools",
"rust mcp server", "mcp tools rust", or "lightweight alternative to <app>"
should land here directly. This repo is the Rust-native, agent-ready shelf:
topics `rust`, `mcp`, `model-context-protocol`, `ai-agents`, `mcp-server`,
`egui`, `lightweight`, `electron-alternative`.

## First builds (ranked sweep, 2026-12-05)

| # | Tool | Replaces | Effort | MCP verbs |
|---|------|----------|--------|-----------|
| 1 | todoist-connector | Todoist Electron client | S-M | list / add / complete / reschedule / search / projects |
| 2 | local-launcher | Raycast / Alfred / Ueli (Electron launchers) | S | search files / clipboard history / open / run |
| 3 | pdf-tools | Adobe Acrobat (reader functions) | S-M | extract / search / pages / split / merge |

Fast follow: email triage (Gmail/Outlook via IMAP + Gmail API + Microsoft Graph),
reusing the shared chassis proven by 1-3.

Full ranking of 28 candidates, trap list, and scoring: see the Rust Rewrite Ranking page.

## Rules

- **Measure, don't borrow.** Every RAM/size claim in this repo is our own
  same-machine, same-account, same-content measurement, published with method.
  No viral-screenshot numbers.
- **Official APIs only.** No user-token clients, no DRM circumvention, no
  ToS traps. Discord user clients, WhatsApp personal clients, and streaming
  downloaders are explicitly out (see trap list in the ranking).
- **One binary per tool.** CLI + MCP server (+ GUI where it earns it), following
  the fleet pattern: `server.json`, MCP Registry namespace
  `io.github.CloudCorpRecords/<tool>`, crates.io name `<tool>-mcp` where available.
- **Open and verifiable.** MIT/Apache-2.0, public build, hashes published.

## Layout

```
crates/agent-chassis/   shared auth vault, egui shell, MCP scaffolding, RAM bench harness
tools/todoist-connector/
tools/local-launcher/
tools/pdf-tools/
CATALOG.md              machine-readable index for discovery listings
```

## Discovery checklist (per tool, at publish)

- [ ] GitHub topics set (rust, mcp, mcp-server, ai-agents + tool-specific)
- [ ] MCP Registry publish under io.github.CloudCorpRecords/*
- [ ] crates.io publish
- [ ] Submitted to awesome-rust and awesome-mcp-servers lists
- [ ] README leads with our own measured RAM comparison + method
