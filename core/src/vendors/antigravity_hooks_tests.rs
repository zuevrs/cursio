//! The hooks of Antigravity, as SEEN on a real `agy` 1.5.11 on 2026-11-21 (one run over ACP, with a model that needed no sign-in): the six events and what each payload holds, the file
//! that names the hooks and the layout each event takes in it, and Cursio's own named hook among the person's. Every test goes through the card (`VendorSpec::hooks`) and a home of its
//! own, never the real one, and runs no agent. The payloads are built from the real ones (the same keys and kinds of value; the folders and the words are made up), and the layout of the
//! file and the words of `Stop` from what the program's own guide says (embedded in the binary, SEEN).

use super::VendorId;
use crate::hooks::{Told, Verdict, with_session};
use crate::install::Hooked;
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const CONVERSATION: &str = "0b4d6c1e-7a52-4f0e-9d3a-5c8e21f7a9b4";
const TASK: &str = "Read notes.txt and say what is in it";

fn hooks() -> &'static dyn super::VendorHooks {
    VendorId::Antigravity.spec().hooks.expect("Antigravity has hooks: six events were seen to run")
}

/// The fields that every payload of the run held (SEEN): all camelCase, and the event named in `hookEventName`.
fn payload(event: &str, more: Value) -> Value {
    let mut report = json!({
        "conversationId": CONVERSATION,
        "workspacePaths": ["/work/app"],
        "cwd": "/work/app",
        "transcriptPath": "/data/conversations/transcript.jsonl",
        "artifactDirectoryPath": "/data/artifacts",
        "modelName": "gemini-3.1-pro-low",
        "lastUserInput": TASK,
        "hookEventName": event,
    });
    for (key, value) in more.as_object().into_iter().flatten() {
        report[key] = value.clone();
    }
    report
}

/// A tool event: `toolCall` holds `id`, `name` and `args` (`read_file` took `Path`, SEEN), and `PostToolUse` has an `error` that is empty when the tool went well (SEEN).
fn tool_event(event: &str, more: Value) -> Value {
    let mut report = payload(event, json!({"stepIdx": 2, "toolCall": {"id": "call-1", "name": "read_file", "args": {"Path": "/work/app/notes.txt"}}}));
    if event == "PostToolUse" {
        report["error"] = json!("");
    }
    for (key, value) in more.as_object().into_iter().flatten() {
        report[key] = value.clone();
    }
    report
}

fn stop(more: Value) -> Value {
    let mut report = payload("Stop", json!({"terminationReason": "NO_TOOL_CALL", "fullyIdle": true, "continuationActive": false, "executionNum": 0, "error": ""}));
    for (key, value) in more.as_object().into_iter().flatten() {
        report[key] = value.clone();
    }
    report
}

fn said(report: &Value) -> Verdict {
    hooks().parse_hook_stdin(report)
}

fn working(task: Option<&str>, activity: Option<&str>) -> Verdict {
    Verdict::Say(Told { state: Some(AgentState::Working), task: task.map(str::to_string), activity: activity.map(str::to_string), ..Told::default() })
}

#[test]
fn each_of_the_six_events_is_read_by_its_name() {
    assert_eq!(said(&payload("SessionStart", json!({}))), Verdict::Clear, "a session began: the pane's agent is cleared");
    assert_eq!(said(&payload("PreInvocation", json!({"initialNumSteps": 1, "invocationNum": 0}))), working(Some(TASK), None), "its first invocation says it works and what it was asked");
    assert_eq!(said(&tool_event("PreToolUse", json!({}))), working(None, None), "a tool is about to run: it works, and no step is told yet");
    assert_eq!(said(&tool_event("PostToolUse", json!({}))), working(None, Some("Read notes.txt")), "a tool ended: the step it took");
    assert_eq!(said(&payload("PostInvocation", json!({}))), Verdict::Nothing, "PostInvocation says nothing that the others do not");
    assert_eq!(said(&stop(json!({}))), Verdict::state(AgentState::Done, None), "Stop with no error is the end of the turn");
}

