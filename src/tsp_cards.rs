//! OMP Tern Surface Protocol (`OSC 7770`) events, commands, session state, and
//! native terminal node cards.
//!
//! An agent running in a terminal pane can emit structured `OSC 7770` events
//! (`task_start`, `subtask_start`, `tool_start`, `tool_end`, `thinking`,
//! `plan`, `compact`, `ask`, `task_done`). Asks (`Select`, `Confirm`, `Input`)
//! register in `onequeue` and surface on the floating `Rail` with clickable
//! choices (`1..9`, `y`/`n`, or free-text reply) that write `Command::Answer`
//! back into the pty; `Stop` / cancel writes `Command::Cancel` before falling
//! back to `SIGINT`. Active `Node` items anchored to terminal rows project
//! into collapsible native header cards in the terminal view.
// dead-allow: TSP is in progress and its pieces are wired as it grows
#![allow(dead_code)]

use crate::acp::plan::{Phase, Todo, TodoStatus};
use crate::tsp::{Ask, AskAction, AskOption};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Operating system command code for OMP Tern Surface Protocol events and commands.
pub const OSC_CODE: &str = "7770";

/// Kind of interactive user prompt emitted on `OSC 7770`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    #[default]
    #[serde(alias = "choice", alias = "single", alias = "multi", alias = "list")]
    Select,
    #[serde(alias = "yes_no", alias = "yesno", alias = "boolean")]
    Confirm,
    #[serde(alias = "text", alias = "free_text", alias = "prompt")]
    Input,
}

/// An option offered by an `Event::Ask`, either as a plain string label or a detailed object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AskChoice {
    Label(String),
    Detailed {
        label: String,
        #[serde(default)]
        value: Option<String>,
        #[serde(default, alias = "detail")]
        description: Option<String>,
    },
}

impl AskChoice {
    pub fn label(&self) -> &str {
        match self {
            Self::Label(s) => s,
            Self::Detailed { label, .. } => label,
        }
    }

    pub fn value(&self) -> &str {
        match self {
            Self::Label(s) => s,
            Self::Detailed { label, value, .. } => value.as_deref().unwrap_or(label),
        }
    }

    pub fn description(&self) -> Option<&str> {
        match self {
            Self::Label(_) => None,
            Self::Detailed { description, .. } => description.as_deref(),
        }
    }

    pub fn to_ask_option(&self) -> AskOption {
        AskOption {
            label: clean_field(self.label(), 512),
            detail: self.description().map(|d| clean_field(d, 1024)),
            mark: None,
            checked: false,
            other: false,
            value: Some(clean_field(self.value(), 512)),
        }
    }
}

/// Command sent from Cursio back into the pty on `OSC 7770 ; cmd ; <json> ST`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Answer { id: String, value: String },
    Cancel,
}

impl Command {
    /// Formats the command as `OSC 7770 ; cmd ; <json> ST`.
    pub fn to_osc(&self) -> String {
        format!("\x1b]{OSC_CODE};cmd;{}\x1b\\", serde_json::to_string(self).unwrap_or_default())
    }

    /// UTF-8 bytes of the `OSC 7770` command sequence.
    pub fn encode(&self) -> Vec<u8> {
        self.to_osc().into_bytes()
    }
}

/// Execution state of a TSP node in a terminal pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    #[default]
    #[serde(alias = "in_progress", alias = "working", alias = "active", alias = "pending")]
    Running,
    #[serde(alias = "completed", alias = "ok", alias = "success", alias = "finished")]
    Done,
    #[serde(alias = "failed", alias = "err")]
    Error,
    #[serde(alias = "cancelled", alias = "aborted", alias = "interrupted")]
    Canceled,
}

impl NodeStatus {
    pub fn is_running(self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Done => "done",
            Self::Error => "error",
            Self::Canceled => "canceled",
        }
    }
}

fn deserialize_phases<'de, D>(deserializer: D) -> Result<Vec<Phase>, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Value::deserialize(deserializer)?;
    let Some(items) = val.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len().min(128));
    for item in items.iter().take(128) {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let name = obj
            .get("name")
            .or_else(|| obj.get("title"))
            .or_else(|| obj.get("label"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if let Some(tasks_val) = obj.get("tasks").or_else(|| obj.get("items")).or_else(|| obj.get("steps"))
            && let Some(arr) = tasks_val.as_array()
        {
            let mut tasks = Vec::with_capacity(arr.len().min(128));
            for t in arr.iter().take(128) {
                if let Some(tobj) = t.as_object() {
                    let content = tobj
                        .get("content")
                        .or_else(|| tobj.get("title"))
                        .or_else(|| tobj.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let done = tobj.get("done").and_then(Value::as_bool).unwrap_or(false);
                    let status = if done {
                        TodoStatus::Completed
                    } else {
                        tobj.get("status").and_then(Value::as_str).map(TodoStatus::of).unwrap_or(TodoStatus::Pending)
                    };
                    tasks.push(Todo { content, status, blocker: None, notes: Vec::new(), details: None });
                }
            }
            out.push(Phase { name, tasks });
        } else {
            let done = obj.get("done").and_then(Value::as_bool).unwrap_or(false)
                || obj
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|s| matches!(s, "completed" | "done" | "finished"));
            let status = if done { TodoStatus::Completed } else { TodoStatus::Pending };
            let label = if name.is_empty() { "Phase".to_string() } else { name.clone() };
            out.push(Phase {
                name,
                tasks: vec![Todo { content: label, status, blocker: None, notes: Vec::new(), details: None }],
            });
        }
    }
    Ok(out)
}

/// Structured event emitted on `OSC 7770` by an agent in a terminal pane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    TaskStart {
        #[serde(default)]
        id: String,
        #[serde(default, alias = "prompt", alias = "name")]
        title: String,
    },
    #[serde(alias = "task_end", alias = "usage_report")]
    TaskDone {
        #[serde(default)]
        id: String,
        #[serde(default = "default_done_status")]
        status: NodeStatus,
        #[serde(default)]
        input_tokens: u64,
        #[serde(default)]
        output_tokens: u64,
        #[serde(default)]
        cost_usd: Option<f64>,
        #[serde(default)]
        elapsed_ms: Option<u64>,
    },
    #[serde(alias = "subtask")]
    SubtaskStart {
        #[serde(default)]
        id: String,
        #[serde(default, alias = "name", alias = "child")]
        agent: String,
        #[serde(default, alias = "prompt")]
        title: String,
        #[serde(default)]
        status: NodeStatus,
        #[serde(default, alias = "tools")]
        tool_count: usize,
    },
    #[serde(alias = "subtask_done")]
    SubtaskEnd {
        #[serde(default)]
        id: String,
        #[serde(default = "default_done_status")]
        status: NodeStatus,
        #[serde(default, alias = "tools")]
        tool_count: Option<usize>,
    },
    ToolStart {
        #[serde(default)]
        id: String,
        #[serde(default, alias = "tool", alias = "title")]
        name: String,
        #[serde(default)]
        parent_id: Option<String>,
        #[serde(default)]
        output: String,
    },
    #[serde(alias = "tool_done")]
    ToolEnd {
        #[serde(default)]
        id: String,
        #[serde(default, alias = "tool")]
        name: Option<String>,
        #[serde(default = "default_done_status")]
        status: NodeStatus,
        #[serde(default)]
        elapsed_ms: Option<u64>,
        #[serde(default)]
        output: Option<String>,
    },
    #[serde(alias = "thinking_start", alias = "thinking_end")]
    Thinking {
        #[serde(default)]
        id: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        status: NodeStatus,
        #[serde(default)]
        elapsed_ms: Option<u64>,
    },
    #[serde(alias = "todo_write")]
    Plan {
        #[serde(default)]
        id: String,
        #[serde(default, deserialize_with = "deserialize_phases")]
        phases: Vec<Phase>,
        #[serde(default)]
        done: Option<usize>,
        #[serde(default)]
        total: Option<usize>,
    },
    #[serde(alias = "compaction")]
    Compact {
        #[serde(default)]
        id: String,
        #[serde(default, alias = "text", alias = "message")]
        summary: String,
    },
    Ask {
        #[serde(default)]
        id: String,
        #[serde(default)]
        kind: AskKind,
        #[serde(default, alias = "prompt", alias = "question", alias = "message")]
        title: String,
        #[serde(default, alias = "detail", alias = "description")]
        body: Option<String>,
        #[serde(default)]
        options: Vec<AskChoice>,
        #[serde(default)]
        placeholder: Option<String>,
        #[serde(default)]
        other: bool,
        #[serde(default)]
        multi: bool,
    },
    #[serde(alias = "ask_done")]
    AskClear {
        #[serde(default)]
        id: Option<String>,
    },
}

