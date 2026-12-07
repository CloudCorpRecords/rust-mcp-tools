//! todoist-connector: one binary, three mouths.
//!
//! - CLI: `todoist-connector list|add|complete|reschedule|search|projects`
//! - MCP: `todoist-connector --mcp` serves the same verbs over stdio via
//!   agent-chassis.
//! - The API token comes from `TODOIST_API_TOKEN` (Todoist Settings ->
//!   Integrations -> Developer). It is never stored by this binary.

mod api;
mod core;

use agent_chassis::{arg_opt_str, arg_str, env_token, Tool, ToolRegistry};
use api::Client;
use core::{filter_tasks, format_task_list, search_tasks, TaskFilter};
use serde_json::{json, Value};

fn client() -> Result<Client, String> {
    let token = env_token(
        "TODOIST_API_TOKEN",
        "get it in Todoist Settings -> Integrations -> Developer",
    )?;
    Ok(Client::new(token))
}

fn list_impl(args: &Value) -> Result<String, String> {
    let c = client()?;
    let tasks = c.list_tasks()?;
    let f = TaskFilter {
        project_id: arg_opt_str(args, "project_id"),
        label: arg_opt_str(args, "label"),
        due_on_or_before: arg_opt_str(args, "due_on_or_before"),
        include_undated: args
            .get("include_undated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        include_completed: false,
    };
    Ok(format_task_list(&filter_tasks(&tasks, &f)))
}

fn add_impl(args: &Value) -> Result<String, String> {
    let c = client()?;
    let content = arg_str(args, "content")?;
    let t = c.add_task(
        &content,
        arg_opt_str(args, "project_id").as_deref(),
        arg_opt_str(args, "due_string").as_deref(),
        args.get("priority").and_then(Value::as_u64).map(|p| p as u8),
    )?;
    Ok(format!("added: {}", core::format_task_line(&t)))
}

fn complete_impl(args: &Value) -> Result<String, String> {
    let c = client()?;
    let id = arg_str(args, "id")?;
    c.complete_task(&id)?;
    Ok(format!("completed task {id}"))
}

fn reschedule_impl(args: &Value) -> Result<String, String> {
    let c = client()?;
    let id = arg_str(args, "id")?;
    let due = arg_str(args, "due_string")?;
    let t = c.reschedule_task(&id, &due)?;
    Ok(format!("rescheduled: {}", core::format_task_line(&t)))
}

fn search_impl(args: &Value) -> Result<String, String> {
    let c = client()?;
    let q = arg_str(args, "query")?;
    let tasks = c.list_tasks()?;
    Ok(format_task_list(&search_tasks(&tasks, &q)))
}

fn projects_impl(_args: &Value) -> Result<String, String> {
    let c = client()?;
    let projects = c.list_projects()?;
    if projects.is_empty() {
        return Ok("no projects".to_string());
    }
    Ok(projects
        .iter()
        .map(|p| format!("{}  ({})", p.name, p.id))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn registry() -> ToolRegistry {
    let str_arg = |props: &[&str], required: &[&str]| -> Value {
        let mut p = serde_json::Map::new();
        for name in props {
            p.insert(name.to_string(), json!({ "type": "string" }));
        }
        json!({ "type": "object", "properties": p, "required": required })
    };
    ToolRegistry::new("io.github.CloudCorpRecords/todoist-connector", "0.1.0")
        .register(Tool::new(
            "todoist_list_tasks",
            "List open Todoist tasks, optionally filtered by project, label, or due on/before an ISO date",
            str_arg(&["project_id", "label", "due_on_or_before"], &[]),
            list_impl,
        ))
        .register(Tool::new(
            "todoist_add_task",
            "Add a Todoist task. due_string is Todoist natural language, e.g. 'tomorrow', 'every monday'",
            str_arg(&["content", "project_id", "due_string"], &["content"]),
            add_impl,
        ))
        .register(Tool::new(
            "todoist_complete_task",
            "Complete a Todoist task by id",
            str_arg(&["id"], &["id"]),
            complete_impl,
        ))
        .register(Tool::new(
            "todoist_reschedule_task",
            "Reschedule a Todoist task by id to a new due_string (natural language)",
            str_arg(&["id", "due_string"], &["id", "due_string"]),
            reschedule_impl,
        ))
        .register(Tool::new(
            "todoist_search_tasks",
            "Search open Todoist tasks by case-insensitive substring over content and labels",
            str_arg(&["query"], &["query"]),
            search_impl,
        ))
        .register(Tool::new(
            "todoist_list_projects",
            "List Todoist projects with their ids",
            json!({ "type": "object", "properties": {} }),
            projects_impl,
        ))
}

fn usage() -> &'static str {
    "todoist-connector: a lean native Todoist client (CLI + MCP in one binary)\n\
     \n\
     USAGE:\n\
     \x20 todoist-connector --mcp                      serve MCP over stdio\n\
     \x20 todoist-connector list [--project ID] [--label L] [--due-before YYYY-MM-DD] [--include-undated]\n\
     \x20 todoist-connector add <content> [--project ID] [--due \"tomorrow\"] [--priority 1-4]\n\
     \x20 todoist-connector complete <task-id>\n\
     \x20 todoist-connector reschedule <task-id> <due-string>\n\
     \x20 todoist-connector search <query>\n\
     \x20 todoist-connector projects\n\
     \n\
     Token: TODOIST_API_TOKEN env var (Todoist Settings -> Integrations -> Developer)."
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn run_cli(argv: &[String]) -> Result<String, String> {
    let cmd = argv.first().map(String::as_str).unwrap_or("");
    let rest = &argv[1.min(argv.len())..];
    match cmd {
        "list" => {
            let mut a = json!({});
            if let Some(p) = flag_value(rest, "--project") {
                a["project_id"] = json!(p);
            }
            if let Some(l) = flag_value(rest, "--label") {
                a["label"] = json!(l);
            }
            if let Some(d) = flag_value(rest, "--due-before") {
                a["due_on_or_before"] = json!(d);
            }
            if rest.iter().any(|x| x == "--include-undated") {
                a["include_undated"] = json!(true);
            }
            list_impl(&a)
        }
        "add" => {
            let content = rest
                .first()
                .ok_or_else(|| "add needs <content>".to_string())?;
            let mut a = json!({ "content": content });
            if let Some(p) = flag_value(rest, "--project") {
                a["project_id"] = json!(p);
            }
            if let Some(d) = flag_value(rest, "--due") {
                a["due_string"] = json!(d);
            }
            if let Some(p) = flag_value(rest, "--priority") {
                let n: u64 = p.parse().map_err(|_| "priority must be 1-4".to_string())?;
                a["priority"] = json!(n);
            }
            add_impl(&a)
        }
        "complete" => {
            let id = rest.first().ok_or_else(|| "complete needs <task-id>".to_string())?;
            complete_impl(&json!({ "id": id }))
        }
        "reschedule" => {
            let id = rest.first().ok_or_else(|| "reschedule needs <task-id>".to_string())?;
            let due = rest.get(1).ok_or_else(|| "reschedule needs <due-string>".to_string())?;
            reschedule_impl(&json!({ "id": id, "due_string": due }))
        }
        "search" => {
            let q = rest.first().ok_or_else(|| "search needs <query>".to_string())?;
            search_impl(&json!({ "query": q }))
        }
        "projects" => projects_impl(&json!({})),
        _ => Err(usage().to_string()),
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.iter().any(|a| a == "--mcp") {
        let reg = registry();
        if let Err(e) = reg.serve_stdio(std::io::stdin(), std::io::stdout()) {
            eprintln!("mcp server error: {e}");
            std::process::exit(1);
        }
        return;
    }
    if argv.is_empty() || argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", usage());
        return;
    }
    match run_cli(&argv) {
        Ok(out) => println!("{out}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
