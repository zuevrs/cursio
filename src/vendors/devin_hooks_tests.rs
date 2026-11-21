//! The hooks of Devin CLI (`devin.rs`): what its six events say, how Cursio puts its entries into Devin's `config.json` without touching the person's own, and how a Devin session
//! that also runs Cursio's copy in Claude Code's settings is told once. The events and their fields are what a real run made on 2026-11-21 (version 3000.14.30821, through ACP):
//! `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `SessionEnd`. `PermissionRequest` was never made by a run, so its test says it reads the shape of Claude Code's
//! and nothing more. Every file here is made under a folder of the test's own; no real Devin is started.

use super::VendorHooks;
use super::devin::{DEVIN_EVENTS, HOOKS, devin, devin_add, devin_command_at, devin_has, devin_hook, devin_remove, is_devin_report};
use crate::hooks::{Told, Verdict};
use crate::install::{ADDED, HAS, HAS_NONE, Hooked, TOOK, backup_path};
use crate::testkit::scratch::Scratch;
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::Path;

/// A report as Devin gave it to a hook of a run: Claude Code's shape in `snake_case`, the session named by two words.
fn seen(event: &str, more: Value) -> Value {
    let mut report = json!({ "session_id": "innate-mind", "hook_event_name": event, "cwd": "/tmp/devin-project" });
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        report[key] = value;
    }
    report
}

/// The settings of a person who has used Devin: its own keys in their order, a hook of their own on an event that Cursio uses and another on one that it does not, and a key after `hooks`.
const PERSONS: &str = r#"{
  "version": 1,
  "shell": "zsh",
  "theme_mode": "dark",
  "hooks": {
    "Stop": [
      { "hooks": [ { "type": "command", "command": "echo mine-after-a-turn" } ] }
    ],
    "PreToolUse": [
      { "matcher": "exec", "hooks": [ { "type": "command", "command": "echo mine-before-a-command", "timeout": 5 } ] }
    ]
  },
  "zz_last_key": { "kept": true }
}
"#;