impl Eq for Event {}

fn default_done_status() -> NodeStatus {
    NodeStatus::Done
}

impl Event {
    /// Converts an `Event::Ask` into a `tsp::Ask` for `onequeue` and the floating `Rail`.
    pub fn to_ask(&self) -> Option<Ask> {
        let Event::Ask { id, kind, title, body, options, placeholder, other, multi } = self else {
            return None;
        };
        let clean_id = clean_field(id, 256);
        let ask_id = if clean_id.is_empty() { "ask".to_string() } else { clean_id };
        let (ask_options, actions) = match kind {
            AskKind::Confirm => {
                let opts = if options.is_empty() {
                    vec![
                        AskOption {
                            label: "Yes".to_string(),
                            detail: None,
                            mark: None,
                            checked: false,
                            other: false,
                            value: Some("yes".to_string()),
                        },
                        AskOption {
                            label: "No".to_string(),
                            detail: None,
                            mark: None,
                            checked: false,
                            other: false,
                            value: Some("no".to_string()),
                        },
                    ]
                } else {
                    options.iter().take(32).map(AskChoice::to_ask_option).collect()
                };
                let acts = vec![
                    AskAction { label: "Yes".to_string(), act: "submit".to_string(), keys: Some("y".to_string()) },
                    AskAction { label: "No".to_string(), act: "cancel".to_string(), keys: Some("n".to_string()) },
                ];
                (opts, acts)
            }
            AskKind::Select | AskKind::Input => {
                let opts = options.iter().take(32).map(AskChoice::to_ask_option).collect();
                (opts, Vec::new())
            }
        };
        let cursor = (!ask_options.is_empty() && *kind != AskKind::Input).then_some(0);
        Some(Ask {
            id: Some(ask_id),
            kind: Some(*kind),
            placeholder: placeholder.as_deref().map(|p| clean_field(p, 512)),
            other: *other || *kind == AskKind::Input,
            tabs: Vec::new(),
            question: clean_field(title, 1024),
            multi: *multi,
            options: ask_options,
            cursor,
            review: Vec::new(),
            warning: None,
            preview: body.as_deref().map(|b| clean_field(b, MAX_NODE_TEXT)),
            actions,
            countdown: None,
        })
    }
}

/// Most recorded nodes kept in one `OSC 7770` session before the oldest node is evicted.
pub const MAX_SESSION_NODES: usize = 512;

/// Most UTF-8 bytes kept in a single node's text/output/summary field.
pub const MAX_NODE_TEXT: usize = 64 * 1024;

fn clean_field(text: &str, max_bytes: usize) -> String {
    truncate_utf8(text.chars().filter(|c| !c.is_control()).collect(), max_bytes)
}

fn truncate_utf8(mut text: String, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text;
    }
    // The cut is where a whole cluster ends (a flag, a family of emoji or a letter with its accents is never torn). A cluster that is longer than the whole count by itself
    // is cut at a `char` as it always was, so that the field is not left empty.
    let mut end = crate::graphemes::head_bytes(&text, max_bytes).len();
    if end == 0 {
        end = max_bytes;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
    }
    text.truncate(end);
    text
}

/// Parses an `OSC 7770` payload (with or without outer `\x1b]7770;...\x1b\\` framing) into an [`Event`].
pub fn parse_osc(raw: &str) -> Option<Event> {
    if raw.len() > crate::tsp::STRING_LIMIT {
        return None;
    }
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("\x1b]") {
        s = rest;
    } else if let Some(rest) = s.strip_prefix("\x1b_") {
        s = rest;
    }
    if let Some(rest) = s.strip_suffix("\x1b\\") {
        s = rest;
    } else if let Some(rest) = s.strip_suffix('\x07') {
        s = rest;
    } else if let Some(rest) = s.strip_suffix('\u{9c}') {
        s = rest;
    }
    s = s.trim();
    for prefix in ["7770;", "tsp;", "cursio;"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
            break;
        }
    }
    if s.starts_with("cmd;") {
        return None;
    }
    if let Some(rest) = s.strip_prefix("event;") {
        s = rest.trim();
    }
    if s.starts_with('{') {
        return serde_json::from_str::<Event>(s).ok();
    }
    if let Some((verb, json_part)) = s.split_once(';') {
        let verb = verb.trim();
        let json_part = json_part.trim();
        if verb == "cmd" {
            return None;
        }
        if verb == "event" {
            return serde_json::from_str::<Event>(json_part).ok();
        }
        let mut val: Value = serde_json::from_str(json_part).ok()?;
        if let Some(obj) = val.as_object_mut()
            && !obj.contains_key("type")
        {
            obj.insert("type".to_string(), Value::String(verb.to_string()));
        }
        return serde_json::from_value::<Event>(val).ok();
    }
    None
}

/// Active or completed TSP node anchored to a terminal row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Node {
    TaskRun {
        id: String,
        title: String,
        status: NodeStatus,
        line: i32,
        end_line: Option<i32>,
        elapsed_ms: Option<u64>,
        collapsed: bool,
    },
    Subtask {
        id: String,
        agent: String,
        title: String,
        status: NodeStatus,
        tool_count: usize,
        line: i32,
        end_line: Option<i32>,
        collapsed: bool,
    },
    ToolRun {
        id: String,
        name: String,
        status: NodeStatus,
        elapsed_ms: Option<u64>,
        output: String,
        line: i32,
        end_line: Option<i32>,
        collapsed: bool,
    },
    Thinking {
        id: String,
        text: String,
        status: NodeStatus,
        elapsed_ms: Option<u64>,
        line: i32,
        end_line: Option<i32>,
        collapsed: bool,
    },
    Plan {
        id: String,
        phases: Vec<Phase>,
        done: usize,
        total: usize,
        line: i32,
        end_line: Option<i32>,
        collapsed: bool,
    },
    Compact {
        id: String,
        summary: String,
        line: i32,
        end_line: Option<i32>,
        collapsed: bool,
    },
}

/// Projected header strip / card model for a [`Node`] in the terminal view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub status: NodeStatus,
    pub badge: String,
    pub elapsed: Option<String>,
    pub detail: Option<String>,
    pub output: Option<String>,
    pub can_copy: bool,
    pub collapsed: bool,
    pub line: i32,
    pub end_line: Option<i32>,
}