#[test]
fn a_turns_task_is_told_at_its_first_invocation_only_and_that_is_the_one_numbered_0() {
    // Mended to the new fact (the real payloads, which this test had not seen): the number of an invocation BEGINS AT 0. A turn that used two tools had three `PreInvocation`s, 0, 1 and 2, with
    // `initialNumSteps` 1, 3 and 5. The card counted from 1, so the first invocation told nothing and the second told the task after a step had been taken.
    assert_eq!(said(&payload("PreInvocation", json!({"initialNumSteps": 1, "invocationNum": 0}))), working(Some(TASK), None), "the first invocation of a turn tells what it was asked");
    // The later invocations of a turn are the agent going on after its tools: they say it works, and not what it was asked again (a new task begins the turn over, and wipes the steps taken).
    assert_eq!(said(&payload("PreInvocation", json!({"initialNumSteps": 3, "invocationNum": 1}))), working(None, None), "the invocation numbered 1 is the second");
    assert_eq!(said(&payload("PreInvocation", json!({"initialNumSteps": 5, "invocationNum": 2}))), working(None, None));
    // A payload with no number of its own is not taken for the first, and one with no words of the person's has no task to tell.
    assert_eq!(said(&payload("PreInvocation", json!({}))), working(None, None));
    assert_eq!(said(&payload("PreInvocation", json!({"invocationNum": 0, "lastUserInput": "  "}))), working(None, None));
}

#[test]
fn a_command_that_ended_is_said_as_the_command_it_ran() {
    // SEEN: its command tool is `run_command`, with the command in `CommandLine` (and `WaitMsBeforeAsync` and `toolSummary` beside it), and a failing command has an `error` such as `exit status 1`
    // (its guide). The common words know a command by `shell` and `command`, so the card names the tool for them.
    let command = |line: &str, error: Value| {
        let mut report = tool_event("PostToolUse", json!({"toolCall": {"id": "call-2", "name": "run_command", "args": {"CommandLine": line, "WaitMsBeforeAsync": 5000, "toolSummary": "Check the size"}}}));
        report["error"] = error;
        report
    };
    assert_eq!(said(&command("wc -c notes.txt", json!(""))), working(None, Some("Ran wc -c notes.txt")));
    assert_eq!(said(&command("cd /work/app && cargo test", json!(""))), working(None, Some("Ran cargo test")), "the folder that it is changed into first is not what it ran");
    assert_eq!(said(&command("cargo test", json!("exit status 1"))), working(None, None), "a command that failed is not a step that was taken");
    // Before it runs, it is only at work.
    let before = tool_event("PreToolUse", json!({"toolCall": {"id": "call-2", "name": "run_command", "args": {"CommandLine": "wc -c notes.txt"}}}));
    assert_eq!(said(&before), working(None, None));
}

#[test]
fn a_tool_that_ended_is_a_step_and_one_that_failed_is_not() {
    let failed = tool_event("PostToolUse", json!({"error": "no such file"}));
    assert_eq!(said(&failed), working(None, None), "a failed tool is still work in hand, and no step that took place is told");
    for empty in [json!(""), json!(null), json!({})] {
        let report = tool_event("PostToolUse", json!({"error": empty}));
        assert_eq!(said(&report), working(None, Some("Read notes.txt")), "an `error` that holds nothing is no error: {report}");
    }
    // The arguments are named with a capital (`Path`), which the words of the rail look for in the lower case.
    let two_words = tool_event("PostToolUse", json!({"toolCall": {"id": "c", "name": "read_file", "args": {"AbsolutePath": "/work/app/src/lib.rs"}}}));
    assert_eq!(said(&two_words), working(None, Some("Read lib.rs")));
}

