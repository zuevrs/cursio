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
            label: self.label().to_string(),
            detail: self.description().map(str::to_string),
            mark: None,
            checked: false,
            other: false,
            value: Some(self.value().to_string()),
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
    let mut out = Vec::with_capacity(items.len());
    for item in items {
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
            let mut tasks = Vec::with_capacity(arr.len());
            for t in arr {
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
        let ask_id = if id.is_empty() { "ask".to_string() } else { id.clone() };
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
                    options.iter().map(AskChoice::to_ask_option).collect()
                };
                let acts = vec![
                    AskAction { label: "Yes".to_string(), act: "submit".to_string(), keys: Some("y".to_string()) },
                    AskAction { label: "No".to_string(), act: "cancel".to_string(), keys: Some("n".to_string()) },
                ];
                (opts, acts)
            }
            AskKind::Select | AskKind::Input => {
                let opts = options.iter().map(AskChoice::to_ask_option).collect();
                (opts, Vec::new())
            }
        };
        let cursor = (!ask_options.is_empty() && *kind != AskKind::Input).then_some(0);
        Some(Ask {
            id: Some(ask_id),
            kind: Some(*kind),
            placeholder: placeholder.clone(),
            other: *other || *kind == AskKind::Input,
            tabs: Vec::new(),
            question: title.clone(),
            multi: *multi,
            options: ask_options,
            cursor,
            review: Vec::new(),
            warning: None,
            preview: body.clone(),
            actions,
            countdown: None,
        })
    }
}

/// Parses an `OSC 7770` payload (with or without outer `\x1b]7770;...\x1b\\` framing) into an [`Event`].
pub fn parse_osc(raw: &str) -> Option<Event> {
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

/// Formats a duration in milliseconds as a compact badge (`240ms`, `1.2s`, `2m 05s`).
pub fn format_elapsed(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1_000.0)
    } else {
        let secs = ms / 1_000;
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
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
            Self::ToolRun { id, name, status, elapsed_ms, output, line, end_line, collapsed } => Card {
                id: id.clone(),
                kind: "tool",
                title: if name.is_empty() { "tool".to_string() } else { name.clone() },
                status: *status,
                badge: status.badge().to_string(),
                elapsed: elapsed_ms.map(format_elapsed),
                detail: None,
                output: (!output.is_empty()).then(|| output.clone()),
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
                detail: (!text.is_empty()).then(|| text.lines().next().unwrap_or_default().to_string()),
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
                detail: (!summary.is_empty()).then(|| summary.clone()),
                output: (!summary.is_empty()).then(|| summary.clone()),
                can_copy: !summary.is_empty(),
                collapsed: *collapsed,
                line: *line,
                end_line: *end_line,
            },
        }
    }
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
    cancel_pending: bool,
    current_task: Option<String>,
    current_activity: Option<String>,
    last_status: Option<NodeStatus>,
    next_seq: usize,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// Recorded TSP nodes in terminal order.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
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
        *self = Self::default();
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
            return given;
        }
        self.next_seq += 1;
        format!("{prefix}-{}", self.next_seq)
    }

    /// Applies an [`Event`] at line `0`.
    pub fn apply(&mut self, event: Event) {
        self.apply_at(event, 0);
    }

    /// Applies an [`Event`] anchored to terminal grid `line`.
    pub fn apply_at(&mut self, event: Event, line: i32) {
        self.active = true;
        self.cancel_pending = false;
        match event {
            Event::TaskStart { id, title } => {
                let id = self.alloc_id(id, "task");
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
                    self.nodes.push(Node::TaskRun {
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
                    self.nodes.push(Node::Subtask {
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
                self.current_activity = Some(name.clone());
                if let Some(parent) = parent_id.as_deref()
                    && let Some(Node::Subtask { tool_count, .. }) =
                        self.nodes.iter_mut().find(|n| matches!(n, Node::Subtask { id: existing, .. } if existing == parent))
                {
                    *tool_count += 1;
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
                    self.nodes.push(Node::ToolRun {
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
                    self.nodes.push(Node::ToolRun {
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
                    self.nodes.push(Node::Thinking {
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
            Event::Plan { id, phases, done, total } => {
                let id = self.alloc_id(id, "plan");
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
                    self.nodes.push(Node::Plan {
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
                self.nodes.push(Node::Compact {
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
mod tests {
    use super::*;
    use crate::menu::{Kind as MenuKind, Press};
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
        assert_eq!(rail::choice_of(&select_menu, "1"), Some(0));
        assert_eq!(rail::choice_of(&select_menu, "2"), Some(1));
        assert_eq!(rail::choice_of(&select_menu, "3"), Some(2));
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
        assert_eq!(rail::choice_of(&confirm_menu, "y"), Some(0));
        assert_eq!(rail::choice_of(&confirm_menu, "n"), Some(1));
        assert_eq!(rail::choice_of(&confirm_menu, "1"), Some(0));
        assert_eq!(rail::choice_of(&confirm_menu, "2"), Some(1));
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