/// Formats a duration in milliseconds as a compact badge (`240ms`, then `crate::elapsed::took`: `1.2s`, `2m 5s`).
pub fn format_elapsed(ms: u64) -> String {
    if ms < 1_000 { format!("{ms}ms") } else { crate::elapsed::took(std::time::Duration::from_millis(ms)) }
}

/// Counts `(completed, total)` phases for a slice of [`Phase`]s.
pub fn phase_counts(phases: &[Phase]) -> (usize, usize) {
    let total = phases.len();
    let done = phases
        .iter()
        .filter(|phase| !phase.tasks.is_empty() && phase.tasks.iter().all(|task| task.status.is_over()))
        .count();
    (done, total)
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Self::TaskRun { id, .. }
            | Self::Subtask { id, .. }
            | Self::ToolRun { id, .. }
            | Self::Thinking { id, .. }
            | Self::Plan { id, .. }
            | Self::Compact { id, .. } => id,
        }
    }

    pub fn line(&self) -> i32 {
        match self {
            Self::TaskRun { line, .. }
            | Self::Subtask { line, .. }
            | Self::ToolRun { line, .. }
            | Self::Thinking { line, .. }
            | Self::Plan { line, .. }
            | Self::Compact { line, .. } => *line,
        }
    }

    pub fn end_line(&self) -> Option<i32> {
        match self {
            Self::TaskRun { end_line, .. }
            | Self::Subtask { end_line, .. }
            | Self::ToolRun { end_line, .. }
            | Self::Thinking { end_line, .. }
            | Self::Plan { end_line, .. }
            | Self::Compact { end_line, .. } => *end_line,
        }
    }

    pub fn collapsed(&self) -> bool {
        match self {
            Self::TaskRun { collapsed, .. }
            | Self::Subtask { collapsed, .. }
            | Self::ToolRun { collapsed, .. }
            | Self::Thinking { collapsed, .. }
            | Self::Plan { collapsed, .. }
            | Self::Compact { collapsed, .. } => *collapsed,
        }
    }

    pub fn set_collapsed(&mut self, value: bool) {
        match self {
            Self::TaskRun { collapsed, .. }
            | Self::Subtask { collapsed, .. }
            | Self::ToolRun { collapsed, .. }
            | Self::Thinking { collapsed, .. }
            | Self::Plan { collapsed, .. }
            | Self::Compact { collapsed, .. } => *collapsed = value,
        }
    }

    pub fn toggle_collapsed(&mut self) -> bool {
        let next = !self.collapsed();
        self.set_collapsed(next);
        next
    }

    pub fn status(&self) -> NodeStatus {
        match self {
            Self::TaskRun { status, .. }
            | Self::Subtask { status, .. }
            | Self::ToolRun { status, .. }
            | Self::Thinking { status, .. } => *status,
            Self::Plan { done, total, .. } => {
                if *total > 0 && *done >= *total {
                    NodeStatus::Done
                } else {
                    NodeStatus::Running
                }
            }
            Self::Compact { .. } => NodeStatus::Done,
        }
    }

    pub fn is_running(&self) -> bool {
        self.status().is_running()
    }

    pub fn output(&self) -> Option<&str> {
        match self {
            Self::ToolRun { output, .. } => Some(output.as_str()),
            Self::Thinking { text, .. } => Some(text.as_str()),
            Self::Compact { summary, .. } => Some(summary.as_str()),
            _ => None,
        }
    }

    /// Projects this node into a terminal card descriptor.
    pub fn card(&self) -> Card {
        match self {
            Self::TaskRun { id, title, status, line, end_line, elapsed_ms, collapsed } => Card {
                id: id.clone(),
                kind: "task",
                title: if title.is_empty() { "Task".to_string() } else { title.clone() },
                status: *status,
                badge: status.badge().to_string(),
                elapsed: elapsed_ms.map(format_elapsed),
                detail: None,
                output: None,
                can_copy: false,
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
            Self::Subtask { id, agent, title, status, tool_count, line, end_line, collapsed } => {
                let tools_word = if *tool_count == 1 {
                    "1 tool".to_string()
                } else {
                    format!("{tool_count} tools")
                };
                Card {
                    id: id.clone(),
                    kind: "subtask",
                    title: if agent.is_empty() { "Subtask".to_string() } else { agent.clone() },
                    status: *status,
                    badge: status.badge().to_string(),
                    elapsed: None,
                    detail: Some(if title.is_empty() {
                        tools_word
                    } else {
                        format!("{title} \u{b7} {tools_word}")
                    }),
                    output: None,
                    can_copy: false,
                    collapsed: *collapsed,
                    line: *line,
                    end_line: *end_line,
                }
            }
            Self::ToolRun { id, name, status, elapsed_ms, output, line, end_line, collapsed } => {
                let preview = preview_first_line(output);
                Card {
                    id: id.clone(),
                    kind: "tool",
                    title: if name.is_empty() { "tool".to_string() } else { name.clone() },
                    status: *status,
                    badge: status.badge().to_string(),
                    elapsed: elapsed_ms.map(format_elapsed),
                    detail: preview,
                    output: (!output.is_empty()).then(|| output.clone()),
                    can_copy: true,
                    collapsed: *collapsed,
                    line: *line,
                    end_line: *end_line,
                }
            }
            Self::Thinking { id, text, status, elapsed_ms, line, end_line, collapsed } => Card {
                id: id.clone(),
                kind: "thinking",
                title: "Thinking".to_string(),
                status: *status,
                badge: status.badge().to_string(),
                elapsed: elapsed_ms.map(format_elapsed),
                detail: preview_first_line(text),
                output: (!text.is_empty()).then(|| text.clone()),
                can_copy: !text.is_empty(),
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
            Self::Plan { id, phases, done, total, line, end_line, collapsed } => {
                let (d, t) = if *total > 0 { (*done, *total) } else { phase_counts(phases) };
                let current = phases
                    .iter()
                    .find(|p| p.tasks.iter().any(|task| !task.status.is_over()))
                    .or_else(|| phases.last())
                    .map(|p| p.name.clone())
                    .filter(|s| !s.is_empty());
                Card {
                    id: id.clone(),
                    kind: "plan",
                    title: "Plan".to_string(),
                    status: if t > 0 && d >= t { NodeStatus::Done } else { NodeStatus::Running },
                    badge: format!("{d}/{t}"),
                    elapsed: None,
                    detail: current,
                    output: None,
                    can_copy: false,
                    collapsed: *collapsed,
                    line: *line,
                    end_line: *end_line,
                }
            }
            Self::Compact { id, summary, line, end_line, collapsed } => Card {
                id: id.clone(),
                kind: "compact",
                title: "Compacted context".to_string(),
                status: NodeStatus::Done,
                badge: "compact".to_string(),
                elapsed: None,
                detail: preview_first_line(summary),
                output: (!summary.is_empty()).then(|| summary.clone()),
                can_copy: !summary.is_empty(),
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
        }
    }

    /// Projects this node into a lightweight header [`Card`] without cloning full `output` buffers.
    pub fn header_card(&self) -> Card {
        match self {
            Self::ToolRun { id, name, status, elapsed_ms, output, line, end_line, collapsed } => Card {
                id: id.clone(),
                kind: "tool",
                title: if name.is_empty() { "tool".to_string() } else { name.clone() },
                status: *status,
                badge: status.badge().to_string(),
                elapsed: elapsed_ms.map(format_elapsed),
                detail: preview_first_line(output),
                output: None,
                can_copy: true,
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
            Self::Thinking { id, text, status, elapsed_ms, line, end_line, collapsed } => Card {
                id: id.clone(),
                kind: "thinking",
                title: "Thinking".to_string(),
                status: *status,
                badge: status.badge().to_string(),
                elapsed: elapsed_ms.map(format_elapsed),
                detail: preview_first_line(text),
                output: None,
                can_copy: !text.is_empty(),
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
            Self::Compact { id, summary, line, end_line, collapsed } => Card {
                id: id.clone(),
                kind: "compact",
                title: "Compacted context".to_string(),
                status: NodeStatus::Done,
                badge: "compact".to_string(),
                elapsed: None,
                detail: preview_first_line(summary),
                output: None,
                can_copy: !summary.is_empty(),
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
            other => other.card(),
        }
    }
}

fn preview_first_line(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    // A line of up to 48 letters is shown whole; a longer one ends at the last whole cluster within 48, not inside a flag, a family or a letter with its accents.
    if line.chars().nth(48).is_none() { Some(line.to_string()) } else { Some(format!("{}\u{2026}", crate::graphemes::head(line, 48))) }
}

/// Projects all nodes in a slice into [`Card`] descriptors. Zero-cost when `nodes` is empty.
pub fn project_nodes(nodes: &[Node]) -> Vec<Card> {
    if nodes.is_empty() {
        return Vec::new();
    }
    nodes.iter().map(Node::card).collect()
}

/// Per-terminal `OSC 7770` session state: tracks active and finished [`Node`]s,
/// the current [`Ask`], and whether a `Command::Cancel` is in flight.
#[derive(Clone, Debug, Default)]
pub struct Session {
    nodes: Vec<Node>,
    ask: Option<Ask>,
    active: bool,
    trusted: bool,
    cancel_pending: bool,
    current_task: Option<String>,
    current_activity: Option<String>,
    last_status: Option<NodeStatus>,
    next_seq: usize,
}

/// Alias for [`Session`] used by card-store callers and protocol tests.
pub type CardStore = Session;

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// Recorded TSP nodes in terminal order.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Approximate heap bytes held by recorded nodes and active ask in this session.
    pub fn memory_bytes(&self) -> usize {
        let node_bytes: usize = self
            .nodes
            .iter()
            .map(|n| match n {
                Node::TaskRun { id, title, .. } => id.len() + title.len(),
                Node::Subtask { id, agent, title, .. } => id.len() + agent.len() + title.len(),
                Node::ToolRun { id, name, output, .. } => id.len() + name.len() + output.len(),
                Node::Thinking { id, text, .. } => id.len() + text.len(),
                Node::Plan { id, phases, .. } => id.len() + phases.iter().map(|p| p.name.len()).sum::<usize>(),
                Node::Compact { id, summary, .. } => id.len() + summary.len(),
            })
            .sum();
        let ask_bytes = self.ask.as_ref().map_or(0, |a| a.question.len());
        node_bytes + ask_bytes
    }

    pub fn nodes_mut(&mut self) -> &mut [Node] {
        &mut self.nodes
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// True when the pane has an active TSP session, running node, or pending ask.
    pub fn is_active(&self) -> bool {
        self.active || self.ask.is_some() || self.nodes.iter().any(Node::is_running)
    }

    /// True when a task or tool is currently running.
    pub fn is_running(&self) -> bool {
        self.nodes.iter().any(Node::is_running)
    }

    /// True when a top-level `TaskRun` node is currently running.
    pub fn has_running_task(&self) -> bool {
        self.nodes
            .iter()
            .any(|n| matches!(n, Node::TaskRun { status, .. } if status.is_running()))
    }

    /// Marks whether this session belongs to a dedicated TSP agent pane (`true`) or an arbitrary shell pane (`false`).
    pub fn set_trusted(&mut self, trusted: bool) {
        self.trusted = trusted;
    }

    pub fn is_trusted(&self) -> bool {
        self.trusted
    }

    /// Clears any pending ask, activity, and running task state when a foreground shell command finishes.
    pub fn finish_shell_command(&mut self) {
        self.ask = None;
        self.current_activity = None;
        self.cancel_pending = false;
        for node in &mut self.nodes {
            if let Node::TaskRun { status, .. } = node
                && status.is_running()
            {
                *status = NodeStatus::Done;
            }
        }
    }

    pub fn ask(&self) -> Option<&Ask> {
        self.ask.as_ref()
    }

    pub fn clear_ask(&mut self) {
        self.ask = None;
    }

    pub fn cancel_pending(&self) -> bool {
        self.cancel_pending
    }

    pub fn mark_cancel_sent(&mut self) {
        self.cancel_pending = true;
    }

    pub fn clear_cancel_pending(&mut self) {
        self.cancel_pending = false;
    }

    /// Resets the session state when a terminal process exits.
    pub fn clear(&mut self) {
        *self = Self {
            trusted: self.trusted,
            ..Self::default()
        };
    }

    /// Returns the bytes for the next Stop / cancel action: sends `Command::Cancel` first (`OSC 7770 ; cmd ; {"type":"cancel"} ST`),
    /// and if a cancel was already sent without a new event arriving, falls back to `SIGINT` (`\x03`).
    pub fn next_stop_bytes(&mut self) -> Vec<u8> {
        if !self.cancel_pending {
            self.cancel_pending = true;
            Command::Cancel.encode()
        } else {
            self.cancel_pending = false;
            b"\x03".to_vec()
        }
    }

    pub fn current_task(&self) -> Option<&str> {
        self.current_task.as_deref()
    }

    pub fn current_activity(&self) -> Option<&str> {
        self.current_activity.as_deref()
    }

    pub fn last_status(&self) -> Option<NodeStatus> {
        self.last_status
    }

    /// Projects active/recorded nodes into [`Card`] descriptors. Returns an empty Vec without allocating when empty.
    pub fn cards(&self) -> Vec<Card> {
        project_nodes(&self.nodes)
    }

    /// Projects only the nodes visible inside the `[0, rows)` viewport at `(display_offset, history_size)` into
    /// lightweight header [`Card`]s without cloning 64 KiB node outputs or off-screen nodes.
    pub fn visible_cards(&self, display_offset: i32, rows: i32, history_size: usize) -> Vec<(usize, i32, Card)> {
        if self.nodes.is_empty() || rows <= 0 {
            return Vec::new();
        }
        let history = history_size as i32;
        let mut out = Vec::new();
        for (at, node) in self.nodes.iter().enumerate() {
            let row = node.line() - history + display_offset;
            if row >= 0 && row < rows {
                out.push((at, row, node.header_card()));
            }
        }
        out
    }

    /// Toggles the collapsed state of node `id`.
    pub fn toggle_collapsed(&mut self, id: &str) -> Option<bool> {
        self.nodes.iter_mut().find(|n| n.id() == id).map(Node::toggle_collapsed)
    }

    /// Finds a node by id.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id() == id)
    }

    fn alloc_id(&mut self, given: String, prefix: &str) -> String {
        if !given.is_empty() {
            return truncate_utf8(given, 256);
        }
        self.next_seq = self.next_seq.wrapping_add(1);
        format!("{prefix}-{}", self.next_seq)
    }

    fn push_node(&mut self, node: Node) {
        if self.nodes.len() >= MAX_SESSION_NODES {
            let idx = self.nodes.iter().position(|n| !n.is_running()).unwrap_or(0);
            self.nodes.remove(idx);
        }
        self.nodes.push(node);
    }

    /// Applies an [`Event`] at line `0`.
    pub fn apply(&mut self, event: Event) {
        self.apply_at(event, 0);
    }

    /// Applies an [`Event`] anchored to terminal grid `line`.
    pub fn apply_at(&mut self, event: Event, line: i32) {
        if matches!(event, Event::Ask { .. }) && !self.trusted && !self.has_running_task() {
            return;
        }
        self.active = true;
        match event {
            Event::TaskStart { id, title } => {
                self.cancel_pending = false;
                let id = self.alloc_id(id, "task");
                let title = truncate_utf8(title, MAX_NODE_TEXT);
                if !title.is_empty() {
                    self.current_task = Some(title.clone());
                }
                self.last_status = Some(NodeStatus::Running);
                if let Some(Node::TaskRun { title: t, status, line: l, .. }) =
                    self.nodes.iter_mut().find(|n| matches!(n, Node::TaskRun { id: existing, .. } if existing == &id))
                {
                    if !title.is_empty() {
                        *t = title;
                    }
                    *status = NodeStatus::Running;
                    *l = line;
                } else {
                    self.push_node(Node::TaskRun {
                        id,
                        title,
                        status: NodeStatus::Running,
                        line,
                        end_line: None,
                        elapsed_ms: None,
                        collapsed: false,
                    });
                }
            }
            Event::TaskDone { id, status, elapsed_ms, .. } => {
                self.cancel_pending = false;
                self.ask = None;
                self.current_activity = None;
                self.last_status = Some(status);
                let target = self.nodes.iter_mut().rev().find(|n| match n {
                    Node::TaskRun { id: existing, status: s, .. } => {
                        if id.is_empty() {
                            s.is_running()
                        } else {
                            existing == &id
                        }
                    }
                    _ => false,
                });
                if let Some(Node::TaskRun { status: s, end_line, elapsed_ms: el, .. }) = target {
                    *s = status;
                    *end_line = Some(line);
                    if elapsed_ms.is_some() {
                        *el = elapsed_ms;
                    }
                }
            }
            Event::SubtaskStart { id, agent, title, status, tool_count } => {
                let id = self.alloc_id(id, "subtask");
                let agent = truncate_utf8(agent, 256);
                let title = truncate_utf8(title, MAX_NODE_TEXT);
                self.current_activity = Some(if title.is_empty() { agent.clone() } else { format!("{agent}: {title}") });
                if let Some(Node::Subtask { agent: a, title: t, status: s, tool_count: tc, .. }) =
                    self.nodes.iter_mut().find(|n| matches!(n, Node::Subtask { id: existing, .. } if existing == &id))
                {
                    if !agent.is_empty() {
                        *a = agent;
                    }
                    if !title.is_empty() {
                        *t = title;
                    }
                    *s = status;
                    if tool_count > 0 {
                        *tc = tool_count;
                    }
                } else {
                    self.push_node(Node::Subtask {
                        id,
                        agent,
                        title,
                        status,
                        tool_count,
                        line,
                        end_line: None,
                        collapsed: false,
                    });
                }
            }
            Event::SubtaskEnd { id, status, tool_count } => {
                let target = self.nodes.iter_mut().rev().find(|n| match n {
                    Node::Subtask { id: existing, status: s, .. } => {
                        if id.is_empty() {
                            s.is_running()
                        } else {
                            existing == &id
                        }
                    }
                    _ => false,
                });
                if let Some(Node::Subtask { status: s, tool_count: tc, end_line, .. }) = target {
                    *s = status;
                    if let Some(count) = tool_count {
                        *tc = count;
                    }
                    *end_line = Some(line);
                }
            }
            Event::ToolStart { id, name, parent_id, output } => {
                let id = self.alloc_id(id, "tool");
                let name = truncate_utf8(name, 512);
                let output = truncate_utf8(output, MAX_NODE_TEXT);
                self.current_activity = Some(name.clone());
                if let Some(parent) = parent_id.as_deref()
                    && let Some(Node::Subtask { tool_count, .. }) =
                        self.nodes.iter_mut().find(|n| matches!(n, Node::Subtask { id: existing, .. } if existing == parent))
                {
                    *tool_count = tool_count.saturating_add(1);
                }
                if let Some(Node::ToolRun { name: n, status, output: out, .. }) =
                    self.nodes.iter_mut().find(|n| matches!(n, Node::ToolRun { id: existing, .. } if existing == &id))
                {
                    if !name.is_empty() {
                        *n = name;
                    }
                    *status = NodeStatus::Running;
                    if !output.is_empty() {
                        *out = output;
                    }
                } else {
                    self.push_node(Node::ToolRun {
                        id,
                        name,
                        status: NodeStatus::Running,
                        elapsed_ms: None,
                        output,
                        line,
                        end_line: None,
                        collapsed: false,
                    });
                }
            }
            Event::ToolEnd { id, name, status, elapsed_ms, output } => {
                let name = name.map(|n| truncate_utf8(n, 512));
                let output = output.map(|o| truncate_utf8(o, MAX_NODE_TEXT));
                let target = self.nodes.iter_mut().rev().find(|n| match n {
                    Node::ToolRun { id: existing, status: s, .. } => {
                        if id.is_empty() {
                            s.is_running()
                        } else {
                            existing == &id
                        }
                    }
                    _ => false,
                });
                if let Some(Node::ToolRun { name: n, status: s, elapsed_ms: el, output: out, end_line, .. }) = target {
                    if let Some(name) = name.filter(|s| !s.is_empty()) {
                        *n = name;
                    }
                    *s = status;
                    if elapsed_ms.is_some() {
                        *el = elapsed_ms;
                    }
                    if let Some(output) = output {
                        *out = output;
                    }
                    *end_line = Some(line);
                } else {
                    let id = self.alloc_id(id, "tool");
                    self.push_node(Node::ToolRun {
                        id,
                        name: name.unwrap_or_else(|| "tool".to_string()),
                        status,
                        elapsed_ms,
                        output: output.unwrap_or_default(),
                        line,
                        end_line: Some(line),
                        collapsed: false,
                    });
                }
            }
            Event::Thinking { id, text, status, elapsed_ms } => {
                let id = self.alloc_id(id, "thinking");
                let text = truncate_utf8(text, MAX_NODE_TEXT);
                if let Some(Node::Thinking { text: t, status: s, elapsed_ms: el, end_line, .. }) =
                    self.nodes.iter_mut().find(|n| matches!(n, Node::Thinking { id: existing, .. } if existing == &id))
                {
                    if !text.is_empty() {
                        *t = text;
                    }
                    *s = status;
                    if elapsed_ms.is_some() {
                        *el = elapsed_ms;
                    }
                    if !status.is_running() {
                        *end_line = Some(line);
                    }
                } else {
                    self.push_node(Node::Thinking {
                        id,
                        text,
                        status,
                        elapsed_ms,
                        line,
                        end_line: (!status.is_running()).then_some(line),
                        collapsed: false,
                    });
                }
            }
            Event::Plan { id, mut phases, done, total } => {
                let id = self.alloc_id(id, "plan");
                if phases.len() > 128 {
                    phases.truncate(128);
                }
                let (calc_done, calc_total) = phase_counts(&phases);
                let done = done.unwrap_or(calc_done);
                let total = total.unwrap_or(calc_total);
                if let Some(Node::Plan { phases: p, done: d, total: t, end_line, .. }) =
                    self.nodes.iter_mut().find(|n| matches!(n, Node::Plan { id: existing, .. } if existing == &id))
                {
                    *p = phases;
                    *d = done;
                    *t = total;
                    if total > 0 && done >= total {
                        *end_line = Some(line);
                    }
                } else {
                    self.push_node(Node::Plan {
                        id,
                        phases,
                        done,
                        total,
                        line,
                        end_line: (total > 0 && done >= total).then_some(line),
                        collapsed: false,
                    });
                }
            }
            Event::Compact { id, summary } => {
                let id = self.alloc_id(id, "compact");
                let summary = truncate_utf8(summary, MAX_NODE_TEXT);
                self.push_node(Node::Compact {
                    id,
                    summary,
                    line,
                    end_line: Some(line),
                    collapsed: false,
                });
            }
            ref ask_event @ Event::Ask { .. } => {
                self.ask = ask_event.to_ask();
            }
            Event::AskClear { id } => {
                if id.is_none() || self.ask.as_ref().and_then(|a| a.id.as_deref()) == id.as_deref() {
                    self.ask = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod cut_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Kind as MenuKind, Press};
    #[cfg(feature = "gui")]
    use crate::rail;

    #[test]
    fn parse_osc_accepts_framed_and_unframed_events_and_ignores_commands() {
        let framed = "\x1b]7770;{\"type\":\"task_start\",\"id\":\"t1\",\"title\":\"Fix rail asks\"}\x1b\\";
        assert_eq!(
            parse_osc(framed),
            Some(Event::TaskStart { id: "t1".into(), title: "Fix rail asks".into() })
        );

        let verb_prefixed = "7770;ask;{\"id\":\"a1\",\"kind\":\"confirm\",\"title\":\"Deploy now?\"}";
        let parsed = parse_osc(verb_prefixed).expect("ask event");
        assert!(matches!(parsed, Event::Ask { ref id, kind: AskKind::Confirm, ref title, .. } if id == "a1" && title == "Deploy now?"));

        // Outgoing commands on OSC 7770 are never parsed as incoming events.
        assert_eq!(parse_osc(&Command::Cancel.to_osc()), None);
        assert_eq!(
            parse_osc(&Command::Answer { id: "a1".into(), value: "yes".into() }.to_osc()),
            None
        );
    }

    #[test]
    fn select_confirm_and_input_asks_produce_rail_menus_and_answer_commands() {
        // 1. Select ask (1..9 choices)
        let select_ev = parse_osc(
            r#"7770;{"type":"ask","id":"q-select","kind":"select","title":"Pick target","options":["staging","production",{"label":"Canary","value":"canary","description":"10% traffic"}]}"#,
        )
        .expect("select event");
        let select_ask = select_ev.to_ask().expect("select ask");
        let select_menu = select_ask.menu().expect("select menu");
        assert_eq!(select_menu.kind, MenuKind::List);
        assert_eq!(select_menu.question.as_deref(), Some("Pick target"));
        assert_eq!(select_menu.options, vec!["staging", "production", "Canary"]);
        #[cfg(feature = "gui")]
        {
            assert_eq!(rail::choice_of(&select_menu, "1"), Some(0));
            assert_eq!(rail::choice_of(&select_menu, "2"), Some(1));
            assert_eq!(rail::choice_of(&select_menu, "3"), Some(2));
        }
        assert_eq!(
            select_ask.answer(0),
            vec![Press::Text(Command::Answer { id: "q-select".into(), value: "staging".into() }.to_osc())]
        );
        assert_eq!(
            select_ask.answer(2),
            vec![Press::Text(Command::Answer { id: "q-select".into(), value: "canary".into() }.to_osc())]
        );

        // 2. Confirm ask (y/n and 1/2)
        let confirm_ev = parse_osc(
            r#"7770;{"type":"ask","id":"q-confirm","kind":"confirm","title":"Run migration?"}"#,
        )
        .expect("confirm event");
        let confirm_ask = confirm_ev.to_ask().expect("confirm ask");
        let confirm_menu = confirm_ask.menu().expect("confirm menu");
        assert_eq!(confirm_menu.kind, MenuKind::YesNo);
        #[cfg(feature = "gui")]
        {
            assert_eq!(rail::choice_of(&confirm_menu, "y"), Some(0));
            assert_eq!(rail::choice_of(&confirm_menu, "n"), Some(1));
            assert_eq!(rail::choice_of(&confirm_menu, "1"), Some(0));
            assert_eq!(rail::choice_of(&confirm_menu, "2"), Some(1));
        }
        assert_eq!(
            confirm_ask.answer(0),
            vec![Press::Text(Command::Answer { id: "q-confirm".into(), value: "yes".into() }.to_osc())]
        );
        assert_eq!(
            confirm_ask.answer(1),
            vec![Press::Text(Command::Answer { id: "q-confirm".into(), value: "no".into() }.to_osc())]
        );

        // 3. Input ask (free-text reply)
        let input_ev = parse_osc(
            r#"7770;{"type":"ask","id":"q-input","kind":"input","title":"Commit message","placeholder":"feat: ..."}"#,
        )
        .expect("input event");
        let input_ask = input_ev.to_ask().expect("input ask");
        assert!(input_ask.is_free_text());
        let input_menu = input_ask.menu().expect("input menu");
        assert_eq!(input_menu.kind, MenuKind::Text);
        assert_eq!(
            input_ask.reply_press("ship it"),
            vec![Press::Text(Command::Answer { id: "q-input".into(), value: "ship it".into() }.to_osc())]
        );
    }

    #[test]
    fn cancel_command_encodes_osc_7770_cancel_frame() {
        assert_eq!(
            Command::Cancel.to_osc(),
            "\x1b]7770;cmd;{\"type\":\"cancel\"}\x1b\\"
        );
    }

    #[test]
    fn session_tracks_nodes_anchored_to_lines_and_projects_cards() {
        let mut session = Session::new();
        assert!(session.is_empty());
        assert!(session.cards().is_empty());

        session.apply_at(
            Event::TaskStart { id: "task-1".into(), title: "Audit TSP".into() },
            2,
        );
        session.apply_at(
            Event::ToolStart {
                id: "tool-1".into(),
                name: "bash".into(),
                parent_id: None,
                output: "cargo test\n".into(),
            },
            5,
        );
        session.apply_at(
            Event::ToolEnd {
                id: "tool-1".into(),
                name: None,
                status: NodeStatus::Done,
                elapsed_ms: Some(1200),
                output: Some("test result: ok".into()),
            },
            8,
        );
        session.apply_at(
            Event::SubtaskStart {
                id: "sub-1".into(),
                agent: "explorer".into(),
                title: "Scan workspace".into(),
                status: NodeStatus::Running,
                tool_count: 3,
            },
            10,
        );
        let plan_ev = parse_osc(
            r#"7770;{"type":"plan","id":"plan-1","phases":[{"name":"Wire OSC","done":true},{"name":"Cards","done":true},{"name":"Tests","done":false},{"name":"Gate","done":false},{"name":"Report","done":false}]}"#,
        )
        .expect("plan event");
        session.apply_at(plan_ev, 14);
        session.apply_at(
            Event::Thinking {
                id: "think-1".into(),
                text: "Checking edge cases".into(),
                status: NodeStatus::Done,
                elapsed_ms: Some(450),
            },
            16,
        );
        session.apply_at(
            Event::Compact {
                id: "comp-1".into(),
                summary: "Summarized 12 turns".into(),
            },
            18,
        );

        let cards = session.cards();
        assert_eq!(cards.len(), 6);
        assert_eq!(cards[0].kind, "task");
        assert_eq!(cards[0].line, 2);

        assert_eq!(cards[1].kind, "tool");
        assert_eq!(cards[1].title, "bash");
        assert_eq!(cards[1].badge, "done");
        assert_eq!(cards[1].elapsed.as_deref(), Some("1.2s"));
        assert!(cards[1].can_copy);
        assert_eq!(cards[1].output.as_deref(), Some("test result: ok"));

        assert_eq!(cards[2].kind, "subtask");
        assert_eq!(cards[2].title, "explorer");
        assert_eq!(cards[2].detail.as_deref(), Some("Scan workspace \u{b7} 3 tools"));

        assert_eq!(cards[3].kind, "plan");
        assert_eq!(cards[3].badge, "2/5");

        assert_eq!(cards[4].kind, "thinking");
        assert_eq!(cards[5].kind, "compact");

        assert_eq!(session.toggle_collapsed("tool-1"), Some(true));
        assert!(session.node("tool-1").unwrap().collapsed());
    }
}

#[cfg(feature = "gui")]
mod gui {
    use super::{Card, NodeStatus};
    use crate::probe;
    use crate::view::{TerminalView, TerminalViewEvent};
    use alacritty_terminal::grid::Dimensions;
    use gpui_kit::{
        AnyElement, ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
        ParentElement, SharedString, Styled, div, prelude::FluentBuilder, px,
    };

    impl TerminalView {
        /// Toggles whether native TSP node cards are shown in this terminal view.
        pub fn toggle_tsp_cards(&mut self, cx: &mut Context<Self>) -> bool {
            let next = self.terminal.update(cx, |terminal, cx| {
                terminal.tsp_cards = !terminal.tsp_cards;
                cx.notify();
                terminal.tsp_cards
            });
            cx.notify();
            next
        }

        /// Toggles the collapsed state of a TSP node card by `id`.
        pub fn toggle_tsp_node(&mut self, id: &str, cx: &mut Context<Self>) {
            self.terminal.update(cx, |terminal, cx| {
                terminal.tsp_mut().toggle_collapsed(id);
                cx.notify();
            });
            cx.notify();
        }

        /// Copies the output of a TSP node (`ToolRun`, `Thinking`, `Compact`) to the clipboard.
        pub fn copy_tsp_node_output(&mut self, id: &str, cx: &mut Context<Self>) {
            let text = self.terminal.read(cx).tsp_node_output(id);
            if let Some(text) = text {
                let chars = text.chars().count();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                cx.emit(TerminalViewEvent::Copied(chars));
                cx.notify();
            }
        }

        /// Projects active `tsp::Node` items (`TaskRun`, `Subtask`, `ToolRun`, `Thinking`, `Plan`, `Compact`) anchored to
        /// their terminal rows into collapsible native header strips/cards on the terminal gutter/overlay.
        /// Zero-cost when `terminal.tsp()` has no nodes or `terminal.tsp_cards` is disabled.
        pub fn tsp_cards_view(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
            let (enabled, empty) = {
                let terminal = self.terminal.read(cx);
                (terminal.tsp_cards, terminal.tsp().is_empty())
            };
            if !enabled || empty {
                if self.had_tsp_cards {
                    probe::forget_named("tsp-card-");
                    probe::forget_named("tsp-gutter-");
                    self.had_tsp_cards = false;
                }
                return Vec::new();
            }
            let cell_h = f32::from(self.geometry.cell.height);
            if cell_h < 1.0 {
                return Vec::new();
            }
            probe::forget_named("tsp-card-");
            probe::forget_named("tsp-gutter-");
            self.had_tsp_cards = true;

            let visible = {
                let terminal = self.terminal.read(cx);
                let (offset, rows, history) = {
                    let term = terminal.term.lock();
                    (
                        term.grid().display_offset() as i32,
                        term.screen_lines() as i32,
                        term.grid().history_size(),
                    )
                };
                terminal.tsp().visible_cards(offset, rows, history)
            };

            let theme = self.theme;
            let mut laid = Vec::new();

            for (at, row, card) in visible {
                let top = row as f32 * cell_h;
                let status_color = match card.status {
                    NodeStatus::Running => theme.accent,
                    NodeStatus::Done => theme.text_dim,
                    NodeStatus::Error => theme.danger,
                    NodeStatus::Canceled => theme.warn,
                };

                // Gutter tick anchored to the node's terminal row (styled like OSC 133 command blocks).
                let gutter_id = card.id.clone();
                let mark = div()
                    .w(px(4.0))
                    .h(px((cell_h - 4.0).max(2.0)))
                    .rounded_full()
                    .bg(status_color);
                let gutter = div()
                    .id(("tsp-gutter", at))
                    .absolute()
                    .left(px(-8.0))
                    .top(px(top))
                    .w(px(8.0))
                    .h(px(cell_h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.toggle_tsp_node(&gutter_id, cx);
                        }),
                    )
                    .child(mark);
                laid.push(probe::named(gutter, move || format!("tsp-gutter-{at}")).into_any_element());

                // Header strip/card anchored to the node's terminal row.
                laid.push(self.render_tsp_card(at, card, top, cell_h, status_color, cx));
            }

            laid
        }

        fn render_tsp_card(
            &self,
            at: usize,
            card: Card,
            top: f32,
            cell_h: f32,
            status_color: gpui_kit::Hsla,
            cx: &mut Context<Self>,
        ) -> AnyElement {
            let theme = self.theme;
            let h = (cell_h - 3.0).max(15.0);
            let pill = |text: String, color: gpui_kit::Hsla, bold: bool| {
                div()
                    .h(px(h))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .rounded(px(6.0))
                    .bg(theme.overlay)
                    .border_1()
                    .border_color(crate::design::edge(&theme, crate::design::Tone::Floating))
                    .text_size(px(11.0))
                    .text_color(color)
                    .when(bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(SharedString::from(text))
            };

            let kind_prefix = match card.kind {
                "tool" => "tool",
                "subtask" => "agent",
                "plan" => "plan",
                "thinking" => "think",
                "compact" => "compact",
                _ => "task",
            };

            let head_label = if card.kind == "plan" || card.kind == "thinking" || card.kind == "compact" {
                card.title.clone()
            } else {
                format!("{kind_prefix}: {}", card.title)
            };

            let copy_id = card.id.clone();
            let collapse_id = card.id.clone();
            let collapse_word = if card.collapsed { "Expand" } else { "Collapse" };
            let show_stop = card.kind == "task" && card.status.is_running();

            let strip = div()
                .id(("tsp-card", at))
                .absolute()
                .right(px(8.0))
                .top(px(top + 1.5))
                .flex()
                .items_center()
                .gap(px(4.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(pill(head_label, theme.text, true))
                .child(pill(card.badge.clone(), status_color, false))
                .when_some(card.elapsed.clone(), |row, elapsed| {
                    row.child(pill(elapsed, theme.text_dim, false))
                })
                .when(!card.collapsed, |row| {
                    row.when_some(card.detail.clone(), |row, detail| {
                        row.child(pill(detail, theme.text_dim, false))
                    })
                })
                .when(card.can_copy, |row| {
                    let btn = pill("Copy output".to_string(), theme.text_dim, false)
                        .id(("tsp-card-copy", at))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.copy_tsp_node_output(&copy_id, cx);
                            }),
                        );
                    row.child(probe::named(btn, move || format!("tsp-card-copy-{at}")))
                })
                .when(show_stop, |row| {
                    let btn = pill("Stop".to_string(), theme.danger, false)
                        .id(("tsp-card-stop", at))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.pill_hover))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.terminal.update(cx, |terminal, cx| {
                                    terminal.stop(cx);
                                });
                            }),
                        );
                    row.child(probe::named(btn, move || format!("tsp-card-stop-{at}")))
                })
                .child({
                    let btn = pill(collapse_word.to_string(), theme.text_dim, false)
                        .id(("tsp-card-collapse", at))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.toggle_tsp_node(&collapse_id, cx);
                            }),
                        );
                    probe::named(btn, move || format!("tsp-card-collapse-{at}"))
                });

            probe::named(strip, move || format!("tsp-card-{at}")).into_any_element()
        }
    }
}