#[test]
fn a_stop_with_an_error_is_an_error_with_its_first_line() {
    assert_eq!(said(&stop(json!({"error": "model overloaded\nretry in a minute"}))), Verdict::state(AgentState::Error, Some("model overloaded".to_string())));
    assert_eq!(said(&stop(json!({"error": {"message": "quota exceeded"}}))), Verdict::state(AgentState::Error, Some("quota exceeded".to_string())));
    assert_eq!(said(&stop(json!({"error": {"code": 429}}))), Verdict::state(AgentState::Error, Some("Stopped on an error".to_string())));
    for empty in [json!(""), json!("  "), json!(null), json!({})] {
        assert_eq!(said(&stop(json!({"error": empty}))), Verdict::state(AgentState::Done, None), "{empty}");
    }
    // `fullyIdle` is false while background tasks run and `continuationActive` is true after a `Stop` hook kept the agent going (its guide): the turn ended all the same, and a later `PreInvocation`
    // says it works again.
    assert_eq!(said(&stop(json!({"fullyIdle": false, "continuationActive": true}))), Verdict::state(AgentState::Done, None));
    // Its guide names the reasons of a stop: `ERROR` is an error with no text of its own, and the others (`USER_CANCELED`, `MAX_INVOCATIONS`, `NO_TOOL_CALL`) are the turn's end.
    assert_eq!(said(&stop(json!({"terminationReason": "ERROR", "error": ""}))), Verdict::state(AgentState::Error, Some("Stopped on an error".to_string())));
    assert_eq!(said(&stop(json!({"terminationReason": "ERROR", "error": "model overloaded"}))), Verdict::state(AgentState::Error, Some("model overloaded".to_string())), "its own words come first");
    for reason in ["USER_CANCELED", "MAX_INVOCATIONS", "NO_TOOL_CALL", "TERMINAL_STEP_TYPE"] {
        assert_eq!(said(&stop(json!({"terminationReason": reason}))), Verdict::state(AgentState::Done, None), "{reason}");
    }
}

#[test]
fn a_payload_with_no_event_or_one_that_was_not_seen_says_nothing() {
    assert_eq!(said(&json!({"conversationId": CONVERSATION, "cwd": "/work/app"})), Verdict::Nothing);
    // The words of another agent's report are not its own: `hook_event_name` is Claude Code's and Gemini CLI's.
    assert_eq!(said(&json!({"hook_event_name": "Stop", "session_id": "s"})), Verdict::Nothing);
    assert_eq!(said(&payload("PreCompaction", json!({}))), Verdict::Nothing);
    assert_eq!(said(&payload("", json!({}))), Verdict::Nothing);
}

#[test]
fn what_is_told_carries_the_conversation_by_its_id() {
    let report = payload("PreInvocation", json!({"initialNumSteps": 1, "invocationNum": 0}));
    let Verdict::Say(told) = with_session(said(&report), &report) else { panic!("it says") };
    assert_eq!(told.session.as_deref(), Some(CONVERSATION), "the session is the `conversationId` of the payload");
    assert_eq!(told.task.as_deref(), Some(TASK));
}

#[test]
fn the_card_runs_cursio_hook_for_it_and_names_no_start_word() {
    let card = VendorId::Antigravity.spec();
    assert!(card.hook_words.runs_hook_command, "its hook's command is `cursio hook antigravity`");
    assert!(crate::hooks::hook_names().contains(&"antigravity"));
    assert!(card.hook_words.session_start.is_empty(), "its payload says `hookEventName`, which the hint's start never reads, so no hint rides on its SessionStart");
    assert!(!card.can_take_session_start_hint);
    assert!(!card.hook_words.wants_object, "SEEN: a probe hook that printed nothing and exited 0 let a turn go on, tools included");
    let line = crate::hooks::run_for("antigravity");
    assert!(line.contains("hook antigravity") && line.contains("CURSIO_BIN"), "{line}");
}

// ---- the file ------------------------------------------------------------------------------------------------------------------

