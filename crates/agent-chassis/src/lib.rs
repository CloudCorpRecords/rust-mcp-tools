//! agent-chassis: the shared core every rust-mcp-tools binary builds on.
//!
//! Three mouths, one core (the fleet pattern):
//! - a CLI (each tool parses its own argv, chassis provides shared helpers),
//! - an MCP server over stdio (this module),
//! - a native GUI shell (egui integration lands with the first tool that
//!   earns a GUI; the dispatch layer below is shared either way).
//!
//! The MCP server speaks newline-delimited JSON-RPC 2.0, the transport the
//! Model Context Protocol uses over stdio. It implements `initialize`,
//! `tools/list`, and `tools/call` against a registry of [`Tool`] values, so
//! a tool binary only has to describe its verbs and handlers once and gets
//! both the MCP surface and (by dispatching the same handlers) the CLI.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};

/// One MCP tool: a name, a human description, a JSON Schema for its input,
/// and the handler that does the work. Handlers return the text payload the
/// MCP client displays, or an error string.
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub handler: Box<dyn Fn(&Value) -> Result<String, String> + Send + Sync>,
}

impl Tool {
    pub fn new(
        name: &'static str,
        description: &'static str,
        input_schema: Value,
        handler: impl Fn(&Value) -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        Tool {
            name,
            description,
            input_schema,
            handler: Box::new(handler),
        }
    }

    fn descriptor(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": self.input_schema,
        })
    }
}

/// A registry of tools plus the server identity reported at `initialize`.
pub struct ToolRegistry {
    server_name: String,
    server_version: String,
    tools: BTreeMap<String, Tool>,
}

impl ToolRegistry {
    pub fn new(server_name: impl Into<String>, server_version: impl Into<String>) -> Self {
        ToolRegistry {
            server_name: server_name.into(),
            server_version: server_version.into(),
            tools: BTreeMap::new(),
        }
    }

    pub fn register(mut self, tool: Tool) -> Self {
        self.tools.insert(tool.name.to_string(), tool);
        self
    }

    /// Handle one JSON-RPC request value. Returns `Some(response)` for
    /// requests with an `id`, `None` for notifications. Pure with respect
    /// to transport, so it is unit-testable without stdio.
    pub fn handle(&self, req: &Value) -> Option<Value> {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let is_notification = req.get("id").is_none();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        let result: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": self.server_name, "version": self.server_version },
            })),
            "ping" => Ok(json!({})),
            "tools/list" => {
                let tools: Vec<Value> = self.tools.values().map(Tool::descriptor).collect();
                Ok(json!({ "tools": tools }))
            }
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match self.tools.get(name) {
                    Some(tool) => match (tool.handler)(&args) {
                        Ok(text) => Ok(json!({
                            "content": [{ "type": "text", "text": text }],
                            "isError": false,
                        })),
                        Err(e) => Ok(json!({
                            "content": [{ "type": "text", "text": e }],
                            "isError": true,
                        })),
                    },
                    None => Err((-32602, format!("unknown tool: {name}"))),
                }
            }
            _ => Err((-32601, format!("method not found: {method}"))),
        };

        if is_notification {
            return None;
        }
        Some(match result {
            Ok(v) => json!({ "jsonrpc": "2.0", "id": id, "result": v }),
            Err((code, msg)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": msg },
            }),
        })
    }

    /// Serve MCP over stdio until EOF: one JSON-RPC message per line in,
    /// one per line out. This is the binary's `--mcp` mode.
    pub fn serve_stdio(&self, input: impl Read, mut output: impl Write) -> std::io::Result<()> {
        let reader = BufReader::new(input);
        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let req: Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(_) => continue, // a malformed line must not kill the server
            };
            if let Some(resp) = self.handle(&req) {
                writeln!(output, "{resp}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

/// Load a credential from an environment variable, with an error message
/// that names the variable and where to get the value. The chassis never
/// stores credentials itself; the OS environment (or a vault the user
/// points it at) is the store.
pub fn env_token(var: &str, help: &str) -> Result<String, String> {
    match std::env::var(var) {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ => Err(format!(
            "missing credential: set {var} in the environment ({help})"
        )),
    }
}

/// Read a string field from a JSON object argument, or fail with a message
/// an agent can act on.
pub fn arg_str(args: &Value, field: &str) -> Result<String, String> {
    args.get(field)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing required string argument: {field}"))
}

/// Read an optional string field.
pub fn arg_opt_str(args: &Value, field: &str) -> Option<String> {
    args.get(field).and_then(Value::as_str).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> ToolRegistry {
        ToolRegistry::new("test-server", "0.1.0").register(Tool::new(
            "echo",
            "Echo the message back",
            json!({
                "type": "object",
                "properties": { "message": { "type": "string" } },
                "required": ["message"],
            }),
            |args| arg_str(args, "message"),
        ))
    }

    #[test]
    fn initialize_reports_identity() {
        let reg = registry();
        let resp = reg
            .handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}))
            .expect("response");
        assert_eq!(resp["result"]["serverInfo"]["name"], "test-server");
        assert_eq!(resp["result"]["protocolVersion"], "2024-11-05");
    }

    #[test]
    fn tools_list_contains_registered_tool() {
        let reg = registry();
        let resp = reg
            .handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
            .expect("response");
        let tools = resp["result"]["tools"].as_array().expect("array");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["name"], "echo");
    }

    #[test]
    fn tools_call_dispatches_and_wraps_text() {
        let reg = registry();
        let resp = reg
            .handle(&json!({
                "jsonrpc":"2.0","id":3,"method":"tools/call",
                "params":{"name":"echo","arguments":{"message":"hello"}}
            }))
            .expect("response");
        assert_eq!(resp["result"]["content"][0]["text"], "hello");
        assert_eq!(resp["result"]["isError"], false);
    }

    #[test]
    fn tools_call_unknown_tool_is_protocol_error() {
        let reg = registry();
        let resp = reg
            .handle(&json!({
                "jsonrpc":"2.0","id":4,"method":"tools/call",
                "params":{"name":"nope","arguments":{}}
            }))
            .expect("response");
        assert_eq!(resp["error"]["code"], -32602);
    }

    #[test]
    fn handler_error_becomes_is_error_result_not_protocol_error() {
        let reg = registry();
        let resp = reg
            .handle(&json!({
                "jsonrpc":"2.0","id":5,"method":"tools/call",
                "params":{"name":"echo","arguments":{}}
            }))
            .expect("response");
        assert_eq!(resp["result"]["isError"], true);
    }

    #[test]
    fn notifications_get_no_response() {
        let reg = registry();
        let resp = reg.handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        assert!(resp.is_none());
    }
}
