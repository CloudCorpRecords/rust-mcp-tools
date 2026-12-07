//! Todoist REST API v2 client. Official API only, bearer token from the
//! `TODOIST_API_TOKEN` environment variable (Todoist Settings ->
//! Integrations -> Developer). No sync API, no user-token scraping.
//!
//! Reference: https://developer.todoist.com/rest/v2/

use serde::{Deserialize, Serialize};

pub const API_BASE: &str = "https://api.todoist.com/rest/v2";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Due {
    pub date: Option<String>,
    pub datetime: Option<String>,
    #[serde(default)]
    pub is_recurring: bool,
    pub string: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Task {
    pub id: String,
    pub content: String,
    pub project_id: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub priority: u8,
    pub due: Option<Due>,
    #[serde(default)]
    pub is_completed: bool,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub is_inbox_project: bool,
    #[serde(default)]
    pub is_shared: bool,
}

pub struct Client {
    token: String,
    base: String,
}

impl Client {
    pub fn new(token: String) -> Self {
        Client {
            token,
            base: API_BASE.to_string(),
        }
    }

    /// For tests and private deployments: point the client at a stub base.
    pub fn with_base(token: String, base: String) -> Self {
        Client { token, base }
    }

    fn get<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, String> {
        let url = format!("{}{}", self.base, path);
        let resp = ureq::get(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .call()
            .map_err(|e| format!("GET {path} failed: {e}"))?;
        resp.into_json::<T>()
            .map_err(|e| format!("GET {path}: bad JSON: {e}"))
    }

    fn post_json<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        body: serde_json::Value,
    ) -> Result<T, String> {
        let url = format!("{}{}", self.base, path);
        let resp = ureq::post(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .send_json(body)
            .map_err(|e| format!("POST {path} failed: {e}"))?;
        resp.into_json::<T>()
            .map_err(|e| format!("POST {path}: bad JSON: {e}"))
    }

    fn post_empty(&self, path: &str) -> Result<(), String> {
        let url = format!("{}{}", self.base, path);
        ureq::post(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .call()
            .map_err(|e| format!("POST {path} failed: {e}"))?;
        Ok(())
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>, String> {
        self.get("/tasks")
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, String> {
        self.get("/projects")
    }

    /// Create a task. `due_string` is Todoist's natural-language due
    /// ("tomorrow", "every monday"), passed through untouched: the server
    /// owns that parsing, and re-implementing it client-side would drift.
    pub fn add_task(
        &self,
        content: &str,
        project_id: Option<&str>,
        due_string: Option<&str>,
        priority: Option<u8>,
    ) -> Result<Task, String> {
        let mut body = serde_json::json!({ "content": content });
        if let Some(p) = project_id {
            body["project_id"] = serde_json::json!(p);
        }
        if let Some(d) = due_string {
            body["due_string"] = serde_json::json!(d);
        }
        if let Some(p) = priority {
            body["priority"] = serde_json::json!(p);
        }
        self.post_json("/tasks", body)
    }

    pub fn complete_task(&self, id: &str) -> Result<(), String> {
        self.post_empty(&format!("/tasks/{id}/close"))
    }

    pub fn reschedule_task(&self, id: &str, due_string: &str) -> Result<Task, String> {
        self.post_json(
            &format!("/tasks/{id}"),
            serde_json::json!({ "due_string": due_string }),
        )
    }
}