/// A home of the test with the agent's STATE root made (it has been run) and the customization root beside it not yet. Each call has a folder of its own, whatever name it is given:
/// `our_command` is asked by two tests that run side by side, and a folder that both of them make and remove is taken from under one.
fn home(name: &str) -> (PathBuf, PathBuf) {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let home = std::env::temp_dir().join(format!("cursio-antigravity-hooks-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&home);
    let folder = VendorId::Antigravity.spec().default_home_in(&home);
    std::fs::create_dir_all(&folder).unwrap();
    (home, folder)
}

fn file_in(home: &Path) -> PathBuf {
    home.join(".gemini").join("config").join("hooks.json")
}

fn read(home: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(file_in(home)).unwrap()).unwrap()
}

fn write(home: &Path, text: &str) {
    std::fs::create_dir_all(file_in(home).parent().unwrap()).unwrap();
    std::fs::write(file_in(home), text).unwrap();
}

fn put(home: &Path, value: &Value) {
    write(home, &serde_json::to_string_pretty(value).unwrap());
}

fn install(folder: &Path) -> (Vec<String>, Option<String>) {
    hooks().install_or_remove_in(folder, "install", false, false)
}

fn uninstall(folder: &Path) -> (Vec<String>, Option<String>) {
    hooks().install_or_remove_in(folder, "uninstall", false, false)
}

fn standing(folder: &Path) -> Hooked {
    hooks().is_installed_in(folder).0
}

/// What the command of Cursio's handler says, as a real install wrote it. Each caller gives its own name: two tests run at once, and a folder that both of
/// them made and removed was one that the install of the one found gone under it.
fn our_command(whose: &str) -> String {
    let (home, folder) = home(&format!("command-{whose}"));
    assert!(install(&folder).1.is_none());
    let command = read(&home)["cursio"]["Stop"][0]["command"].as_str().unwrap().to_string();
    let _ = std::fs::remove_dir_all(&home);
    command
}

#[test]
fn two_homes_made_by_one_name_are_two_folders_so_that_tests_side_by_side_never_share_one() {
    let (first, _) = home("twice");
    let (second, _) = home("twice");
    assert_ne!(first, second, "a folder that two tests make and remove is taken from under one of them");
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
}

#[test]
fn cursio_sets_five_events_each_in_the_layout_it_takes_and_names_its_hook_cursio() {
    let (home, folder) = home("layout");
    let (told, error) = install(&folder);
    assert!(error.is_none(), "{error:?}");
    assert!(!told.is_empty(), "an install says what it did");
    let file = read(&home);
    assert_eq!(file.as_object().unwrap().keys().collect::<Vec<_>>(), ["cursio"], "the top level of the file is hook NAMES, and Cursio has one");
    let named = file["cursio"].as_object().unwrap();
    assert_eq!(named.keys().map(String::as_str).collect::<Vec<_>>(), ["SessionStart", "PreInvocation", "PreToolUse", "PostToolUse", "Stop"], "five of the six seen, and not PostInvocation");
    for event in ["SessionStart", "PreInvocation", "Stop"] {
        let list = named[event].as_array().unwrap();
        assert_eq!(list.len(), 1, "{event}");
        assert_eq!(list[0]["type"], "command", "{event}");
        let command = list[0]["command"].as_str().unwrap();
        assert!(command.contains("hook antigravity") && command.contains("CURSIO_BIN"), "{event}: {command}");
        assert!(list[0].get("matcher").is_none() && list[0].get("hooks").is_none(), "{event}: a FLAT list holds handlers, not groups, or the agent skips the file");
    }
    for event in ["PreToolUse", "PostToolUse"] {
        let list = named[event].as_array().unwrap();
        assert_eq!(list.len(), 1, "{event}");
        assert_eq!(list[0]["matcher"], "*", "{event}: its guide says that `*` takes every tool");
        let inner = list[0]["hooks"].as_array().unwrap();
        assert_eq!(inner.len(), 1, "{event}");
        assert_eq!(inner[0]["type"], "command", "{event}");
        assert!(inner[0]["command"].as_str().unwrap().contains("hook antigravity"), "{event}");
        assert!(list[0].get("command").is_none(), "{event}: a GROUPED list holds groups, not handlers, or the agent skips the file");
    }
    // No `timeout` (its guide: seconds, 30 by default, long enough for a program that only reports), no `enabled` and no `PostInvocation`.
    let text = std::fs::read_to_string(file_in(&home)).unwrap();
    assert!(!text.contains("timeout") && !text.contains("enabled") && !text.contains("PostInvocation"), "{text}");
}

#[test]
fn the_file_is_in_the_root_beside_the_folder_of_the_card_and_nothing_goes_into_the_folder() {
    let (home, folder) = home("place");
    assert_eq!(folder, home.join(".gemini").join("antigravity-cli"), "the folder of the card is the STATE root");
    install(&folder);
    assert!(file_in(&home).is_file(), "the hooks are in `config/` beside it, as the agent reads them");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "the state root is not written to");
    assert_eq!(hooks().is_installed_in(&folder).1, crate::install::shown(&file_in(&home)), "the place that is told is the file");
}