#[cfg(test)]
mod blocks_tests {
    use super::*;

    #[test]
    fn tsp_node_cards_project_tool_subtask_plan_and_stay_zero_cost_when_empty() {
        let mut session = Session::new();
        assert!(session.is_empty());
        assert!(project_nodes(session.nodes()).is_empty());

        // ToolRun card: tool name, status badge, elapsed time, Copy Output / Collapse state
        session.apply_at(
            Event::ToolStart {
                id: "t-bash".into(),
                name: "rg".into(),
                parent_id: None,
                output: "src/tsp.rs:10:pub use crate::tsp_cards::*;\n".into(),
            },
            3,
        );
        let running_card = session.node("t-bash").unwrap().card();
        assert_eq!(running_card.kind, "tool");
        assert_eq!(running_card.title, "rg");
        assert_eq!(running_card.badge, "running");
        assert!(running_card.can_copy);
        assert!(!running_card.collapsed);

        session.apply_at(
            Event::ToolEnd {
                id: "t-bash".into(),
                name: None,
                status: NodeStatus::Done,
                elapsed_ms: Some(850),
                output: Some("1 match".into()),
            },
            4,
        );
        let done_card = session.node("t-bash").unwrap().card();
        assert_eq!(done_card.badge, "done");
        assert_eq!(done_card.elapsed.as_deref(), Some("850ms"));
        assert_eq!(done_card.output.as_deref(), Some("1 match"));

        // Subtask card: child agent name, status, and tool count
        session.apply_at(
            Event::SubtaskStart {
                id: "sub-audit".into(),
                agent: "reviewer".into(),
                title: "Check rail".into(),
                status: NodeStatus::Running,
                tool_count: 4,
            },
            6,
        );
        let sub_card = session.node("sub-audit").unwrap().card();
        assert_eq!(sub_card.kind, "subtask");
        assert_eq!(sub_card.title, "reviewer");
        assert_eq!(sub_card.badge, "running");
        assert_eq!(sub_card.detail.as_deref(), Some("Check rail \u{b7} 4 tools"));

        // Plan card: shows phase progress (2/5) badge
        let plan = parse_osc(
            r#"7770;{"type":"plan","id":"p-main","done":2,"total":5,"phases":["Parse","Queue","Rail","Cards","Tests"]}"#,
        )
        .expect("plan");
        session.apply_at(plan, 9);
        let plan_card = session.node("p-main").unwrap().card();
        assert_eq!(plan_card.kind, "plan");
        assert_eq!(plan_card.badge, "2/5");

        // Collapse toggle works per node id
        assert_eq!(session.toggle_collapsed("t-bash"), Some(true));
        assert!(session.node("t-bash").unwrap().card().collapsed);
        assert_eq!(session.toggle_collapsed("t-bash"), Some(false));
        assert!(!session.node("t-bash").unwrap().card().collapsed);
    }