fn file_with(folder: &Scratch, text: &str) -> std::path::PathBuf {
    let path = folder.create().join("config.json");
    std::fs::write(&path, text).unwrap();
    path
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn keys(value: &Value) -> Vec<&str> {
    value.as_object().unwrap().keys().map(String::as_str).collect()
}

#[test]
fn a_prompt_is_work_and_the_words_of_it_are_the_task() {
    let said = devin(&seen("UserPromptSubmit", json!({ "prompt": "read notes.txt", "prompt_id": "p1", "source": "user" })));
    assert_eq!(said, Verdict::Say(Told { state: Some(AgentState::Working), task: Some("read notes.txt".to_string()), ..Told::default() }));
}

#[test]
fn a_tool_that_is_done_is_a_step_and_one_that_is_about_to_run_is_only_work() {
    let input = json!({ "file_path": "/tmp/devin-project/notes.txt" });
    let before = devin(&seen("PreToolUse", json!({ "tool_name": "read", "tool_input": input, "tool_use_id": "t1" })));
    assert_eq!(before, Verdict::Say(Told { state: Some(AgentState::Working), ..Told::default() }), "it is about to read: at work, no step said yet");
    let after = devin(&seen(
        "PostToolUse",
        json!({ "tool_name": "read", "tool_input": input, "tool_use_id": "t1", "tool_response": { "success": true, "output": "hello" } }),
    ));
    assert_eq!(after, Verdict::Say(Told { state: Some(AgentState::Working), activity: Some("Read notes.txt".to_string()), ..Told::default() }));
}

#[test]
fn the_end_of_a_turn_is_done_and_says_the_last_words_of_the_agent() {
    let said = devin(&seen("Stop", json!({ "last_assistant_message": "The file says hello.", "stop_hook_active": false })));
    assert_eq!(said, Verdict::state(AgentState::Done, Some("The file says hello.".to_string())));
    assert_eq!(devin(&seen("Stop", json!({ "stop_hook_active": false }))), Verdict::state(AgentState::Done, None), "no last words: done, and nothing to quote");
}

#[test]
fn a_session_that_starts_or_ends_is_no_state_and_one_that_goes_on_after_a_compaction_is_left_alone() {
    assert_eq!(devin(&seen("SessionStart", json!({ "source": "startup" }))), Verdict::Clear, "SEEN: startup");
    for source in ["resume", "clear"] {
        assert_eq!(devin(&seen("SessionStart", json!({ "source": source }))), Verdict::Clear, "{source}");
    }
    assert_eq!(devin(&seen("SessionStart", json!({}))), Verdict::Clear, "no source says a start too");
    assert_eq!(devin(&seen("SessionStart", json!({ "source": "compact" }))), Verdict::Nothing, "the middle of a session is not its start");
    assert_eq!(devin(&seen("SessionEnd", json!({ "reason": "other" }))), Verdict::Clear);
}

/// `PermissionRequest` is on Devin's page and in no run of it (the six events of the run did not have it), so what Cursio reads is the shape that Claude Code's has, and this test pins that and no more.
/// The only name of a tool of Devin's that was seen is `read`: a name that `hooks::normal` knows for a command is said as a command (`bash` stands for the name of Devin's own, which is not known),
/// and a name that it does not know is said as it is.
#[test]
fn a_request_for_a_permission_that_no_run_has_made_yet_is_read_as_claude_codes_is_and_waits() {
    let said = devin(&seen("PermissionRequest", json!({ "tool_name": "bash", "tool_input": { "command": "cargo test" } })));
    let Verdict::Say(told) = said else { panic!("a request to be allowed is told: {said:?}") };
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Wants to run cargo test"));
    let unknown = devin(&seen("PermissionRequest", json!({ "tool_name": "exec", "tool_input": { "command": "cargo test" } })));
    let Verdict::Say(told) = unknown else { panic!("a request to be allowed is told: {unknown:?}") };
    assert_eq!(told.message.as_deref(), Some("Wants to use exec"), "a name that nothing knows is not guessed at");
    let bare = devin(&seen("PermissionRequest", json!({})));
    assert_eq!(bare, Verdict::state(AgentState::Waiting, Some("Wants a permission".to_string())), "no tool named: still waiting, in plain words");
}

#[test]
fn an_event_that_nobody_installs_or_saw_tells_the_pane_nothing() {
    for event in ["PostCompaction", "Notification", "SubagentStop", "SomethingNew"] {
        assert_eq!(devin(&seen(event, json!({}))), Verdict::Nothing, "{event}");
    }
    assert_eq!(devin(&json!({ "session_id": "innate-mind" })), Verdict::Nothing, "a report with no event name");
    assert!(!DEVIN_EVENTS.contains(&"PreToolUse") && !DEVIN_EVENTS.contains(&"PostCompaction"), "seen and not set up, and not seen");
}

/// The events that are set up are the ones above that say something a pane shows: a turn begins and ends, a tool is done, it asks to be allowed, a session begins and ends.
#[test]
fn the_entry_that_cursio_writes_is_a_command_that_runs_its_own_hook_and_names_no_matcher_and_no_timeout() {
    let hook = devin_hook();
    assert_eq!(hook["type"], "command");
    let command = hook["command"].as_str().expect("a command");
    assert!(command.contains("CURSIO_BIN") && command.contains("hook devin"), "{command}");
    assert!(hook.get("timeout").is_none(), "what unit a timeout counts in was never seen: {hook}");
    assert_eq!(DEVIN_EVENTS, ["SessionStart", "UserPromptSubmit", "PostToolUse", "PermissionRequest", "Stop", "SessionEnd"]);
}

#[test]
fn installing_adds_the_six_events_and_keeps_every_key_and_hook_of_the_person_in_their_order() {
    let folder = Scratch::new("devin_hooks_merge");
    let path = file_with(&folder, PERSONS);
    let (lines, problem) = devin_command_at(&path, "install", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains(ADDED), "{lines:?}");

    let after: Value = serde_json::from_str(&read(&path)).unwrap();
    let before: Value = serde_json::from_str(PERSONS).unwrap();
    assert_eq!(keys(&after), ["version", "shell", "theme_mode", "hooks", "zz_last_key"], "the person's keys keep their order and none is replaced");
    for key in ["version", "shell", "theme_mode", "zz_last_key"] {
        assert_eq!(after[key], before[key], "{key}");
    }
    assert_eq!(after["hooks"]["PreToolUse"], before["hooks"]["PreToolUse"], "an event that Cursio does not use is not touched");
    assert_eq!(keys(&after["hooks"]), ["Stop", "PreToolUse", "SessionStart", "UserPromptSubmit", "PostToolUse", "PermissionRequest", "SessionEnd"], "their events first, in their order");
    let stop = after["hooks"]["Stop"].as_array().unwrap();
    assert_eq!(stop[0], before["hooks"]["Stop"][0], "their own hook on Stop stays first, as it was");
    assert_eq!(stop.len(), 2, "and Cursio's is one entry beside it");
    assert_eq!(stop[1]["hooks"][0], devin_hook());
    assert_eq!(devin_has(Some(&read(&path))).unwrap(), DEVIN_EVENTS);
    assert_eq!(read(&backup_path(&path)), PERSONS, "the file as the person had it is kept beside it");
}

#[test]
fn installing_twice_changes_nothing_the_second_time_and_a_dry_run_changes_nothing_at_all() {
    let folder = Scratch::new("devin_hooks_twice");
    let path = file_with(&folder, PERSONS);

    let (lines, problem) = devin_command_at(&path, "install", true);
    assert_eq!(problem, None);
    assert!(lines[0].contains("would change"), "{lines:?}");
    assert_eq!(read(&path), PERSONS, "a dry run writes nothing");
    assert!(!backup_path(&path).exists(), "and keeps no copy");

    devin_command_at(&path, "install", false);
    let once = read(&path);
    let (lines, problem) = devin_command_at(&path, "install", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains(HAS), "{lines:?}");
    assert_eq!(read(&path), once, "the second install leaves the file as it is");
}

#[test]
fn uninstalling_takes_only_cursios_entries_out_and_leaves_the_rest_as_the_person_had_it() {
    let folder = Scratch::new("devin_hooks_out");
    let path = file_with(&folder, PERSONS);
    devin_command_at(&path, "install", false);
    let (lines, problem) = devin_command_at(&path, "uninstall", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains(TOOK), "{lines:?}");

    let after: Value = serde_json::from_str(&read(&path)).unwrap();
    let before: Value = serde_json::from_str(PERSONS).unwrap();
    assert_eq!(after, before, "every key and every hook of the person's is as it was");
    assert_eq!(keys(&after), keys(&before), "in their order");
    assert_eq!(keys(&after["hooks"]), ["Stop", "PreToolUse"]);
    assert_eq!(devin_has(Some(&read(&path))).unwrap(), Vec::<&str>::new());
    assert!(path.exists(), "the file is Devin's own and is never taken away");

    let (lines, problem) = devin_command_at(&path, "uninstall", false);
    assert_eq!((problem, lines[0].contains(HAS_NONE)), (None, true), "a second uninstall has nothing to take: {lines:?}");
}

#[test]
fn a_file_that_has_only_cursios_entries_loses_its_hooks_key_and_keeps_the_rest() {
    let folder = Scratch::new("devin_hooks_only");
    let path = file_with(&folder, "{\n  \"version\": 1,\n  \"theme_mode\": \"light\"\n}\n");
    devin_command_at(&path, "install", false);
    devin_command_at(&path, "uninstall", false);
    let after: Value = serde_json::from_str(&read(&path)).unwrap();
    assert_eq!(after, json!({ "version": 1, "theme_mode": "light" }));
}

#[test]
fn a_devin_that_has_not_run_has_no_file_and_none_is_made_for_it() {
    let folder = Scratch::new("devin_hooks_absent");
    let path = folder.create().join("config.json");
    let (lines, problem) = devin_command_at(&path, "install", false);
    assert!(lines.is_empty(), "{lines:?}");
    let problem = problem.expect("the person is told why");
    assert!(problem.contains("is not there yet") && problem.contains("start it once"), "{problem}");
    assert!(!path.exists(), "Cursio does not make the file");
    let (lines, _) = devin_command_at(&path, "status", false);
    assert!(lines[0].contains("no hooks in"), "{lines:?}");
    let (lines, problem) = devin_command_at(&path, "uninstall", false);
    assert_eq!((problem, lines[0].contains(HAS_NONE)), (None, true), "{lines:?}");
    assert!(!path.exists());
}

#[test]
fn a_file_that_is_not_json_or_has_a_hooks_that_is_not_an_object_is_told_and_left_as_it_is() {
    for (name, text, why) in [
        ("not_json", "{ \"version\": 1, ", "is not valid JSON"),
        ("hooks_list", "{ \"hooks\": [] }", "\"hooks\" that is not an object"),
        ("event_object", "{ \"hooks\": { \"Stop\": {} } }", "hooks for Stop that are not a list"),
    ] {
        let folder = Scratch::new(&format!("devin_hooks_{name}"));
        let path = file_with(&folder, text);
        let (lines, problem) = devin_command_at(&path, "install", false);
        let problem = problem.unwrap_or_else(|| panic!("{name}: no problem told, said {lines:?}"));
        assert!(problem.contains(why), "{name}: {problem}");
        assert_eq!(read(&path), text, "{name}: the file is as it was");
    }
}

#[test]
fn status_says_how_it_stands_and_the_card_reads_the_same_file_in_the_folder_it_is_given() {
    let folder = Scratch::new("devin_hooks_status");
    let (state, place) = HOOKS.is_installed_in(&folder);
    assert_eq!(state, Hooked::NotHere, "no folder: Devin is not here ({place})");

    let path = file_with(&folder, PERSONS);
    assert!(place.ends_with("config.json"), "{place}");
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::No, "their hooks are not Cursio's");
    let (lines, _) = devin_command_at(&path, "status", false);
    assert!(lines[0].contains("no hooks in"), "{lines:?}");

    let (lines, problem) = HOOKS.install_or_remove_in(&folder, "install", false, true);
    assert_eq!(problem, None);
    assert!(lines[0].contains(ADDED), "{lines:?}");
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);
    let (lines, _) = devin_command_at(&path, "status", false);
    assert!(lines[0].contains("installed in"), "{lines:?}");

    let some = devin_add(Some("{}")).unwrap().unwrap().0;
    let mut half: Value = serde_json::from_str(&some).unwrap();
    for event in &DEVIN_EVENTS[2..] {
        half["hooks"].as_object_mut().unwrap().shift_remove(*event);
    }
    std::fs::write(&path, half.to_string()).unwrap();
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Partly(2, DEVIN_EVENTS.len()));

    std::fs::write(&path, "[1, 2]").unwrap();
    assert!(matches!(HOOKS.is_installed_in(&folder).0, Hooked::Unreadable(_)));
}

