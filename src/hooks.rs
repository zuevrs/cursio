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
use crate::deed_voice::Call;
use crate::plugins;
use crate::server;
use crate::wire::{AgentState, Request, SubagentNote, tidy_message, tidy_said};
use serde_json::Value;
use std::path::PathBuf;

pub use crate::vendors::claude::claude_settings;
pub use crate::vendors::codex::codex_settings;
pub use crate::vendors::cursor::cursor_settings;
pub use crate::vendors::gemini::gemini_settings;
pub use crate::vendors::grok::grok_settings;

// The `RUN_*` lines are what `run_without_server` wrote out by hand before the cards said it; tests keep them to say the two are the same.
#[cfg(test)]
pub use crate::vendors::claude::{CLAUDE_EVENTS, RUN_CLAUDE, claude};
#[cfg(test)]
pub use crate::vendors::codex::{CODEX_EVENTS, CODEX_TIMEOUT, RUN_CODEX, codex, codex_hook};
#[cfg(test)]
pub use crate::vendors::cursor::{CURSOR_EVENTS, RUN_CURSOR, cursor};
#[cfg(test)]
pub use crate::vendors::dsh::dsh;
#[cfg(test)]
pub use crate::vendors::gemini::{GEMINI_EVENTS, GEMINI_TIMEOUT, RUN_GEMINI, gemini};
#[cfg(test)]
pub use crate::vendors::grok::{GROK_EVENTS, RUN_GROK, grok};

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
    /// How many background tasks of the agent still run, said with the end of a turn by an agent that keeps a roster of them (a Thread's engine): its
    /// Manager is told that it is done for now and that they will wake it. None where the agent says nothing of them, and for a turn that left none.
    pub background: Option<u32>,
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
    pub(crate) fn state(state: AgentState, message: Option<String>) -> Verdict {
        Verdict::Say(Told { state: Some(state), message, ..Told::default() })
    }
}

/// The last part of a path: what a person calls the file.
pub(crate) fn base(path: &str) -> &str {
    crate::os_paths::name_of(path)
}

