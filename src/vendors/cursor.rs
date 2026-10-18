//! Vendor specification for Cursor Agent.

use super::{McpConfigShape, VendorHooks, VendorId, VendorSpec};
use crate::hooks::{Told, Verdict, first_text, other_step, pretty_json, run_for, step, text};
use crate::install::{Hooked, is_ours, json_command, parse_json, pretty, read_for_status, shown, status_json};
use crate::procinfo;
use crate::wire::{AgentState, SubagentNote};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub struct CursorHooks;
pub static HOOKS: CursorHooks = CursorHooks;

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Cursor,
    key: "cursor",
    display_name: "Cursor Agent",
    chip_label: "Cursor",
    tui_binary: "cursor-agent",
    binaries: &["cursor-agent", "cursor-acp"],
    aliases: &[],
    default_acp_command: Some("cursor-agent acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CURSOR_CONFIG_DIR"),
    config_env_vars: &["CURSOR_CONFIG_DIR"],
    default_home_rel: ".cursor",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-cursor.svg",
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[".cursor/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: true,
    prompt_folders: &[("commands", false)],
    hooks: Some(&HOOKS),
    sessions: None,
};

impl VendorHooks for CursorHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        cursor(report)
    }

    fn folder(&self) -> PathBuf {
        cursor_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let path = folder.join("hooks.json");
        let place = shown(&path);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match cursor_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == CURSOR_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), CURSOR_EVENTS.len()),
        };
        (state, place)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        cursor_command(verb, dry)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        cursor_command_at(&folder.join("hooks.json"), verb, dry)
    }

    fn reply_of(&self, report: Option<&Value>) -> Option<&'static str> {
        Some(match report.and_then(|report| text(report, "hook_event_name")) {
            Some("beforeSubmitPrompt") => r#"{"continue":true}"#,
            Some("subagentStart") => r#"{"permission":"allow"}"#,
            _ => "{}",
        })
    }

    fn session_start_reply(&self, report: &Value, hint: &str) -> Option<String> {
        if report.get("hookEventName").is_some() {
            return None;
        }
        if !matches!(text(report, "hook_event_name"), Some("sessionStart" | "SessionStart")) {
            return None;
        }
        if !matches!(text(report, "source"), None | Some("startup" | "resume" | "clear" | "compact" | "fork")) {
            return None;
        }
        Some(
            json!({
                "additional_context": hint,
            })
            .to_string(),
        )
    }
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
    json!({ "command": run_for("cursor"), "timeout": CURSOR_TIMEOUT })
}

/// Cursor's `~/.cursor/hooks.json`, with only what tells Cursio in it.
pub fn cursor_settings() -> String {
    let hooks: Map<String, Value> =
        CURSOR_EVENTS.into_iter().map(|event| (event.to_string(), json!([cursor_hook()]))).collect();
    pretty_json(&json!({ "version": 1, "hooks": hooks }))
}