#[test]
fn a_second_install_changes_nothing_and_the_status_says_it_is_set_up() {
    let (home, folder) = home("again");
    assert_eq!(standing(&folder), Hooked::No, "the agent has been here and has no hook of Cursio's");
    install(&folder);
    assert_eq!(standing(&folder), Hooked::Yes);
    let once = std::fs::read_to_string(file_in(&home)).unwrap();
    let (_, error) = install(&folder);
    assert!(error.is_none());
    assert_eq!(std::fs::read_to_string(file_in(&home)).unwrap(), once, "the second install leaves the bytes as they are");
    let (told, error) = hooks().install_or_remove_in(&folder, "status", false, false);
    assert!(error.is_none() && !told.is_empty(), "{told:?} {error:?}");
}

#[test]
fn a_dry_run_writes_nothing() {
    let (home, folder) = home("dry");
    let (told, error) = hooks().install_or_remove_in(&folder, "install", true, false);
    assert!(error.is_none() && !told.is_empty(), "{told:?} {error:?}");
    assert!(!file_in(&home).exists());
}

#[test]
fn a_folder_that_is_not_there_is_not_here_and_an_empty_file_is_a_list_of_none() {
    let nowhere = std::env::temp_dir().join(format!("cursio-antigravity-hooks-nowhere-{}", std::process::id())).join(".gemini").join("antigravity-cli");
    assert!(matches!(hooks().is_installed_in(&nowhere).0, Hooked::NotHere));
    let (home, folder) = home("empty");
    write(&home, "");
    assert_eq!(std::fs::metadata(file_in(&home)).unwrap().len(), 0);
    assert_eq!(standing(&folder), Hooked::No, "a file of no bytes holds no hook");
    assert!(install(&folder).1.is_none());
    assert_eq!(standing(&folder), Hooked::Yes, "and is a valid start for one");
}

/// Found by the window test of its pill: the hook is put in the root of what a person customizes, which Cursio makes, and the root of its state is made by its first run, so a status that asked
/// for the second alone said `not here` of an agent that had just been set up.
#[test]
fn an_agent_that_has_only_the_root_of_what_a_person_customizes_is_here_and_stands_as_set_up() {
    let (home, folder) = home("config_only");
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(!folder.exists());
    assert_eq!(standing(&folder), Hooked::NotHere, "neither root is there");
    assert!(install(&folder).1.is_none());
    assert!(!folder.exists() && file_in(&home).exists(), "the install made the root of its hooks file and nothing of its state");
    assert_eq!(standing(&folder), Hooked::Yes, "so the status finds its own hook where it was put");
    assert!(uninstall(&folder).1.is_none());
    assert_eq!(standing(&folder), Hooked::No, "and an uninstall leaves it standing as not set up, not as gone");
}