#[test]
fn what_devin_runs_through_claude_codes_settings_is_dropped_there_and_told_once_by_its_own_entry() {
    let claude = &crate::vendors::claude::HOOKS;
    let own = &HOOKS;
    for (event, more) in [
        ("SessionStart", json!({ "source": "startup" })),
        ("UserPromptSubmit", json!({ "prompt": "read notes.txt", "prompt_id": "p1", "source": "user" })),
        ("PreToolUse", json!({ "tool_name": "read", "tool_input": { "file_path": "/tmp/x/notes.txt" }, "tool_use_id": "t1" })),
        ("PostToolUse", json!({ "tool_name": "read", "tool_input": { "file_path": "/tmp/x/notes.txt" }, "tool_use_id": "t1", "tool_response": { "success": true, "output": "hi" } })),
        ("Stop", json!({ "last_assistant_message": "done", "stop_hook_active": false })),
        ("SessionEnd", json!({ "reason": "other" })),
    ] {
        let report = seen(event, more);
        assert_eq!(claude.parse_hook_stdin(&report), Verdict::Nothing, "{event}: the copy in Claude Code's settings says nothing of a session of Devin's");
        assert_ne!(own.parse_hook_stdin(&report), Verdict::Nothing, "{event}: its own entry says it, once");
    }
    assert_eq!(claude.level_ran(&seen("Stop", json!({}))), None, "the end of a Devin turn is not a turn of Claude Code's");
    assert_eq!(
        crate::hooks::session_start_note_reply("claude", Some(&seen("SessionStart", json!({ "source": "startup" }))), true, || Some("a hint".to_string())),
        None,
        "the five lines for Claude Code are not put into a Devin session"
    );
}

