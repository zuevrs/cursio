//! How an agent in a pane says how it is: working, waiting for the user, done,
//! failed. Guessing from the silence of its output is what Cursio does when it
//! is not told; this is the telling.
//!
//! Every pane's shell has `CURSIO_PANE` (which pane it is), `CURSIO_SOCK` (the
//! session server) and `CURSIO_BIN` (this program) in its environment, and so
//! has everything started in it, hooks included. `cursio status` says a word
//! about the pane it runs in. `cursio hook claude` and `cursio hook codex` are
//! what those two agents are set to run (`cursio hooks` prints how): they read
//! the agent's own report of what happened and turn it into the same word.

use crate::activity::{Act, Note, Verb};
use crate::config;
use crate::plugins;
use crate::server;
use crate::wire::{AgentState, Request, SubagentNote, tidy_message};
use serde_json::Value;
use std::io::Read as _;
use std::path::PathBuf;

/// What an agent's report has to say about it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Told {
    pub state: Option<AgentState>,
    pub message: Option<String>,
    /// What it was asked, when this is the start of a turn.
    pub task: Option<String>,
    /// A step it took.
    pub activity: Option<String>,
    /// What it is called, when the program in the pane is not it but what
    /// talks to it.
    pub agent: Option<String>,
    /// What it says of a helper it started: begun, at a step, or done.
    pub subagent: Option<SubagentNote>,
    /// The session it is in, as the agent knows it by: what it can be told to go back to (`claude --resume`).
    /// Said with what the agent itself did, and not with what a helper of it did.
    pub session: Option<String>,
    /// What it did or asks, typed (`note_of`): a call that began or ended, a question, a request to be allowed. Made where a report
    /// is told, from the report, and not by the adapters that make the words of it.
    pub act: Option<Note>,
}

/// What an agent's report comes to. A short-lived value, passed on at once.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum Verdict {
    Say(Told),
    /// It is no longer anything in particular: a session began or ended.
    Clear,
    /// Not something to tell the pane about.
    Nothing,
}

impl Verdict {
    fn state(state: AgentState, message: Option<String>) -> Verdict {
        Verdict::Say(Told { state: Some(state), message, ..Told::default() })
    }
}

/// The last part of a path: what a person calls the file.
fn base(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// What a patch of Codex's does, by the files it names: `Wrote notes.md`,
/// `Edited lib.rs`, `Edited 3 files`.
fn patch_step(input: &Value) -> String {
    let mut files: Vec<(&str, &str)> = Vec::new();
    let patch = input
        .get("command")
        .and_then(|c| c.as_str().or_else(|| c.as_array().and_then(|w| w.get(1)).and_then(Value::as_str)))
        .or_else(|| input.get("patch").and_then(Value::as_str))
        .or_else(|| input.get("input").and_then(Value::as_str))
        .unwrap_or("");
    for line in patch.lines() {
        for (marker, verb) in
            [("*** Add File: ", "Wrote"), ("*** Update File: ", "Edited"), ("*** Delete File: ", "Deleted")]
        {
            if let Some(path) = line.strip_prefix(marker) {
                files.push((verb, path.trim()));
            }
        }
    }
    match files.as_slice() {
        [] => "Edited files".to_string(),
        [(verb, path)] => format!("{verb} {}", base(path)),
        several => format!("Edited {} files", several.len()),
    }
}

/// A tool's input, shortened to what a person would say it did: `Ran cargo
/// test`, `Read main.rs`.
fn step(tool: &str, input: &Value) -> Option<String> {
    let field = |name: &str| input.get(name).and_then(Value::as_str).filter(|text| !text.trim().is_empty());
    let first_line = |text: &str| text.lines().next().unwrap_or("").trim().to_string();
    let said = match tool {
        "apply_patch" => patch_step(input),
        "Bash" | "BashOutput" | "PowerShell" | "exec_command" | "shell" | "shell_command" => {
            match field("command").or_else(|| field("cmd")) {
                Some(command) => format!("Ran {}", first_line(command)),
                None => "Ran a command".to_string(),
            }
        }
        "write_stdin" => "Ran a command".to_string(),
        "Read" | "read_file" | "view_image" => format!("Read {}", base(field("file_path").or_else(|| field("path"))?)),
        "Edit" | "MultiEdit" | "NotebookEdit" => {
            format!("Edited {}", base(field("file_path").or_else(|| field("notebook_path")).or_else(|| field("path"))?))
        }
        "Write" => format!("Wrote {}", base(field("file_path").or_else(|| field("path"))?)),
        "Grep" | "Glob" | "grep_files" | "search_query" | "list_dir" => {
            match field("pattern").or_else(|| field("query")) {
                Some(pattern) => format!("Searched for {pattern}"),
                None => "Searched".to_string(),
            }
        }
        "WebFetch" => match field("url") {
            Some(url) => format!(
                "Fetched {}",
                url.split("://").last().unwrap_or(url).split('/').next().unwrap_or(url)
            ),
            None => "Fetched a page".to_string(),
        },
        "WebSearch" | "web_search" => "Searched the web".to_string(),
        // Said when the helper is done: it ran, as a subagent.
        "Task" | "Agent" | "spawn_agent" | "spawnAgent" => {
            match field("subagent_type")
                .or_else(|| field("subagentType"))
                .or_else(|| field("agent_type"))
                .or_else(|| field("role"))
            {
                Some(kind) => format!("Ran the {kind} subagent"),
                None => "Ran a subagent".to_string(),
            }
        }
        "TodoWrite" | "TaskCreate" | "TaskUpdate" | "TaskList" | "update_plan" | "ExitPlanMode" => {
            "Updated the plan".to_string()
        }
        other => format!("Used {}", other.trim_start_matches("mcp__").trim_start_matches("MCP:").replace("__", " ")),
    };
    shorten(&said)
}

/// What a tool that waits to be allowed means to do, in the words of the rail: `Wants to run cargo test`, `Wants to
/// edit main.rs`. Said as the dialog is about to be shown, with what the tool is given.
fn wants(tool: &str, input: &Value) -> Option<String> {
    let field = |name: &str| input.get(name).and_then(Value::as_str).filter(|text| !text.trim().is_empty());
    let first_line = |text: &str| text.lines().next().unwrap_or("").trim().to_string();
    let said = match tool {
        "Bash" | "PowerShell" | "exec_command" | "shell" | "shell_command" => {
            match field("command").or_else(|| field("cmd")) {
                Some(command) => format!("Wants to run {}", first_line(command)),
                None => "Wants to run a command".to_string(),
            }
        }
        "Read" | "read_file" | "view_image" => {
            format!("Wants to read {}", base(field("file_path").or_else(|| field("path"))?))
        }
        "Edit" | "MultiEdit" | "NotebookEdit" => {
            format!("Wants to edit {}", base(field("file_path").or_else(|| field("notebook_path")).or_else(|| field("path"))?))
        }
        "Write" => format!("Wants to write {}", base(field("file_path").or_else(|| field("path"))?)),
        "WebFetch" => match field("url") {
            Some(url) => format!(
                "Wants to fetch {}",
                url.split("://").last().unwrap_or(url).split('/').next().unwrap_or(url)
            ),
            None => "Wants to fetch a page".to_string(),
        },
        "WebSearch" | "web_search" => "Wants to search the web".to_string(),
        "AskUserQuestion" | "request_user_input" => {
            match input
                .get("questions")
                .and_then(Value::as_array)
                .and_then(|q| q.first())
                .and_then(|q| text(q, "question"))
                .or_else(|| field("question"))
            {
                Some(q) => format!("Question: {}", first_line(q)),
                None => "Wants to use AskUserQuestion".to_string(),
            }
        }
        "ExitPlanMode" => "Plan: Approve Plan".to_string(),
        other => format!("Wants to use {}", other.trim_start_matches("mcp__").trim_start_matches("MCP:").replace("__", " ")),
    };
    shorten(&said)
}

/// What a step says, kept to what a line of the rail has room for.
fn shorten(said: &str) -> Option<String> {
    tidy_message(said).map(|said| {
        if said.chars().count() > 48 {
            let mut cut: String = said.chars().take(47).collect();
            cut.push('\u{2026}');
            cut
        } else {
            said
        }
    })
}

fn text<'a>(report: &'a Value, key: &str) -> Option<&'a str> {
    report.get(key)?.as_str().filter(|text| !text.trim().is_empty())
}

/// Which helper a report of Claude Code's is about: the hooks that run inside
/// a helper carry its `agent_id`, and the ones of the agent itself do not.
fn subagent_id(report: &Value) -> Option<String> {
    text(report, "agent_id").map(str::to_string)
}

/// What Claude Code puts to an agent when a helper of it is done: a prompt
/// of its own kind, that begins with `<agent-message from="ID">`, and has
/// the report of the helper, indented, after a line that says what it is:
///
/// ```text
/// <agent-message from="a5bd">
/// [Subagent hand-back] ... The report follows:
///   What the helper found.
/// </agent-message>
/// ```
///
/// Says which helper it is the end of, and the first line of what it found.
/// `None` for any prompt that is a prompt.
fn hand_back(prompt: &str) -> Option<SubagentNote> {
    let rest = prompt.trim_start().strip_prefix("<agent-message")?;
    let from = rest
        .split('>')
        .next()
        .and_then(|tag| tag.split("from=\"").nth(1))
        .and_then(|from| from.split('"').next())
        .unwrap_or("");
    let found = prompt
        .split_once("The report follows:")
        .and_then(|(_, report)| {
            report
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty() && !line.starts_with("</agent-message"))
        })
        .map(str::to_string);
    Some(SubagentNote { id: from.to_string(), activity: found, done: true, ..SubagentNote::default() })
}

/// What Claude Code's hooks are told, on standard input, when something
/// happens: which event, and its particulars.
pub fn claude(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    // Grok and Cursor read the settings of Claude Code too, and run the hooks
    // in them: with what happened told in their own words.
    if report.get("hookEventName").is_some() {
        return grok(report);
    }
    if event.starts_with(|first: char| first.is_ascii_lowercase()) {
        return cursor(report);
    }
    match event {
        // Work begins, with what it was asked... (When a helper is done, what it
        // found is put to the agent as if it were a prompt, and that is no
        // new thing that the user asked: the agent goes on with its work.)
        "UserPromptSubmit" => match text(report, "prompt").and_then(hand_back) {
            Some(note) => Verdict::Say(Told {
                state: Some(AgentState::Working),
                subagent: Some(note),
                ..Told::default()
            }),
            None => Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: text(report, "prompt").map(str::to_string),
                ..Told::default()
            }),
        },
        // ...or goes on after the user said yes to a tool. A tool that a
        // helper used is a step of the helper's, and not of the agent's.
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            let step = text(report, "tool_name")
                .filter(|_| event != "PreToolUse")
                .and_then(|tool| step(tool, report.get("tool_input").unwrap_or(&Value::Null)));
            match subagent_id(report) {
                Some(id) => Verdict::Say(Told {
                    state: Some(AgentState::Working),
                    subagent: Some(SubagentNote {
                        id,
                        name: text(report, "agent_type").map(str::to_string),
                        activity: step,
                        ..SubagentNote::default()
                    }),
                    ..Told::default()
                }),
                None => Verdict::Say(Told { state: Some(AgentState::Working), activity: step, ..Told::default() }),
            }
        }
        // A helper was started, and has ended: the agent is as it was.
        "SubagentStart" => match subagent_id(report) {
            Some(id) => Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id,
                    name: text(report, "agent_type").map(str::to_string),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            }),
            None => Verdict::Nothing,
        },
        "SubagentStop" => match subagent_id(report) {
            Some(id) => Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id,
                    name: text(report, "agent_type").map(str::to_string),
                    activity: text(report, "last_assistant_message").map(str::to_string),
                    done: true,
                    ..SubagentNote::default()
                }),
                ..Told::default()
            }),
            None => Verdict::Nothing,
        },
        "Notification" => match text(report, "notification_type") {
            Some("permission_prompt" | "elicitation_dialog" | "agent_needs_input") | None => {
                Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string))
            }
            // The turn is over (the Stop hook said so); this is a reminder.
            Some(_) => Verdict::Nothing,
        },
        // Said as the dialog is about to be shown, with what the tool is given: sooner than the `Notification` that
        // comes of it, which Claude Code sends after the user has been away from the keyboard for a few seconds.
        "PermissionRequest" => Verdict::state(
            AgentState::Waiting,
            Some(match text(report, "tool_name") {
                Some(tool) => wants(tool, report.get("tool_input").unwrap_or(&Value::Null))
                    .unwrap_or_else(|| format!("Wants to use {tool}")),
                None => "Wants a permission".to_string(),
            }),
        ),
        "Stop" => Verdict::state(AgentState::Done, text(report, "last_assistant_message").map(str::to_string)),
        "StopFailure" => Verdict::state(
            AgentState::Error,
            text(report, "message")
                .or_else(|| text(report, "error"))
                .map(str::to_string),
        ),
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            // Compacting happens in the middle of the work.
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// What Codex tells, in either of the two ways it can. A hook (`hooks.json`)
/// is told what happened on standard input, the way Claude Code's are, and
/// says more; `notify` runs a program with one argument, once a turn is over.
pub fn codex(report: &Value) -> Verdict {
    if let Some(event) = text(report, "hook_event_name") {
        return match event {
            // What it wants to do, in the words it gives when it gives some.
            "PermissionRequest" => {
                let why = report.get("tool_input").and_then(|input| text(input, "description"));
                Verdict::state(
                    AgentState::Waiting,
                    Some(match (why, text(report, "tool_name")) {
                        (Some(why), _) => why.to_string(),
                        (None, Some(tool)) => format!("Wants to use {tool}"),
                        (None, None) => "Wants a permission".to_string(),
                    }),
                )
            }
            // The user stopped the turn (Escape): there is no `Stop` after that,
            // and what is asked of it is done, as far as it will go.
            "Interrupt" => Verdict::state(AgentState::Done, Some("Interrupted".to_string())),
            // The rest are told the way Claude Code tells them.
            _ => claude(report),
        };
    }
    match text(report, "type") {
        Some("agent-turn-complete") => Verdict::Say(Told {
            state: Some(AgentState::Done),
            message: text(report, "last-assistant-message").map(str::to_string),
            // What it was asked is the last of what it was given.
            task: report
                .get("input-messages")
                .and_then(Value::as_array)
                .and_then(|messages| messages.iter().rev().find_map(Value::as_str))
                .filter(|text| !text.trim().is_empty())
                .map(str::to_string),
            activity: None,
            agent: None,
            subagent: None,
            session: None,
            act: None,
        }),
        Some(other) if other.contains("approval") || other.contains("input") => {
            Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string))
        }
        _ => Verdict::Nothing,
    }
}

/// What an agent that says its name in Warp's way is called, for the ones
/// whose name is not how they are called.
fn agent_name(id: &str) -> String {
    match id {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini CLI",
        "cursor" => "Cursor Agent",
        "opencode" => "OpenCode",
        "auggie" => "Auggie",
        "amp" => "Amp",
        "droid" => "Droid",
        "copilot" => "Copilot",
        other => other,
    }
    .to_string()
}

/// What an agent reports in Warp's way (see `osc`): `event` says what
/// happened, and the rest what there is to say of it. omp reports so by
/// itself where it is told it can, the extensions Cursio puts in pi and
/// OpenCode do, and so do the plugins Warp has for other agents.
pub fn warp(report: &Value) -> Verdict {
    let Some(event) = text(report, "event") else {
        return Verdict::Nothing;
    };
    let agent = text(report, "agent").map(agent_name);
    let say = |state: AgentState, message: Option<&str>, task: Option<&str>, activity: Option<String>| {
        Verdict::Say(Told {
            state: Some(state),
            message: message.map(str::to_string),
            task: task.map(str::to_string),
            activity,
            agent: agent.clone(),
            subagent: None,
            session: None,
            act: None,
        })
    };
    match event {
        // The user asked for something.
        "prompt_submit" | "user_prompt_submit" => say(
            AgentState::Working,
            None,
            text(report, "query").or_else(|| text(report, "prompt")),
            None,
        ),
        "pre_tool_use" => say(AgentState::Working, None, None, None),
        // A tool is done, so the agent is back at work: either it was let
        // run by the user, or it needed no one's say.
        "tool_complete" | "post_tool_use" => say(
            AgentState::Working,
            None,
            None,
            text(report, "tool_name").and_then(|tool| {
                let input = report.get("tool_input").or_else(|| report.get("args")).unwrap_or(&Value::Null);
                if input.is_object() {
                    other_step(tool, input).or_else(|| step(tool, input))
                } else {
                    step(tool, &Value::Null)
                }
            }),
        ),
        "permission_replied" => say(AgentState::Working, None, None, None),
        "permission_request" => {
            let wants = text(report, "tool_name").map(|tool| format!("Wants to use {tool}"));
            say(
                AgentState::Waiting,
                Some(text(report, "summary").or(wants.as_deref()).unwrap_or("Wants a permission")),
                None,
                None,
            )
        }
        "question_asked" => say(AgentState::Waiting, Some(text(report, "summary").unwrap_or("Has a question")), None, None),
        "notification" => {
            if text(report, "notification_type") == Some("idle_prompt") {
                Verdict::Nothing
            } else {
                say(
                    AgentState::Waiting,
                    Some(text(report, "summary").or_else(|| text(report, "message")).unwrap_or("Waiting")),
                    None,
                    None,
                )
            }
        }
        // A helper of the agent's, which is a session of its own: told by
        // that session's number, as it begins, as it takes a step, and as it
        // ends. The agent is as it was.
        "subagent_start" | "subagent_step" | "subagent_stop" => {
            let Some(id) = text(report, "session_id").or_else(|| text(report, "id")) else {
                return Verdict::Nothing;
            };
            let ended = event == "subagent_stop";
            Verdict::Say(Told {
                agent: agent.clone(),
                subagent: Some(SubagentNote {
                    id: id.to_string(),
                    name: text(report, "name").map(str::to_string),
                    task: text(report, "query").map(str::to_string),
                    activity: if ended {
                        text(report, "response").map(str::to_string)
                    } else {
                        text(report, "tool_name").and_then(|tool| step(tool, &Value::Null))
                    },
                    done: ended,
                }),
                ..Told::default()
            })
        }
        // The turn is over: what it was asked was said when it began.
        "stop" => say(AgentState::Done, text(report, "response"), None, None),
        // With no word of why, the word for how it stands (`Failed`) says all there is: a message that only repeats it is left out.
        "stop_failure" => say(AgentState::Error, text(report, "response").or_else(|| text(report, "error_type")), None, None),
        // A session beginning says nothing of how the agent is, and
        // `idle_prompt` is a reminder after a stop.
        _ => Verdict::Nothing,
    }
}