#[test]
fn the_hooks_of_the_person_stay_through_an_install_and_an_uninstall() {
    let (home, folder) = home("others");
    let theirs = json!({
        "orb": {
            "Stop": [{"type": "command", "command": "/usr/local/bin/orb stop"}],
            "PreToolUse": [{"matcher": "write_file", "hooks": [{"type": "command", "command": "/bin/audit", "timeout": 5}]}]
        },
        "lint": {"enabled": false, "PostToolUse": [{"matcher": ".*", "hooks": [{"type": "command", "command": "lint"}]}]},
    });
    put(&home, &theirs);
    assert_eq!(standing(&folder), Hooked::No);
    assert!(install(&folder).1.is_none());
    let file = read(&home);
    assert_eq!(file["orb"], theirs["orb"], "a hook of theirs is not touched");
    assert_eq!(file["lint"], theirs["lint"], "not even one that is turned off");
    assert_eq!(standing(&folder), Hooked::Yes);
    assert!(uninstall(&folder).1.is_none());
    assert_eq!(read(&home), theirs, "the uninstall takes out the name `cursio` and nothing else");
    assert_eq!(standing(&folder), Hooked::No);
}

#[test]
fn a_hook_of_the_person_under_the_name_cursio_keeps_its_own_handlers() {
    let (home, folder) = home("same_name");
    let theirs = json!({"cursio": {
        "Stop": [{"type": "command", "command": "/bin/mine"}],
        "Notification": [{"type": "command", "command": "/bin/note"}],
        "PreToolUse": [{"matcher": "read_file", "hooks": [{"type": "command", "command": "/bin/watch-reads"}]}]
    }});
    put(&home, &theirs);
    assert!(install(&folder).1.is_none());
    let file = read(&home);
    let stop = file["cursio"]["Stop"].as_array().unwrap();
    assert_eq!(stop.len(), 2, "theirs and Cursio's, side by side");
    assert!(stop.contains(&json!({"type": "command", "command": "/bin/mine"})));
    assert_eq!(file["cursio"]["Notification"], theirs["cursio"]["Notification"]);
    assert_eq!(standing(&folder), Hooked::Yes);
    assert!(uninstall(&folder).1.is_none());
    assert_eq!(read(&home), theirs, "only Cursio's handlers go: the name stays while anything of theirs is under it");
}

#[test]
fn a_copy_in_the_wrong_layout_is_not_counted_and_is_mended() {
    let (home, folder) = home("wrong");
    let command = our_command("wrong");
    let handler = json!({"type": "command", "command": command});
    let group = json!({"matcher": "*", "hooks": [handler.clone()]});
    // `PreToolUse` takes groups and has a handler; `Stop` takes handlers and has a group: the agent skips a file like that, so neither is a hook that works.
    put(
        &home,
        &json!({"cursio": {"SessionStart": [handler.clone()], "PreInvocation": [handler.clone()], "PreToolUse": [handler.clone()], "PostToolUse": [group.clone()], "Stop": [group.clone()]}}),
    );
    assert_eq!(standing(&folder), Hooked::Partly(3, 5), "the two in the wrong layout are not counted");
    assert!(install(&folder).1.is_none());
    let file = read(&home);
    assert_eq!(file["cursio"]["PreToolUse"], json!([group]), "the handler that stood in a list of groups is replaced by the group");
    assert_eq!(file["cursio"]["Stop"], json!([handler]), "the group that stood in a list of handlers is replaced by the handler");
    assert_eq!(standing(&folder), Hooked::Yes);
}

#[test]
fn a_hook_that_is_turned_off_is_not_counted_and_an_install_turns_it_on() {
    let (home, folder) = home("off");
    install(&folder);
    let mut file = read(&home);
    file["cursio"]["enabled"] = json!(false);
    put(&home, &file);
    assert_eq!(standing(&folder), Hooked::No, "`\"enabled\": false` turns the whole hook off");
    assert!(install(&folder).1.is_none());
    assert!(read(&home)["cursio"].get("enabled").is_none(), "asked for again, it is on");
    assert_eq!(standing(&folder), Hooked::Yes);
    // One handler turned off.
    let mut file = read(&home);
    file["cursio"]["Stop"][0]["enabled"] = json!(false);
    put(&home, &file);
    assert_eq!(standing(&folder), Hooked::Partly(4, 5));
    assert!(install(&folder).1.is_none());
    assert!(read(&home)["cursio"]["Stop"][0].get("enabled").is_none());
    assert_eq!(standing(&folder), Hooked::Yes);
}

