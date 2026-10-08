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
    for line in input.get("command").and_then(Value::as_str).unwrap_or("").lines() {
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
        "Bash" | "BashOutput" => match field("command") {
            Some(command) => format!("Ran {}", first_line(command)),
            None => "Ran a command".to_string(),
        },
        "Read" => format!("Read {}", base(field("file_path")?)),
        "Edit" | "MultiEdit" | "NotebookEdit" => {
            format!("Edited {}", base(field("file_path").or_else(|| field("notebook_path"))?))
        }
        "Write" => format!("Wrote {}", base(field("file_path")?)),
        "Grep" | "Glob" => match field("pattern") {
            Some(pattern) => format!("Searched for {pattern}"),
            None => "Searched".to_string(),
        },
        "WebFetch" => match field("url") {
            Some(url) => format!(
                "Fetched {}",
                url.split("://").last().unwrap_or(url).split('/').next().unwrap_or(url)
            ),
            None => "Fetched a page".to_string(),
        },
        "WebSearch" => "Searched the web".to_string(),
        // Said when the helper is done: it ran, as a subagent.
        "Task" | "Agent" => match field("subagent_type") {
            Some(kind) => format!("Ran the {kind} subagent"),
            None => "Ran a subagent".to_string(),
        },
        "TodoWrite" => "Updated the plan".to_string(),
        other => format!("Used {}", other.trim_start_matches("mcp__").replace("__", " ")),
    };
    tidy_message(&said).map(|said| {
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
        "PermissionRequest" => Verdict::state(
            AgentState::Waiting,
            Some(match text(report, "tool_name") {
                Some(tool) => format!("Wants to use {tool}"),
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
        })
    };
    match event {
        // The user asked for something.
        "prompt_submit" => say(AgentState::Working, None, text(report, "query"), None),
        // A tool is done, so the agent is back at work: either it was let
        // run by the user, or it needed no one's say.
        "tool_complete" => say(
            AgentState::Working,
            None,
            None,
            text(report, "tool_name").and_then(|tool| step(tool, &Value::Null)),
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
        "stop_failure" => say(
            AgentState::Error,
            Some(text(report, "response").or_else(|| text(report, "error_type")).unwrap_or("Stopped by an error")),
            None,
            None,
        ),
        // A session beginning says nothing of how the agent is, and
        // `idle_prompt` is a reminder after a stop.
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
        },
    )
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

/// `cursio hook claude`, `codex` and `warp`: what the agents run. They never
/// fail the agent: outside Cursio, or with no server to tell, they do nothing.
pub fn hook_command(args: &[String]) -> i32 {
    let (Some(agent), rest) = (args.first().map(String::as_str), args.get(1..).unwrap_or_default()) else {
        eprintln!("usage: cursio hook claude|codex|warp [report]\n  (the report is read from standard input unless given)");
        return 2;
    };
    let read: fn(&Value) -> Verdict = match agent {
        "claude" => claude,
        "codex" => codex,
        "warp" => warp,
        other => {
            eprintln!("cursio: no hook for `{other}`; there are claude, codex and warp");
            return 2;
        }
    };
    // Outside Cursio there is nobody to tell, and nothing to read for.
    let Some(target) = target(None) else {
        return 0;
    };
    let report = match rest.first() {
        Some(report) => report.clone(),
        None => {
            let mut report = String::new();
            let _ = std::io::stdin().take(1 << 20).read_to_string(&mut report);
            report
        }
    };
    let Ok(report) = serde_json::from_str::<Value>(&report) else {
        return 0;
    };
    let told = match read(&report) {
        Verdict::Say(told) => tell(&target, told),
        Verdict::Clear => tell(&target, Told::default()),
        Verdict::Nothing => Ok(()),
    };
    if let Err(error) = told
        && std::env::var_os("CURSIO_DEBUG").is_some() {
            eprintln!("cursio: hook: {error}");
        }
    0
}

/// What an agent is set to run: nothing at all outside a Cursio pane, so that
/// the same settings can be used everywhere.
const RUN: &str = r#"[ -z \"$CURSIO_BIN\" ] || \"$CURSIO_BIN\" hook claude"#;

/// The same, as the command itself, rather than as it is written in JSON.
pub const RUN_CLAUDE: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook claude"#;

/// The events of Claude Code that Cursio is told of: a turn begins and ends, a
/// tool is done, it needs the user, the session ends, and a helper (a
/// subagent) starts and stops.
pub const CLAUDE_EVENTS: [&str; 7] = [
    "UserPromptSubmit",
    "PostToolUse",
    "Notification",
    "Stop",
    "SessionEnd",
    "SubagentStart",
    "SubagentStop",
];

/// The part of Claude Code's `~/.claude/settings.json` that tells Cursio.
pub fn claude_settings() -> String {
    let hook = |event: &str| {
        format!(
            r#"    "{event}": [{{ "hooks": [{{ "type": "command", "command": "{RUN}" }}] }}]"#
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
    serde_json::json!({ "type": "command", "command": RUN_CODEX, "timeout": CODEX_TIMEOUT })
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

/// `cursio hooks`: how to set the agents up.
pub fn hooks_command(args: &[String]) -> i32 {
    if let Some(verb @ ("install" | "uninstall" | "status")) = args.first().map(String::as_str) {
        return crate::install::command(verb, &args[1..]);
    }
    let which = args.first().map(String::as_str);
    let claude_wanted = matches!(which, None | Some("claude"));
    let codex_wanted = matches!(which, None | Some("codex"));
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
    if which == Some("omp") {
        println!(
            "omp: nothing to put in. omp tells a terminal how it is by itself, when the terminal says\n\
             that it hears (Cursio's panes do, by WARP_CLI_AGENT_PROTOCOL_VERSION in their environment)."
        );
        return 0;
    }
    if !claude_wanted && !codex_wanted {
        eprintln!("usage: cursio hooks [claude|codex|pi|opencode]");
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
    println!(
        "Or let Cursio do it: `cursio hooks install` adds them to the settings of the agents\n\
         that are installed (the file as it was is kept beside it; for Codex it also\n\
         records that its hooks are trusted, unless --no-trust), `cursio hooks status`\n\
         says whether they are there, and `cursio hooks uninstall` takes them out again.\n"
    );
    if which.is_none() {
        println!(
            "pi and OpenCode load extensions of their own: `cursio hooks pi` and `cursio hooks opencode`\n\
             show what Cursio puts there (`cursio hooks install pi` does it). omp says how it is by\n\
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

    #[test]
    fn the_command_is_the_same_as_written_and_as_run() {
        assert_eq!(RUN.replace("\\\"", "\""), RUN_CLAUDE);
        let settings: Value = serde_json::from_str(&claude_settings()).unwrap();
        assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["command"], RUN_CLAUDE);
        assert_eq!(settings["hooks"].as_object().unwrap().len(), CLAUDE_EVENTS.len());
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
        assert_eq!(
            said(json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash"})),
            state(AgentState::Waiting, Some("Wants to use Bash"))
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
        assert_eq!(said("stop_failure", json!({})), told(AgentState::Error, Some("Stopped by an error"), None, None));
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
    }

    #[test]
    fn status_wants_a_state_a_pane_and_a_server() {
        assert_eq!(status_command(&[]), 2);
        assert_eq!(status_command(&["sleepy".to_string()]), 2);
        assert_eq!(status_command(&["done".to_string(), "--pane".to_string()]), 2);
    }
}