// ---- agents that tell what happened in words of their own --------------------------
//
// Gemini CLI, Cursor Agent and Grok have hooks the way Claude Code does: a
// command that is run with what happened on its standard input. What they
// call the events, and the fields of what they say, are their own.

/// The first of the fields that has text in it.
fn first_text<'a>(report: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| text(report, key))
}

/// The session an agent's report is of: every agent says it, by one name or another. What is not a plain id (the
/// ones the agents write are letters, digits and dashes) is not taken: it is typed into a shell to go back to it.
/// Cursor Agent tells it as `session_id` (its build of October 2026 puts the id of the conversation there in every report);
/// the field that it has told since the start, and that older builds tell alone, is `conversation_id`, the same id: it is
/// what `cursor-agent --resume` takes.
pub fn session_of(report: &Value) -> Option<String> {
    first_text(report, &["session_id", "sessionId", "conversation_id", "conversationId"])
        .filter(|id| id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .map(str::to_string)
}

/// What an agent's report comes to, with the session it is in: told of what the agent itself did, and not of what a
/// helper of it did (a helper may be a session of its own).
pub fn with_session(verdict: Verdict, report: &Value) -> Verdict {
    match verdict {
        Verdict::Say(mut told) if told.subagent.is_none() => {
            told.session = session_of(report);
            Verdict::Say(told)
        }
        other => other,
    }
}

/// A tool of an agent that is not Claude Code, said as one of Claude Code's is
/// (`Ran cargo test`, `Read main.rs`): what it is called, and what it is given,
/// are put in the words that `step` knows.
fn other_step(tool: &str, input: &Value) -> Option<String> {
    let lowered = tool.to_ascii_lowercase().replace('-', "_");
    if matches!(lowered.as_str(), "delete" | "delete_file") {
        return shorten(&format!("Deleted {}", base(first_text(input, &PATH_KEYS)?)));
    }
    let (name, input) = normal(tool, input);
    step(&name, &input)
}

/// The fields in which agents give the file a tool is about.
const PATH_KEYS: [&str; 5] = ["file_path", "absolute_path", "path", "target_file", "filePath"];

/// A tool of an agent that is not Claude Code, as Claude Code's tool of the same work, with the input it would be given: what
/// `step` and `act_of` know the tools of Claude Code and Codex by.
fn normal(tool: &str, input: &Value) -> (String, Value) {
    let path = first_text(input, &PATH_KEYS);
    let word = |value: Option<&str>| value.map_or(Value::Null, |text| Value::String(text.to_string()));
    let lowered = tool.to_ascii_lowercase().replace('-', "_");
    let (name, input) = match lowered.as_str() {
        "shell" | "bash" | "pwsh" | "run_shell_command" | "run_terminal_command" => {
            ("Bash", serde_json::json!({ "command": word(first_text(input, &["command", "cmd"])) }))
        }
        "read" | "read_file" | "read_many_files" | "view" => ("Read", serde_json::json!({ "file_path": word(path) })),
        "write" | "write_file" | "create_file" => ("Write", serde_json::json!({ "file_path": word(path) })),
        "edit" | "replace" | "search_replace" | "strreplace" | "str_replace" | "edit_file" | "multiedit" => {
            ("Edit", serde_json::json!({ "file_path": word(path) }))
        }
        "delete" | "delete_file" => ("Edit", serde_json::json!({ "file_path": word(path) })),
        "grep" | "glob" | "search_file_content" | "grep_search" | "glob_file_search" | "codebase_search"
        | "semanticsearch" | "list_dir" | "list_directory" | "ls" => (
            "Grep",
            serde_json::json!({ "pattern": word(first_text(input, &["pattern", "query", "regex", "glob_pattern"])) }),
        ),
        "webfetch" | "web_fetch" => ("WebFetch", serde_json::json!({ "url": word(first_text(input, &["url", "uri"])) })),
        "websearch" | "web_search" | "google_web_search" => ("WebSearch", Value::Null),
        "task" | "spawn_subagent" => (
            "Task",
            serde_json::json!({ "subagent_type": word(first_text(input, &["subagent_type", "subagentType"])) }),
        ),
        "todowrite" | "write_todos" | "todo_write" => ("TodoWrite", Value::Null),
        // dsh's one tool for looking at, making and changing a file, by the `command` it is given.
        "str_replace_editor" => (
            match text(input, "command") {
                Some("view") => "Read",
                Some("create") => "Write",
                _ => "Edit",
            },
            serde_json::json!({ "file_path": word(path) }),
        ),
        _ => (tool, input.clone()),
    };
    (name.to_string(), input)
}

// ---- what a report says, typed -------------------------------------------------------------------------------------------
//
// The words above (`step`, `wants`) are what the rail has always said. These are the same facts as data, which the server's
// tracker (`activity::Tracker`) keeps and the windows say in one set of words.

/// A path as the folder of the agent's work calls it: without that folder, when the file is in it.
fn relative<'a>(path: &'a str, cwd: Option<&str>) -> &'a str {
    cwd.and_then(|cwd| path.strip_prefix(cwd.trim_end_matches('/'))).and_then(|rest| rest.strip_prefix('/')).unwrap_or(path)
}

/// The files that a patch of Codex's names, in the order it names them.
fn patch_paths(input: &Value) -> Vec<String> {
    patch_text(input)
        .lines()
        .filter_map(|line| ["*** Add File: ", "*** Update File: ", "*** Delete File: "].iter().find_map(|marker| line.strip_prefix(marker)))
        .map(|path| path.trim().to_string())
        .collect()
}

fn patch_text(input: &Value) -> &str {
    input
        .get("command")
        .and_then(|c| c.as_str().or_else(|| c.as_array().and_then(|w| w.get(1)).and_then(Value::as_str)))
        .or_else(|| input.get("patch").and_then(Value::as_str))
        .or_else(|| input.get("input").and_then(Value::as_str))
        .unwrap_or("")
}

/// A tool as a call: its verb and what it is done to, in the names of Claude Code and Codex and, through `normal`, of the other
/// agents. None for a tool that is no work to tell of (a plan that is kept, a question that is asked).
fn act_of(tool: &str, input: &Value, cwd: Option<&str>) -> Option<Act> {
    if tool == "apply_patch" {
        let paths = patch_paths(input);
        return Some(Act::new(Verb::Edit, paths.first().map_or("", |path| relative(path, cwd))));
    }
    let (name, input) = normal(tool, input);
    let verb = Verb::of_tool(&name)?;
    let said = |keys: &[&str]| first_text(&input, keys);
    let what = match verb {
        Verb::Run => said(&["command", "cmd"]).map(|command| command.lines().next().unwrap_or("").trim().to_string()),
        Verb::Read | Verb::Edit => said(&["file_path", "notebook_path", "path"]).map(|path| relative(path, cwd).to_string()),
        Verb::Search => said(&["pattern", "query"]).map(str::to_string),
        Verb::Fetch => said(&["url"]).map(|url| url.split("://").last().unwrap_or(url).split('/').next().unwrap_or(url).to_string()),
        Verb::Agent => said(&["subagent_type", "subagentType", "agent_type", "role"]).map(str::to_string),
        Verb::Other => Some(name.trim_start_matches("mcp__").trim_start_matches("MCP:").replace("__", " ")),
        Verb::Think => None,
    };
    Some(Act::new(verb, &what.unwrap_or_default()))
}

/// How many lines an edit put in and took out, less the lines that the old and the new have in common at their two ends: an edit that
/// changes one line in a block is one added and one removed.
fn lines_changed(old: &str, new: &str) -> (u32, u32) {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[head..], &new[head..]);
    let tail = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    ((new.len() - tail) as u32, (old.len() - tail) as u32)
}

/// How many lines the input of an edit tool adds and takes away, when it says: Claude Code's `Edit` (`old_string`, `new_string`),
/// `MultiEdit` (`edits`), `Write` (`content`, all of it new) and Codex's patches. What gives none has none.
fn edit_size(input: &Value) -> Option<(u32, u32)> {
    let field = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    let sum = |sizes: Vec<(u32, u32)>| sizes.iter().fold((0u32, 0u32), |(a, r), (more, less)| (a + more, r + less));
    if let (Some(old), Some(new)) = (field(input, "old_string"), field(input, "new_string")) {
        return Some(lines_changed(&old, &new));
    }
    if let Some(edits) = input.get("edits").and_then(Value::as_array) {
        let sizes: Vec<(u32, u32)> =
            edits.iter().filter_map(|edit| Some(lines_changed(&field(edit, "old_string")?, &field(edit, "new_string")?))).collect();
        return (!sizes.is_empty()).then(|| sum(sizes));
    }
    if let Some(content) = field(input, "content") {
        return Some((content.lines().count() as u32, 0));
    }
    let patch = patch_text(input);
    if patch.contains("*** ") {
        let (mut added, mut removed) = (0u32, 0u32);
        for line in patch.lines() {
            match line.as_bytes().first() {
                Some(b'+') => added += 1,
                Some(b'-') => removed += 1,
                _ => {}
            }
        }
        return Some((added, removed));
    }
    None
}

/// What a person is asked to allow, in the words of a request: `run cargo test`, `edit main.rs`.
fn approval_of(tool: &str, input: &Value, cwd: Option<&str>) -> String {
    let Some(act) = act_of(tool, input, cwd) else {
        return format!("use {tool}");
    };
    let what = match act.verb {
        Verb::Read | Verb::Edit => base(&act.what).to_string(),
        _ => act.what.clone(),
    };
    let verb = match act.verb {
        Verb::Run => "run",
        Verb::Read => "read",
        Verb::Edit => "edit",
        Verb::Search => "search for",
        Verb::Fetch => "fetch",
        Verb::Agent => "start the subagent",
        Verb::Other => "use",
        Verb::Think => "think",
    };
    if what.is_empty() {
        match act.verb {
            Verb::Run => "run a command".to_string(),
            Verb::Search => "search".to_string(),
            Verb::Agent => "start a subagent".to_string(),
            _ => format!("{verb} a file"),
        }
    } else {
        format!("{verb} {what}")
    }
}

/// What a tool that is asked to be allowed, or that asks, says as a note: a question as the question, the rest as what is to be allowed.
fn ask_note(tool: &str, input: &Value, cwd: Option<&str>) -> Note {
    match tool {
        "AskUserQuestion" | "request_user_input" => {
            let question = input
                .get("questions")
                .and_then(Value::as_array)
                .and_then(|questions| questions.first())
                .and_then(|question| text(question, "question"))
                .or_else(|| text(input, "question"));
            Note::Asks(question.map_or_else(|| "has a question".to_string(), |question| question.lines().next().unwrap_or("").trim().to_string()))
        }
        "ExitPlanMode" => Note::Asks("approve the plan".to_string()),
        _ => Note::Approval(approval_of(tool, input, cwd)),
    }
}

/// What a report of an agent says in the typed form: a call that began or ended, a question, a request to be allowed. Made from the
/// report by its shape, for whichever agent told it (Claude Code and Codex, Gemini CLI, Cursor Agent, Grok, Warp's way, dsh). Nothing for
/// what a helper of the agent did, and for what is no call: the words of the state are all there is of it.
///
/// Cursor Agent's `beforeShellExecution`, `afterShellExecution` and `afterFileEdit` are not typed: it tells a tool call by `preToolUse` and
/// `postToolUse` as well, and a call would be counted twice. The events of Claude Code that are installed are those that end a call
/// (`PostToolUse`); `PreToolUse` is heard when the user has set it up, and then what goes on is said while it goes on.
pub fn note_of(report: &Value) -> Option<Note> {
    if report.get("agent_id").is_some() || first_text(report, &["subagentType", "subagent_type"]).is_some() {
        return None;
    }
    let event = first_text(report, &["hook_event_name", "hookEventName", "event"])?;
    let cwd = text(report, "cwd");
    let tool = first_text(report, &["tool_name", "toolName"]);
    let input = report.get("tool_input").or_else(|| report.get("toolInput")).or_else(|| report.get("args")).unwrap_or(&Value::Null);
    let call = |begins: bool, failed: bool| -> Option<Note> {
        let act = act_of(tool?, input, cwd)?;
        Some(if begins {
            Note::Begin(act)
        } else {
            let size = if failed || act.verb != Verb::Edit { None } else { edit_size(input) };
            Note::End { act, size }
        })
    };
    match event {
        "PreToolUse" | "preToolUse" | "pre_tool_use" | "BeforeTool" => call(true, false),
        "PostToolUse" | "postToolUse" | "post_tool_use" | "AfterTool" | "tool_complete" | "tool" => call(false, false),
        "PostToolUseFailure" | "postToolUseFailure" => call(false, true),
        "PermissionRequest" | "permission_request" => tool.map(|tool| ask_note(tool, input, cwd)),
        _ => None,
    }
}

/// What Gemini CLI's hooks are told: Claude Code's way, with events of its own
/// (`BeforeAgent` when a turn begins, `AfterAgent` when it ends).
pub fn gemini(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    match event {
        "BeforeAgent" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        // A tool is done: the user said yes to it, or it needed no one's say.
        "BeforeTool" | "AfterTool" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            activity: text(report, "tool_name")
                .filter(|_| event == "AfterTool")
                .and_then(|tool| other_step(tool, report.get("tool_input").unwrap_or(&Value::Null))),
            ..Told::default()
        }),
        "Notification" => Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string)),
        "AfterAgent" => Verdict::state(AgentState::Done, text(report, "prompt_response").map(str::to_string)),
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// What Cursor Agent's hooks are told, by the names of its own events
/// (`beforeSubmitPrompt`, `stop`). It has none for asking the user, which its
/// screen says.
pub fn cursor(report: &Value) -> Verdict {
    // Grok reads Cursor's hooks too, and tells them in its words.
    if report.get("hookEventName").is_some() {
        return grok(report);
    }
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    let working = |activity: Option<String>| {
        Verdict::Say(Told { state: Some(AgentState::Working), activity, ..Told::default() })
    };
    let input = report.get("tool_input").unwrap_or(&Value::Null);
    match event {
        "beforeSubmitPrompt" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        "preToolUse" | "beforeShellExecution" | "beforeMCPExecution" | "afterAgentThought" => working(None),
        "postToolUse" | "postToolUseFailure" => working(text(report, "tool_name").and_then(|tool| other_step(tool, input))),
        "afterMCPExecution" => working(text(report, "tool_name").and_then(|tool| other_step(&format!("MCP:{tool}"), &Value::Null))),
        "afterShellExecution" => working(
            text(report, "command").and_then(|command| step("Bash", &serde_json::json!({ "command": command }))),
        ),
        "afterFileEdit" => working(
            text(report, "file_path").and_then(|path| step("Edit", &serde_json::json!({ "file_path": path }))),
        ),
        // A helper: what it was asked is what it is known by, for the end of
        // it does not say which helper it is.
        "subagentStart" | "subagentStop" => {
            let id = first_text(report, &["task", "subagent_id", "subagent_type"]).unwrap_or("helper");
            let ended = event == "subagentStop";
            Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id: id.to_string(),
                    name: text(report, "subagent_type").map(str::to_string),
                    task: text(report, "task").map(str::to_string),
                    activity: if ended { text(report, "summary").map(str::to_string) } else { None },
                    done: ended,
                }),
                ..Told::default()
            })
        }
        "stop" => match text(report, "status") {
            Some("error") => Verdict::state(AgentState::Error, None),
            Some("aborted") => Verdict::state(AgentState::Done, Some("Interrupted".to_string())),
            _ => Verdict::state(AgentState::Done, None),
        },
        "sessionStart" | "sessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// An event named the way Grok names it (`user_prompt_submit`) in Claude