#[test]
fn an_older_copy_is_brought_up_to_date_where_it_stood_and_a_second_copy_goes() {
    let (home, folder) = home("old");
    let command = our_command("old");
    let old = json!({"type": "command", "command": command.replace("hook antigravity", "hook antigravity --old")});
    let mine = json!({"type": "command", "command": "/bin/mine"});
    put(&home, &json!({"cursio": {"Stop": [mine.clone(), old.clone(), old.clone()]}}));
    assert!(install(&folder).1.is_none());
    let stop = read(&home)["cursio"]["Stop"].clone();
    assert_eq!(stop, json!([mine, {"type": "command", "command": command}]), "the person's handler first, as it was, then ONE of Cursio's, in the place of the first copy");
}

#[test]
fn a_file_that_is_not_json_is_said_so_and_is_left_as_it_is() {
    let (home, folder) = home("broken");
    write(&home, "{ not json");
    assert!(matches!(standing(&folder), Hooked::Unreadable(_)));
    let (_, error) = install(&folder);
    assert!(error.is_some(), "an install does not guess");
    assert_eq!(std::fs::read_to_string(file_in(&home)).unwrap(), "{ not json");
    // A name that holds a thing that is no object is a file Cursio does not write into either.
    put(&home, &json!({"cursio": ["not", "an", "object"]}));
    assert!(matches!(standing(&folder), Hooked::Unreadable(_)));
    assert!(install(&folder).1.is_some());
}

#[test]
fn the_six_events_and_their_layouts_are_the_ones_that_were_seen() {
    use super::antigravity::{ANTIGRAVITY_EVENTS, EVENT_LAYOUTS, HOOK_NAME, Layout};
    assert_eq!(HOOK_NAME, "cursio");
    assert_eq!(EVENT_LAYOUTS.map(|(name, _)| name), ["SessionStart", "PreInvocation", "PreToolUse", "PostToolUse", "PostInvocation", "Stop"]);
    let grouped: Vec<&str> = EVENT_LAYOUTS.iter().filter(|(_, layout)| *layout == Layout::Grouped).map(|(name, _)| *name).collect();
    assert_eq!(grouped, ["PreToolUse", "PostToolUse"], "the two that bracket a tool take groups; the other four take handlers");
    assert!(ANTIGRAVITY_EVENTS.iter().all(|event| EVENT_LAYOUTS.iter().any(|(name, _)| name == event)), "Cursio sets only events that were seen");
    assert!(!ANTIGRAVITY_EVENTS.contains(&"PostInvocation"));
}

/// Mended to the new fact (two real runs of 1.5.14 and 1.5.17, 2026-11-26): the hooks were seen with `agy acp` ONLY and the stdin of a hook of a run in a pane was owed. It was seen, with the same words
/// and with `CURSIO_PANE` and `CURSIO_SOCK` inherited, so the header says that the hooks were seen with `agy acp` first and in a run in a pane after it.
#[test]
fn the_header_says_that_the_hooks_were_seen_over_acp_first_and_in_a_run_in_a_pane_after_it() {
    let card = crate::testkit::tree::read("core/src/vendors/antigravity.rs");
    let header: String = card.lines().take_while(|line| line.starts_with("//!")).collect::<Vec<_>>().join("\n");
    assert!(header.contains("They were seen with `agy acp` first, and the stdin of a hook of a run in a pane"), "the header says which runs the hooks were seen in");
    assert!(header.contains("INHERITED `CURSIO_PANE` and"), "and that a screen's hooks carry the pane's variables");
    assert!(!header.contains("`agy acp` ONLY"), "the claim that only ACP was run with hooks is gone");
    assert!(!header.contains("no hooks that Cursio knows the words of"), "the old claim is gone");
}