/// What Cursor Agent's hooks are told, by the names of its own events
/// (`beforeSubmitPrompt`, `stop`). It has none for asking the user, which its
/// screen says.
pub fn cursor(report: &Value) -> Verdict {
    // Grok reads Cursor's hooks too, and tells them in its words.
    if report.get("hookEventName").is_some() {
        return super::grok::grok(report);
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
            text(report, "command").and_then(|command| step("Bash", &json!({ "command": command }))),
        ),
        "afterFileEdit" => working(
            text(report, "file_path").and_then(|path| step("Edit", &json!({ "file_path": path }))),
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

/// Where Cursor keeps its things, the hooks it runs for the user among them.
pub fn cursor_folder() -> PathBuf {
    procinfo::home().unwrap_or_default().join(".cursor")
}

/// Where Cursor keeps the hooks of the user.
pub fn cursor_path() -> PathBuf {
    cursor_folder().join("hooks.json")
}

/// The settings with Cursio's hooks in them, and which events were added to.
pub fn cursor_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    let mut settings = parse_json(text)?;
    settings.entry("version").or_insert_with(|| json!(1));
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("has a \"hooks\" that is not an object")?;
    let mut added = Vec::new();
    for &event in &CURSOR_EVENTS {
        let entries = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("has hooks for {event} that are not a list"))?;
        if entries.iter().any(|hook| is_ours(hook, "cursor")) {
            continue;
        }
        entries.push(cursor_hook());
        added.push(event);
    }
    Ok((!added.is_empty()).then(|| (pretty(settings), added)))
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub fn cursor_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    let mut settings = parse_json(text)?;
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut removed = Vec::new();
    for (event, entries) in hooks.iter_mut() {
        let Some(entries) = entries.as_array_mut() else {
            continue;
        };
        let before = entries.len();
        entries.retain(|hook| !is_ours(hook, "cursor"));
        if entries.len() != before {
            removed.push(event.clone());
        }
    }
    for event in &removed {
        if hooks.get(event).and_then(Value::as_array).is_some_and(Vec::is_empty) {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() && !removed.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok((!removed.is_empty()).then(|| (pretty(settings), removed)))
}

/// Which of the events the settings have a hook of Cursio's for.
pub fn cursor_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    let settings = parse_json(text)?;
    Ok(CURSOR_EVENTS
        .iter()
        .copied()
        .filter(|event| {
            settings
                .get("hooks")
                .and_then(|hooks| hooks.get(*event))
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().any(|hook| is_ours(hook, "cursor")))
        })
        .collect())
}

/// The same for Cursor Agent: the hooks of the user are one file.
pub(crate) fn cursor_command(verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    cursor_command_at(&cursor_path(), verb, dry)
}

pub(crate) fn cursor_command_at(path: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "cursor", &CURSOR_EVENTS.len(), cursor_has),
        |text| cursor_add(text).map(|done| done.map(|(text, _)| text)),
        |text| cursor_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::with_session;

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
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
            let Verdict::Say(through) = with_session(super::super::claude::claude(&report), &report) else { panic!("{event} says something") };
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
    fn cursor_works_and_is_done_and_says_what_it_did() {
        let said = |report: Value| cursor(&report);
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
    fn cursor_gets_its_hooks_as_they_are_listed_and_the_version_of_the_file() {
        let (text, added) = cursor_add(None).unwrap().unwrap();
        assert_eq!(added, CURSOR_EVENTS);
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["hooks"]["stop"][0]["command"], run_for("cursor"));
        // What is his stays where it was, whatever the version he gave.
        let before = r#"{"version": 2, "hooks": {"stop": [{"command": "./audit.sh", "loop_limit": 3}], "preToolUse": [{"command": "./guard.sh"}]}}"#;
        let (after, _) = cursor_add(Some(before)).unwrap().unwrap();
        let value: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(value["version"], 2);
        let stop = value["hooks"]["stop"].as_array().unwrap();
        assert_eq!((stop.len(), stop[0]["command"].as_str(), stop[0]["loop_limit"].as_u64()), (2, Some("./audit.sh"), Some(3)));
        assert_eq!(value["hooks"]["preToolUse"].as_array().unwrap().len(), 1, "what Cursio does not listen to is not touched");
        assert!(cursor_add(Some(&after)).unwrap().is_none(), "not added twice");
        assert_eq!(cursor_has(Some(&after)).unwrap().len(), CURSOR_EVENTS.len());
        // Taken out, his are left.
        let (gone, removed) = cursor_remove(Some(&after)).unwrap().unwrap();
        assert_eq!(removed.len(), CURSOR_EVENTS.len());
        let value: Value = serde_json::from_str(&gone).unwrap();
        assert_eq!(value["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"].as_object().unwrap().len(), 2, "his two events, and no more");
        assert!(cursor_remove(Some(&gone)).unwrap().is_none());
        // What cannot be understood is not touched.
        assert!(cursor_add(Some(r#"{"hooks": []}"#)).unwrap_err().contains("not an object"));
        assert!(cursor_add(Some(r#"{"hooks": {"stop": {}}}"#)).unwrap_err().contains("not a list"));
        assert!(cursor_add(Some("[1]")).is_err());
    }
}