/// Code's words (`UserPromptSubmit`).
fn pascal(snake: &str) -> String {
    snake
        .split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
        })
        .collect()
}

/// What Grok's hooks are told: the events of Claude Code, by its names, and
/// the fields in camelCase, with the tools it has of its own. What happens in a
/// helper's session carries the kind of helper it is (`subagentType`).
pub fn grok(report: &Value) -> Verdict {
    let event = text(report, "hook_event_name")
        .map(str::to_string)
        .or_else(|| text(report, "hookEventName").map(pascal));
    let Some(event) = event else {
        return Verdict::Nothing;
    };
    let helper = first_text(report, &["subagentType", "subagent_type"]);
    let said = first_text(report, &["lastAssistantMessage", "last_assistant_message"]).map(str::to_string);
    let tool = || {
        first_text(report, &["toolName", "tool_name"]).and_then(|tool| {
            other_step(tool, report.get("toolInput").or_else(|| report.get("tool_input")).unwrap_or(&Value::Null))
        })
    };
    // What a helper is known by, wherever it is told of: its kind, when it has
    // no number of its own.
    let note = |done: bool, activity: Option<String>| SubagentNote {
        id: first_text(report, &["subagentId", "agentId"]).or(helper).unwrap_or("helper").to_string(),
        name: helper.map(str::to_string),
        task: None,
        activity,
        done,
    };
    let helper_says = |note: SubagentNote| Verdict::Say(Told { subagent: Some(note), ..Told::default() });
    match event.as_str() {
        "UserPromptSubmit" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            let step = tool().filter(|_| event != "PreToolUse");
            if helper.is_some() {
                Verdict::Say(Told {
                    state: Some(AgentState::Working),
                    subagent: Some(note(false, step)),
                    ..Told::default()
                })
            } else {
                Verdict::Say(Told { state: Some(AgentState::Working), activity: step, ..Told::default() })
            }
        }
        "SubagentStart" => helper_says(note(false, None)),
        "SubagentStop" | "SubagentEnd" => helper_says(note(true, said)),
        // Only what waits for the user is told of: `idle_prompt` and
        // `task_complete` come after a turn is over, which `Stop` said.
        "Notification" => {
            let kind = first_text(report, &["notificationType", "notification_type", "type"]).unwrap_or("");
            if ["permission", "approval", "question", "input", "elicit"].iter().any(|word| kind.contains(word)) {
                Verdict::state(AgentState::Waiting, first_text(report, &["message", "body", "title"]).map(str::to_string))
            } else {
                Verdict::Nothing
            }
        }
        // `Stop` is told once more as the session ends, with another reason.
        "Stop" => match (helper, text(report, "reason")) {
            (Some(_), _) => helper_says(note(true, said)),
            (None, Some(reason)) if reason != "end_turn" => Verdict::Nothing,
            (None, _) => Verdict::state(AgentState::Done, said),
        },
        "StopFailure" => Verdict::state(
            AgentState::Error,
            first_text(report, &["errorDetails", "error_details"])
                .map(str::to_string)
                .or(said)
                .or_else(|| text(report, "error").map(str::to_string)),
        ),
        "StopCancelled" if helper.is_none() => Verdict::state(
            AgentState::Done,
            Some(
                match text(report, "reason") {
                    Some("permission_rejected") => "A tool was declined",
                    Some("max_turns") => "Reached its turn limit",
                    Some("no_progress") => "Gave up: no progress",
                    Some("user_interrupt" | "permission_cancelled") => "Interrupted",
                    _ => "Stopped",
                }
                .to_string(),
            ),
        ),
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" if helper.is_none() => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

// ---- dsh ------------------------------------------------------------------------------

/// What Cursio's plugin for dsh tells (`extensions/dsh.mjs`, which `cursio hooks install dsh` puts in dsh's home). dsh
/// has no hook that runs a command, so the plugin listens where its agent loop says what it does and runs
/// `cursio hook dsh` with one of these on standard input, in the order they happened. `event` says which:
///
/// - `session-start` (`source`): a session began or was taken up again.
/// - `running`: a turn began (dsh's `agent/status`); `prompt` (`prompt`): what the user asked it (`agent/pre-step`).
/// - `tool` (`tool_name`, `tool_input`): a step is done (`tools/result`).
/// - `waiting` (`kind`: `approval` or `question`, `tool_name`, `message`): it stopped for the user (`approval/request`,
///   `user-questions/request`); `resumed`: the user answered.
/// - `done` (`message`: what it answered): the turn is over. `error` (`message`): it is over because of an error
///   (`agent/error`).
///
/// And `session_id` with all that the agent itself does, which is what `dsh --resume` is given.
pub fn dsh(report: &Value) -> Verdict {
    let working = |task: Option<String>, activity: Option<String>| {
        Verdict::Say(Told { state: Some(AgentState::Working), task, activity, ..Told::default() })
    };
    let said = |key: &str| text(report, key).map(str::to_string);
    match text(report, "event") {
        Some("session-start") => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        Some("running" | "resumed") => working(None, None),
        Some("prompt") => working(said("prompt"), None),
        Some("tool") => {
            let input = report.get("tool_input").unwrap_or(&Value::Null);
            working(None, text(report, "tool_name").and_then(|tool| other_step(tool, input)))
        }
        Some("waiting") => Verdict::state(
            AgentState::Waiting,
            said("message").or_else(|| match (text(report, "kind"), text(report, "tool_name")) {
                (Some("question"), _) => Some("Has a question".to_string()),
                (_, Some(tool)) => Some(format!("Wants to use {tool}")),
                // Nothing is known of what it waits for: `Needs you` says it.
                _ => None,
            }),
        ),
        Some("done") => Verdict::state(AgentState::Done, said("message")),
        Some("error") => Verdict::state(AgentState::Error, said("message")),
        _ => Verdict::Nothing,
    }
}

// ---- finding the pane --------------------------------------------------------

/// The pane this program runs in, and the server that has it; none when it
/// was not started in a Cursio pane.
struct Target {
    pane: u32,
    socket: PathBuf,
}

fn target(pane: Option<u32>) -> Option<Target> {
    let pane = pane.or_else(|| std::env::var("CURSIO_PANE").ok()?.trim().parse().ok())?;
    let socket = std::env::var_os("CURSIO_SOCK")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(config::socket_path);
    Some(Target { pane, socket })
}

fn tell(target: &Target, told: Told) -> std::io::Result<()> {
    server::tell(
        &target.socket,
        Request::Status {
            pane: target.pane,
            state: told.state,
            message: told.message.as_deref().and_then(tidy_message),
            task: told.task,
            activity: told.activity,
            agent: told.agent,
            subagent: told.subagent,
            session: told.session,
            act: told.act,
        },
    )
}

// ---- agents that were not started in a pane ------------------------------------

/// The longest a hook waits for the server when it is not in a pane: it is an agent that is being held up, and the
/// word is of use to nobody a moment late.
pub const OUTSIDE_WITHIN: std::time::Duration = std::time::Duration::from_millis(150);

/// The socket of a server that is listening for this user, when there is one: a file that is a socket, which one
/// `stat` says. Where there is none the hook costs no more than that.
fn outside_socket() -> Option<PathBuf> {
    socket_at(server::socket())
}

fn socket_at(socket: PathBuf) -> Option<PathBuf> {
    use std::os::unix::fs::FileTypeExt as _;
    std::fs::metadata(&socket).ok().filter(|meta| meta.file_type().is_socket()).map(|_| socket)
}

/// What an agent that runs outside Cursio says is put to the server as it is: the agent is found among the
/// processes above the hook (the hook is run by a shell it started), and its session, or failing that its terminal
/// and process, tells which agent it is. Never anything for a helper of the agent, and never a fault: the agent is not
/// to be held up by a server that is slow or old.
fn tell_outside(agent: &str, socket: &std::path::Path, report: &Value, verdict: Verdict) -> std::io::Result<()> {
    let told = match with_session(verdict, report) {
        Verdict::Say(told) if told.subagent.is_none() => told,
        Verdict::Say(_) | Verdict::Nothing => return Ok(()),
        Verdict::Clear => Told::default(),
    };
    let parent = std::os::unix::process::parent_id();
    let (pid, tty) = crate::outside::find_agent(parent, crate::outside::proc_of).unwrap_or((parent, "??".to_string()));
    let session = told.session.clone().or_else(|| session_of(report));
    let cwd = first_text(report, &["cwd"])
        .map(str::to_string)
        .or_else(|| std::env::current_dir().ok().map(|dir| dir.to_string_lossy().into_owned()));
    let request = Request::Outside {
        agent: told.agent.clone().unwrap_or_else(|| agent_name(agent)),
        key: crate::outside::key_of(agent, session.as_deref(), &tty, pid),
        state: told.state,
        message: told.message.as_deref().and_then(tidy_message),
        task: told.task,
        activity: told.activity,
        session,
        cwd,
        host: crate::outside::host_here(),
        pid: Some(pid),
    };
    server::tell_within(socket, &request, OUTSIDE_WITHIN)
}

/// What a program that runs in a pane says about itself when it is the one
/// that knows: nothing is said, and nothing fails, outside a Cursio pane or
/// with no server to tell.
pub fn report(told: Told) {
    if let Some(target) = target(None) {
        let _ = tell(&target, told);
    }
}

// ---- the commands --------------------------------------------------------------

const STATUS_USAGE: &str = "\
usage: cursio status working|waiting|done|error [message]
       cursio status clear
       (--pane N names another pane than the one this runs in)
";

/// `cursio status`: a word about the pane this runs in.
pub fn status_command(args: &[String]) -> i32 {
    let mut pane = None;
    let mut words = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--pane" {
            match rest.next().and_then(|number| number.parse::<u32>().ok()) {
                Some(number) => pane = Some(number),
                None => {
                    eprint!("cursio: --pane wants a pane number\n\n{STATUS_USAGE}");
                    return 2;
                }
            }
        } else {
            words.push(arg.as_str());
        }
    }
    let Some((&word, message)) = words.split_first() else {
        eprint!("{STATUS_USAGE}");
        return 2;
    };
    let state = if word == "clear" {
        None
    } else {
        match AgentState::parse(word) {
            Some(state) => Some(state),
            None => {
                eprint!("cursio: `{word}` is not a state\n\n{STATUS_USAGE}");
                return 2;
            }
        }
    };
    let Some(target) = target(pane) else {
        eprintln!("cursio: not in a Cursio pane (CURSIO_PANE is not set); --pane N says which one");
        return 1;
    };
    let message = (!message.is_empty()).then(|| message.join(" "));
    match tell(&target, Told { state, message, ..Told::default() }) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("cursio: {error}");
            1
        }
    }
}

/// Whether what an agent said is a turn that begins or ends, for the checkpoints of the project (`checkpoints = true`):
/// what the person asked, said as work with its task, begins one; done or failed ends it (checked first: Codex says
/// the end of a turn with the task in it). A helper's word is not the agent's, and a step or a wait is neither.
fn turn_edge(verdict: &Verdict) -> Option<crate::checkpoint::Edge> {
    use crate::checkpoint::Edge;
    let Verdict::Say(told) = verdict else { return None };
    match told.state {
        _ if told.subagent.is_some() => None,
        Some(AgentState::Done | AgentState::Error) => Some(Edge::End),
        Some(AgentState::Working) if told.task.is_some() => Some(Edge::Start),
        _ => None,
    }
}

/// `cursio hook claude`, `codex`, `warp`, `dsh` ...: what the agents run. They never
/// fail the agent: outside Cursio, or with no server to tell, they do nothing.
pub fn hook_command(args: &[String]) -> i32 {
    let (Some(agent), rest) = (args.first().map(String::as_str), args.get(1..).unwrap_or_default()) else {
        eprintln!("usage: cursio hook claude|codex|gemini|cursor|grok|warp|dsh [report]\n  (the report is read from standard input unless given)");
        return 2;
    };
    let read: fn(&Value) -> Verdict = match agent {
        "claude" => claude,
        "codex" => codex,
        "gemini" => gemini,
        "cursor" => cursor,
        "grok" => grok,
        "warp" => warp,
        "dsh" => dsh,
        other => {
            eprintln!("cursio: no hook for `{other}`; there are claude, codex, gemini, cursor, grok, warp and dsh");
            return 2;
        }
    };
    // Outside a pane there is nobody in it to tell, and nothing to read for: but a server may be listening, to be told
    // of an agent that was started in iTerm, and the agents that want an answer on standard output are given it.
    let target = target(None);
    let elsewhere = if target.is_none() { outside_socket() } else { None };
    if target.is_none() && elsewhere.is_none() && reply_of(agent, None).is_none() {
        return 0;
    }
    let report = match rest.first() {
        Some(report) => report.clone(),
        None => {
            let mut report = String::new();
            let _ = std::io::stdin().take(1 << 20).read_to_string(&mut report);
            report
        }
    };
    let report = serde_json::from_str::<Value>(&report).ok();
    if let (Some(target), Some(report)) = (&target, &report) {
        let verdict = with_session(read(report), report);
        let edge = turn_edge(&verdict);
        let told = match verdict {
            Verdict::Say(mut told) => {
                // What it did, typed, goes with the words of it: the server says what the agent does from these.
                if told.subagent.is_none() {
                    told.act = note_of(report);
                    if told.agent.is_none() && agent != "warp" {
                        told.agent = Some(agent_name(agent));
                    }
                }
                tell(target, told)
            }
            Verdict::Clear => tell(target, Told::default()),
            Verdict::Nothing => Ok(()),
        };
        if let Err(error) = told
            && std::env::var_os("CURSIO_DEBUG").is_some() {
                eprintln!("cursio: hook: {error}");
            }
        // A turn begins or ends: the project is kept as it is, after the pane was told. Nothing, unless the config says so.
        if let Some(edge) = edge {
            crate::checkpoint::hook(target.pane, first_text(report, &["cwd"]), edge);
        }
    } else if let (Some(socket), Some(report)) = (&elsewhere, &report)
        && let Err(error) = tell_outside(agent, socket, report, read(report))
        && std::env::var_os("CURSIO_DEBUG").is_some()
    {
        eprintln!("cursio: hook: {error}");
    }
    if let Some(reply) = session_start_reply(agent, report.as_ref(), target.is_some(), || config::Config::load().0.tell_agents)
        .or_else(|| reply_of(agent, report.as_ref()).map(str::to_string))
    {
        println!("{reply}");
    }
    0
}

/// Where this build is and where its server listens, to be written in the settings of an agent so that a hook can
/// tell the server of an agent that runs outside a pane: the program that does it, and the socket. None when either
/// has a character in it that could not be quoted; the settings are then as they were before this was. A test is
/// never given the program it runs as (it would be run as a hook, with the names of tests for its arguments).
fn outside_paths() -> Option<(String, String)> {
    #[cfg(test)]
    let bin = Some("/nonexistent/cursio".to_string());
    #[cfg(not(test))]
    let bin = std::env::current_exe().ok().map(|path| path.to_string_lossy().into_owned());
    let socket = config::socket_path().to_string_lossy().into_owned();
    let plain = |path: &str| path.starts_with('/') && !path.contains(['\'', '\n', '\r', '\0']);
    let bin = bin.filter(|path| plain(path))?;
    plain(&socket).then_some((bin, socket))
}