/// What a patch of Codex's does, by the files it names: `Wrote notes.md`,
/// `Edited lib.rs`, `Edited 3 files`.
pub(crate) fn patch_step(input: &Value) -> String {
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
pub(crate) fn step(tool: &str, input: &Value) -> Option<String> {
    let field = |name: &str| input.get(name).and_then(Value::as_str).filter(|text| !text.trim().is_empty());
    let said = match tool {
        "apply_patch" => patch_step(input),
        "Bash" | "BashOutput" | "PowerShell" | "exec_command" | "shell" | "shell_command" => {
            match field("command").or_else(|| field("cmd")) {
                Some(command) => format!("Ran {}", crate::activity::script_title(command)),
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
pub(crate) fn wants(tool: &str, input: &Value) -> Option<String> {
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
pub(crate) fn shorten(said: &str) -> Option<String> {
    tidy_message(said).map(|said| {
        if said.chars().count() > 48 {
            let mut cut = crate::graphemes::head(&said, 47).to_string();
            cut.push('\u{2026}');
            cut
        } else {
            said
        }
    })
}

pub(crate) fn text<'a>(report: &'a Value, key: &str) -> Option<&'a str> {
    report.get(key)?.as_str().filter(|text| !text.trim().is_empty())
}

/// What an agent that says its name in Warp's way is called, for the ones
/// whose name is not how they are called.
fn agent_name(id: &str) -> String {
    if let Some(vendor) = crate::vendors::by_key(id) {
        return vendor.spec().display_name.to_string();
    }
    match id {
        "auggie" => "Auggie",
        "amp" => "Amp",
        "copilot" => "Copilot",
        other => other,
    }
    .to_string()
}

/// What a subagent step says it is doing: when `tool_input` / `args` is given, say the specific target (`Read hooks.rs`,
/// `Ran cargo test`); when no target is given, say the tool's name as a plain verb (`Reading a file`, `Running a command`).
fn subagent_tool_step(tool: &str, input: &Value) -> Option<String> {
    if input.as_object().is_some_and(|obj| !obj.is_empty())
        && let Some(said) = other_step(tool, input).or_else(|| step(tool, input))
    {
        return Some(said);
    }
    let lowered = tool.to_ascii_lowercase().replace('-', "_");
    let plain = match lowered.as_str() {
        "bash" | "bashoutput" | "powershell" | "pwsh" | "exec_command" | "shell" | "shell_command"
        | "run_shell_command" | "run_terminal_command" | "write_stdin" => "Running a command",
        "read" | "read_file" | "read_many_files" | "view" | "view_image" => "Reading a file",
        "edit" | "multiedit" | "notebookedit" | "replace" | "search_replace" | "strreplace" | "str_replace"
        | "edit_file" | "apply_patch" => "Editing a file",
        "write" | "write_file" | "create_file" => "Writing a file",
        "delete" | "delete_file" => "Deleting a file",
        "grep" | "glob" | "grep_files" | "search_query" | "search_file_content" | "grep_search"
        | "glob_file_search" | "codebase_search" | "semanticsearch" | "list_dir" | "list_directory" | "ls" | "find" => {
            "Searching files"
        }
        "webfetch" | "web_fetch" | "fetch" => "Fetching a page",
        "websearch" | "web_search" | "google_web_search" => "Searching the web",
        "task" | "agent" | "spawn_agent" | "spawnagent" | "spawn_subagent" => "Running a subagent",
        "todowrite" | "taskcreate" | "taskupdate" | "tasklist" | "update_plan" | "exitplanmode" | "write_todos"
        | "todo_write" => "Updating the plan",
        _ => return step(tool, &Value::Null),
    };
    shorten(plain)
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
            background: None,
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
                background: None,
                agent: agent.clone(),
                subagent: Some(SubagentNote {
                    id: id.to_string(),
                    name: text(report, "name").map(str::to_string),
                    task: text(report, "query").map(str::to_string),
                    activity: if ended {
                        text(report, "response").map(str::to_string)
                    } else {
                        text(report, "tool_name").or_else(|| text(report, "current_tool")).and_then(|tool| {
                            let input = report.get("tool_input").or_else(|| report.get("args")).unwrap_or(&Value::Null);
                            subagent_tool_step(tool, input)
                        })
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
pub(crate) fn first_text<'a>(report: &'a Value, keys: &[&str]) -> Option<&'a str> {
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
pub(crate) fn other_step(tool: &str, input: &Value) -> Option<String> {
    let lowered = tool.to_ascii_lowercase().replace('-', "_");
    if matches!(lowered.as_str(), "delete" | "delete_file") {
        return shorten(&format!("Deleted {}", base(first_text(input, &PATH_KEYS)?)));
    }
    let (name, input) = normal(tool, input);
    step(&name, &input)
}

/// The fields in which agents give the file a tool is about.
pub(crate) const PATH_KEYS: [&str; 5] = ["file_path", "absolute_path", "path", "target_file", "filePath"];

/// A tool of an agent that is not Claude Code, as Claude Code's tool of the same work, with the input it would be given: what
/// `step` and `act_of` know the tools of Claude Code and Codex by.
pub(crate) fn normal(tool: &str, input: &Value) -> (String, Value) {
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
    cwd.and_then(|cwd| crate::os_paths::inside(path, cwd)).unwrap_or(path)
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
        // A call of one agent to another is kept as the call it is and who it is for (`deed_voice`), and the window says it in the words of the Thread's row.
        Verb::Other => Some(match Call::of_hook(&name, &input) {
            Some(call) => call.what(),
            None => name.trim_start_matches("mcp__").trim_start_matches("MCP:").replace("__", " "),
        }),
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
    // A call of one agent to another is asked as the call (`Call::what`): it holds no word of a language, and the window words what is asked.
    if act.verb == Verb::Other && Call::of_what(&act.what).is_some() {
        return act.what;
    }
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

/// The longest that a hook of an agent in a pane waits for the server, all of it: the agent waits for its hooks (one runs before and one after each tool), and a word of the pane's state is of no
/// use late. A server that does not answer (a Mac just woken, a server swapped out to disk) held each hook for three seconds while this was `server::tell`'s own wait, and one that kept sending
/// something that is not its answer held it for good: a wait with an end of its own is `server::tell_within`.
const TELL_WITHIN: std::time::Duration = std::time::Duration::from_secs(1);

fn tell(target: &Target, told: Told) -> std::io::Result<()> {
    server::tell_within(&target.socket, &status_request(target.pane, told), TELL_WITHIN)
}

/// What a pane is told of the level that the agent's last turn ran at (`VendorHooks::level_ran`): none says that the turn ended and said no level, which takes an earlier report back.
fn tell_ran(target: &Target, level: Option<String>) -> std::io::Result<()> {
    server::tell_within(&target.socket, &Request::Ran { pane: target.pane, level }, TELL_WITHIN)
}

/// What a pane is told of an agent that said `told`. The message is kept by what the agent says it is in (`wire::tidy_said`): the words of an
/// answer for one that is done, the one line of what was said for the others.
pub(crate) fn status_request(pane: u32, told: Told) -> Request {
    Request::Status {
        pane,
        state: told.state,
        message: told.message.as_deref().and_then(|text| tidy_said(told.state, text)),
        task: told.task,
        activity: told.activity,
        agent: told.agent,
        subagent: told.subagent,
        session: told.session,
        act: told.act,
        background: told.background,
    }
}

// ---- agents whose hooks run apart from the pane ---------------------------------
//
// Hermes runs the hooks of every screen and every Thread of a home in ONE background gateway, so what a hook finds in its environment is the first pane's or none (SEEN:
// FACTS_2 point 9), and the one link to a pane is the banner on the screen. These reports find their pane by asking the server for its panes and looking at the text of the
// ones that could be the screen, and say nothing when no pane is found: never a guess, and never a row among the agents outside Cursio (`tell_outside`), which would be a second
// row for a Thread that the Thread tells itself.

/// What finds the pane that a report of an agent that runs its hooks apart from the pane (`VendorHooks::runs_apart`) belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenMark {
    /// The session the report is of, as the server keeps it for a pane that was told it (`PaneStatus::session`): the pane is the one that has it, when exactly one has.
    pub session: String,
    /// What the text of the pane shows of that session (Hermes: `Session: 09d64e5e`). None when the report must find its pane by the session alone, with no look at a screen.
    pub mark: Option<String>,
}

/// The longest that such a hook waits for the server, all of it (the connection, the panes, the screens it reads and the word): it holds the agent up, and a word is of no use late.
const APART_WITHIN: std::time::Duration = std::time::Duration::from_millis(1500);

/// The rows of a pane's text that are read for the mark when its screen alone does not show it: the screen and what has scrolled off it, so a banner that a long resumed
/// conversation has pushed up is still there. (A read of more rows than a quiet pane holds brings it back from its lightened state, so the screen is looked at first.)
const SCREEN_ROWS: usize = 1500;

/// The most panes whose text is read for one report.
const MOST_SCREENS: usize = 12;

/// Whether the text of a pane shows `mark` and not a longer word that starts with it (a session whose first eight characters are the same as another's has more of them).
fn shows(text: &str, mark: &str) -> bool {
    text.match_indices(mark).any(|(at, _)| !text[at + mark.len()..].starts_with(|ch: char| ch.is_ascii_hexdigit()))
}

/// Whether a pane could be the screen of an agent: it has not ended, and its program is no shell and not Cursio's own (a Thread runs `cursio`; the screen of an agent is the agent).
fn could_be_a_screen(pane: &crate::wire::PaneInfo) -> bool {
    let program = crate::os_paths::last_part(pane.process.split_whitespace().next().unwrap_or("")).trim_start_matches('-');
    pane.exited.is_none() && !program.is_empty() && !crate::procinfo::is_shell(program) && !crate::remote_update::is_cursio_program(program)
}

/// The pane that a report belongs to, out of the server's `panes`: the one pane that was told this session already (the cheap way, and the only one for a report with no mark),
/// else, when the report has a mark, the one pane whose text shows it, read through `screen_of(pane, rows)` (the screen alone first, and what has scrolled off it only when no screen
/// shows it). None when no pane is, or when more than one is (two screens of one session: nobody is told, for a guess between them could be the wrong one).
pub(crate) fn pane_for<'a>(
    panes: &'a [crate::wire::PaneInfo],
    mark: &ScreenMark,
    mut screen_of: impl FnMut(u32, usize) -> std::io::Result<String>,
) -> std::io::Result<Option<&'a crate::wire::PaneInfo>> {
    let possible: Vec<&crate::wire::PaneInfo> = panes.iter().filter(|pane| could_be_a_screen(pane)).collect();
    let told: Vec<&&crate::wire::PaneInfo> = possible.iter().filter(|pane| pane.status.as_ref().and_then(|status| status.session.as_deref()) == Some(mark.session.as_str())).collect();
    if let [only] = told.as_slice() {
        return Ok(Some(**only));
    }
    let Some(words) = &mark.mark else { return Ok(None) };
    for rows in [0, SCREEN_ROWS] {
        let mut showing = Vec::new();
        for pane in possible.iter().take(MOST_SCREENS) {
            if shows(&screen_of(pane.id, rows)?, words) {
                showing.push(*pane);
            }
        }
        match showing.as_slice() {
            [] => {}
            [only] => return Ok(Some(only)),
            _ => return Ok(None),
        }
    }
    Ok(None)
}

/// The pane that was told, and the folder its program is in.
struct Reached {
    pane: u32,
    cwd: Option<String>,
}

fn next_reply(reader: &mut std::io::BufReader<crate::os_socket::Stream>, started: std::time::Instant) -> std::io::Result<crate::wire::Reply> {
    loop {
        let left = APART_WITHIN.saturating_sub(started.elapsed());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        reader.get_ref().set_read_timeout(Some(left))?;
        if let crate::wire::Outgoing::Reply(reply) = crate::wire::read_raw(reader)?.into_outgoing()? {
            return Ok(reply);
        }
    }
}

/// Tells the pane of the server at `socket` that `mark` finds what `told` says, on one connection: the welcome has the panes, a read has the text of each that could be the screen, and
/// the word is the last. None when no pane is found.
fn tell_by_screen(socket: &std::path::Path, mark: &ScreenMark, told: &Told) -> std::io::Result<Option<Reached>> {
    use crate::wire::{Reply, Request};
    use std::io::Write as _;
    let started = std::time::Instant::now();
    let left = || APART_WITHIN.saturating_sub(started.elapsed()).max(std::time::Duration::from_millis(1));
    let stream = crate::os_socket::connect_within(socket, left())?;
    stream.set_write_timeout(Some(left()))?;
    let mut reader = std::io::BufReader::new(stream);
    reader.get_mut().write_all(&crate::wire::control(&Request::Hello { version: crate::wire::VERSION, outside: false, native: false, tabs: false }))?;
    let panes = loop {
        match next_reply(&mut reader, started)? {
            Reply::Welcome { panes, .. } => break panes,
            Reply::Error { message, .. } => return Err(std::io::Error::other(message)),
            _ => {}
        }
    };
    let found = pane_for(&panes, mark, |pane, rows| {
        reader.get_mut().write_all(&crate::wire::control(&Request::Read { pane, lines: rows, marked: false }))?;
        loop {
            match next_reply(&mut reader, started)? {
                Reply::Text { pane: of, text } if of == pane => return Ok(text),
                Reply::Error { message, .. } => return Err(std::io::Error::other(message)),
                _ => {}
            }
        }
    })?;
    let Some(found) = found else { return Ok(None) };
    reader.get_mut().write_all(&crate::wire::control(&status_request(found.id, told.clone())))?;
    loop {
        match next_reply(&mut reader, started)? {
            Reply::Ok => return Ok(Some(Reached { pane: found.id, cwd: found.cwd.clone() })),
            Reply::Error { message, .. } => return Err(std::io::Error::other(message)),
            _ => {}
        }
    }
}

/// The sockets of servers to look at for a hook that runs apart from its pane: the one that this process's own environment names (what the gateway inherited from whoever started it:
/// it may be a window that is gone, or another window's) and the standard one, each only when a socket is there. The first server that has a pane that the report finds is told.
fn apart_sockets() -> Vec<PathBuf> {
    let mut sockets: Vec<PathBuf> = Vec::new();
    if let Some(own) = std::env::var_os("CURSIO_SOCK").filter(|path| !path.is_empty()).map(PathBuf::from) {
        sockets.push(own);
    }
    let standard = config::socket_path();
    if !sockets.contains(&standard) {
        sockets.push(standard);
    }
    sockets.into_iter().filter_map(socket_at).collect()
}

/// `cursio hook AGENT` for an agent whose hooks run apart from its pane: what the report comes to is told to the pane that it finds, and to none otherwise. It never fails the agent,
/// never reads `CURSIO_PANE` (it may be an older pane's), and never says anything of an agent outside Cursio.
fn hook_apart(agent: &str, hooks: &dyn crate::vendors::VendorHooks, rest: &[String]) -> i32 {
    let report = match rest.first() {
        Some(report) => report.clone(),
        None => read_report(std::io::stdin()),
    };
    hook_apart_at(agent, hooks, &report, &apart_sockets())
}

/// The same for a report that is given as text and the sockets of the servers to look at, in order (a test gives its own: the process's environment is not touched).
fn hook_apart_at(agent: &str, hooks: &dyn crate::vendors::VendorHooks, report: &str, sockets: &[PathBuf]) -> i32 {
    // A report that holds half of a letter in a string (an agent that cut a text through an emoji) is the same report (`lone_halves`).
    let Some(report) = crate::lone_halves::value_of(report) else { return 0 };
    let Some(mark) = hooks.screen_mark(&report) else { return 0 };
    let verdict = with_session(hooks.parse_hook_stdin(&report), &report);
    let edge = turn_edge(&verdict);
    let told = match verdict {
        Verdict::Say(mut told) => {
            if told.subagent.is_none() {
                told.act = note_of(&report);
                if told.agent.is_none() {
                    told.agent = Some(agent_name(agent));
                }
            }
            told
        }
        Verdict::Clear => Told::default(),
        Verdict::Nothing => return 0,
    };
    for socket in sockets {
        match tell_by_screen(socket, &mark, &told) {
            Ok(Some(found)) => {
                // A turn begins or ends: the project is kept as it is, in the folder of the pane's program (the report's own `cwd` is the agent's install folder). Nothing, unless the config says so.
                if let Some(edge) = edge {
                    crate::checkpoint::hook(found.pane, found.cwd.as_deref(), edge);
                }
                return 0;
            }
            Ok(None) => {}
            Err(error) if std::env::var_os("CURSIO_DEBUG").is_some() => eprintln!("cursio: hook: {}", crate::io_words::why(&error)),
            Err(_) => {}
        }
    }
    0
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
    use crate::os_fs::FileTypeExt as _;
    let meta = std::fs::metadata(&socket).ok()?;
    // On Windows the socket is a plain file that names the port and holds the key (`os_socket`), which a server that is gone may have left: asking it is refused at once.
    (if cfg!(windows) { meta.is_file() } else { meta.file_type().is_socket() }).then_some(socket)
}

/// Whose report this is, which is not always the one whose command ran: Cursor Agent and Grok run the commands in `~/.claude/settings.json` as well as their own,
/// and hand the first their own report. Each card says which keys its report has that Claude Code's has none of (`VendorHooks::report_marks`: Cursor's `cursor_version`, Grok's `hookEventName`
/// and `sessionId`), and a report of the command of Claude Code that has all of an agent's marks as text is that agent's: it is told as that agent and under the key of its own hook, and a chat
/// is one row on the rail, not a second one called Claude Code. The next agent of this kind is a line in its card and no change here (b4832). The reply on standard output stays the command's.
fn told_by<'a>(agent: &'a str, report: Option<&Value>) -> &'a str {
    let Some(report) = report.filter(|_| agent == "claude") else { return agent };
    for &vendor in crate::vendors::all() {
        let marks = vendor.spec().hooks.map_or(&[][..], |hooks| hooks.report_marks());
        if !marks.is_empty() && marks.iter().all(|mark| text(report, mark).is_some()) {
            return vendor.spec().key;
        }
    }
    agent
}

/// The folder an agent outside Cursio works in: what its report says, else for Cursor Agent the first folder its window has open and none for a chat
/// in a window with no folder (a hook runs in the folder of a settings file, which says nothing of the chat), else the folder the hook runs in.
fn outside_cwd(agent: &str, report: &Value) -> Option<String> {
    if let Some(cwd) = first_text(report, &["cwd"]) {
        return Some(cwd.to_string());
    }
    if agent == "cursor" {
        return report.get("workspace_roots")?.get(0)?.as_str().filter(|root| !root.is_empty()).map(str::to_string);
    }
    std::env::current_dir().ok().map(|dir| dir.to_string_lossy().into_owned())
}

/// What an agent that runs outside Cursio says is put to the server as it is: the agent is found among the
/// processes above the hook (the hook is run by a shell it started), and its session, or failing that its terminal
/// and process, tells which agent it is. Never anything for a helper of the agent, and never a fault: the agent is not
/// to be held up by a server that is slow or old. On Windows the processes are those of the list that the system gives (`outside::processes`).
fn tell_outside(agent: &str, socket: &std::path::Path, report: &Value, verdict: Verdict) -> std::io::Result<()> {
    let agent = told_by(agent, Some(report));
    let told = match with_session(verdict, report) {
        Verdict::Say(told) if told.subagent.is_none() => told,
        Verdict::Say(_) | Verdict::Nothing => return Ok(()),
        Verdict::Clear => Told::default(),
    };
    let parent = crate::os_process::parent_id();
    let (pid, tty) = crate::outside::find_agent(parent, crate::outside::processes()).unwrap_or((parent, "??".to_string()));
    let session = told.session.clone().or_else(|| session_of(report));
    let cwd = outside_cwd(agent, report);
    let request = Request::Outside {
        agent: told.agent.clone().unwrap_or_else(|| agent_name(agent)),
        key: crate::outside::key_of(agent, session.as_deref(), &tty, pid),
        state: told.state,
        message: told.message.as_deref().and_then(|text| tidy_said(told.state, text)),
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
            eprintln!("cursio: {}", crate::control::server_words(&error));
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

/// The card of the agent that a word names, by its key exactly (an alias or the name of its program is not a key).
pub(crate) fn card_named(key: &str) -> Option<&'static crate::vendors::VendorSpec> {
    let spec = crate::vendors::by_key(key)?.spec();
    (spec.key == key).then_some(spec)
}

/// The card of an agent whose hooks run `cursio hook KEY` (`HookWords::runs_hook_command`), by the key.
pub(crate) fn runs_hook_command(key: &str) -> Option<&'static crate::vendors::VendorSpec> {
    card_named(key).filter(|spec| spec.hook_words.runs_hook_command)
}

/// The names `cursio hook` takes, in the order its words say them: the first five, `warp` (Warp's own way, which is no card) and dsh, which came
/// after it, and then every other card that runs the command, in the order of the registry.
pub(crate) fn hook_names() -> Vec<&'static str> {
    const ORDER: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "warp", "dsh"];
    let mut names: Vec<&'static str> =
        ORDER.iter().copied().filter(|name| *name == "warp" || runs_hook_command(name).is_some()).collect();
    for &vendor in crate::vendors::all() {
        let spec = vendor.spec();
        if spec.hook_words.runs_hook_command && !names.contains(&spec.key) {
            names.push(spec.key);
        }
    }
    names
}

/// What `cursio hooks WORD` hands to `cursio hook` when a report is piped to it: a name that command takes, or the name of an agent's program
/// (`cursor-agent` for `cursor`).
fn hook_key_of(word: &str) -> Option<&'static str> {
    hook_names().into_iter().find(|name| *name == word).or_else(|| {
        crate::vendors::all()
            .iter()
            .map(|vendor| vendor.spec())
            .find(|spec| spec.hook_words.runs_hook_command && spec.tui_binary == word)
            .map(|spec| spec.key)
    })
}

