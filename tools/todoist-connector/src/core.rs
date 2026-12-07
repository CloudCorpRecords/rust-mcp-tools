//! Pure task logic: filtering, searching, and formatting. Everything here
//! is deterministic and unit-tested against recorded API fixtures, so the
//! CLI and the MCP handlers (which both call into this module) cannot
//! drift apart, and the behavior is verifiable without network access.

use crate::api::Task;

/// Filter criteria for a task list. All set fields must match (AND).
#[derive(Debug, Default, Clone)]
pub struct TaskFilter {
    pub project_id: Option<String>,
    pub label: Option<String>,
    /// ISO date `YYYY-MM-DD`: keep tasks due on or before this date
    /// (tasks with no due date are kept only when `include_undated`).
    pub due_on_or_before: Option<String>,
    pub include_undated: bool,
    pub include_completed: bool,
}

pub fn filter_tasks(tasks: &[Task], f: &TaskFilter) -> Vec<Task> {
    tasks
        .iter()
        .filter(|t| f.include_completed || !t.is_completed)
        .filter(|t| match &f.project_id {
            Some(p) => &t.project_id == p,
            None => true,
        })
        .filter(|t| match &f.label {
            Some(l) => t.labels.iter().any(|x| x == l),
            None => true,
        })
        .filter(|t| match &f.due_on_or_before {
            Some(limit) => match due_date(t) {
                Some(d) => d <= limit.as_str(),
                None => f.include_undated,
            },
            None => true,
        })
        .cloned()
        .collect()
}

/// The sortable due date of a task: the date part of `due.date`, or of
/// `due.datetime` when only a datetime is set.
pub fn due_date(t: &Task) -> Option<&str> {
    let due = t.due.as_ref()?;
    if let Some(d) = &due.date {
        return Some(d.as_str());
    }
    due.datetime.as_deref().map(|dt| &dt[..10.min(dt.len())])
}

/// Case-insensitive substring search over task content and labels.
pub fn search_tasks(tasks: &[Task], query: &str) -> Vec<Task> {
    let q = query.to_lowercase();
    tasks
        .iter()
        .filter(|t| {
            t.content.to_lowercase().contains(&q)
                || t.labels.iter().any(|l| l.to_lowercase().contains(&q))
        })
        .cloned()
        .collect()
}

/// Sort by due date (undated last), then priority descending, then
/// content, so CLI and MCP listings are stable and comparable.
pub fn sort_tasks(tasks: &mut [Task]) {
    tasks.sort_by(|a, b| {
        let da = due_date(a).unwrap_or("9999-12-31");
        let db = due_date(b).unwrap_or("9999-12-31");
        da.cmp(db)
            .then(b.priority.cmp(&a.priority))
            .then(a.content.cmp(&b.content))
    });
}

/// One line per task: `[p4] 2026-12-07  Buy milk  @home #errands`.
pub fn format_task_line(t: &Task) -> String {
    let due = due_date(t).unwrap_or("-");
    let labels = if t.labels.is_empty() {
        String::new()
    } else {
        format!(
            "  {}",
            t.labels
                .iter()
                .map(|l| format!("#{l}"))
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    format!("[p{}] {}  {}  ({}){}", t.priority, due, t.content, t.id, labels)
}

pub fn format_task_list(tasks: &[Task]) -> String {
    if tasks.is_empty() {
        return "no tasks".to_string();
    }
    let mut sorted = tasks.to_vec();
    sort_tasks(&mut sorted);
    sorted
        .iter()
        .map(format_task_line)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Due;

    fn task(id: &str, content: &str, due: Option<&str>, labels: &[&str], priority: u8) -> Task {
        Task {
            id: id.into(),
            content: content.into(),
            project_id: "p1".into(),
            labels: labels.iter().map(|s| s.to_string()).collect(),
            priority,
            due: due.map(|d| Due {
                date: Some(d.into()),
                datetime: None,
                is_recurring: false,
                string: None,
            }),
            is_completed: false,
            url: None,
        }
    }

    fn fixture() -> Vec<Task> {
        vec![
            task("1", "Buy milk", Some("2026-12-07"), &["errands"], 2),
            task("2", "Ship the release", Some("2026-12-06"), &["work"], 4),
            task("3", "Read a book", None, &["home"], 1),
            task("4", "Buy eggs", Some("2026-12-09"), &["errands"], 2),
        ]
    }

    #[test]
    fn fixture_parses_from_api_json() {
        // Recorded shape of GET /rest/v2/tasks (trimmed): guards the serde
        // mapping in api.rs against silent field drift.
        let raw = r#"[{"id":"10","content":"Call the bank","project_id":"p9",
            "labels":["money"],"priority":3,
            "due":{"date":"2026-12-08","is_recurring":false,"string":"Dec 8"},
            "is_completed":false,"url":"https://todoist.com/showTask?id=10"}]"#;
        let tasks: Vec<Task> = serde_json::from_str(raw).expect("fixture parses");
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].content, "Call the bank");
        assert_eq!(due_date(&tasks[0]), Some("2026-12-08"));
    }

    #[test]
    fn filter_by_label() {
        let f = TaskFilter {
            label: Some("errands".into()),
            ..Default::default()
        };
        let out = filter_tasks(&fixture(), &f);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|t| t.labels.contains(&"errands".to_string())));
    }

    #[test]
    fn filter_due_on_or_before_excludes_undated_by_default() {
        let f = TaskFilter {
            due_on_or_before: Some("2026-12-07".into()),
            ..Default::default()
        };
        let out = filter_tasks(&fixture(), &f);
        let ids: Vec<&str> = out.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["1", "2"]);
    }

    #[test]
    fn filter_due_on_or_before_can_include_undated() {
        let f = TaskFilter {
            due_on_or_before: Some("2026-12-07".into()),
            include_undated: true,
            ..Default::default()
        };
        let out = filter_tasks(&fixture(), &f);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn search_is_case_insensitive_and_covers_labels() {
        let tasks = fixture();
        assert_eq!(search_tasks(&tasks, "BUY").len(), 2);
        assert_eq!(search_tasks(&tasks, "work").len(), 1);
        assert_eq!(search_tasks(&tasks, "zzz").len(), 0);
    }

    #[test]
    fn sort_puts_earliest_due_first_and_undated_last() {
        let mut tasks = fixture();
        sort_tasks(&mut tasks);
        let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["2", "1", "4", "3"]);
    }

    #[test]
    fn format_line_is_stable() {
        let t = &fixture()[0];
        assert_eq!(format_task_line(t), "[p2] 2026-12-07  Buy milk  (1)  #errands");
    }
}