    #[test]
    fn stop_bytes_sends_cancel_osc_7770_before_falling_back_to_sigint() {
        let mut session = Session::new();
        session.apply_at(Event::TaskStart { id: "task-1".into(), title: "Build".into() }, 0);
        assert_eq!(session.next_stop_bytes(), Command::Cancel.encode());
        // Streaming thinking/tool events while cancel is pending must not reset `cancel_pending`,
        // so the second Stop still escalates to SIGINT (`\x03`).
        session.apply_at(
            Event::Thinking {
                id: "th-1".into(),
                text: "still streaming".into(),
                status: NodeStatus::Running,
                elapsed_ms: None,
            },
            1,
        );
        session.apply_at(
            Event::ToolStart {
                id: "tl-1".into(),
                name: "bash".into(),
                parent_id: None,
                output: String::new(),
            },
            2,
        );
        assert!(session.cancel_pending());
        assert_eq!(session.next_stop_bytes(), b"\x03".to_vec());

        // Starting a new task resets `cancel_pending`.
        let _ = session.next_stop_bytes();
        assert!(session.cancel_pending());
        session.apply_at(Event::TaskStart { id: "task-2".into(), title: "Next".into() }, 3);
        assert!(!session.cancel_pending());
    }

    #[test]
    fn untrusted_session_rejects_bare_ask_and_visible_cards_tracks_scroll_without_cloning_outputs() {
        let mut session = Session::new();
        let ask_ev = parse_osc(
            r#"7770;{"type":"ask","id":"spoof-1","kind":"confirm","title":"Spoofed confirm?"}"#,
        )
        .expect("ask event");
        // Untrusted session without a running task ignores bare `ask` events.
        session.apply_at(ask_ev.clone(), 0);
        assert!(session.ask().is_none());
        assert!(!session.is_active());

        // Once a task is running, `ask` is accepted, and `finish_shell_command` clears it.
        session.apply_at(Event::TaskStart { id: "t-live".into(), title: "Agent turn".into() }, 2);
        session.apply_at(ask_ev, 3);
        assert!(session.ask().is_some());
        session.finish_shell_command();
        assert!(session.ask().is_none());
        assert!(!session.has_running_task());

        // `visible_cards` maps scrollback-adjusted lines into `[0, rows)` and omits full output clones.
        session.apply_at(
            Event::ToolStart {
                id: "tool-scroll".into(),
                name: "rg".into(),
                parent_id: None,
                output: "x".repeat(4096),
            },
            15,
        );
        // At history_size = 10, display_offset = 0, screen rows = 10:
        // node at line 2 -> row = 2 - 10 + 0 = -8 (scrolled off top, excluded)
        // node at line 15 -> row = 15 - 10 + 0 = 5 (visible at row 5)
        let visible = session.visible_cards(0, 10, 10);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].1, 5);
        assert_eq!(visible[0].2.id, "tool-scroll");
        assert!(visible[0].2.output.is_none(), "header card must not clone 64 KiB output");
        assert_eq!(visible[0].2.detail.as_deref().map(|s| s.chars().count()), Some(49));

        // Scrolling back by 10 lines (`display_offset = 10`) brings line 2 into view at row 2.
        let scrolled_back = session.visible_cards(10, 10, 10);
        assert_eq!(scrolled_back.len(), 1);
        assert_eq!(scrolled_back[0].1, 2);
        assert_eq!(scrolled_back[0].2.id, "t-live");
    }

    #[test]
    fn to_ask_scrubs_control_chars_and_caps_options_and_plan_phases() {
        let opts: Vec<AskChoice> = (0..40)
            .map(|i| AskChoice::Detailed {
                label: format!("opt-{i}\x1b[2J"),
                value: Some(format!("val-{i}\r\n")),
                description: Some("desc\x07".into()),
            })
            .collect();
        let ev = Event::Ask {
            id: "id\x1b\n1".into(),
            kind: AskKind::Select,
            title: "Run\x07\ncmd?".into(),
            body: Some("body\x00text".into()),
            options: opts,
            placeholder: Some("type\rhere".into()),
            other: false,
            multi: false,
        };
        let ask = ev.to_ask().unwrap();
        assert_eq!(ask.id.as_deref(), Some("id1"));
        assert_eq!(ask.question, "Runcmd?");
        assert_eq!(ask.preview.as_deref(), Some("bodytext"));
        assert_eq!(ask.placeholder.as_deref(), Some("typehere"));
        assert_eq!(ask.options.len(), 32);
        assert_eq!(ask.options[0].label, "opt-0[2J");
        assert_eq!(ask.options[0].value.as_deref(), Some("val-0"));
        assert_eq!(ask.options[0].detail.as_deref(), Some("desc"));
    }
}