/// `cursio hook claude`, `codex`, `warp`, `dsh` ...: what the agents run. They never
/// fail the agent: outside Cursio, or with no server to tell, they do nothing.
pub fn hook_command(args: &[String]) -> i32 {
    let (Some(agent), rest) = (args.first().map(String::as_str), args.get(1..).unwrap_or_default()) else {
        eprintln!("usage: cursio hook {} [report]\n  (the report is read from standard input unless given)", hook_names().join("|"));
        return 2;
    };
    let vendor_hooks = match agent {
        "warp" => None,
        other => match runs_hook_command(other) {
            Some(spec) => spec.hooks,
            None => {
                let mut names = hook_names();
                let last = names.pop().unwrap_or("warp");
                eprintln!("cursio: no hook for `{other}`; there are {} and {last}", names.join(", "));
                return 2;
            }
        },
    };
    // An agent whose hooks run apart from its pane finds the pane by what the screen shows, never by the environment of the hook.
    if let Some(hooks) = vendor_hooks.filter(|hooks| hooks.runs_apart()) {
        return hook_apart(agent, hooks, rest);
    }
    let read = |report: &Value| match vendor_hooks {
        Some(hooks) => hooks.parse_hook_stdin(report),
        None => warp(report),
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
        None => read_report(std::io::stdin()),
    };
    let report = crate::lone_halves::value_of(&report);
    if let (Some(target), Some(report)) = (&target, &report) {
        let verdict = with_session(read(report), report);
        let edge = turn_edge(&verdict);
        let told = match verdict {
            Verdict::Say(mut told) => {
                // What it did, typed, goes with the words of it: the server says what the agent does from these.
                if told.subagent.is_none() {
                    told.act = note_of(report);
                    if told.agent.is_none() && agent != "warp" {
                        told.agent = Some(agent_name(told_by(agent, Some(report))));
                    }
                }
                tell(target, told)
            }
            Verdict::Clear => tell(target, Told::default()),
            Verdict::Nothing => Ok(()),
        };
        // The level that the turn which ended ran at is a fact of the pane's of its own, told after the words of its state (`Request::Ran`): nothing of the state needs it.
        let told = match (told, vendor_hooks.and_then(|hooks| hooks.level_ran(report))) {
            (Ok(()), Some(level)) => tell_ran(target, level),
            (told, _) => told,
        };
        if let Err(error) = told
            && std::env::var_os("CURSIO_DEBUG").is_some() {
                eprintln!("cursio: hook: {}", crate::io_words::why(&error));
            }
        // A turn begins or ends: the project is kept as it is, after the pane was told. Nothing, unless the config says so.
        if let Some(edge) = edge {
            crate::checkpoint::hook(target.pane, first_text(report, &["cwd"]), edge);
        }
    } else if let (Some(socket), Some(report)) = (&elsewhere, &report)
        && let Err(error) = tell_outside(agent, socket, report, read(report))
        && std::env::var_os("CURSIO_DEBUG").is_some()
    {
        eprintln!("cursio: hook: {}", crate::io_words::why(&error));
    }
    if let Some(reply) = session_start_note_reply(agent, report.as_ref(), target.is_some(), || config::Config::load().0.session_note())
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
#[cfg(unix)]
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

/// What an agent is set to run when there is no server to name and no program that can be quoted: its pane's `CURSIO_BIN` or nothing, and for an
/// agent that wants an object on standard output (`HookWords::wants_object`) the object, which is what the old `RUN_*` constants say.
#[cfg(any(not(windows), test))]
pub(crate) fn run_without_server(agent: &str) -> String {
    if card_named(agent).is_some_and(|spec| spec.hook_words.wants_object) {
        format!(r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook {agent}; else echo '{{}}'; fi"#)
    } else {
        format!(r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook {agent}"#)
    }
}

/// What an agent is set to run: in a Cursio pane its `CURSIO_BIN` says what the pane's agent says; outside one, where
/// a server is listening (a socket there, which is a test of one file), this very program does, for the agent that
/// was started in iTerm. With no server, and no Cursio, it does nothing at all and succeeds, so that the same
/// settings can be used everywhere. `agent` is the key of a card that runs `cursio hook`.
#[cfg(unix)]
pub fn run_for(agent: &str) -> String {
    let Some((bin, socket)) = outside_paths() else {
        return run_without_server(agent);
    };
    // Gemini CLI wants an object on standard output from whoever runs the command, and a hook says it.
    let otherwise = if card_named(agent).is_some_and(|spec| spec.hook_words.wants_object) { " else echo '{}';" } else { "" };
    format!(
        r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook {agent}; elif [ -S '{socket}' ] && [ -x '{bin}' ]; then '{bin}' hook {agent};{otherwise} fi"#
    )
}

/// Where this build is and where its server listens on Windows, to be written in the line of a hook (`outside_paths` of a Unix): the program (`outside_program`), which a test is never
/// given as the one it runs as (it would be run as a hook, with the names of tests for its arguments), and the file that is the socket. The line takes only the places that
/// the three shells read alike (`os_shell::hook_line_outside`), so a place with a letter of its own in it is no part of the settings.
#[cfg(windows)]
fn outside_paths() -> Option<(String, String)> {
    #[cfg(test)]
    let bin = Some(r"C:\nonexistent\cursio.exe".to_string());
    #[cfg(not(test))]
    let bin = std::env::current_exe().ok().map(|path| outside_program(&path));
    Some((bin?, config::socket_path().to_string_lossy().into_owned()))
}

/// The program that the line of a hook outside a pane runs, for the Cursio that runs as `exe`. The line is written into an agent's own settings and stays there through every update,
/// and a Windows install keeps each build in a folder of its own (`<root>\<build>\cursio.exe`) that an update takes away once newer builds have pushed it out. Outside a pane the line
/// tests that its program is there before it runs it, so a line that named the folder of the build that wrote it went quiet one day: it ran nothing and said nothing, `hooks status`
/// still said that the hooks were in, and the agents that a person started in a terminal of their own were no longer told to Cursio. What stays beside the folders is the launcher
/// `cursio.cmd`, which runs the build that `current` names and is a console program in the end (rule 10 of `docs/WINDOWS.md`): it is what the status line of Claude Code names
/// as well (`install::stable_program`). A program that is not the file of the build that `current` names, or has no launcher beside its folder, is written as it is.
#[cfg(any(windows, test))]
fn outside_program(exe: &std::path::Path) -> String {
    crate::install::stable_program(&crate::os_fs::plain(exe)).to_string_lossy().into_owned()
}

/// What an agent is set to run on Windows: one PowerShell line, which `cmd`, PowerShell and a Git Bash all read the same. In a pane it runs `CURSIO_BIN`, as the
/// line of a Unix does; outside one, where a server is listening (its socket's file is there, and this program is), this very program does, for an agent that was
/// started in a terminal of the person's own (`os_shell::hook_line_outside`); with neither it does nothing, and succeeds (`os_shell::hook_line`).
#[cfg(windows)]
pub fn run_for(agent: &str) -> String {
    outside_paths()
        .and_then(|(bin, socket)| crate::os_shell::hook_line_outside(agent, &bin, &socket))
        .unwrap_or_else(|| crate::os_shell::hook_line(agent))
}

/// The places of this PC that the line of a hook outside a pane is not written with (`os_shell::hook_places_refused`): this program, and the file that is the socket. With one of them
/// in the way the hooks of an agent that was not started in a pane are silent, and `cursio doctor` says so in one line (b2461). None where the line is written.
#[cfg(windows)]
pub(crate) fn silent_places() -> Vec<String> {
    let Some((bin, socket)) = outside_paths() else { return Vec::new() };
    crate::os_shell::hook_places_refused(&[bin.as_str(), socket.as_str()]).into_iter().map(str::to_string).collect()
}

pub(crate) fn pretty_json(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// Whether a report is a `SessionStart` (`sessionStart` for Cursor Agent, `session-start` for dsh) where the session
/// just started, resumed, or had its context dropped (`clear`, `compact`, `fork`, or no `source` field).
pub(crate) fn is_session_start_for_hint(agent: &str, report: &Value) -> bool {
    if report.get("hookEventName").is_some() {
        return false;
    }
    let event = text(report, "hook_event_name");
    let words = card_named(agent).map_or(crate::vendors::hook_words::HookWords::NONE, |spec| spec.hook_words);
    let is_start = event.is_some_and(|event| words.session_start.contains(&event))
        || words.session_start_event.is_some_and(|start| text(report, "event") == Some(start));
    if !is_start {
        return false;
    }
    matches!(text(report, "source"), None | Some("startup" | "resume" | "clear" | "compact" | "fork"))
}

/// What `cursio hook <agent>` prints on `SessionStart` when running inside a Cursio pane (`in_pane`) and
/// `tell_agents` is on; `None` when the usual `reply_of` applies instead. The note is the briefing for a Terminal with the lines that are kept by default (`hint::note(false)`): this is
/// what the pins of it ask for, and the command says `session_start_note_reply`, which is given the note that the config makes.
#[cfg(test)]
pub fn session_start_reply(
    agent: &str,
    report: Option<&Value>,
    in_pane: bool,
    tell_agents: impl FnOnce() -> bool,
) -> Option<String> {
    session_start_note_reply(agent, report, in_pane, || tell_agents().then(|| crate::hint::note(false)))
}

/// The same with the note that is to be said (`Config::session_note`, asked only for a start of a session in a pane); `None` from `note`
/// says nothing. It is the one place that hands the note to an agent's own way of taking it (`session_start_reply` of its card).
pub fn session_start_note_reply(
    agent: &str,
    report: Option<&Value>,
    in_pane: bool,
    note: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if !in_pane {
        return None;
    }
    let report = report?;
    if !is_session_start_for_hint(agent, report) {
        return None;
    }
    let note = note()?;
    crate::vendors::by_key(agent)
        .and_then(|v| v.spec().hooks)
        .and_then(|h| h.session_start_reply(report, &note))
}

/// What Cursor and Gemini CLI want on standard output after a hook of Cursio's
/// ran: a JSON object, and for the events of Cursor that can hold something
/// back, that nothing is held back.
fn reply_of(agent: &str, report: Option<&Value>) -> Option<&'static str> {
    crate::vendors::by_key(agent)
        .and_then(|v| v.spec().hooks)
        .and_then(|h| h.reply_of(report))
}

#[cfg(unix)]
fn piped_hook_report() -> Option<String> {
    use std::io::IsTerminal as _;
    if std::io::stdin().is_terminal() {
        return None;
    }
    let mut pfd = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
    if unsafe { libc::poll(&mut pfd, 1, 20) } <= 0 {
        return None;
    }
    let text = read_report(std::io::stdin());
    text.trim_start().starts_with('{').then_some(text)
}

/// The same on a Windows, where a pipe cannot be asked whether it has anything in it yet without system calls that the standard library does not
/// wrap: a thread reads it, and the first byte is waited for as long as the Unix way waits for it.
#[cfg(windows)]
fn piped_hook_report() -> Option<String> {
    use std::io::IsTerminal as _;
    if std::io::stdin().is_terminal() {
        return None;
    }
    let text = report_when_it_comes(std::io::stdin(), std::time::Duration::from_millis(20))?;
    text.trim_start().starts_with('{').then_some(text)
}

/// What `source` says, when its first byte comes within `wait`: none if it is at its end first, or fails, or says nothing in time (the thread that
/// waits for it is left to it and ends with the process). Once the first byte is there the rest is waited for until the pipe is closed or says nothing
/// for as long as `read_report` allows.
#[cfg(any(windows, test))]
fn report_when_it_comes(source: impl std::io::Read + Send + 'static, wait: std::time::Duration) -> Option<String> {
    use std::io::Read as _;
    let (first_came, first) = std::sync::mpsc::channel();
    let (report_came, report) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut source = source;
        let mut byte = [0u8; 1];
        if !matches!(source.read(&mut byte), Ok(1)) {
            return;
        }
        let _ = first_came.send(());
        let _ = report_came.send(read_report(std::io::Cursor::new(byte).chain(source)));
    });
    first.recv_timeout(wait).ok()?;
    report.recv().ok()
}

/// What an agent's hook is told on standard input, as text: no more than 1 MiB of it (a report that is longer is cut, and a cut report is
/// no JSON, so it says nothing), and a byte in it that is not UTF-8 is the replacement letter and not the loss of the whole report
/// (`read_to_string` gives nothing at all when one byte is not text, and the pane was then never told what the agent did). A report that a
/// Windows program wrote begins with the mark of a UTF-8 file, which is no JSON: it is taken off (`os_fs::without_mark`; a Unix keeps every byte).
/// The pipe is read for its end and no longer than it says something: an agent writes the report at once and closes the pipe, and one that keeps the end it writes to open (a program
/// that it started holds a copy) would leave the hook reading for an end that does not come, and the agent that waits for its hooks with it. What came by then is the report.
fn read_report(from: impl std::io::Read + Send + 'static) -> String {
    use std::io::Read as _;
    let (parts, arriving) = std::sync::mpsc::channel::<Vec<u8>>();
    // The thread that reads is left to a pipe that is never closed, and ends with the process.
    std::thread::spawn(move || {
        let mut from = from.take(1 << 20);
        let mut chunk = [0u8; 8192];
        loop {
            match from.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => {
                    if parts.send(chunk[..count].to_vec()).is_err() {
                        break;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
    let mut bytes = Vec::new();
    while let Ok(part) = arriving.recv_timeout(REPORT_SILENCE) {
        bytes.extend_from_slice(&part);
    }
    String::from_utf8_lossy(crate::os_fs::without_mark(&bytes)).into_owned()
}

/// How long the pipe of a report may say nothing, and still be open, before what came is the report (`read_report`).
const REPORT_SILENCE: std::time::Duration = std::time::Duration::from_secs(2);

/// The options of `cursio hooks look`: `--usage`. Another one is said, as `install` and `uninstall` say it, and nothing is read.
pub(crate) fn look_options_ok(args: &[String]) -> Result<(), String> {
    crate::control::check_options("cursio hooks look", args, &["--usage"])
}

/// The line `cursio hooks` says when it is given a word that it has nothing for: the agents whose cards have hooks, the first agents in the order
/// they had and then every other card in the order of the registry, so that a card that is added is named with no line of its own here.
pub(crate) fn hooks_usage() -> String {
    const FIRST: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "pi", "opencode", "dsh"];
    let keys = crate::vendors::views::ordered(crate::vendors::all(), FIRST, |spec| spec.hooks.is_some(), |vendor| vendor.spec().key);
    format!("usage: cursio hooks [{}]", keys.join("|"))
}

/// The agents whose programs no folder of the places of programs has and the login shell of this computer does, in the order of their names. `ask` is the shell's own word for the names that are
/// asked (`agents::ask_login_shell`), and is not asked at all where every program is found without it.
fn found_by_the_login_shell(ask: &dyn Fn(&[String]) -> std::collections::HashSet<String>) -> Vec<String> {
    let dirs = crate::agents::search_dirs();
    let missing: Vec<String> = crate::welcome::Agent::all().iter().map(|agent| agent.word().to_string()).filter(|word| crate::agents::find(word, &dirs).is_none()).collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<String> = ask(&missing).into_iter().collect();
    found.sort();
    found
}

/// `cursio hooks`: how to set the agents up.
pub fn hooks_command(args: &[String]) -> i32 {
    if let Some(verb @ ("install" | "uninstall" | "status")) = args.first().map(String::as_str) {
        return crate::install::command(verb, &args[1..]);
    }
    if args.len() == 1
        && let Some(agent) = hook_key_of(&args[0])
        && let Some(report) = piped_hook_report()
    {
        return hook_command(&[agent.to_string(), report]);
    }
    // How each agent stands here, a line each, for a window on another computer
    // to read (it changes nothing). The agents that are named after it are
    // running there, so that their programs are known to be here.
    if args.first().map(String::as_str) == Some("look") {
        if let Err(message) = look_options_ok(&args[1..]) {
            eprintln!("{message}");
            return 2;
        }
        // (How Claude Code's limits stand is a line of its own: `look claude --usage`.)
        if args.iter().any(|arg| arg == "--usage") {
            print!("{}", crate::install::usage_look());
            return 0;
        }
        // What the window names as running there, and what this computer's own login shell has that no folder of the places of programs does: a session that ssh opens has none of the PATH of
        // a terminal (a version manager or a startup file put it there), and the agent that the person installed under it is on this computer all the same.
        let by_shell = found_by_the_login_shell(&crate::agents::ask_login_shell);
        let running: Vec<&str> = args[1..].iter().map(String::as_str).chain(by_shell.iter().map(String::as_str)).collect();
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
            kind.noun(),
            crate::install::shown(&kind.path()),
            kind.source()
        );
        if let Some((place, files)) = kind.form_listing() {
            println!(
                "\n{}'s newer line reads it as a folder, {} (the file above is its `index.js`; a program of the older line reads the one file and no folder):",
                kind.title(),
                crate::install::shown(&place)
            );
            for (name, text) in files.iter().filter(|(name, _)| *name != "index.js") {
                println!("\n{name}:\n\n{text}");
            }
        }
        return 0;
    }
    if which == Some("dsh") {
        println!("{}", plugins::dsh::explain());
        return 0;
    }
    if which == Some("omp") {
        // The one file omp can be given, for the parts of its context in a Thread: printed for a person to put where they choose, and put in only by `install omp --context`.
        if args.iter().any(|arg| arg == "--context") {
            println!("{}", plugins::omp_context::explain());
            return 0;
        }
        println!(
            "omp: no hooks to put in. omp tells a terminal how it is by itself, when the terminal says\n\
             that it hears (Cursio's panes do, by WARP_CLI_AGENT_PROTOCOL_VERSION in their environment).\n\
             {}",
            plugins::omp_context::optional_words(None)
        );
        return 0;
    }
    if !claude_wanted && !codex_wanted && !gemini_wanted && !cursor_wanted && !grok_wanted {
        eprintln!("{}", hooks_usage());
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

/// The line that `cursio hooks` says for a word it has nothing for: the cards that have hooks, named by the registry.
#[cfg(test)]
mod usage_tests;
// What `hooks look` says of a computer whose login shell has agents that no folder of the places has.
#[cfg(test)]
mod look_by_shell_tests;
#[cfg(test)]
mod hostile_tests;
/// An agent whose hooks run apart from its pane finds its pane by the banner of its screen (Hermes).
#[cfg(test)]
mod apart_tests;
/// What an agent's hook can make the rail say, read with a hostile eye (fix102 s3).
#[cfg(test)]
mod doors_tests;
#[cfg(test)]
mod hostile_more_tests;
/// A report that begins with the mark of a UTF-8 file (b1592).
#[cfg(test)]
mod hostile_leftovers_tests;
#[cfg(test)]
mod hostile_third_tests;
#[cfg(test)]
mod hostile_fourth_tests;
/// Reading a report from a pipe that cannot be polled, the way a Windows does (plain threads, so it is tried everywhere).
#[cfg(test)]
mod stdin_tests;
/// A report of many lines and of every script that arrives in pieces, cut at every place, a byte at a time, and through a real pipe.
#[cfg(test)]
mod fragments_tests;
/// A report whose pipe is never closed.
#[cfg(test)]
mod open_pipe_tests;
/// The path of a file that a hook names, from the folder of the work, with the separators of the system.
#[cfg(test)]
mod windows_paths_tests;
/// The program that the line of a hook outside a pane runs on a Windows install: the launcher that an update leaves, and not the folder of a build.
#[cfg(test)]
mod windows_launcher_tests;
#[cfg(all(test, windows))]
mod odd_names_tests;
#[cfg(test)]
mod agent_name_tests;
/// A chat of Cursor that runs the hooks of Claude Code's settings is one row, named for Cursor Agent, in the folder of the chat.
#[cfg(test)]
mod cursor_by_claude_tests;
/// A chat of Grok that runs the hooks of Claude Code's settings is one row, named for Grok, under the key of Grok's own hook.
#[cfg(test)]
mod grok_by_claude_tests;
/// Whose report a report of the command of Claude Code is, read from the marks that the cards carry (b4832).
#[cfg(test)]
mod report_marks_tests;
/// What a hook line does once the app is dragged to the Trash: nothing, outside a pane, whether the server's socket is still there or not.
#[cfg(all(test, unix))]
mod app_gone_tests;
/// `cursio hook` as a process: the bytes of a hostile or broken agent at its pipe, and a server that is not there or does not answer (b4941).
#[cfg(all(test, unix))]
mod process_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;
    #[cfg(unix)]
    use std::time::Instant;

    #[cfg(unix)]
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

    /// What an agent is set to run on Windows (`run_for`), as the one line that `cmd`, PowerShell and a Git Bash read alike: the pane's way first and whole, and outside a pane the
    /// program that tells a server, where its file is (build228 t2).
    #[cfg(windows)]
    #[test]
    fn the_command_on_windows_reaches_a_server_from_outside_a_pane_and_does_nothing_where_there_is_none() {
        let command = run_for("claude");
        assert!(command.starts_with("powershell.exe -NoProfile -NonInteractive -Command \"if ("), "{command}");
        assert!(command.contains(" hook claude } elseif ((Test-Path -LiteralPath '"), "outside a pane it asks for the socket's file first: {command}");
        assert!(command.contains(r"server.json') -and (Test-Path -LiteralPath 'C:\nonexistent\cursio.exe')) { & 'C:\nonexistent\cursio.exe' hook claude }"), "{command}");
        // What recognises Cursio's hooks still does, for every agent that runs `cursio hook`.
        for agent in ["claude", "codex", "gemini", "cursor", "grok"] {
            assert!(crate::install::ours(&run_for(agent), agent), "{agent}: {command}");
        }
        // Gemini CLI is still given the object it wants, from whoever runs the command, and no other agent is.
        assert!(run_for("gemini").ends_with(" else { Write-Output '{}' }\""));
        assert!(!run_for("claude").contains("Write-Output"));
        assert!(!command.contains(['$', '%', '`']), "no letter that a shell would read by its own rules: {command}");
    }

    /// The line is run by the shells that an agent runs it with, `cmd` and PowerShell (`-Command` is what the line itself starts): in a pane it runs the program that `CURSIO_BIN` names, with
    /// `hook AGENT` and the report on its standard input; with no pane and no server nothing runs, and it succeeds, and Gemini CLI is given its object (build228 t2, t4).
    #[cfg(windows)]
    #[test]
    fn the_hook_line_on_windows_runs_the_program_of_a_pane_with_the_report_and_does_nothing_where_there_is_none() {
        use std::io::Write as _;
        use std::os::windows::process::CommandExt as _;
        use std::process::{Command, Stdio};
        let scratch = crate::testkit::scratch::Scratch::new("hook-line-shells");
        let dir = scratch.create();
        // A program that keeps what it was run with and what it was told, as the one that a pane runs would be told by an agent.
        let recorder = dir.join("record.cmd");
        std::fs::write(&recorder, "@echo off\r\n>\"%~dp0words.txt\" echo %*\r\nfindstr \"^\" >\"%~dp0told.txt\"\r\n").unwrap();
        let report = r#"{"hook_event_name":"Stop","session_id":"s"}"#;
        // The line as an agent hands it to a shell: `cmd /c LINE` takes the line as it is written (and `/s` takes the quotes round all of it off), and PowerShell's `-Command`
        // takes it as one argument.
        let shell = |name: &str, line: &str| {
            let mut command = Command::new(name);
            if name == "cmd.exe" {
                command.raw_arg(format!("/d /s /c \"{line}\""));
            } else {
                command.args(["-NoProfile", "-NonInteractive", "-Command"]).arg(line);
            }
            command
        };
        for name in ["cmd.exe", "powershell.exe"] {
            for kept in ["words.txt", "told.txt"] {
                let _ = std::fs::remove_file(dir.join(kept));
            }
            let mut child = shell(name, &run_for("claude")).env("CURSIO_BIN", &recorder).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(report.as_bytes()).unwrap();
            assert!(child.wait().unwrap().success(), "{name} ran the line of a pane's agent");
            let kept = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap_or_default().trim().to_string();
            assert_eq!(kept("words.txt"), "hook claude", "{name}: the program is run with the words of the hook");
            assert_eq!(kept("told.txt"), report, "{name}: the report reaches it on its standard input");
            // Outside a pane, with no server and no program there, nothing is run and the agent is not held up; Gemini CLI is told `{}`.
            for (agent, said) in [("claude", ""), ("gemini", "{}")] {
                let output = shell(name, &run_for(agent)).env_remove("CURSIO_BIN").stdin(Stdio::null()).output().unwrap();
                assert!(output.status.success(), "{name} {agent}: nothing is done, and well");
                assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), said, "{name} {agent}");
            }
        }
    }

    /// A server that is only listening: it keeps what it is told, and says it is done with it. Its socket is `os_socket`'s: a Unix socket, and on Windows the file that
    /// names a port and holds the key.
    fn listening(name: &str) -> Option<(PathBuf, std::sync::mpsc::Receiver<Request>)> {
        use std::io::Write as _;
        // `cursio-hook-NAME-PID-N` under the temporary folder, or a short folder in `/tmp` where the socket would not bind under it.
        let dir = crate::testkit::scratch::socket_folder(&format!("hook-{name}"), "cursio.sock");
        let path = dir.join("cursio.sock");
        let listener = match crate::os_socket::Listener::bind(&path) {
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

    /// How many calls of the hook are made to a server that is listening.
    const CALLS: usize = 5;

    /// The most times that a call is tried again when it runs out of time, before the test says that none of them got through.
    const MOST_TRIES: usize = 40;

    /// What a call says when the hook gave up on the server: `TimedOut`, or `WouldBlock`, which is what a read or a write that ran out of its time
    /// says on a Unix.
    fn gave_up(error: &std::io::Error) -> bool {
        matches!(error.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock)
    }

    /// Calls `tell_outside` until one call gets through, and says how many calls that took. A call that gave up is the hook doing what it is meant to
    /// do with a server that did not answer within `OUTSIDE_WITHIN` (the word is of use to nobody late), which a machine that gave the server's
    /// thread no time for that long makes it do, so the call is made again; any other fault is a fault, and `MOST_TRIES` of them in a row is a hook
    /// that cannot tell a server that listens. The word of a call that gave up was written before the hook waited, so the server hears it too: the
    /// caller counts the words by the calls.
    fn told_until_it_got_through(path: &std::path::Path, report: &Value, verdict: impl Fn() -> Verdict) -> usize {
        for tried in 1..=MOST_TRIES {
            match tell_outside("claude", path, report, verdict()) {
                Ok(()) => return tried,
                Err(error) if gave_up(&error) => {}
                Err(error) => panic!("the hook failed with something that is not its own deadline: {error}"),
            }
        }
        panic!("none of {MOST_TRIES} calls to a server that was listening got through within its deadline")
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
        // No clock decides this test (b430): the hook's own deadline is `tell_within`'s, which gives up (`TimedOut` or `WouldBlock`) when the server
        // did not answer in time, so a call that got through (`Ok`) was inside it. Five calls get through, and each of all the calls put ONE word to
        // the server.
        let mut tried = 0;
        for _ in 0..CALLS {
            tried += told_until_it_got_through(&path, &report, || with_session(claude(&report), &report));
        }
        let words: Vec<Request> = (0..tried).map(|_| heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).expect("each call put its word to the server")).collect();
        assert!(heard.try_recv().is_err(), "no call put its word twice");
        let Some(Request::Outside { agent, key, state, message, session, cwd, host, pid, .. }) = words.into_iter().next() else {
            panic!("not the word");
        };
        assert_eq!((agent.as_str(), key.as_str()), ("Claude Code", "claude:0b1c-22"));
        assert_eq!((state, session.as_deref(), cwd.as_deref()), (Some(AgentState::Waiting), Some("0b1c-22"), Some("/work/app")));
        assert!(message.is_some_and(|message| message.contains("Bash") || message.contains("ls")));
        assert!(!host.is_empty() && pid.is_some_and(|pid| pid > 1));
        // The end of a session says no state; a helper's words, and what means nothing, say nothing at all.
        let tried = told_until_it_got_through(&path, &report, || Verdict::Clear);
        for _ in 0..tried {
            let Request::Outside { state, .. } = heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).unwrap() else { panic!() };
            assert_eq!(state, None);
        }
        tell_outside("claude", &path, &report, Verdict::Nothing).unwrap();
        let helper = Told { state: Some(AgentState::Working), subagent: Some(SubagentNote::default()), ..Told::default() };
        tell_outside("claude", &path, &report, Verdict::Say(helper)).unwrap();
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "nothing more was said");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A server that is listening, hears the word and never answers it: the connection is held open and silent until `release` is dropped.
    #[cfg(unix)]
    fn stalled(name: &str) -> Option<(PathBuf, std::sync::mpsc::Sender<()>)> {
        let dir = crate::testkit::scratch::socket_folder(&format!("hook-{name}"), "cursio.sock");
        let path = dir.join("cursio.sock");
        let listener = match std::os::unix::net::UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                return None;
            }
            Err(error) => panic!("{error}"),
        };
        let (release, held) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let mut reader = std::io::BufReader::new(stream);
                let _ = crate::wire::read_raw(&mut reader);
                let _ = crate::wire::read_raw(&mut reader);
                let _ = held.recv();
            }
        });
        Some((path, release))
    }

    /// The same on a Windows, where the socket is `os_socket`'s: a loopback port with a key (`Listener::bind` writes the file that names it).
    #[cfg(windows)]
    fn stalled(name: &str) -> Option<(PathBuf, std::sync::mpsc::Sender<()>)> {
        let dir = crate::testkit::scratch::socket_folder(&format!("hook-{name}"), "cursio.sock");
        let path = dir.join("cursio.sock");
        let listener = match crate::os_socket::Listener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                return None;
            }
            Err(error) => panic!("{error}"),
        };
        let (release, held) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Some(Ok(stream)) = listener.incoming().next() {
                let mut reader = std::io::BufReader::new(stream);
                let _ = crate::wire::read_raw(&mut reader);
                let _ = crate::wire::read_raw(&mut reader);
                let _ = held.recv();
            }
        });
        Some((path, release))
    }

    /// The point of the hook's deadline, which the test above leaves to `tell_within` (b430): an agent outside Cursio is not held up by a server
    /// that hears the word and never answers. The call gives up and says so; it does not wait for ever. It runs on a thread of its own, so that a
    /// hook that did wait fails this test in its own words after thirty seconds and does not stand in it. No clock bounds how long the call took.
    #[test]
    fn a_hook_that_tells_a_server_that_never_answers_gives_up_at_its_deadline_and_does_not_wait_for_ever() {
        let Some((path, release)) = stalled("silent") else { return };
        let (done, ended) = std::sync::mpsc::channel();
        let there = path.clone();
        std::thread::spawn(move || {
            let report = json!({"hook_event_name": "Stop", "session_id": "s"});
            let _ = done.send(tell_outside("claude", &there, &report, with_session(claude(&report), &report)).map_err(|error| error.kind()));
        });
        let said = ended.recv_timeout(crate::testkit::slack_for(Duration::from_secs(30)));
        drop(release);
        let said = said.expect("the hook waited thirty seconds for a server that never answers");
        assert!(matches!(said, Err(std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock)), "the hook gives up and says so: {said:?}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_hook_that_finds_no_server_says_nothing_and_fails_not() {
        let dir = crate::testkit::scratch::socket_folder("hook-none", "stale.sock");
        // Nothing there, a file, a folder: none is a socket, which one `stat` says.
        assert_eq!(socket_at(dir.join("cursio.sock")), None);
        std::fs::write(dir.join("file.sock"), b"x").unwrap();
        assert_eq!(socket_at(dir.join("file.sock")), None);
        assert_eq!(socket_at(dir.clone()), None);
        // A socket that nobody listens at (a server that was killed) is found by the stat, and refused at once.
        let stale = dir.join("stale.sock");
        match crate::os_socket::Listener::bind(&stale) {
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

    /// A Windows says that a port that nobody listens at refuses a connection after about two seconds (it asks again before it gives up), and the file of a server that
    /// is gone, whose process number a program that runs has taken since (a Windows hands numbers out again soon), names such a port. The hook of an agent outside Cursio
    /// gives itself `OUTSIDE_WITHIN` for all it says to the server; the connect is within it as the write and the read are, and does not wait for the refusal.
    #[cfg(windows)]
    #[test]
    fn a_hook_that_finds_the_file_of_a_server_that_listens_no_more_gives_up_at_its_deadline_and_not_at_the_refusal_of_the_system() {
        let dir = crate::testkit::scratch::socket_folder("hook-refused", "gone.sock");
        let gone = dir.join("gone.sock");
        match crate::os_socket::Listener::bind(&gone) {
            Ok(listener) => {
                let file = std::fs::read(&gone).unwrap();
                drop(listener);
                // The file stays as the server left it (with the number of this process, which runs, and the port that nobody listens at now).
                if !gone.exists() {
                    std::fs::write(&gone, file).unwrap();
                }
                let report = json!({"hook_event_name": "Stop", "session_id": "s"});
                let started = std::time::Instant::now();
                let told = tell_outside("claude", &gone, &report, with_session(claude(&report), &report));
                let took = started.elapsed();
                assert!(told.is_err(), "nothing listens at the port of the file: {told:?}");
                let most = crate::testkit::slack_below(Duration::from_secs(1), Duration::from_secs(2));
                assert!(took < most, "the hook waited {took:?} for a port that refuses, where it gives itself {OUTSIDE_WITHIN:?}");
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
                background: None,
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
    fn what_is_not_understood_is_left_alone() {
        assert_eq!(said(json!({})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "SomethingNew"})), Verdict::Nothing);
        assert_eq!(said(json!([1, 2])), Verdict::Nothing);
        assert_eq!(codex(&json!({"type": "something-else"})), Verdict::Nothing);
        assert_eq!(codex(&json!("text")), Verdict::Nothing);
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

    /// What the agents run does nothing, and succeeds, where there is no Cursio:
    /// the same settings are used on every machine.
    #[cfg(unix)]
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
                background: None,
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
                assert_eq!(parsed["hookSpecificOutput"]["additionalContext"], crate::hint::note(false));
            }
            // Codex and dsh print the plain lines.
            let codex_out = session_start_reply("codex", Some(&report), true, || true).expect("codex reply");
            assert_eq!(codex_out, crate::hint::note(false));
            let dsh_report = match source {
                Some(s) => json!({"event": "session-start", "source": s}),
                None => json!({"event": "session-start"}),
            };
            let dsh_out = session_start_reply("dsh", Some(&dsh_report), true, || true).expect("dsh reply");
            assert_eq!(dsh_out, crate::hint::note(false));
            assert_eq!(session_start_reply("dsh", Some(&dsh_report), false, || true), None);
            assert_eq!(session_start_reply("dsh", Some(&dsh_report), true, || false), None);

            // Cursor accepts SessionStart or sessionStart and prints additional_context.
            let cursor_report = match source {
                Some(s) => json!({"hook_event_name": "sessionStart", "source": s}),
                None => json!({"hook_event_name": "sessionStart"}),
            };
            let cursor_out = session_start_reply("cursor", Some(&cursor_report), true, || true).expect("cursor reply");
            let cursor_json: Value = serde_json::from_str(&cursor_out).expect("valid json");
            assert_eq!(cursor_json["additional_context"], crate::hint::note(false));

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

    #[test]
    fn the_start_of_a_session_hears_the_line_that_asks_for_a_name_only_when_the_note_has_it() {
        let report = json!({"hook_event_name": "SessionStart", "source": "startup"});
        let said = |note: Option<String>, agent: &str, in_pane: bool| session_start_note_reply(agent, Some(&report), in_pane, || note);
        // Off is what it always was: the lines that are kept by default, in the way of each agent. `pack_agents_one_briefing_1128` mended the counts to the NEW fact: the note is six lines
        // (the commands that Cursio has are their own line now) and the one that asks for a name is the seventh.
        assert_eq!(said(Some(crate::hint::note(false)), "codex", true), Some(crate::hint::note(false)));
        // On: the six and the seventh.
        let name = crate::briefing::fact_words(crate::briefing::Fact::Name, crate::briefing::Surface::Terminal);
        let seven = said(Some(crate::hint::note(true)), "codex", true).expect("codex reply");
        assert_eq!(seven.lines().count(), 7, "{seven}");
        assert!(seven.ends_with(&name), "{seven}");
        let claude: Value = serde_json::from_str(&said(Some(crate::hint::note(true)), "claude", true).expect("claude reply")).expect("valid json");
        assert_eq!(claude["hookSpecificOutput"]["additionalContext"], crate::hint::note(true));
        // With the note itself off, the person who asked for names hears that one line.
        assert_eq!(said(Some(name.clone()), "codex", true), Some(name));
        // Nothing to say, not in a pane, or not the start of a session: nothing, and the note is not even asked for.
        assert_eq!(said(None, "codex", true), None);
        assert_eq!(said(Some(crate::hint::note(true)), "codex", false), None);
        let stop = json!({"hook_event_name": "Stop"});
        let mut asked = false;
        assert_eq!(session_start_note_reply("codex", Some(&stop), true, || { asked = true; Some(crate::hint::note(true)) }), None);
        assert!(!asked, "the config is read for a start of a session and for nothing else");
    }

    #[test]
    fn warp_subagent_step_surfaces_tool_input_when_given_and_plain_verb_when_not() {
        let activity_of = |report: Value| -> Option<String> {
            match warp(&report) {
                Verdict::Say(told) => told.subagent.and_then(|sub| sub.activity),
                _ => None,
            }
        };
        for (tool, expected) in [
            ("Read", "Reading a file"),
            ("read", "Reading a file"),
            ("Edit", "Editing a file"),
            ("Write", "Writing a file"),
            ("Bash", "Running a command"),
            ("Grep", "Searching files"),
            ("Glob", "Searching files"),
        ] {
            assert_eq!(
                activity_of(json!({"event": "subagent_step", "agent": "omp", "session_id": "sub_1", "tool_name": tool})).as_deref(),
                Some(expected),
                "tool_name={tool}"
            );
            assert_eq!(
                activity_of(json!({"event": "subagent_step", "agent": "omp", "session_id": "sub_1", "current_tool": tool})).as_deref(),
                Some(expected),
                "current_tool={tool}"
            );
        }
        assert_eq!(
            activity_of(json!({
                "event": "subagent_step",
                "agent": "omp",
                "session_id": "sub_1",
                "tool_name": "Read",
                "tool_input": {"file_path": "/work/src/hooks.rs"}
            }))
            .as_deref(),
            Some("Read hooks.rs")
        );
        assert_eq!(
            activity_of(json!({
                "event": "subagent_step",
                "agent": "omp",
                "session_id": "sub_1",
                "tool_name": "bash",
                "tool_input": {"command": "cargo test --locked"}
            }))
            .as_deref(),
            Some("Ran cargo test --locked")
        );
    }
}
