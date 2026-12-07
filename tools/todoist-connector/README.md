# todoist-connector

A lean native Todoist client for terminals and AI agents. One Rust binary
that replaces the Electron app for the everyday verbs, and doubles as an
MCP server so agents can drive the same surface.

## Verbs

| CLI | MCP tool | What it does |
|-----|----------|--------------|
| `list [--project ID] [--label L] [--due-before DATE] [--include-undated]` | `todoist_list_tasks` | List open tasks, filtered |
| `add <content> [--project ID] [--due "tomorrow"] [--priority 1-4]` | `todoist_add_task` | Create a task |
| `complete <id>` | `todoist_complete_task` | Complete a task |
| `reschedule <id> <due-string>` | `todoist_reschedule_task` | Move a task's due date |
| `search <query>` | `todoist_search_tasks` | Substring search over content and labels |
| `projects` | `todoist_list_projects` | List projects with ids |
| `--mcp` | (server mode) | Serve all verbs over stdio (MCP) |

## Setup

The token comes from the environment, never from a file this binary writes:

```
export TODOIST_API_TOKEN=...   # Todoist Settings -> Integrations -> Developer
todoist-connector list
todoist-connector --mcp        # for an MCP client config
```

## Design

- Official Todoist REST API v2 only. `due_string` natural language is
  passed through to the server, which owns that parsing.
- All filtering/search/formatting lives in `src/core.rs` as pure
  functions, unit-tested against recorded API fixtures. The CLI and the
  MCP handlers call the same functions, so the two surfaces cannot drift.
- The MCP plumbing (JSON-RPC over stdio, `initialize` / `tools/list` /
  `tools/call`) comes from the shared `agent-chassis` crate.

## Status

Code complete 2026-12-06; `cargo build` + `cargo test` verification runs
on the Razer (the fleet's Rust machine) per BUILD-HANDOFF.md in the repo
root workspace. Not yet published to crates.io or the MCP Registry.