/// What an agent is set to run: in a Cursio pane its `CURSIO_BIN` says what the pane's agent says; outside one, where
/// a server is listening (a socket there, which is a test of one file), this very program does, for the agent that
/// was started in iTerm. With no server, and no Cursio, it does nothing at all and succeeds, so that the same
/// settings can be used everywhere. `agent` is `claude`, `codex`, `gemini`, `cursor` or `grok`.
pub fn run_for(agent: &str) -> String {
    let Some((bin, socket)) = outside_paths() else {
        return match agent {
            "claude" => RUN_CLAUDE.to_string(),
            "codex" => RUN_CODEX.to_string(),
            "gemini" => RUN_GEMINI.to_string(),
            "cursor" => RUN_CURSOR.to_string(),
            "grok" => RUN_GROK.to_string(),
            other => format!(r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook {other}"#),
        };
    };
    // Gemini CLI wants an object on standard output from whoever runs the command, and a hook says it.
    let otherwise = if agent == "gemini" { " else echo '{}';" } else { "" };
    format!(
        r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook {agent}; elif [ -S '{socket}' ] && [ -x '{bin}' ]; then '{bin}' hook {agent};{otherwise} fi"#
    )
}

/// The same, as the command itself, rather than as it is written in JSON.
pub const RUN_CLAUDE: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook claude"#;

/// The events of Claude Code that Cursio is told of: a turn begins and ends, a
/// tool is done, it is about to ask the user (`PermissionRequest`, at once; the
/// `Notification` comes after a few seconds, and is for the rest of what it
/// needs), the session ends, and a helper (a subagent) starts and stops.
pub const CLAUDE_EVENTS: [&str; 9] = [
    "UserPromptSubmit",
    "PostToolUse",
    "PermissionRequest",
    "Notification",
    "Stop",
    "SessionEnd",
    "SubagentStart",
    "SubagentStop",
    "SessionStart",
];

/// The part of Claude Code's `~/.claude/settings.json` that tells Cursio.
pub fn claude_settings() -> String {
    let command = serde_json::to_string(&run_for("claude")).unwrap_or_default();
    let hook = |event: &str| {
        format!(
            r#"    "{event}": [{{ "hooks": [{{ "type": "command", "command": {command} }}] }}]"#
        )
    };
    format!(
        "{{\n  \"hooks\": {{\n{}\n  }}\n}}\n",
        CLAUDE_EVENTS.map(hook).join(",\n")
    )
}

/// What Codex is set to run: the same, for Codex.
pub const RUN_CODEX: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook codex"#;

/// The events of Codex that Cursio is told of: a session begins and ends, a turn
/// starts and ends (or is stopped by the user, which `Stop` is not told of), a
/// tool is done, and the user is asked. A Codex that does not know one of them
/// goes by without it.
pub const CODEX_EVENTS: [&str; 7] =
    ["SessionStart", "UserPromptSubmit", "PermissionRequest", "PostToolUse", "Stop", "Interrupt", "SessionEnd"];

/// How many seconds Codex lets one of Cursio's hooks take. Each one tells a
/// socket and is done; a hook that hangs would hang the agent with it. Three
/// is the most that Codex gives the hooks of `SessionEnd` (it would say so, and
/// use three, for any more), and the same for all is simplest.
pub const CODEX_TIMEOUT: u64 = 3;

/// One of Cursio's hooks, as it stands in Codex's `~/.codex/hooks.json`.
pub fn codex_hook() -> Value {
    serde_json::json!({ "type": "command", "command": run_for("codex"), "timeout": CODEX_TIMEOUT })
}

/// Codex's `~/.codex/hooks.json`, with only what tells Cursio in it.
pub fn codex_settings() -> String {
    let hooks: serde_json::Map<String, Value> = CODEX_EVENTS
        .into_iter()
        .map(|event| (event.to_string(), serde_json::json!([{ "hooks": [codex_hook()] }])))
        .collect();
    let mut text = serde_json::to_string_pretty(&serde_json::json!({ "hooks": hooks })).unwrap_or_default();
    text.push('\n');
    text
}

/// What Gemini CLI is set to run. Gemini CLI wants a JSON object on standard
/// output from every hook, whoever runs it, so outside Cursio it is `{}`.
pub const RUN_GEMINI: &str = r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook gemini; else echo '{}'; fi"#;

/// The events of Gemini CLI that Cursio is told of: a session begins and ends,
/// a turn begins and ends, a tool is done, and the user is asked.
pub const GEMINI_EVENTS: [&str; 6] =
    ["SessionStart", "BeforeAgent", "AfterTool", "Notification", "AfterAgent", "SessionEnd"];

/// How many milliseconds Gemini CLI lets one of Cursio's hooks take (it gives
/// a minute): each one tells a socket and is done.
pub const GEMINI_TIMEOUT: u64 = 5000;

/// One of Cursio's hooks, as it stands in Gemini CLI's `settings.json`.
pub fn gemini_hook() -> Value {
    serde_json::json!({ "name": "cursio", "type": "command", "command": run_for("gemini"), "timeout": GEMINI_TIMEOUT })
}

/// What Cursor Agent is set to run: nothing at all outside a Cursio pane.
pub const RUN_CURSOR: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook cursor"#;

/// The events of Cursor Agent that Cursio is told of: a session begins and
/// ends, a prompt is sent, a tool or a command or an edit is done, a helper
/// starts and stops, and the turn ends. Cursor has no event for asking the
/// user, so that is read off the screen. Nothing that can allow or refuse an
/// action is among them: what Cursio is told is what has happened.
pub const CURSOR_EVENTS: [&str; 9] = [
    "sessionStart",
    "beforeSubmitPrompt",
    "postToolUse",
    "afterShellExecution",
    "afterFileEdit",
    "subagentStart",
    "subagentStop",
    "stop",
    "sessionEnd",
];

/// How many seconds Cursor lets one of Cursio's hooks take.
pub const CURSOR_TIMEOUT: u64 = 5;

/// One of Cursio's hooks, as it stands in Cursor's `~/.cursor/hooks.json`.
pub fn cursor_hook() -> Value {
    serde_json::json!({ "command": run_for("cursor"), "timeout": CURSOR_TIMEOUT })
}

/// What Grok is set to run: nothing at all outside a Cursio pane.
pub const RUN_GROK: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook grok"#;

/// The events of Grok that Cursio is told of: a session begins and ends, a
/// turn begins and ends (done, failed, or stopped by the user), a tool is done,
/// the user is asked, and a helper starts and stops.
pub const GROK_EVENTS: [&str; 10] = [
    "SessionStart",
    "UserPromptSubmit",
    "PostToolUse",
    "Notification",
    "Stop",
    "StopFailure",
    "StopCancelled",
    "SubagentStart",
    "SubagentStop",
    "SessionEnd",
];

/// How many seconds Grok lets one of Cursio's hooks take (it gives five, and
/// ten minutes to the ones that can hold a turn back).
pub const GROK_TIMEOUT: u64 = 5;

/// One of Cursio's hooks, as it stands in a file of Grok's `hooks` folder.
pub fn grok_hook() -> Value {
    serde_json::json!({ "type": "command", "command": run_for("grok"), "timeout": GROK_TIMEOUT })
}

fn pretty_json(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// Gemini CLI's `~/.gemini/settings.json`, with only what tells Cursio in it.
pub fn gemini_settings() -> String {
    let hooks: serde_json::Map<String, Value> = GEMINI_EVENTS
        .into_iter()
        .map(|event| (event.to_string(), serde_json::json!([{ "matcher": "*", "hooks": [gemini_hook()] }])))
        .collect();
    pretty_json(&serde_json::json!({ "hooks": hooks }))
}

/// Cursor's `~/.cursor/hooks.json`, with only what tells Cursio in it.
pub fn cursor_settings() -> String {
    let hooks: serde_json::Map<String, Value> =
        CURSOR_EVENTS.into_iter().map(|event| (event.to_string(), serde_json::json!([cursor_hook()]))).collect();
    pretty_json(&serde_json::json!({ "version": 1, "hooks": hooks }))
}

/// The file of Cursio's in Grok's `hooks` folder.
pub fn grok_settings() -> String {
    let hooks: serde_json::Map<String, Value> = GROK_EVENTS
        .into_iter()
        .map(|event| (event.to_string(), serde_json::json!([{ "hooks": [grok_hook()] }])))
        .collect();
    pretty_json(&serde_json::json!({ "hooks": hooks }))
}

/// Whether a report is a `SessionStart` (`sessionStart` for Cursor Agent) where the session just started,
/// resumed, or had its context dropped (`clear`, `compact`, `fork`, or no `source` field).
fn is_session_start_for_hint(agent: &str, report: &Value) -> bool {
    if report.get("hookEventName").is_some() {
        return false;
    }
    let event = text(report, "hook_event_name");
    let is_start = match agent {
        "cursor" => matches!(event, Some("sessionStart" | "SessionStart")),
        "claude" | "codex" | "gemini" => matches!(event, Some("SessionStart")),
        _ => false,
    };
    if !is_start {
        return false;
    }
    matches!(text(report, "source"), None | Some("startup" | "resume" | "clear" | "compact" | "fork"))
}

/// What `cursio hook <agent>` prints on `SessionStart` when running inside a Cursio pane (`in_pane`) and
/// `tell_agents` is on; `None` when the usual `reply_of` applies instead.
pub fn session_start_reply(
    agent: &str,
    report: Option<&Value>,
    in_pane: bool,
    tell_agents: impl FnOnce() -> bool,
) -> Option<String> {
    if !in_pane {
        return None;
    }
    let report = report?;
    if !is_session_start_for_hint(agent, report) || !tell_agents() {
        return None;
    }
    let hint = crate::hint::TEXT;
    match agent {
        "claude" | "gemini" => Some(
            serde_json::json!({
                "hookSpecificOutput": {
                    "hookEventName": "SessionStart",
                    "additionalContext": hint,
                }
            })
            .to_string(),
        ),
        "codex" => Some(hint.to_string()),
        "cursor" => Some(
            serde_json::json!({
                "additional_context": hint,
            })
            .to_string(),
        ),
        _ => None,
    }
}

/// What Cursor and Gemini CLI want on standard output after a hook of Cursio's
/// ran: a JSON object, and for the events of Cursor that can hold something
/// back, that nothing is held back.
fn reply_of(agent: &str, report: Option<&Value>) -> Option<&'static str> {
    match agent {
        "gemini" => Some("{}"),
        "cursor" => Some(match report.and_then(|report| text(report, "hook_event_name")) {
            Some("beforeSubmitPrompt") => r#"{"continue":true}"#,
            Some("subagentStart") => r#"{"permission":"allow"}"#,
            _ => "{}",
        }),
        _ => None,
    }
}

fn piped_hook_report() -> Option<String> {
    use std::io::IsTerminal as _;
    if std::io::stdin().is_terminal() {
        return None;
    }
    let mut pfd = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
    if unsafe { libc::poll(&mut pfd, 1, 20) } <= 0 {
        return None;
    }
    let mut text = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut text);
    text.trim_start().starts_with('{').then_some(text)
}