#[test]
fn a_session_of_claude_code_is_still_told_through_its_own_name() {
    let claude = &crate::vendors::claude::HOOKS;
    let own = |event: &str, more: Value| {
        let mut report = seen(event, more);
        report["session_id"] = json!("3f8b0c1e-5d2a-4a77-9c1b-0e2d7f6a9b10");
        report
    };
    let Verdict::Say(told) = claude.parse_hook_stdin(&own("UserPromptSubmit", json!({ "prompt": "hi" }))) else { panic!("Claude Code's own prompt is told") };
    assert_eq!((told.state, told.task.as_deref()), (Some(AgentState::Working), Some("hi")));
    assert!(claude.level_ran(&own("Stop", json!({}))).is_some(), "a turn of Claude Code's is still a turn");
    assert!(
        crate::hooks::session_start_note_reply("claude", Some(&own("SessionStart", json!({ "source": "startup" }))), true, || Some("a hint".to_string())).is_some(),
        "and Claude Code still takes the five lines"
    );
}

#[test]
fn whose_a_report_is_is_told_by_the_look_of_its_session_and_by_the_environment_of_the_hook() {
    let with_id = |id: &str| json!({ "session_id": id, "hook_event_name": "Stop" });
    for id in ["innate-mind", "calm-river", "ab-cd", "abcdefghijklmn-abcdefghijklmn"] {
        assert!(is_devin_report(&with_id(id), false), "{id}: two words of lower case");
    }
    for id in ["", "a-b", "innate-mind-again", "Innate-Mind", "innate_mind", "innate", "abcdefghijklmno-abc", "3f8b0c1e-5d2a-4a77-9c1b-0e2d7f6a9b10"] {
        assert!(!is_devin_report(&with_id(id), false), "{id:?} is not the look of Devin's");
    }
    assert!(is_devin_report(&with_id("x_1"), true), "a look that is neither: the variable that only Devin's hooks have says it");
    assert!(!is_devin_report(&with_id("x_1"), false));
    assert!(is_devin_report(&json!({ "hook_event_name": "Stop" }), true), "no id at all, and the variable");
    assert!(!is_devin_report(&with_id("3f8b0c1e-5d2a-4a77-9c1b-0e2d7f6a9b10"), true), "an id of Claude Code's wins over the variable: a Claude Code started in a shell that Devin started");
}

#[test]
fn removing_cursios_hooks_from_claude_codes_settings_does_not_touch_devins_and_the_other_way_round() {
    let claude_side = crate::vendors::claude::claude_add_for(Some(PERSONS), None).unwrap().unwrap().0;
    let both = devin_add(Some(&claude_side)).unwrap().unwrap().0;
    let without_devin = devin_remove(Some(&both)).unwrap().unwrap().0;
    assert_eq!(devin_has(Some(&without_devin)).unwrap(), Vec::<&str>::new());
    assert!(without_devin.contains("hook claude"), "Cursio's entries for Claude Code stay when Devin's go");
    let without_claude = crate::install::hooks_remove(Some(&both), "claude").unwrap().unwrap().0;
    assert_eq!(devin_has(Some(&without_claude)).unwrap(), DEVIN_EVENTS, "and Devin's stay when Claude Code's go");
}