/// `cursio hooks`: how to set the agents up.
pub fn hooks_command(args: &[String]) -> i32 {
    if let Some(verb @ ("install" | "uninstall" | "status")) = args.first().map(String::as_str) {
        return crate::install::command(verb, &args[1..]);
    }
    if args.len() == 1
        && matches!(args[0].as_str(), "claude" | "codex" | "gemini" | "cursor" | "cursor-agent" | "grok" | "warp" | "dsh")
        && let Some(report) = piped_hook_report()
    {
        let agent = if args[0] == "cursor-agent" { "cursor".to_string() } else { args[0].clone() };
        return hook_command(&[agent, report]);
    }
    // How each agent stands here, a line each, for a window on another computer
    // to read (it changes nothing). The agents that are named after it are
    // running there, so that their programs are known to be here.
    if args.first().map(String::as_str) == Some("look") {
        // (How Claude Code's limits stand is a line of its own: `look claude --usage`.)
        if args.iter().any(|arg| arg == "--usage") {
            print!("{}", crate::install::usage_look());
            return 0;
        }
        let running: Vec<&str> = args[1..].iter().map(String::as_str).collect();
        print!("{}", crate::welcome::look_lines(&crate::welcome::look_with(&running)));
        return 0;
    }
    let which = args.first().map(String::as_str);
    let claude_wanted = matches!(which, None | Some("claude"));
    let codex_wanted = matches!(which, None | Some("codex"));
    let gemini_wanted = matches!(which, None | Some("gemini"));
    let cursor_wanted = matches!(which, None | Some("cursor" | "cursor-agent"));
    let grok_wanted = matches!(which, None | Some("grok"));
    if let Some(kind) = which.and_then(plugins::Which::from_word) {
        println!(
            "{}: put this where {} looks for {}, which is {} (a file that begins with the\n\
             line it has now is known for Cursio's by `cursio hooks uninstall`). It says nothing\n\
             where WARP_CLI_AGENT_PROTOCOL_VERSION is not set, which is a pane of Cursio:\n\n{}",
            kind.title(),
            kind.title(),
            if kind == plugins::Which::Pi { "extensions" } else { "plugins" },
            crate::install::shown(&kind.path()),
            kind.source()
        );
        return 0;
    }
    if which == Some("dsh") {
        println!("{}", plugins::dsh::explain());
        return 0;
    }
    if which == Some("omp") {
        println!(
            "omp: nothing to put in. omp tells a terminal how it is by itself, when the terminal says\n\
             that it hears (Cursio's panes do, by WARP_CLI_AGENT_PROTOCOL_VERSION in their environment)."
        );
        return 0;
    }
    if !claude_wanted && !codex_wanted && !gemini_wanted && !cursor_wanted && !grok_wanted {
        eprintln!("usage: cursio hooks [claude|codex|gemini|cursor|grok|pi|opencode|dsh]");
        return 2;
    }
    println!(
        "An agent that says how it is gets a state on its tab (working, waiting for you,\n\
         done, failed) and a notification when it needs you, instead of Cursio guessing\n\
         from how long its output has been quiet. Nothing changes outside Cursio: the\n\
         settings below do nothing where CURSIO_BIN is not set.\n"
    );
    if claude_wanted {
        println!(
            "Claude Code: merge this into ~/.claude/settings.json (or a project's\n\
             .claude/settings.json), keeping any hooks that are already there:\n\n{}",
            claude_settings()
        );
    }
    if codex_wanted {
        println!(
            "Codex: merge this into ~/.codex/hooks.json, keeping any hooks that are already\n\
             there. Codex runs only the hooks it was told to trust, so look at them in its\n\
             /hooks once, or let Cursio record that (below):\n\n{}",
            codex_settings()
        );
    }
    if gemini_wanted {
        println!(
            "Gemini CLI: merge this into ~/.gemini/settings.json, keeping any hooks that are\n\
             already there:\n\n{}",
            gemini_settings()
        );
    }
    if cursor_wanted {
        println!(
            "Cursor Agent: merge this into ~/.cursor/hooks.json, keeping any hooks that are\n\
             already there. Cursor has no hook for asking you, so when it asks Cursio reads\n\
             that off its screen:\n\n{}",
            cursor_settings()
        );
    }
    if grok_wanted {
        println!(
            "Grok: put this in ~/.grok/hooks/cursio.json, a file of Cursio's own (Grok reads every\n\
             file of that folder):\n\n{}",
            grok_settings()
        );
    }
    println!(
        "Or let Cursio do it: `cursio hooks install` adds them to the settings of the agents\n\
         that are installed (the file as it was is kept beside it; for Codex it also\n\
         records that its hooks are trusted, unless --no-trust), `cursio hooks status`\n\
         says whether they are there, and `cursio hooks uninstall` takes them out again.\n"
    );
    if which.is_none() {
        println!(
            "pi and OpenCode load extensions of their own: `cursio hooks pi` and `cursio hooks opencode`\n\
             show what Cursio puts there (`cursio hooks install pi` does it), and so does dsh (`cursio hooks dsh`:\n\
             a plugin in its home, and a block in its cordis.patch.yml that names it). omp says how it is by\n\
             itself, and so does any program that speaks Warp's CLI-agent protocol: in a pane of\n\
             Cursio it is heard as it is.\n"
        );
    }
    println!("Any other program: `cursio status working|waiting|done|error [message]`, and `cursio status clear`.");
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::{Duration, Instant};

    #[test]
    fn the_command_is_the_same_as_written_and_as_run() {
        let settings: Value = serde_json::from_str(&claude_settings()).unwrap();
        assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["command"], run_for("claude"));
        assert_eq!(settings["hooks"].as_object().unwrap().len(), CLAUDE_EVENTS.len());
    }

    #[test]
    fn the_command_reaches_a_server_from_outside_a_pane_and_costs_a_test_of_a_file_when_there_is_none() {
        let command = run_for("claude");
        // In a pane it is what it was; outside one it is told only where a socket is, and the program is there.
        assert!(command.starts_with(r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook claude; elif [ -S '"#), "{command}");
        assert!(command.contains("cursio.sock") && command.contains("' hook claude; fi"), "{command}");
        // What recognises Cursio's hooks still does.
        for agent in ["claude", "codex", "gemini", "cursor", "grok"] {
            let command = run_for(agent);
            assert!(command.contains("CURSIO_BIN") && command.contains(&format!("hook {agent}")), "{command}");
        }
        // Gemini CLI is still given the object it wants, from whoever runs the command.
        assert!(run_for("gemini").contains("else echo '{}'; fi"));
        assert!(!run_for("claude").contains("echo"));
        // Nothing in it is of the machine it is written on that another could not be: no home folder is written as `~`.
        assert!(!command.contains('~'));
        let status = std::process::Command::new("sh")
            .args(["-c", &command])
            .env_remove("CURSIO_BIN")
            .stdin(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "no server and no program: nothing is done, and well");
    }

    /// A server that is only listening: it keeps what it is told, and says it is done with it.
    fn listening(name: &str) -> Option<(PathBuf, std::sync::mpsc::Receiver<Request>)> {
        use std::io::Write as _;
        static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-hook-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cursio.sock");
        let listener = match std::os::unix::net::UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                return None;
            }
            Err(error) => panic!("{error}"),
        };
        let (told, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut writer = stream.try_clone().unwrap();
                let mut reader = std::io::BufReader::new(stream);
                let _ = crate::wire::read_raw(&mut reader);
                if let Ok(crate::wire::Incoming::Request(request)) =
                    crate::wire::read_raw(&mut reader).and_then(|raw| raw.into_incoming())
                {
                    let _ = told.send(request);
                    let _ = writer.write_all(&crate::wire::control(&crate::wire::Reply::Ok));
                    let _ = crate::wire::read_raw(&mut reader);
                }
            }
        });
        Some((path, heard))
    }

    #[test]
    fn an_agent_outside_a_pane_is_told_to_a_server_that_is_listening_with_who_and_where_it_is() {
        let Some((path, heard)) = listening("told") else { return };
        let report = json!({
            "hook_event_name": "PermissionRequest",
            "session_id": "0b1c-22",
            "cwd": "/work/app",
            "tool_name": "Bash",
            "tool_input": {"command": "ls"},
        });
        let mut first = None;
        let best = (0..5)
            .map(|_| {
                let started = Instant::now();
                tell_outside("claude", &path, &report, with_session(claude(&report), &report)).unwrap();
                let elapsed = started.elapsed();
                let req = heard.recv_timeout(Duration::from_secs(2)).unwrap();
                first.get_or_insert(req);
                elapsed
            })
            .min()
            .unwrap();
        assert!(best < OUTSIDE_WITHIN, "{best:?}");
        let Request::Outside { agent, key, state, message, session, cwd, host, pid, .. } = first.unwrap() else {
            panic!("not the word");
        };
        assert_eq!((agent.as_str(), key.as_str()), ("Claude Code", "claude:0b1c-22"));
        assert_eq!((state, session.as_deref(), cwd.as_deref()), (Some(AgentState::Waiting), Some("0b1c-22"), Some("/work/app")));
        assert!(message.is_some_and(|message| message.contains("Bash") || message.contains("ls")));
        assert!(!host.is_empty() && pid.is_some_and(|pid| pid > 1));
        // The end of a session says no state; a helper's words, and what means nothing, say nothing at all.
        tell_outside("claude", &path, &report, Verdict::Clear).unwrap();
        let Request::Outside { state, .. } = heard.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!() };
        assert_eq!(state, None);
        tell_outside("claude", &path, &report, Verdict::Nothing).unwrap();
        let helper = Told { state: Some(AgentState::Working), subagent: Some(SubagentNote::default()), ..Told::default() };
        tell_outside("claude", &path, &report, Verdict::Say(helper)).unwrap();
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "nothing more was said");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_hook_that_finds_no_server_says_nothing_and_fails_not() {
        let dir = std::env::temp_dir().join(format!("cursio-hook-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Nothing there, a file, a folder: none is a socket, which one `stat` says.
        assert_eq!(socket_at(dir.join("cursio.sock")), None);
        std::fs::write(dir.join("file.sock"), b"x").unwrap();
        assert_eq!(socket_at(dir.join("file.sock")), None);
        assert_eq!(socket_at(dir.clone()), None);
        // A socket that nobody listens at (a server that was killed) is found by the stat, and refused at once.
        let stale = dir.join("stale.sock");
        match std::os::unix::net::UnixListener::bind(&stale) {
            Ok(listener) => {
                drop(listener);
                assert_eq!(socket_at(stale.clone()), Some(stale.clone()));
                let report = json!({"hook_event_name": "Stop", "session_id": "s"});
                let best = (0..5)
                    .map(|_| {
                        let started = Instant::now();
                        assert!(tell_outside("claude", &stale, &report, with_session(claude(&report), &report)).is_err());
                        started.elapsed()
                    })
                    .min()
                    .unwrap();
                assert!(best < Duration::from_millis(100), "{best:?}");
            }
            Err(error) => println!("SKIPPED: no socket here ({error})"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn said(report: Value) -> Verdict {
        claude(&report)
    }

    /// What it comes to when only a state, and maybe a message, is said.
    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    #[test]
    fn claude_at_work_is_working() {
        for event in ["UserPromptSubmit", "PreToolUse", "PostToolUse"] {
            assert_eq!(
                said(json!({"hook_event_name": event})),
                state(AgentState::Working, None),
                "{event}"
            );
        }
    }

    #[test]
    fn claude_says_what_it_was_asked_and_what_it_did() {
        assert_eq!(
            said(json!({"hook_event_name": "UserPromptSubmit", "prompt": "fix the build"})),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: Some("fix the build".into()),
                ..Told::default()
            })
        );
        let did = |tool: &str, input: Value| match said(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": tool,
            "tool_input": input,
        })) {
            Verdict::Say(told) => told.activity,
            other => panic!("{other:?}"),
        };
        assert_eq!(did("Bash", json!({"command": "cargo test --release\nand more"})).as_deref(), Some("Ran cargo test --release"));
        assert_eq!(did("Read", json!({"file_path": "/src/app/main.rs"})).as_deref(), Some("Read main.rs"));
        assert_eq!(did("Edit", json!({"file_path": "/src/lib.rs"})).as_deref(), Some("Edited lib.rs"));
        assert_eq!(did("Write", json!({"file_path": "notes.md"})).as_deref(), Some("Wrote notes.md"));
        assert_eq!(did("Grep", json!({"pattern": "TODO"})).as_deref(), Some("Searched for TODO"));
        assert_eq!(did("WebFetch", json!({"url": "https://docs.rs/serde/latest"})).as_deref(), Some("Fetched docs.rs"));
        assert_eq!(did("mcp__github__create_issue", json!({})).as_deref(), Some("Used github create_issue"));
        // A long command is shortened, and what has no input still says something.
        let long = did("Bash", json!({"command": "x".repeat(200)})).unwrap();
        assert_eq!(long.chars().count(), 48);
        assert_eq!(did("Bash", json!({})).as_deref(), Some("Ran a command"));
        assert_eq!(did("Task", json!({"subagent_type": "Explore", "prompt": "find it"})).as_deref(), Some("Ran the Explore subagent"));
        assert_eq!(did("Agent", json!({})).as_deref(), Some("Ran a subagent"));
        // The step is told after it was taken, not before.
        assert_eq!(
            said(json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}})),
            state(AgentState::Working, None)
        );
    }

    #[test]
    fn claude_starting_and_stopping_a_helper_is_told_of_it_and_the_agent_is_as_it_was() {
        assert_eq!(
            said(json!({"hook_event_name": "SubagentStart", "agent_id": "agent-abc", "agent_type": "Explore"})),
            Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id: "agent-abc".into(),
                    name: Some("Explore".into()),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        assert_eq!(
            said(json!({
                "hook_event_name": "SubagentStop",
                "agent_id": "agent-abc",
                "agent_type": "Explore",
                "last_assistant_message": "Found it in parser.rs",
            })),
            Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id: "agent-abc".into(),
                    name: Some("Explore".into()),
                    activity: Some("Found it in parser.rs".into()),
                    done: true,
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        // Without an id of a helper there is nobody to tell of. (Claude Code
        // stops some agents of its own, which no one asked for, so as well.)
        assert_eq!(said(json!({"hook_event_name": "SubagentStart", "agent_type": "Explore"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "SubagentStop", "agent_id": "  "})), Verdict::Nothing);
    }

    #[test]
    fn what_a_helper_found_is_put_to_the_agent_as_a_prompt_and_is_no_task() {
        // As Claude Code 2.1 does it.
        let prompt = "<agent-message from=\"a5bdb53e157806d94\">\n[Subagent hand-back] The text below is the final \
            report of a subagent this session delegated to. The report follows:\n  Contents of /tmp/work: three \
            files.\n  \n  1. a.txt\n</agent-message>\n";
        assert_eq!(
            said(json!({"hook_event_name": "UserPromptSubmit", "prompt": prompt})),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                subagent: Some(SubagentNote {
                    id: "a5bdb53e157806d94".into(),
                    activity: Some("Contents of /tmp/work: three files.".into()),
                    done: true,
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        // One without a report, or without who it is from, is no task either.
        let Verdict::Say(bare) = said(json!({"hook_event_name": "UserPromptSubmit", "prompt": "<agent-message>\nhi"})) else {
            panic!("it says");
        };
        assert_eq!((bare.task, bare.state), (None, Some(AgentState::Working)));
        assert_eq!(bare.subagent.map(|note| (note.id, note.activity)), Some((String::new(), None)));
        // What the user types is a task, whatever it looks like.
        let Verdict::Say(typed) = said(json!({"hook_event_name": "UserPromptSubmit", "prompt": "what is <agent-message> in html"}))
        else {
            panic!("it says");
        };
        assert_eq!(typed.task.as_deref(), Some("what is <agent-message> in html"));
        assert_eq!(typed.subagent, None);
    }

    #[test]
    fn a_tool_that_a_helper_used_is_a_step_of_the_helper_and_not_of_the_agent() {
        let told = said(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Read",
            "tool_input": {"file_path": "/src/main.rs"},
            "agent_id": "agent-abc",
            "agent_type": "Explore",
        }));
        assert_eq!(
            told,
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                subagent: Some(SubagentNote {
                    id: "agent-abc".into(),
                    name: Some("Explore".into()),
                    activity: Some("Read main.rs".into()),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        // Before the tool is done, nothing is said of what it was.
        let Verdict::Say(before) = said(json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Read",
            "agent_id": "agent-abc",
        })) else {
            panic!("it says");
        };
        assert_eq!(before.activity, None);
        assert_eq!(before.subagent.unwrap().activity, None);
        // The agent's own are the agent's, as ever.
        let Verdict::Say(own) = said(json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": "x.rs"}}))
        else {
            panic!("it says");
        };
        assert_eq!((own.activity.as_deref(), own.subagent), (Some("Read x.rs"), None));
    }

    #[test]
    fn what_the_extensions_say_of_a_helper_is_told_by_its_session() {
        let said = |report: Value| warp(&report);
        assert_eq!(
            said(json!({
                "event": "subagent_start",
                "agent": "opencode",
                "session_id": "ses_child",
                "name": "explore",
                "query": "find the parser",
            })),
            Verdict::Say(Told {
                agent: Some("OpenCode".into()),
                subagent: Some(SubagentNote {
                    id: "ses_child".into(),
                    name: Some("explore".into()),
                    task: Some("find the parser".into()),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        let Verdict::Say(step) = said(json!({"event": "subagent_step", "session_id": "ses_child", "tool_name": "read"})) else {
            panic!("it says");
        };
        let note = step.subagent.unwrap();
        assert!(!note.done && note.activity.is_some());
        let Verdict::Say(stop) =
            said(json!({"event": "subagent_stop", "session_id": "ses_child", "response": "It is in parser.rs"}))
        else {
            panic!("it says");
        };
        let note = stop.subagent.unwrap();
        assert!(note.done);
        assert_eq!(note.activity.as_deref(), Some("It is in parser.rs"));
        // What the agent says of itself is not changed by any of it.
        assert_eq!(stop.state, None);
        assert_eq!(said(json!({"event": "subagent_start"})), Verdict::Nothing);
    }

    #[test]
    fn the_session_an_agent_is_in_is_told_with_what_it_does_and_not_with_what_a_helper_does() {
        let said_with = |report: Value| with_session(claude(&report), &report);
        // Every agent says it, by one name or another.
        for key in ["session_id", "sessionId"] {
            let mut report = json!({"hook_event_name": "UserPromptSubmit", "prompt": "hi"});
            report[key] = json!("0b1c-22_x");
            let Verdict::Say(told) = with_session(claude(&report), &report) else { panic!("it says") };
            assert_eq!(told.session.as_deref(), Some("0b1c-22_x"), "{key}");
        }
        // Not what a helper of it says, which may be a session of its own...
        let Verdict::Say(told) = said_with(json!({
            "hook_event_name": "SubagentStart", "agent_id": "a1", "session_id": "parent"
        })) else {
            panic!("it says")
        };
        assert_eq!(told.session, None);
        // ...nor what is not an id, which is typed into a shell to go back to it.
        for bad in ["a b", "x;rm -rf ~", "", "$(id)"] {
            let report = json!({"hook_event_name": "Stop", "session_id": bad});
            let Verdict::Say(told) = with_session(claude(&report), &report) else { panic!("it says") };
            assert_eq!(told.session, None, "{bad:?}");
        }
        // A session that ends is not told of: nothing is the word.
        let report = json!({"hook_event_name": "SessionEnd", "session_id": "gone"});
        assert_eq!(with_session(claude(&report), &report), Verdict::Clear);
    }

    #[test]
    fn the_session_that_cursor_agent_is_in_reaches_the_pane_with_what_it_does_and_is_the_one_to_go_back_to() {
        let id = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
        // What the installed Cursor Agent puts in every report: the common fields, with `session_id` the conversation's.
        let report = |event: &str| {
            json!({
                "conversation_id": id, "session_id": id, "generation_id": "g-1", "model": "composer", "hook_event_name": event,
                "cursor_version": "2026.10.01", "workspace_roots": ["/w/app"], "user_email": null, "transcript_path": null,
                "prompt": "fix it", "command": "ls", "file_path": "/w/app/a.rs", "tool_name": "Shell", "status": "completed",
            })
        };
        for event in ["beforeSubmitPrompt", "postToolUse", "afterShellExecution", "afterFileEdit", "stop"] {
            let report = report(event);
            let Verdict::Say(told) = with_session(cursor(&report), &report) else { panic!("{event} says something") };
            assert_eq!(told.session.as_deref(), Some(id), "{event}");
            // The way a report is run when it goes through Claude Code's settings, which Cursor reads too.
            let Verdict::Say(through) = with_session(claude(&report), &report) else { panic!("{event} says something") };
            assert_eq!(through, told, "{event}");
        }
        // An older Cursor Agent tells the conversation alone, and that is the session as well.
        let older = json!({"hook_event_name": "beforeSubmitPrompt", "conversation_id": "c-1_x", "prompt": "go"});
        let Verdict::Say(told) = with_session(cursor(&older), &older) else { panic!("it says") };
        assert_eq!((told.session.as_deref(), told.state), (Some("c-1_x"), Some(AgentState::Working)));
        // When it says both, the session is the one it calls so.
        let both = json!({"hook_event_name": "stop", "conversation_id": "c-2", "session_id": "s-2", "status": "completed"});
        let Verdict::Say(told) = with_session(cursor(&both), &both) else { panic!("it says") };
        assert_eq!(told.session.as_deref(), Some("s-2"));
        // A helper's report is not the agent's: it may be a session of its own.
        let helper = json!({"hook_event_name": "subagentStart", "conversation_id": "c-1", "session_id": "c-1", "subagent_id": "a1", "task": "look"});
        let Verdict::Say(told) = with_session(cursor(&helper), &helper) else { panic!("it says") };
        assert_eq!(told.session, None);
        // What is not an id is not typed into a shell to go back to it, from either field.
        for bad in ["a b", "x;rm -rf ~", "", "$(id)", "a/b"] {
            for key in ["session_id", "conversation_id"] {
                let mut report = json!({"hook_event_name": "stop", "status": "completed"});
                report[key] = json!(bad);
                let Verdict::Say(told) = with_session(cursor(&report), &report) else { panic!("it says") };
                assert_eq!(told.session, None, "{key} {bad:?}");
            }
        }
        // Where the session ends or begins there is nothing to say, as for the others.
        let begins = report("sessionStart");
        assert_eq!(with_session(cursor(&begins), &begins), Verdict::Clear);
    }

    #[test]
    fn claude_asking_is_waiting_with_its_words() {
        assert_eq!(
            said(json!({
                "hook_event_name": "Notification",
                "notification_type": "permission_prompt",
                "message": "Claude needs your permission to use Bash",
            })),
            state(AgentState::Waiting, Some("Claude needs your permission to use Bash"))
        );
        // An older Claude has no type: any notification is it asking.
        assert_eq!(
            said(json!({"hook_event_name": "Notification", "message": "Claude is waiting"})),
            state(AgentState::Waiting, Some("Claude is waiting"))
        );
        // It is told as the dialog is about to be shown, with what the tool is given.
        for (input, said_so) in [
            (json!({"command": "cargo test --workspace\nrm x"}), "Wants to run cargo test --workspace"),
            (json!({}), "Wants to run a command"),
        ] {
            assert_eq!(
                said(json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": input})),
                state(AgentState::Waiting, Some(said_so))
            );
        }
        for (tool, input, said_so) in [
            ("Edit", json!({"file_path": "/work/src/main.rs"}), "Wants to edit main.rs"),
            ("Write", json!({"file_path": "/work/notes.md"}), "Wants to write notes.md"),
            ("Read", json!({"file_path": "/etc/hosts"}), "Wants to read hosts"),
            ("WebFetch", json!({"url": "https://docs.rs/serde/latest"}), "Wants to fetch docs.rs"),
            ("WebSearch", json!({"query": "x"}), "Wants to search the web"),
            ("mcp__fs__read", json!({}), "Wants to use fs read"),
            // A tool without what it is given says what it is.
            ("Edit", json!({}), "Wants to use Edit"),
        ] {
            assert_eq!(
                said(json!({"hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input})),
                state(AgentState::Waiting, Some(said_so)),
                "{tool}"
            );
        }
        assert_eq!(
            said(json!({"hook_event_name": "PermissionRequest"})),
            state(AgentState::Waiting, Some("Wants a permission"))
        );
        // A reminder after the turn, and a login, are not asking.
        for kind in ["idle_prompt", "auth_success"] {
            assert_eq!(
                said(json!({"hook_event_name": "Notification", "notification_type": kind})),
                Verdict::Nothing
            );
        }
    }

    #[test]
    fn claude_stopping_is_done_or_failed() {
        assert_eq!(
            said(json!({"hook_event_name": "Stop", "stop_hook_active": false})),
            state(AgentState::Done, None)
        );
        assert_eq!(
            said(json!({"hook_event_name": "Stop", "last_assistant_message": "All green."})),
            state(AgentState::Done, Some("All green."))
        );
        assert_eq!(
            said(json!({"hook_event_name": "StopFailure", "error": "rate limit"})),
            state(AgentState::Error, Some("rate limit"))
        );
        assert_eq!(
            said(json!({"hook_event_name": "StopFailure"})),
            state(AgentState::Error, None)
        );
    }

    #[test]
    fn claude_sessions_clear_the_word() {
        assert_eq!(said(json!({"hook_event_name": "SessionEnd"})), Verdict::Clear);
        assert_eq!(
            said(json!({"hook_event_name": "SessionStart", "source": "startup"})),
            Verdict::Clear
        );
        assert_eq!(
            said(json!({"hook_event_name": "SessionStart", "source": "compact"})),
            Verdict::Nothing
        );
    }

    #[test]
    fn what_is_not_understood_is_left_alone() {
        assert_eq!(said(json!({})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "SomethingNew"})), Verdict::Nothing);
        assert_eq!(said(json!([1, 2])), Verdict::Nothing);
        assert_eq!(codex(&json!({"type": "something-else"})), Verdict::Nothing);
        assert_eq!(codex(&json!("text")), Verdict::Nothing);
    }

    #[test]
    fn codex_turn_complete_is_done_with_what_it_said() {
        assert_eq!(
            codex(&json!({
                "type": "agent-turn-complete",
                "thread-id": "abc",
                "turn-id": "1",
                "cwd": "/tmp",
                "input-messages": ["fix it"],
                "last-assistant-message": "Fixed the test.",
            })),
            Verdict::Say(Told {
                state: Some(AgentState::Done),
                message: Some("Fixed the test.".into()),
                task: Some("fix it".into()),
                activity: None,
                agent: None,
                subagent: None,
                session: None,
                act: None,
            })
        );
        assert_eq!(
            codex(&json!({"type": "agent-turn-complete"})),
            state(AgentState::Done, None)
        );
    }

    #[test]
    fn the_settings_that_are_printed_are_valid() {
        let settings: Value = serde_json::from_str(&claude_settings()).unwrap();
        let hooks = settings["hooks"].as_object().unwrap();
        assert_eq!(hooks.len(), CLAUDE_EVENTS.len());
        assert!(hooks.contains_key("SubagentStart") && hooks.contains_key("SubagentStop"));
        for (event, entry) in hooks {
            let command = entry[0]["hooks"][0]["command"].as_str().unwrap();
            assert!(command.contains("hook claude"), "{event}");
            assert_eq!(entry[0]["hooks"][0]["type"], "command");
        }
        let settings: Value = serde_json::from_str(&codex_settings()).unwrap();
        let hooks = settings["hooks"].as_object().unwrap();
        assert_eq!(hooks.keys().map(String::as_str).collect::<Vec<_>>(), CODEX_EVENTS);
        for (event, entry) in hooks {
            assert_eq!(entry[0]["hooks"][0], codex_hook(), "{event}");
            assert!(entry[0]["hooks"][0]["command"].as_str().unwrap().contains("hook codex"), "{event}");
        }
        // Codex lets a hook take ten minutes unless told: Cursio's say how long.
        assert_eq!(codex_hook()["timeout"], CODEX_TIMEOUT);
    }

    // What Codex 0.160 really sent a hook, from a run of it: the same
    // fields as Claude Code's, and its own names for what it uses.
    fn real(event: &str) -> Value {
        let mut report = json!({
            "session_id": "01a116de-20ee-7c10-acd5-216bcb088237",
            "transcript_path": "/tmp/codex/sessions/rollout.jsonl",
            "cwd": "/private/tmp/work",
            "model": "gpt-6.1-sol",
            "permission_mode": "default",
        });
        // Only what happens in a turn says which turn.
        if !matches!(event, "SessionStart" | "SessionEnd") {
            report["turn_id"] = json!("01a116de-215e-7bc0-960c-ebfae1ca6082");
        }
        let extra = match event {
            "SessionStart" => json!({ "hook_event_name": event, "source": "startup" }),
            "UserPromptSubmit" => json!({
                "hook_event_name": event,
                "prompt": "Run the shell command: echo hello. Then reply with exactly: done",
            }),
            "PostToolUse" => json!({
                "hook_event_name": event,
                "tool_name": "Bash",
                "tool_input": { "command": "echo hello" },
                "tool_response": "hello\n",
                "tool_use_id": "exec-193ab019-8524-4d52-b8e5-3150f829adea",
            }),
            "ApplyPatch" => json!({
                "hook_event_name": "PostToolUse",
                "tool_name": "apply_patch",
                "tool_input": {
                    "command": "*** Begin Patch\n*** Add File: /private/tmp/work/note.txt\n+hi\n*** End Patch",
                },
                "tool_response": "Exit code: 0\nOutput:\nSuccess. Updated the following files:\nA /private/tmp/work/note.txt\n",
            }),
            "Stop" => json!({ "hook_event_name": event, "stop_hook_active": false, "last_assistant_message": "done" }),
            "SessionEnd" => json!({ "hook_event_name": event, "reason": "other" }),
            other => panic!("{other}"),
        };
        for (key, value) in extra.as_object().unwrap() {
            report[key] = value.clone();
        }
        report
    }

    #[test]
    fn codex_hooks_say_what_claudes_say() {
        assert_eq!(codex(&real("SessionStart")), Verdict::Clear);
        assert_eq!(codex(&real("SessionEnd")), Verdict::Clear);
        assert_eq!(
            codex(&real("UserPromptSubmit")),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: Some("Run the shell command: echo hello. Then reply with exactly: done".into()),
                ..Told::default()
            })
        );
        assert_eq!(
            codex(&real("PostToolUse")),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                activity: Some("Ran echo hello".into()),
                ..Told::default()
            })
        );
        assert_eq!(codex(&real("Stop")), state(AgentState::Done, Some("done")));
        // Escape in the middle of a turn: no `Stop` comes, `Interrupt` does.
        assert_eq!(
            codex(&json!({ "hook_event_name": "Interrupt", "session_id": "x", "turn_id": "y" })),
            state(AgentState::Done, Some("Interrupted"))
        );
    }

    #[test]
    fn codex_patches_are_told_by_the_files() {
        let did = |patch: &str| match codex(&json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "apply_patch",
            "tool_input": { "command": patch },
        })) {
            Verdict::Say(told) => told.activity,
            other => panic!("{other:?}"),
        };
        assert_eq!(did("*** Begin Patch\n*** Add File: /a/b/note.txt\n+hi\n*** End Patch").as_deref(), Some("Wrote note.txt"));
        assert_eq!(did("*** Begin Patch\n*** Update File: src/lib.rs\n@@\n-a\n+b\n*** End Patch").as_deref(), Some("Edited lib.rs"));
        assert_eq!(did("*** Begin Patch\n*** Delete File: old.rs\n*** End Patch").as_deref(), Some("Deleted old.rs"));
        assert_eq!(
            did("*** Begin Patch\n*** Update File: a.rs\n*** Add File: b.rs\n*** Delete File: c.rs\n*** End Patch").as_deref(),
            Some("Edited 3 files")
        );
        assert_eq!(did("not a patch").as_deref(), Some("Edited files"));
        assert_eq!(real("ApplyPatch")["tool_name"], "apply_patch");
        assert_eq!(
            codex(&real("ApplyPatch")),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                activity: Some("Wrote note.txt".into()),
                ..Told::default()
            })
        );
    }

    #[test]
    fn codex_asking_is_waiting_with_its_reason_or_the_tool() {
        assert_eq!(
            codex(&json!({
                "hook_event_name": "PermissionRequest",
                "tool_name": "Bash",
                "tool_input": { "command": "touch /etc/x", "description": "Do you want to allow writing outside the workspace?" },
            })),
            state(AgentState::Waiting, Some("Do you want to allow writing outside the workspace?"))
        );
        assert_eq!(
            codex(&json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}})),
            state(AgentState::Waiting, Some("Wants to use Bash"))
        );
        assert_eq!(
            codex(&json!({"hook_event_name": "PermissionRequest", "tool_name": "mcp__fs__read", "tool_input": {"description": " "}})),
            state(AgentState::Waiting, Some("Wants to use mcp__fs__read"))
        );
        assert_eq!(
            codex(&json!({"hook_event_name": "PermissionRequest"})),
            state(AgentState::Waiting, Some("Wants a permission"))
        );
        // What a Codex of the future has, and this does not know, is left.
        assert_eq!(codex(&json!({"hook_event_name": "SomethingNew"})), Verdict::Nothing);
        assert_eq!(codex(&json!({"hook_event_name": "SubagentStop"})), Verdict::Nothing);
    }

    /// What the agents run does nothing, and succeeds, where there is no Cursio:
    /// the same settings are used on every machine.
    #[test]
    fn the_hooks_are_harmless_outside_cursio() {
        let settings: Value = serde_json::from_str(&claude_settings()).unwrap();
        let command = settings["hooks"]["Stop"][0]["hooks"][0]["command"].as_str().unwrap().to_string();
        let status = std::process::Command::new("sh")
            .args(["-c", &command])
            .env_remove("CURSIO_BIN")
            .stdin(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());

        let settings: Value = serde_json::from_str(&codex_settings()).unwrap();
        let command = settings["hooks"]["Stop"][0]["hooks"][0]["command"].as_str().unwrap().to_string();
        let status = std::process::Command::new("sh")
            .args(["-c", &command])
            .env_remove("CURSIO_BIN")
            .stdin(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// What omp, and the extensions Cursio puts in pi and OpenCode, say in
    /// Warp's way: the events are those of the reports that omp itself
    /// prints (`src/modes/warp-events.ts` in omp 18).
    #[test]
    fn what_agents_report_in_warps_way_is_their_state() {
        let said = |event: &str, more: Value| {
            let mut report = json!({"v": 1, "agent": "omp", "event": event, "session_id": "s", "cwd": "/w", "project": "w"});
            for (key, value) in more.as_object().into_iter().flatten() {
                report[key] = value.clone();
            }
            warp(&report)
        };
        let told = |state: AgentState, message: Option<&str>, task: Option<&str>, activity: Option<&str>| {
            Verdict::Say(Told {
                state: Some(state),
                message: message.map(str::to_string),
                task: task.map(str::to_string),
                activity: activity.map(str::to_string),
                agent: Some("omp".to_string()),
                subagent: None,
                session: None,
                act: None,
            })
        };
        // A turn begins with what the user asked.
        assert_eq!(
            said("prompt_submit", json!({"query": "fix the build"})),
            told(AgentState::Working, None, Some("fix the build"), None)
        );
        // A tool that is done says the agent is at work, and what it did.
        assert_eq!(said("tool_complete", json!({"tool_name": "bash"})), told(AgentState::Working, None, None, Some("Used bash")));
        assert_eq!(said("tool_complete", json!({})), told(AgentState::Working, None, None, None));
        // It stops for the user in two ways, and goes on when the user has said.
        assert_eq!(
            said("permission_request", json!({"tool_name": "bash", "summary": "omp wants to run bash"})),
            told(AgentState::Waiting, Some("omp wants to run bash"), None, None)
        );
        assert_eq!(
            said("permission_request", json!({"tool_name": "bash"})),
            told(AgentState::Waiting, Some("Wants to use bash"), None, None)
        );
        assert_eq!(said("permission_request", json!({})), told(AgentState::Waiting, Some("Wants a permission"), None, None));
        assert_eq!(
            said("question_asked", json!({"summary": "Waiting for your answer"})),
            told(AgentState::Waiting, Some("Waiting for your answer"), None, None)
        );
        assert_eq!(said("question_asked", json!({})), told(AgentState::Waiting, Some("Has a question"), None, None));
        assert_eq!(said("permission_replied", json!({})), told(AgentState::Working, None, None, None));
        // The turn ends with what it answered, or with what went wrong.
        assert_eq!(
            said("stop", json!({"query": "fix the build", "response": "Done: the build passes."})),
            told(AgentState::Done, Some("Done: the build passes."), None, None)
        );
        assert_eq!(said("stop", json!({"response": ""})), told(AgentState::Done, None, None, None));
        assert_eq!(
            said("stop_failure", json!({"response": "rate limited", "error_type": "error"})),
            told(AgentState::Error, Some("rate limited"), None, None)
        );
        assert_eq!(said("stop_failure", json!({"error_type": "aborted"})), told(AgentState::Error, Some("aborted"), None, None));
        assert_eq!(said("stop_failure", json!({})), told(AgentState::Error, None, None, None), "nothing said of why: `Failed` says it");
        // A session beginning, a reminder, and what is not known are not news.
        for event in ["session_start", "idle_prompt", "something_new"] {
            assert_eq!(said(event, json!({})), Verdict::Nothing, "{event}");
        }
        assert_eq!(warp(&json!({"agent": "omp"})), Verdict::Nothing);
        assert_eq!(warp(&json!("text")), Verdict::Nothing);
        // An agent that does not name itself is the program in the pane.
        assert_eq!(
            warp(&json!({"event": "stop"})),
            Verdict::Say(Told { state: Some(AgentState::Done), ..Told::default() })
        );
        // Extended warp aliases (user_prompt_submit, pre_tool_use, post_tool_use with args, notification).
        assert_eq!(
            said("user_prompt_submit", json!({"prompt": "run tests"})),
            told(AgentState::Working, None, Some("run tests"), None)
        );
        assert_eq!(
            said("pre_tool_use", json!({"tool_name": "bash"})),
            told(AgentState::Working, None, None, None)
        );
        assert_eq!(
            said("post_tool_use", json!({"tool_name": "bash", "tool_input": {"command": "cargo test"}})),
            told(AgentState::Working, None, None, Some("Ran cargo test"))
        );
        assert_eq!(
            said("notification", json!({"summary": "Approve deploy?"})),
            told(AgentState::Waiting, Some("Approve deploy?"), None, None)
        );
        assert_eq!(
            said("notification", json!({"notification_type": "idle_prompt"})),
            Verdict::Nothing
        );
    }

    #[test]
    fn status_wants_a_state_a_pane_and_a_server() {
        assert_eq!(status_command(&[]), 2);
        assert_eq!(status_command(&["sleepy".to_string()]), 2);
        assert_eq!(status_command(&["done".to_string(), "--pane".to_string()]), 2);
    }

    // ---- Gemini CLI, Cursor Agent and Grok ------------------------------------------

    fn said_by(read: fn(&Value) -> Verdict, report: Value) -> Verdict {
        read(&report)
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
    }

    #[test]
    fn gemini_works_waits_and_answers() {
        let said = |report: Value| said_by(gemini, report);
        assert_eq!(
            said(json!({"hook_event_name": "BeforeAgent", "prompt": "fix the build"})),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: Some("fix the build".into()),
                ..Told::default()
            })
        );
        // A tool is told of once it is done, with what it did.
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "run_shell_command", "tool_input": {"command": "cargo test\nmore"}})),
            working_at("Ran cargo test")
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "read_file", "tool_input": {"file_path": "/src/main.rs"}})),
            working_at("Read main.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "replace", "tool_input": {"file_path": "/src/lib.rs"}})),
            working_at("Edited lib.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "google_web_search", "tool_input": {"query": "rust"}})),
            working_at("Searched the web")
        );
        // Before the tool is only work: it may be asked about next.
        assert_eq!(
            said(json!({"hook_event_name": "BeforeTool", "tool_name": "run_shell_command"})),
            state(AgentState::Working, None)
        );
        assert_eq!(
            said(json!({"hook_event_name": "Notification", "notification_type": "ToolPermission", "message": "Allow ls?"})),
            state(AgentState::Waiting, Some("Allow ls?"))
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterAgent", "prompt": "q", "prompt_response": "All green."})),
            state(AgentState::Done, Some("All green."))
        );
        assert_eq!(said(json!({"hook_event_name": "AfterAgent"})), state(AgentState::Done, None));
        for source in ["startup", "resume", "clear"] {
            assert_eq!(said(json!({"hook_event_name": "SessionStart", "source": source})), Verdict::Clear);
        }
        assert_eq!(said(json!({"hook_event_name": "SessionEnd", "reason": "exit"})), Verdict::Clear);
        assert_eq!(said(json!({"hook_event_name": "PreCompress"})), Verdict::Nothing);
        assert_eq!(said(json!({"prompt": "no event"})), Verdict::Nothing);
    }

    #[test]
    fn cursor_works_and_is_done_and_says_what_it_did() {
        let said = |report: Value| said_by(cursor, report);
        assert_eq!(
            said(json!({"hook_event_name": "beforeSubmitPrompt", "prompt": "fix it", "attachments": []})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix it".into()), ..Told::default() })
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "Shell", "tool_input": {"command": "npm test"}})),
            working_at("Ran npm test")
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "Read", "tool_input": {"path": "/a/b.rs"}})),
            working_at("Read b.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "Delete", "tool_input": {"path": "/a/old.rs"}})),
            working_at("Deleted old.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "MCP:linear_list"})),
            working_at("Used linear_list")
        );
        assert_eq!(said(json!({"hook_event_name": "afterShellExecution", "command": "ls -la", "output": "x"})), working_at("Ran ls -la"));
        assert_eq!(said(json!({"hook_event_name": "afterFileEdit", "file_path": "/p/q.rs", "edits": []})), working_at("Edited q.rs"));
        assert_eq!(said(json!({"hook_event_name": "stop", "status": "completed", "loop_count": 0})), state(AgentState::Done, None));
        assert_eq!(
            said(json!({"hook_event_name": "stop", "status": "aborted"})),
            state(AgentState::Done, Some("Interrupted"))
        );
        assert_eq!(
            said(json!({"hook_event_name": "stop", "status": "error"})),
            state(AgentState::Error, None)
        );
        assert_eq!(said(json!({"hook_event_name": "sessionStart", "session_id": "s"})), Verdict::Clear);
        assert_eq!(said(json!({"hook_event_name": "sessionEnd", "reason": "completed"})), Verdict::Clear);
        // What is not told of, and what is not Cursor's.
        assert_eq!(said(json!({"hook_event_name": "preCompact"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "Stop"})), Verdict::Nothing);
    }

    #[test]
    fn cursor_says_which_helper_by_what_it_was_asked() {
        let started = cursor(&json!({
            "hook_event_name": "subagentStart", "subagent_id": "abc", "subagent_type": "explore",
            "task": "Look at the auth flow"
        }));
        let ended = cursor(&json!({
            "hook_event_name": "subagentStop", "status": "completed", "subagent_type": "explore",
            "task": "Look at the auth flow", "summary": "It is in auth.rs"
        }));
        let (Verdict::Say(started), Verdict::Say(ended)) = (started, ended) else { panic!() };
        let (started, ended) = (started.subagent.unwrap(), ended.subagent.unwrap());
        assert_eq!(started.id, ended.id, "the end has no number of its own: the task is what it is known by");
        assert_eq!(started.name.as_deref(), Some("explore"));
        assert!(!started.done && ended.done);
        assert_eq!(ended.activity.as_deref(), Some("It is in auth.rs"));
    }

    #[test]
    fn a_helper_of_cursors_alone_leaves_the_agent_as_it_was() {
        for event in ["subagentStart", "subagentStop"] {
            let Verdict::Say(told) = cursor(&json!({"hook_event_name": event, "task": "t", "subagent_type": "explore"})) else {
                panic!("{event}")
            };
            assert_eq!(told.state, None, "{event}");
        }
    }

    #[test]
    fn grok_works_waits_is_done_failed_or_stopped() {
        let said = |report: Value| said_by(grok, report);
        let event = |snake: &str, pascal: &str, more: Value| {
            let mut report = json!({"hookEventName": snake, "hook_event_name": pascal, "sessionId": "s", "cwd": "/w"});
            for (key, value) in more.as_object().unwrap() {
                report[key] = value.clone();
            }
            report
        };
        assert_eq!(
            said(event("user_prompt_submit", "UserPromptSubmit", json!({"prompt": "fix it"}))),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix it".into()), ..Told::default() })
        );
        assert_eq!(
            said(event("post_tool_use", "PostToolUse", json!({"toolName": "run_terminal_command", "toolInput": {"command": "npm test"}}))),
            working_at("Ran npm test")
        );
        assert_eq!(
            said(event("post_tool_use", "PostToolUse", json!({"toolName": "search_replace", "toolInput": {"file_path": "/a/x.rs"}}))),
            working_at("Edited x.rs")
        );
        assert_eq!(
            said(event("notification", "Notification", json!({"notificationType": "permission_prompt", "message": "Run rm?"}))),
            state(AgentState::Waiting, Some("Run rm?"))
        );
        // A reminder after the turn is over is not news.
        for kind in ["idle_prompt", "task_complete"] {
            assert_eq!(said(event("notification", "Notification", json!({"notificationType": kind}))), Verdict::Nothing, "{kind}");
        }
        assert_eq!(
            said(event("stop", "Stop", json!({"reason": "end_turn", "lastAssistantMessage": "All done."}))),
            state(AgentState::Done, Some("All done."))
        );
        assert_eq!(said(event("stop", "Stop", json!({}))), state(AgentState::Done, None));
        // The Stop that comes as the session ends is not a turn that ended.
        assert_eq!(said(event("stop", "Stop", json!({"reason": "shutdown"}))), Verdict::Nothing);
        assert_eq!(
            said(event("stop_failure", "StopFailure", json!({"error": "rate_limit", "errorDetails": "Too many requests"}))),
            state(AgentState::Error, Some("Too many requests"))
        );
        assert_eq!(said(event("stop_failure", "StopFailure", json!({"error": "unknown"}))), state(AgentState::Error, Some("unknown")));
        for (reason, said_of_it) in [
            ("user_interrupt", "Interrupted"),
            ("permission_rejected", "A tool was declined"),
            ("max_turns", "Reached its turn limit"),
            ("something_new", "Stopped"),
        ] {
            assert_eq!(
                said(event("stop_cancelled", "StopCancelled", json!({"reason": reason}))),
                state(AgentState::Done, Some(said_of_it)),
                "{reason}"
            );
        }
        assert_eq!(said(event("session_start", "SessionStart", json!({"source": "startup"}))), Verdict::Clear);
        assert_eq!(said(event("session_end", "SessionEnd", json!({}))), Verdict::Clear);
        // Told by its own name for the event only, it is the same.
        assert_eq!(
            said(json!({"hookEventName": "user_prompt_submit", "prompt": "go"})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("go".into()), ..Told::default() })
        );
        assert_eq!(said(json!({"hookEventName": "pre_compact"})), Verdict::Nothing);
    }

    #[test]
    fn grok_tells_of_its_helpers_and_not_as_if_they_were_it() {
        let said = |report: Value| said_by(grok, report);
        let (Verdict::Say(started), Verdict::Say(step), Verdict::Say(ended)) = (
            said(json!({"hook_event_name": "SubagentStart", "subagentType": "explore"})),
            said(json!({"hook_event_name": "PostToolUse", "subagentType": "explore", "toolName": "read_file", "toolInput": {"path": "/a/b.rs"}})),
            said(json!({"hook_event_name": "SubagentStop", "subagentType": "explore", "lastAssistantMessage": "Found it"})),
        ) else {
            panic!()
        };
        assert_eq!(started.state, None, "a helper starting leaves the agent as it was");
        assert_eq!(step.state, Some(AgentState::Working), "a step of a helper says the agent is at work");
        assert_eq!(step.activity, None, "but it is the helper's step, not the agent's");
        assert_eq!(step.subagent.as_ref().and_then(|note| note.activity.as_deref()), Some("Read b.rs"));
        assert_eq!(ended.state, None);
        let ended = ended.subagent.unwrap();
        assert!(ended.done);
        assert_eq!(ended.id, started.subagent.unwrap().id);
        // What a helper's session ends with is not the end of the agent's turn.
        assert!(matches!(
            said(json!({"hook_event_name": "Stop", "subagentType": "explore", "lastAssistantMessage": "x"})),
            Verdict::Say(Told { state: None, subagent: Some(_), .. })
        ));
        assert_eq!(said(json!({"hook_event_name": "SessionEnd", "subagentType": "explore"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "StopCancelled", "subagentType": "explore", "reason": "user_interrupt"})), Verdict::Nothing);
    }

    #[test]
    fn what_cursor_and_grok_tell_of_the_hooks_of_claude_code_is_understood() {
        // Both read `~/.claude/settings.json` too, and the command in it is Claude Code's.
        assert_eq!(
            claude(&json!({"hook_event_name": "beforeSubmitPrompt", "conversation_id": "c", "prompt": "go"})),
            cursor(&json!({"hook_event_name": "beforeSubmitPrompt", "prompt": "go"}))
        );
        assert_eq!(
            claude(&json!({"hook_event_name": "stop", "conversation_id": "c", "status": "completed"})),
            state(AgentState::Done, None)
        );
        let from_grok = json!({
            "hookEventName": "stop", "hook_event_name": "Stop", "sessionId": "s", "lastAssistantMessage": "Done."
        });
        assert_eq!(claude(&from_grok), grok(&from_grok));
        assert_eq!(claude(&from_grok), state(AgentState::Done, Some("Done.")));
        // And the hooks of Cursor, which Grok reads.
        assert_eq!(cursor(&from_grok), grok(&from_grok));
        // What Claude Code tells is still as it was.
        assert_eq!(claude(&json!({"hook_event_name": "Stop", "last_assistant_message": "Ok"})), state(AgentState::Done, Some("Ok")));
    }

    #[test]
    fn gemini_and_cursor_are_answered_with_an_object_and_what_cannot_hold_anything_back_does_not() {
        assert_eq!(reply_of("gemini", None), Some("{}"));
        assert_eq!(reply_of("gemini", Some(&json!({"hook_event_name": "AfterAgent"}))), Some("{}"));
        assert_eq!(reply_of("cursor", Some(&json!({"hook_event_name": "beforeSubmitPrompt"}))), Some(r#"{"continue":true}"#));
        assert_eq!(reply_of("cursor", Some(&json!({"hook_event_name": "subagentStart"}))), Some(r#"{"permission":"allow"}"#));
        assert_eq!(reply_of("cursor", Some(&json!({"hook_event_name": "stop"}))), Some("{}"));
        assert_eq!(reply_of("cursor", None), Some("{}"));
        // Those that want nothing are given nothing.
        for agent in ["claude", "codex", "grok", "warp"] {
            assert_eq!(reply_of(agent, None), None, "{agent}");
        }
    }

    #[test]
    fn the_settings_for_gemini_cursor_and_grok_are_valid_and_the_commands_are_as_run() {
        let gemini: Value = serde_json::from_str(&gemini_settings()).unwrap();
        assert_eq!(gemini["hooks"].as_object().unwrap().len(), GEMINI_EVENTS.len());
        assert_eq!(gemini["hooks"]["AfterAgent"][0]["matcher"], "*");
        assert_eq!(gemini["hooks"]["AfterAgent"][0]["hooks"][0]["command"], run_for("gemini"));
        assert_eq!(gemini["hooks"]["AfterAgent"][0]["hooks"][0]["timeout"], GEMINI_TIMEOUT);
        let cursor: Value = serde_json::from_str(&cursor_settings()).unwrap();
        assert_eq!(cursor["version"], 1);
        assert_eq!(cursor["hooks"].as_object().unwrap().len(), CURSOR_EVENTS.len());
        assert_eq!(cursor["hooks"]["stop"][0]["command"], run_for("cursor"));
        let grok: Value = serde_json::from_str(&grok_settings()).unwrap();
        assert_eq!(grok["hooks"].as_object().unwrap().len(), GROK_EVENTS.len());
        assert_eq!(grok["hooks"]["Stop"][0]["hooks"][0]["command"], run_for("grok"));
        // Nothing among Cursor's can allow or refuse an action: what it tells is what has happened.
        for event in CURSOR_EVENTS {
            assert!(!event.starts_with("before") || event == "beforeSubmitPrompt", "{event}");
            assert!(!event.contains("preTool"), "{event}");
        }
        // Gemini wants an object on standard output from whoever runs the command.
        assert!(RUN_GEMINI.contains("echo '{}'"));
        // Every command is told for what it is: the pane's own program, or nothing.
        for command in [RUN_GEMINI, RUN_CURSOR, RUN_GROK] {
            assert!(command.contains("$CURSIO_BIN"), "{command}");
        }
    }

    #[test]
    fn what_other_agents_call_their_tools_is_said_the_way_claude_codes_are() {
        let did = |tool: &str, input: Value| other_step(tool, &input);
        assert_eq!(did("run_shell_command", json!({"command": "ls -la"})).as_deref(), Some("Ran ls -la"));
        assert_eq!(did("Shell", json!({"command": "ls"})).as_deref(), Some("Ran ls"));
        assert_eq!(did("Shell", json!({})).as_deref(), Some("Ran a command"));
        assert_eq!(did("write_file", json!({"file_path": "/x/notes.md"})).as_deref(), Some("Wrote notes.md"));
        assert_eq!(did("StrReplace", json!({"path": "/x/a.rs"})).as_deref(), Some("Edited a.rs"));
        assert_eq!(did("Grep", json!({"pattern": "TODO"})).as_deref(), Some("Searched for TODO"));
        assert_eq!(did("glob", json!({"pattern": "*.rs"})).as_deref(), Some("Searched for *.rs"));
        assert_eq!(did("web_fetch", json!({"url": "https://docs.rs/x/1"})).as_deref(), Some("Fetched docs.rs"));
        assert_eq!(did("Task", json!({"subagent_type": "explore"})).as_deref(), Some("Ran the explore subagent"));
        assert_eq!(did("spawn_subagent", json!({})).as_deref(), Some("Ran a subagent"));
        assert_eq!(did("write_todos", json!({})).as_deref(), Some("Updated the plan"));
        // A file that is not named has no step to say, and a tool that is not known is named.
        assert_eq!(did("read_file", json!({})), None);
        assert_eq!(did("linear__save_issue", json!({})).as_deref(), Some("Used linear save_issue"));
        let long = did("Shell", json!({"command": "x".repeat(200)})).unwrap();
        assert_eq!(long.chars().count(), 48);
    }

    #[test]
    fn grok_names_the_events_in_its_own_way() {
        assert_eq!(pascal("user_prompt_submit"), "UserPromptSubmit");
        assert_eq!(pascal("stop"), "Stop");
        assert_eq!(pascal("StopFailure"), "StopFailure");
        assert_eq!(pascal(""), "");
    }

    // ---- dsh ---------------------------------------------------------------------------

    #[test]
    fn dsh_works_asks_is_done_or_failed_in_the_words_of_the_others() {
        let said = |report: Value| said_by(dsh, report);
        assert_eq!(said(json!({"event": "running", "session_id": "s1"})), state(AgentState::Working, None));
        assert_eq!(said(json!({"event": "resumed"})), state(AgentState::Working, None));
        // What it was asked starts a turn, as it does for the others.
        assert_eq!(
            said(json!({"event": "prompt", "prompt": "fix the build"})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix the build".into()), ..Told::default() })
        );
        assert_eq!(said(json!({"event": "prompt", "prompt": "  "})), state(AgentState::Working, None));
        // It stops for the user: for a permission, in its own words when it has them, and for a question.
        assert_eq!(
            said(json!({"event": "waiting", "kind": "approval", "tool_name": "bash", "message": "run cargo publish"})),
            state(AgentState::Waiting, Some("run cargo publish"))
        );
        assert_eq!(
            said(json!({"event": "waiting", "kind": "approval", "tool_name": "bash"})),
            state(AgentState::Waiting, Some("Wants to use bash"))
        );
        assert_eq!(said(json!({"event": "waiting", "kind": "approval"})), state(AgentState::Waiting, None));
        assert_eq!(
            said(json!({"event": "waiting", "kind": "question", "message": "Which branch?"})),
            state(AgentState::Waiting, Some("Which branch?"))
        );
        assert_eq!(said(json!({"event": "waiting", "kind": "question"})), state(AgentState::Waiting, Some("Has a question")));
        // The turn is over: with what it answered, or with what went wrong.
        assert_eq!(said(json!({"event": "done", "message": "Fixed it."})), state(AgentState::Done, Some("Fixed it.")));
        assert_eq!(said(json!({"event": "done"})), state(AgentState::Done, None));
        assert_eq!(said(json!({"event": "error", "message": "rate limited"})), state(AgentState::Error, Some("rate limited")));
        assert_eq!(said(json!({"event": "error"})), state(AgentState::Error, None));
    }

    #[test]
    fn dsh_steps_are_said_as_the_others_say_them() {
        let said = |tool: &str, input: Value| said_by(dsh, json!({"event": "tool", "tool_name": tool, "tool_input": input}));
        assert_eq!(said("bash", json!({"command": "cargo test --release"})), working_at("Ran cargo test --release"));
        assert_eq!(said("pwsh", json!({"command": "dir"})), working_at("Ran dir"));
        assert_eq!(said("read", json!({"path": "/w/src/main.rs"})), working_at("Read main.rs"));
        assert_eq!(said("write", json!({"file_path": "/w/notes.md"})), working_at("Wrote notes.md"));
        assert_eq!(said("edit", json!({"path": "/w/src/lib.rs"})), working_at("Edited lib.rs"));
        assert_eq!(said("grep", json!({"pattern": "TODO"})), working_at("Searched for TODO"));
        assert_eq!(said("glob", json!({"pattern": "**/*.rs"})), working_at("Searched for **/*.rs"));
        assert_eq!(said("web_fetch", json!({"url": "https://example.com/a/b"})), working_at("Fetched example.com"));
        assert_eq!(said("web_search", json!({})), working_at("Searched the web"));
        assert_eq!(said("todo_write", json!({})), working_at("Updated the plan"));
        // One tool for looking at, making and changing a file: what it does is the `command`.
        assert_eq!(said("str_replace_editor", json!({"command": "view", "path": "/w/a.py"})), working_at("Read a.py"));
        assert_eq!(said("str_replace_editor", json!({"command": "create", "path": "/w/a.py"})), working_at("Wrote a.py"));
        assert_eq!(said("str_replace_editor", json!({"command": "str_replace", "path": "/w/a.py"})), working_at("Edited a.py"));
        assert_eq!(said("skill", json!({})), working_at("Used skill"));
        // No tool named is no step to say, but still at work.
        assert_eq!(said_by(dsh, json!({"event": "tool"})), state(AgentState::Working, None));
    }

    #[test]
    fn dsh_clears_the_pane_when_a_session_begins_and_says_nothing_of_what_it_does_not_know() {
        let said = |report: Value| said_by(dsh, report);
        for source in ["startup", "resume", "clear"] {
            assert_eq!(said(json!({"event": "session-start", "source": source})), Verdict::Clear, "{source}");
        }
        assert_eq!(said(json!({"event": "session-start"})), Verdict::Clear);
        assert_eq!(said(json!({"event": "session-start", "source": "compact"})), Verdict::Nothing);
        for odd in [json!({}), json!({"event": "mystery"}), json!({"event": 3}), json!("running"), json!(null)] {
            assert_eq!(said(odd.clone()), Verdict::Nothing, "{odd}");
        }
    }

    #[test]
    fn dsh_says_which_session_it_is_in_and_its_own_command_is_known() {
        // The session is added to what it says, the way it is for every agent.
        let report = json!({"event": "running", "session_id": "1f2e3d4c-aaaa-bbbb-cccc-0123456789ab", "cwd": "/w"});
        let Verdict::Say(told) = with_session(dsh(&report), &report) else { panic!("said something") };
        assert_eq!(told.session.as_deref(), Some("1f2e3d4c-aaaa-bbbb-cccc-0123456789ab"));
        // What is not a plain id is not taken.
        let odd = json!({"event": "running", "session_id": "a b; rm -rf /"});
        let Verdict::Say(told) = with_session(dsh(&odd), &odd) else { panic!("said something") };
        assert_eq!(told.session, None);
        // `cursio hook dsh` is a hook that is there (it is not "no hook for dsh"). What is told is not said to a pane here:
        // a report that is nothing is all that is tried.
        assert_eq!(hook_command(&["dsh".to_string(), "{\"event\":\"mystery\"}".to_string()]), 0);
        assert_eq!(hook_command(&["nonesuch".to_string()]), 2);
    }

    // ---- the checkpoints of a turn -----------------------------------------------------

    #[test]
    fn what_the_person_asks_begins_a_turn_and_a_stop_ends_it_for_every_agent() {
        use crate::checkpoint::Edge::{End, Start};
        let grok_says = |event: &str, pascal: &str, more: Value| {
            let mut report = json!({"hookEventName": event, "hook_event_name": pascal, "sessionId": "s", "cwd": "/w"});
            for (key, value) in more.as_object().unwrap() {
                report[key] = value.clone();
            }
            report
        };
        // What each says when the person asks, and when it stops.
        type Agent = (&'static str, fn(&Value) -> Verdict, Value, Value);
        let agents: [Agent; 8] = [
            ("claude", claude, json!({"hook_event_name": "UserPromptSubmit", "prompt": "fix it"}), json!({"hook_event_name": "Stop"})),
            ("codex", codex, json!({"hook_event_name": "UserPromptSubmit", "prompt": "fix it"}), json!({"hook_event_name": "Stop"})),
            ("codex notify", codex, json!({"hook_event_name": "UserPromptSubmit", "prompt": "fix it"}), json!({"type": "agent-turn-complete", "input-messages": ["fix it"]})),
            ("gemini", gemini, json!({"hook_event_name": "BeforeAgent", "prompt": "fix it"}), json!({"hook_event_name": "AfterAgent"})),
            ("cursor", cursor, json!({"hook_event_name": "beforeSubmitPrompt", "prompt": "fix it"}), json!({"hook_event_name": "stop", "status": "completed"})),
            ("grok", grok, grok_says("user_prompt_submit", "UserPromptSubmit", json!({"prompt": "fix it"})), grok_says("stop", "Stop", json!({}))),
            ("warp", warp, json!({"event": "prompt_submit", "query": "fix it"}), json!({"event": "stop"})),
            ("dsh", dsh, json!({"event": "prompt", "prompt": "fix it"}), json!({"event": "done"})),
        ];
        for (name, read, asked, stopped) in agents {
            assert_eq!(turn_edge(&read(&asked)), Some(Start), "{name}: the person asked");
            assert_eq!(turn_edge(&read(&stopped)), Some(End), "{name}: it stopped");
        }
        // A turn that went wrong, or that the person stopped, is over too.
        assert_eq!(turn_edge(&cursor(&json!({"hook_event_name": "stop", "status": "error"}))), Some(End));
        assert_eq!(turn_edge(&cursor(&json!({"hook_event_name": "stop", "status": "aborted"}))), Some(End));
        assert_eq!(turn_edge(&dsh(&json!({"event": "error"}))), Some(End));
        assert_eq!(turn_edge(&grok(&grok_says("stop_failure", "StopFailure", json!({"error": "rate_limit"})))), Some(End));
        assert_eq!(turn_edge(&codex(&json!({"hook_event_name": "Interrupt"}))), Some(End));
    }

    #[test]
    fn a_step_a_wait_a_helper_and_a_session_are_not_the_edge_of_a_turn() {
        let none = |report: Value| assert_eq!(turn_edge(&claude(&report)), None, "{report}");
        none(json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}}));
        none(json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "tool_input": {"file_path": "x.rs"}}));
        none(json!({"hook_event_name": "Notification", "notification_type": "permission_prompt"}));
        none(json!({"hook_event_name": "SessionStart", "source": "startup"}));
        none(json!({"hook_event_name": "SessionEnd"}));
        none(json!({"hook_event_name": "Mystery"}));
        // What a helper does is not what the agent does: not its start, its steps or its stop.
        none(json!({"hook_event_name": "SubagentStart", "agent_id": "h1", "agent_type": "explore"}));
        none(json!({"hook_event_name": "SubagentStop", "agent_id": "h1", "agent_type": "explore"}));
        none(json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": "x.rs"}, "agent_id": "h1"}));
        // What a helper found, put to the agent as if it were a prompt, is not a new thing that the person asked.
        none(json!({"hook_event_name": "UserPromptSubmit", "prompt": "<agent-message>\nhi"}));
        // A prompt with nothing in it is a turn with no task: the agent's own word is all that is known of it.
        assert_eq!(turn_edge(&dsh(&json!({"event": "prompt", "prompt": "  "}))), None);
        assert_eq!(turn_edge(&dsh(&json!({"event": "tool", "tool_name": "bash"}))), None);
        assert_eq!(turn_edge(&dsh(&json!({"event": "waiting", "kind": "question"}))), None);
        assert_eq!(turn_edge(&warp(&json!({"event": "permission_request", "tool_name": "bash"}))), None);
        assert_eq!(turn_edge(&warp(&json!({"event": "subagent_stop", "session_id": "ses_child"}))), None);
        assert_eq!(turn_edge(&Verdict::Clear), None);
        assert_eq!(turn_edge(&Verdict::Nothing), None);
        // The Stop that comes as a Grok session ends is not a turn that ended.
        let shutdown = json!({"hookEventName": "stop", "hook_event_name": "Stop", "reason": "shutdown"});
        assert_eq!(turn_edge(&grok(&shutdown)), None);
    }

    #[test]
    fn claude_and_codex_hooks_say_newer_tools_and_questions_in_the_same_words_as_acp() {
        let claude_step = |tool: &str, input: Value| {
            said_by(claude, json!({"hook_event_name": "PostToolUse", "tool_name": tool, "tool_input": input}))
        };
        let claude_ask = |tool: &str, input: Value| {
            said_by(claude, json!({"hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input}))
        };
        assert_eq!(claude_step("PowerShell", json!({"command": "Get-ChildItem"})), working_at("Ran Get-ChildItem"));
        assert_eq!(claude_step("TaskCreate", json!({"subject": "Add tests"})), working_at("Updated the plan"));
        assert_eq!(claude_step("ExitPlanMode", json!({"plan": "# Plan"})), working_at("Updated the plan"));
        assert_eq!(
            claude_ask("AskUserQuestion", json!({"questions": [{"question": "Which database?"}]})),
            state(AgentState::Waiting, Some("Question: Which database?"))
        );
        assert_eq!(
            claude_ask("ExitPlanMode", json!({"plan": "# Plan"})),
            state(AgentState::Waiting, Some("Plan: Approve Plan"))
        );

        let codex_step = |tool: &str, input: Value| {
            said_by(codex, json!({"hook_event_name": "PostToolUse", "tool_name": tool, "tool_input": input}))
        };
        assert_eq!(codex_step("exec_command", json!({"cmd": "cargo check"})), working_at("Ran cargo check"));
        assert_eq!(
            codex_step("apply_patch", json!({"patch": "*** Begin Patch\n*** Update File: src/lib.rs\n*** End Patch"})),
            working_at("Edited lib.rs")
        );
        assert_eq!(codex_step("read_file", json!({"path": "/w/src/main.rs"})), working_at("Read main.rs"));
        assert_eq!(codex_step("grep_files", json!({"query": "fn main"})), working_at("Searched for fn main"));
        assert_eq!(codex_step("web_search", json!({"query": "rust gpui"})), working_at("Searched the web"));
        assert_eq!(codex_step("update_plan", json!({"plan": []})), working_at("Updated the plan"));
        assert_eq!(codex_step("spawnAgent", json!({"role": "explorer"})), working_at("Ran the explorer subagent"));
    }

    #[test]
    fn what_a_report_says_is_a_typed_note_for_the_server_to_keep() {
        let note = |report: Value| note_of(&report);
        let act = |verb, what: &str| Act::new(verb, what);
        let ended = |verb, what: &str| Some(Note::End { act: act(verb, what), size: None });
        // Claude Code: a call that ended, with the file as the folder of the work calls it...
        assert_eq!(
            note(json!({"hook_event_name": "PostToolUse", "cwd": "/w/app", "tool_name": "Read", "tool_input": {"file_path": "/w/app/src/lib.rs"}})),
            ended(Verb::Read, "src/lib.rs")
        );
        // ...and one that began, when the user has set that event up: the first line of a command is the call.
        assert_eq!(
            note(json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "cargo test\nsecond line"}})),
            Some(Note::Begin(act(Verb::Run, "cargo test")))
        );
        // An edit says how much it changed: a line replaced by two is +2 -1, and lines that both sides have do not count.
        assert_eq!(
            note(json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "tool_input": {"file_path": "a.rs", "old_string": "one\nsame\n", "new_string": "uno\ndos\nsame\n"}})),
            Some(Note::End { act: act(Verb::Edit, "a.rs"), size: Some((2, 1)) })
        );
        assert_eq!(lines_changed("a\nb\nc", "a\nB\nc"), (1, 1));
        assert_eq!(lines_changed("", "x\ny"), (2, 0));
        // A write is all new, a call that failed has no size, a patch is counted by its lines.
        assert_eq!(
            note(json!({"hook_event_name": "PostToolUse", "tool_name": "Write", "tool_input": {"file_path": "n.md", "content": "a\nb\nc\n"}})),
            Some(Note::End { act: act(Verb::Edit, "n.md"), size: Some((3, 0)) })
        );
        assert_eq!(
            note(json!({"hook_event_name": "PostToolUseFailure", "tool_name": "Edit", "tool_input": {"file_path": "a.rs", "old_string": "x", "new_string": "y"}})),
            ended(Verb::Edit, "a.rs")
        );
        let patch = "*** Begin Patch\n*** Update File: src/main.rs\n@@\n-old\n+new\n+newer\n*** End Patch";
        assert_eq!(
            note(json!({"hook_event_name": "PostToolUse", "tool_name": "apply_patch", "tool_input": {"command": patch}})),
            Some(Note::End { act: act(Verb::Edit, "src/main.rs"), size: Some((2, 1)) })
        );
        // What asks: a request to be allowed says what for, a question is the question, a plan is approved.
        assert_eq!(
            note(json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "git push"}})),
            Some(Note::Approval("run git push".into()))
        );
        assert_eq!(
            note(json!({"hook_event_name": "PermissionRequest", "tool_name": "Edit", "tool_input": {"file_path": "/w/app/src/lib.rs"}})),
            Some(Note::Approval("edit lib.rs".into()))
        );
        assert_eq!(
            note(json!({"hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion", "tool_input": {"questions": [{"question": "Which branch?"}]}})),
            Some(Note::Asks("Which branch?".into()))
        );
        assert_eq!(note(json!({"hook_event_name": "PermissionRequest", "tool_name": "ExitPlanMode"})), Some(Note::Asks("approve the plan".into())));
        // The other agents, by the shape of their reports: Cursor's lowercase events and names, Gemini's, Warp's, dsh's.
        assert_eq!(note(json!({"hook_event_name": "postToolUse", "tool_name": "Shell", "tool_input": {"command": "npm test"}})), ended(Verb::Run, "npm test"));
        assert_eq!(
            note(json!({"hook_event_name": "BeforeTool", "tool_name": "read_file", "tool_input": {"file_path": "/src/main.rs"}})),
            Some(Note::Begin(act(Verb::Read, "/src/main.rs")))
        );
        assert_eq!(note(json!({"event": "tool_complete", "tool_name": "bash", "tool_input": {"command": "ls"}})), ended(Verb::Run, "ls"));
        assert_eq!(note(json!({"event": "tool", "tool_name": "grep", "tool_input": {"pattern": "TODO"}})), ended(Verb::Search, "TODO"));
        assert_eq!(note(json!({"hook_event_name": "PostToolUse", "tool_name": "mcp__linear__list_issues", "tool_input": {}})), ended(Verb::Other, "linear list_issues"));
        // What is no call, what a helper did, and what Cursor tells twice say nothing: the words of the state are all there is.
        assert_eq!(note(json!({"hook_event_name": "UserPromptSubmit", "prompt": "hi"})), None);
        assert_eq!(note(json!({"hook_event_name": "PostToolUse", "tool_name": "TodoWrite", "tool_input": {}})), None);
        assert_eq!(note(json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": "x.rs"}, "agent_id": "h1"})), None);
        assert_eq!(note(json!({"hook_event_name": "afterShellExecution", "command": "ls"})), None);
        // A hook tells it with the words of it.
        let words = said(json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": "x.rs"}}));
        assert!(matches!(words, Verdict::Say(Told { act: None, .. })), "the adapters make the words and the note is made where the word is told");
    }

    #[test]
    fn session_start_replies_carry_the_hint_only_in_a_pane_when_told_and_in_each_agents_format() {
        for source in [Some("startup"), Some("resume"), Some("clear"), Some("compact"), None] {
            let report = match source {
                Some(s) => json!({"hook_event_name": "SessionStart", "source": s}),
                None => json!({"hook_event_name": "SessionStart"}),
            };
            // Claude and Gemini print JSON hookSpecificOutput.additionalContext.
            for agent in ["claude", "gemini"] {
                let out = session_start_reply(agent, Some(&report), true, || true).expect("reply");
                let parsed: Value = serde_json::from_str(&out).expect("valid json");
                assert_eq!(parsed["hookSpecificOutput"]["hookEventName"], "SessionStart");
                assert_eq!(parsed["hookSpecificOutput"]["additionalContext"], crate::hint::TEXT);
            }
            // Codex prints the plain lines.
            let codex_out = session_start_reply("codex", Some(&report), true, || true).expect("codex reply");
            assert_eq!(codex_out, crate::hint::TEXT);

            // Cursor accepts SessionStart or sessionStart and prints additional_context.
            let cursor_report = match source {
                Some(s) => json!({"hook_event_name": "sessionStart", "source": s}),
                None => json!({"hook_event_name": "sessionStart"}),
            };
            let cursor_out = session_start_reply("cursor", Some(&cursor_report), true, || true).expect("cursor reply");
            let cursor_json: Value = serde_json::from_str(&cursor_out).expect("valid json");
            assert_eq!(cursor_json["additional_context"], crate::hint::TEXT);

            // Grok (and pi/opencode/omp) prints nothing extra.
            for other in ["grok", "pi", "opencode", "omp"] {
                assert_eq!(session_start_reply(other, Some(&report), true, || true), None);
            }

            // Outside a pane or with tell_agents off, none of them prints the hint.
            for agent in ["claude", "gemini", "codex", "cursor"] {
                assert_eq!(session_start_reply(agent, Some(&report), false, || true), None);
                assert_eq!(session_start_reply(agent, Some(&report), true, || false), None);
            }
        }

        // Other events or non-hint SessionStart sources do not print the hint.
        let non_hint_source = json!({"hook_event_name": "SessionStart", "source": "mcp"});
        let stop_event = json!({"hook_event_name": "Stop"});
        for agent in ["claude", "gemini", "codex", "cursor"] {
            assert_eq!(session_start_reply(agent, Some(&non_hint_source), true, || true), None);
            assert_eq!(session_start_reply(agent, Some(&stop_event), true, || true), None);
        }
    }
}
