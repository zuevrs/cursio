//! The hooks of Droid (`droid.rs`, `HOOKS`): what `cursio hook droid` makes of the reports that Droid sends, and what an install, an uninstall, a status and a dry run do to the two files of
//! its folder that hold hooks: `hooks.json`, keyed by the event names themselves, and the `hooks` key of `settings.json`, the same map. Every file here is in a folder of the test's own under the
//! temporary folder (never a real `~/.factory`), and no program is run.
//!
//! WHERE THE FIXTURES COME FROM. The six reports below are the six that the orchestrator SAW a real Droid 1.17.0 send on 2026-11-21 (`R12` of `.par/ref/real_checks_matrix.md`: `SessionStart`,
//! `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `SessionEnd`), and they are the BYTES that Droid wrote: `.par/runs/agents_here/droid/evidence/hooks_seen/event_0.json` to `event_10.json`, each copied
//! whole as one line (the paths in them are those of the private home of that look, and the tool is `Create`, Droid's own name for a write). An earlier version of this file shaped them by the field list of
//! Factory's page, before those files reached this machine; the real ones carry `permission_mode`, `message_id`, `has_images`, `CLAUDE_ENV_FILE` and a `tool_response` that is a STRING of JSON, and they name the tool
//! `Create` where Claude Code says `Write` (`droid::claude_name`). `Notification` was never seen to fire (it needs a prompt that asks): its reports are built from the page's own words and say so in their names.
//! THE TRAP of the two files is a sentence of the page (an event in `hooks.json` REPLACES the same event of `settings.json`), not a thing that was tried on a real Droid: the tests that hold it are built from the sentence.

use super::claude::claude;
use super::droid::{DROID_EVENTS, HOOKS, droid, droid_command_at, droid_hook, droid_standing};
use super::*;
use crate::hooks::{Told, Verdict, run_for};
use crate::install::Hooked;
use crate::testkit::scratch::Scratch;
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::PathBuf;

const SESSION_START: &str = r#"{"session_id":"391fb5af-dc6e-4261-b7ea-5038d93830ab","transcript_path":"/Users/zuevrs/.orch_scratch/droid_home/.factory/sessions/-Users-zuevrs-Projects-cursio-dev/391fb5af-dc6e-4261-b7ea-5038d93830ab.jsonl","cwd":"/Users/zuevrs/Projects/cursio-dev","permission_mode":"auto-low","hook_event_name":"SessionStart","source":"startup","CLAUDE_ENV_FILE":"/Users/zuevrs/.orch_scratch/droid_home/.factory/temp/session-env-stage-member/60d6e3a7-ce71-4bf3-aea6-209908ed98cf/0000-639c296d1c55057d.sh"}"#;
const USER_PROMPT_SUBMIT: &str = r#"{"session_id":"391fb5af-dc6e-4261-b7ea-5038d93830ab","transcript_path":"/Users/zuevrs/.orch_scratch/droid_home/.factory/sessions/-Users-zuevrs-Projects-cursio-dev/391fb5af-dc6e-4261-b7ea-5038d93830ab.jsonl","cwd":"/Users/zuevrs/Projects/cursio-dev","permission_mode":"auto-low","hook_event_name":"UserPromptSubmit","message_id":"263f7810-c4a2-4e15-9365-e5115fd4254a","prompt":"Create a file named hello.txt containing the word hi, then say DONE","has_images":false}"#;
const PRE_TOOL_USE: &str = r#"{"session_id":"391fb5af-dc6e-4261-b7ea-5038d93830ab","transcript_path":"/Users/zuevrs/.orch_scratch/droid_home/.factory/sessions/-Users-zuevrs-Projects-cursio-dev/391fb5af-dc6e-4261-b7ea-5038d93830ab.jsonl","cwd":"/Users/zuevrs/Projects/cursio-dev","permission_mode":"auto-low","hook_event_name":"PreToolUse","tool_name":"Create","tool_input":{"file_path":"/Users/zuevrs/Projects/cursio-dev/hello.txt","content":"hi\n"}}"#;
const POST_TOOL_USE: &str = r#"{"session_id":"391fb5af-dc6e-4261-b7ea-5038d93830ab","transcript_path":"/Users/zuevrs/.orch_scratch/droid_home/.factory/sessions/-Users-zuevrs-Projects-cursio-dev/391fb5af-dc6e-4261-b7ea-5038d93830ab.jsonl","cwd":"/Users/zuevrs/Projects/cursio-dev","permission_mode":"auto-low","hook_event_name":"PostToolUse","tool_name":"Create","tool_input":{"file_path":"/Users/zuevrs/Projects/cursio-dev/hello.txt","content":"hi\n"},"tool_response":"{\"success\":true,\"file_path\":\"/Users/zuevrs/Projects/cursio-dev/hello.txt\"}"}"#;
const STOP: &str = r#"{"session_id":"391fb5af-dc6e-4261-b7ea-5038d93830ab","transcript_path":"/Users/zuevrs/.orch_scratch/droid_home/.factory/sessions/-Users-zuevrs-Projects-cursio-dev/391fb5af-dc6e-4261-b7ea-5038d93830ab.jsonl","cwd":"/Users/zuevrs/Projects/cursio-dev","permission_mode":"auto-low","hook_event_name":"Stop","message_id":"f367209d-444e-45de-b2b3-df456e521f52","stop_hook_active":false,"tool_execution_count":1,"elapsed_time":20437}"#;
const SESSION_END: &str = r#"{"session_id":"391fb5af-dc6e-4261-b7ea-5038d93830ab","transcript_path":"/Users/zuevrs/.orch_scratch/droid_home/.factory/sessions/-Users-zuevrs-Projects-cursio-dev/391fb5af-dc6e-4261-b7ea-5038d93830ab.jsonl","cwd":"/Users/zuevrs/Projects/cursio-dev","permission_mode":"auto-low","hook_event_name":"SessionEnd","message_id":"f367209d-444e-45de-b2b3-df456e521f52","reason":"other","session_duration_ms":20598.044677734375,"message_count":10}"#;

/// Built from the page's field list and NOT seen: the notice that asks the person, and the notice that says the person stopped a turn.
const NOTICE_PERMISSION: &str = r#"{"session_id":"7d3c1f0a-5b2e-4c11-9a64-0d2f6c1b8e01","cwd":"/tmp/droid-look","hook_event_name":"Notification","notification_type":"permission_prompt","message":"Droid needs your permission to use Execute"}"#;
const NOTICE_ELICITATION: &str = r#"{"session_id":"7d3c1f0a-5b2e-4c11-9a64-0d2f6c1b8e01","cwd":"/tmp/droid-look","hook_event_name":"Notification","notification_type":"elicitation_dialog","message":"Which branch?"}"#;
const NOTICE_IDLE: &str = r#"{"session_id":"7d3c1f0a-5b2e-4c11-9a64-0d2f6c1b8e01","cwd":"/tmp/droid-look","hook_event_name":"Notification","notification_type":"idle_prompt","message":"Droid is waiting for your input"}"#;

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("a JSON text")
}

fn said(report: &str) -> Verdict {
    droid(&json_of(report))
}

fn working(task: Option<&str>, activity: Option<&str>) -> Verdict {
    Verdict::Say(Told { state: Some(AgentState::Working), task: task.map(str::to_string), activity: activity.map(str::to_string), ..Told::default() })
}

#[test]
fn the_events_that_were_seen_say_the_words_that_claude_code_says_of_the_same_report() {
    assert_eq!(said(SESSION_START), Verdict::Clear, "a session that begins is no state to keep");
    assert_eq!(said(USER_PROMPT_SUBMIT), working(Some("Create a file named hello.txt containing the word hi, then say DONE"), None), "work begins, with what it was asked");
    assert_eq!(said(PRE_TOOL_USE), working(None, None), "a tool about to run says no step of its own");
    assert_eq!(said(POST_TOOL_USE), working(None, Some("Wrote hello.txt")), "a tool that is done is a step (Droid's `Create` is a write), and the work goes on after a yes");
    assert_eq!(said(STOP), Verdict::state(AgentState::Done, None), "the turn is over");
    assert_eq!(said(SESSION_END), Verdict::Clear, "the session is over");
    // The same report, read as Claude Code reads it: the card's words are Claude's for every event that Droid shares with it.
    for report in [SESSION_START, USER_PROMPT_SUBMIT, PRE_TOOL_USE, STOP, SESSION_END, NOTICE_PERMISSION, NOTICE_ELICITATION] {
        assert_eq!(said(report), claude(&json_of(report)), "{report}");
    }
    // A tool is the one report of the six whose words depend on the NAME: Droid says `Create` for what Claude Code calls `Write`, and told in Claude's name the same report reads alike.
    let in_claudes_name = POST_TOOL_USE.replace(r#""tool_name":"Create""#, r#""tool_name":"Write""#);
    assert_ne!(in_claudes_name, POST_TOOL_USE, "the real report names its tool `Create`");
    assert_eq!(said(POST_TOOL_USE), claude(&json_of(&in_claudes_name)));
}

#[test]
fn the_tools_that_droid_names_in_its_own_words_are_told_as_the_tools_of_claude_code_that_do_the_same_work() {
    // The page's table: `Bash` is `Execute`, `Write` is `Create`, `WebFetch` is `FetchUrl`, `Agent` is `Task`; and `Read`, `Edit`, `Grep`, `Glob` and `WebSearch` are called alike. The reports below are built
    // from the page's names and its one example of an input (`.tool_input.command` of `Execute`); only `Create` was seen.
    let tool = |name: &str, input: Value| json!({"hook_event_name": "PostToolUse", "tool_name": name, "tool_input": input, "session_id": "s"});
    let activity = |name: &str, input: Value| droid(&tool(name, input));
    let ran = activity("Execute", json!({"command": "cargo test --lib"}));
    assert_eq!(ran, claude(&tool("Bash", json!({"command": "cargo test --lib"}))));
    assert_eq!(ran, working(None, Some("Ran cargo test --lib")));
    assert_eq!(activity("Create", json!({"file_path": "/tmp/work/notes.md", "content": "x"})), working(None, Some("Wrote notes.md")));
    assert_eq!(activity("Read", json!({"file_path": "/tmp/work/notes.md"})), working(None, Some("Read notes.md")));
    assert_eq!(activity("Edit", json!({"file_path": "/tmp/work/notes.md"})), working(None, Some("Edited notes.md")));
    assert_eq!(activity("Grep", json!({"pattern": "todo"})), working(None, Some("Searched for todo")));
    assert_eq!(activity("WebSearch", json!({"query": "droid hooks"})), working(None, Some("Searched the web")));
    // The fields of `FetchUrl` are not on the page: with none that `step` knows, it says a page was fetched.
    assert_eq!(activity("FetchUrl", json!({})), working(None, Some("Fetched a page")));
    // What has no word of Claude Code's to be told in is said as `step` says any tool it does not know: `ApplyPatch` has no `file_path` (the page), and `LS` was not seen.
    assert_eq!(activity("ApplyPatch", json!({"input": "*** Begin Patch"})), working(None, Some("Used ApplyPatch")));
    assert_eq!(activity("LS", json!({"directory_path": "/tmp/work"})), working(None, Some("Used LS")));
    // A tool that is about to run (PreToolUse) says no step whatever its name is, and a tool with no name says none either.
    assert_eq!(droid(&json!({"hook_event_name": "PreToolUse", "tool_name": "Execute", "tool_input": {"command": "ls"}})), working(None, None));
    assert_eq!(droid(&json!({"hook_event_name": "PostToolUse", "tool_input": {"command": "ls"}})), working(None, None));
}

#[test]
fn a_notice_built_from_the_pages_words_waits_where_the_person_is_asked_and_is_idle_where_the_person_stopped_the_turn() {
    // NOT seen to fire: the three reports are built from Factory's page, and say so in their names.
    assert_eq!(said(NOTICE_PERMISSION), Verdict::state(AgentState::Waiting, Some("Droid needs your permission to use Execute".to_string())));
    assert_eq!(said(NOTICE_ELICITATION), Verdict::state(AgentState::Waiting, Some("Which branch?".to_string())));
    // `idle_prompt` is the person's own stop of a turn: no `Stop` follows it, so a pane left at `Waiting` or `Working` would stay so. (Claude Code's word for the same notice is nothing: there it is a reminder
    // that comes after the `Stop` hook, so this is the one report on which the two parsers differ, on purpose.)
    assert_eq!(said(NOTICE_IDLE), Verdict::state(AgentState::Done, None));
    assert_ne!(said(NOTICE_IDLE), claude(&json_of(NOTICE_IDLE)));
    // A notice of no kind, or of a kind that no page names, holds no pane at `Waiting`.
    assert_eq!(droid(&json!({"hook_event_name": "Notification", "message": "something"})), Verdict::Nothing);
    assert_eq!(droid(&json!({"hook_event_name": "Notification", "notification_type": "auth_success"})), Verdict::Nothing);
}

#[test]
fn what_no_page_or_look_gives_a_word_for_is_nothing_and_never_a_state() {
    // `PermissionRequest` is Claude Code's event and no event of Droid's ("ignored and reported"), `SubagentStop` and `PreCompact` were not seen, and a start after a compaction is the middle of the work.
    for event in ["PermissionRequest", "SubagentStop", "SubagentStart", "PreCompact", "PostToolUseFailure", "StopFailure", "Stop ", "stop", "stop_hook", ""] {
        assert_eq!(droid(&json!({"hook_event_name": event, "tool_name": "Execute", "session_id": "s"})), Verdict::Nothing, "{event:?}");
    }
    assert_eq!(droid(&json!({"hook_event_name": "SessionStart", "source": "compact"})), Verdict::Nothing);
    assert_eq!(droid(&json!({"hook_event_name": "SessionStart", "source": "resume"})), Verdict::Clear);
    assert_eq!(droid(&json!({"hook_event_name": "SessionStart"})), Verdict::Clear, "no source is a start");
}

#[test]
fn a_report_of_another_shape_than_the_page_says_is_never_a_panic_and_a_field_of_another_kind_is_no_word() {
    let odd = [
        json!(null),
        json!([]),
        json!("Stop"),
        json!(5),
        json!({}),
        json!({"hook_event_name": 5}),
        json!({"hook_event_name": ["Stop"]}),
        json!({"hook_event_name": null}),
        json!({"hook_event_name": "Notification", "notification_type": 3, "message": 4}),
        json!({"hook_event_name": "Notification", "notification_type": ["permission_prompt"]}),
        json!({"hook_event_name": "UserPromptSubmit", "prompt": {"a": 1}}),
        json!({"hook_event_name": "UserPromptSubmit", "prompt": ["x"]}),
        json!({"hook_event_name": "PostToolUse", "tool_name": 7, "tool_input": 8}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": "not an object"}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "Read"}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "\u{202e}Re\u{0}ad", "tool_input": {"file_path": "\u{0}\u{1b}[31m"}}),
        json!({"hook_event_name": "SessionStart", "source": 12}),
    ];
    for report in &odd {
        let _ = droid(report);
        let _ = HOOKS.reply_of(Some(report));
        let _ = HOOKS.session_start_reply(report, "a hint");
        let _ = HOOKS.level_ran(report);
    }
    // A prompt that is no text is no task; the turn has begun all the same.
    assert_eq!(droid(&json!({"hook_event_name": "UserPromptSubmit", "prompt": {"a": 1}})), working(None, None));
    // A notice whose kind is no word, and a tool whose name is none, hold nothing.
    assert_eq!(droid(&json!({"hook_event_name": "Notification", "notification_type": ["permission_prompt"]})), Verdict::Nothing);
    assert_eq!(droid(&json!({"hook_event_name": "PostToolUse", "tool_name": 7})), working(None, None));
    // A very long prompt is told whole: the cut of what a pane shows is the pane's.
    let long = "é".repeat(100_000);
    assert_eq!(droid(&json!({"hook_event_name": "UserPromptSubmit", "prompt": long.clone()})), working(Some(long.as_str()), None));
}

#[test]
fn nothing_is_printed_back_to_droid_and_the_line_that_its_hooks_run_is_cursio_hook_droid() {
    for report in [SESSION_START, USER_PROMPT_SUBMIT, STOP, NOTICE_PERMISSION] {
        let value = json_of(report);
        assert_eq!(HOOKS.reply_of(Some(&value)), None, "nothing to print: `{{}}` is not needed");
        assert_eq!(HOOKS.session_start_reply(&value, "a hint"), None, "no word of Cursio's goes back into the session");
    }
    assert_eq!(HOOKS.reply_of(None), None);
    let line = droid_hook();
    assert_eq!(line["type"], "command");
    assert_eq!(line["command"], run_for("droid"), "the hook runs the line that every card with `runs_hook_command` runs");
    assert!(line["command"].as_str().unwrap().contains("hook droid"), "{line}");
    assert!(crate::hooks::runs_hook_command("droid").is_some(), "`cursio hook droid` is a word that the command takes");
    assert!(crate::hooks::hook_names().contains(&"droid"));
    assert!(crate::install::ours(line["command"].as_str().unwrap(), "droid"), "and Cursio finds its own by that line");
    assert!(!crate::install::ours(&run_for("claude"), "droid"), "and not another agent's");
}

#[test]
fn the_events_that_cursio_asks_for_are_five_that_were_seen_and_the_notice_and_never_the_event_of_claude_code() {
    assert_eq!(DROID_EVENTS, ["SessionStart", "UserPromptSubmit", "PostToolUse", "Notification", "Stop", "SessionEnd"]);
    // `PostToolUse` is the one beyond the five of the task: it was SEEN to fire, and without it a pane that waited for the person is told `Waiting` until the turn ends.
    // It is one word to take out of the list if the owner does not want it. `PreToolUse` fires before the ask and would end the wait too early, so it is not asked for.
    assert!(!DROID_EVENTS.contains(&"PreToolUse") && !DROID_EVENTS.contains(&"PermissionRequest"));
}

// ---- the files ------------------------------------------------------------------------------

/// A home of the test's own, with `.factory` in it as far as the test makes it. It is taken away with everything in it.
struct Home {
    scratch: Scratch,
}

impl Home {
    fn new(name: &str) -> Home {
        Home { scratch: Scratch::new(name) }
    }

    fn folder(&self) -> PathBuf {
        self.scratch.path().join(".factory")
    }

    fn put(&self, file: &str, text: &str) {
        std::fs::create_dir_all(self.folder()).unwrap();
        std::fs::write(self.folder().join(file), text).unwrap();
    }

    fn text(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(self.folder().join(file)).ok()
    }

    fn json(&self, file: &str) -> Value {
        json_of(&self.text(file).unwrap_or_else(|| panic!("{file} is there")))
    }

    fn standing(&self) -> (Hooked, String) {
        droid_standing(&self.folder())
    }

    fn run(&self, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
        droid_command_at(&self.folder(), verb, dry)
    }

    fn install(&self) {
        let (_, problem) = self.run("install", false);
        assert!(problem.is_none(), "{problem:?}");
    }

    fn uninstall(&self) {
        let (_, problem) = self.run("uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
    }
}

/// The commands that the groups of an event's list run, in order.
fn commands(list: &Value) -> Vec<String> {
    list.as_array()
        .map(|groups| groups.iter().flat_map(|group| group["hooks"].as_array().cloned().unwrap_or_default()).filter_map(|hook| hook["command"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn is_ours(command: &str) -> bool {
    crate::install::ours(command, "droid")
}

#[test]
fn an_install_in_a_folder_with_nothing_writes_hooks_json_keyed_by_the_event_names_and_no_other_file() {
    let home = Home::new("droid-hooks-fresh");
    assert_eq!(home.standing().0, Hooked::NotHere, "no folder is no Droid here, and looking makes none");
    assert!(!home.folder().exists());
    let (lines, problem) = home.run("install", false);
    assert!(problem.is_none(), "{problem:?}");
    assert!(lines.iter().any(|line| line.contains("hooks.json")), "{lines:?}");
    let file = home.json("hooks.json");
    // Keyed by the event names themselves, with no `hooks` key above them, and only the events that were asked for: `PermissionRequest` is none of Droid's.
    assert_eq!(file.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), DROID_EVENTS);
    for event in DROID_EVENTS {
        assert_eq!(file[event], json!([{ "hooks": [droid_hook()] }]), "{event}");
    }
    assert!(home.text("settings.json").is_none(), "the person's settings are not made for it");
    let (state, place) = home.standing();
    assert_eq!(state, Hooked::Yes);
    assert!(place.ends_with("hooks.json"), "{place}");
}

#[test]
fn a_second_install_changes_nothing_and_a_dry_run_changes_less_than_nothing() {
    let home = Home::new("droid-hooks-twice");
    home.install();
    let first = home.text("hooks.json").unwrap();
    home.install();
    assert_eq!(home.text("hooks.json").unwrap(), first, "the file is as it was: no event has a second hook of Cursio's");
    // A dry run of an install that has nothing to do, and of an uninstall that has something, writes nothing.
    let (lines, problem) = home.run("install", true);
    assert!(problem.is_none() && lines.iter().all(|line| line.contains("nothing")), "{lines:?}");
    let (lines, problem) = home.run("uninstall", true);
    assert!(problem.is_none() && lines.iter().any(|line| line.contains("would change") && line.contains("nothing was written")), "{lines:?}");
    assert_eq!(home.text("hooks.json").unwrap(), first, "and a dry run leaves the file whole");
    assert_eq!(home.standing().0, Hooked::Yes);

    let empty = Home::new("droid-hooks-dry");
    let (lines, problem) = empty.run("install", true);
    assert!(problem.is_none() && lines.iter().any(|line| line.contains("would change") && line.contains("hooks.json") && line.contains("nothing was written")), "{lines:?}");
    assert!(!empty.folder().exists(), "a dry run makes no folder and no file");
}

#[test]
fn what_a_person_has_in_hooks_json_stays_through_an_install_and_an_uninstall_and_the_copy_keeps_the_file_as_it_was() {
    let home = Home::new("droid-hooks-merge");
    let own = r#"{
  "Stop": [{"matcher": "", "hooks": [{"type": "command", "command": "my-own-stop", "timeout": 5}]}],
  "PreToolUse": [{"matcher": "Execute", "hooks": [{"type": "command", "command": "my-guard"}]}],
  "notes": {"kept": true}
}
"#;
    home.put("hooks.json", own);
    home.install();
    let file = home.json("hooks.json");
    assert_eq!(commands(&file["Stop"]).len(), 2, "{file}");
    assert_eq!(commands(&file["Stop"])[0], "my-own-stop", "theirs stays where it was and is first");
    assert!(is_ours(&commands(&file["Stop"])[1]));
    assert_eq!(file["Stop"][0], json_of(own)["Stop"][0], "and is not touched: its matcher and its timeout are as they were");
    assert_eq!(file["PreToolUse"], json_of(own)["PreToolUse"], "an event that Cursio does not ask for is not touched");
    assert_eq!(file["notes"], json!({"kept": true}), "a key that is no event is kept");
    assert_eq!(home.standing().0, Hooked::Yes);
    assert_eq!(std::fs::read_to_string(crate::install::backup_path(&home.folder().join("hooks.json"))).unwrap(), own, "the copy that stays beside it is the file as the person had it");

    home.uninstall();
    assert_eq!(home.json("hooks.json"), json_of(own), "only Cursio's lines went: what is left is what the person had");
    assert_eq!(home.standing().0, Hooked::No);
}

#[test]
fn where_the_person_keeps_hooks_in_settings_json_ours_go_beside_theirs_there_and_hooks_json_is_not_made() {
    // THE TRAP, from the page's sentence: an event in `hooks.json` replaces the same event of `settings.json`, so a `Stop` of Cursio's in a new `hooks.json` would silence the person's own `Stop`.
    let home = Home::new("droid-hooks-trap");
    let own = r#"{"model":"custom:Local-Flash-0","hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-settings-stop"}]}]}}"#;
    home.put("settings.json", own);
    home.install();
    assert!(home.text("hooks.json").is_none(), "no file is made that would take the person's events away");
    let settings = home.json("settings.json");
    assert_eq!(settings["model"], "custom:Local-Flash-0", "a key of theirs that is no hook is kept");
    let hooks = settings["hooks"].as_object().unwrap();
    assert_eq!(hooks.keys().map(String::as_str).collect::<Vec<_>>(), ["Stop", "SessionStart", "UserPromptSubmit", "PostToolUse", "Notification", "SessionEnd"], "theirs first, ours after");
    assert_eq!(commands(&settings["hooks"]["Stop"]).len(), 2);
    assert_eq!(commands(&settings["hooks"]["Stop"])[0], "my-settings-stop");
    assert!(is_ours(&commands(&settings["hooks"]["Stop"])[1]));
    for event in DROID_EVENTS {
        assert!(commands(&settings["hooks"][event]).iter().any(|command| is_ours(command)), "{event}");
    }
    let (state, place) = home.standing();
    assert_eq!(state, Hooked::Yes);
    assert!(place.ends_with("settings.json"), "the file that holds them is the one that is named: {place}");

    home.uninstall();
    assert_eq!(home.json("settings.json"), json_of(own), "theirs, and nothing else, is left");
    assert!(home.text("hooks.json").is_none(), "and no file was made on the way back");
    assert_eq!(home.standing().0, Hooked::No);
}

#[test]
fn an_event_that_hooks_json_has_keeps_ours_in_hooks_json_because_there_it_replaces_the_one_in_settings_json() {
    let home = Home::new("droid-hooks-both");
    let json_own = r#"{"Stop":[{"hooks":[{"type":"command","command":"my-json-stop"}]}]}"#;
    let settings_own = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-settings-stop"}]}],"Notification":[{"hooks":[{"type":"command","command":"my-notice"}]}]}}"#;
    home.put("hooks.json", json_own);
    home.put("settings.json", settings_own);
    assert_eq!(home.standing().0, Hooked::No);
    home.install();
    let (direct, nested) = (home.json("hooks.json"), home.json("settings.json"));
    // `Stop`: Droid reads the list of `hooks.json` and not the other, so ours is in that one, beside theirs; the list of `settings.json` is not touched (a hook put there would be taken away).
    assert_eq!(commands(&direct["Stop"]).len(), 2);
    assert_eq!(commands(&direct["Stop"])[0], "my-json-stop");
    assert!(is_ours(&commands(&direct["Stop"])[1]));
    assert_eq!(nested["hooks"]["Stop"], json_of(settings_own)["hooks"]["Stop"], "the person's `Stop` of `settings.json` is exactly as it was");
    // Every other event is read from `settings.json`, where ours go beside theirs.
    assert_eq!(direct.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), ["Stop"], "hooks.json got the one event that it already had");
    for event in DROID_EVENTS.iter().filter(|event| **event != "Stop") {
        assert!(commands(&nested["hooks"][*event]).iter().any(|command| is_ours(command)), "{event}");
    }
    assert_eq!(commands(&nested["hooks"]["Notification"])[0], "my-notice");
    assert_eq!(home.standing().0, Hooked::Yes, "each event has a hook of Cursio's where Droid reads it");

    home.uninstall();
    assert_eq!(home.json("hooks.json"), json_of(json_own));
    assert_eq!(home.json("settings.json"), json_of(settings_own));
    assert_eq!(home.standing().0, Hooked::No);
}

#[test]
fn a_hooks_key_of_settings_json_that_is_no_object_is_left_alone_and_the_hooks_go_to_hooks_json() {
    let home = Home::new("droid-hooks-odd-key");
    home.put("settings.json", r#"{"hooks":[],"model":"x"}"#);
    home.install();
    assert_eq!(home.text("settings.json").unwrap(), r#"{"hooks":[],"model":"x"}"#, "it is not theirs to be merged into, and is as it was");
    assert_eq!(home.json("hooks.json").as_object().unwrap().len(), DROID_EVENTS.len());
    assert_eq!(home.standing().0, Hooked::Yes);
}

#[test]
fn an_event_that_was_taken_out_by_hand_is_told_as_some_and_an_install_puts_back_that_one_only() {
    let home = Home::new("droid-hooks-partly");
    home.install();
    let mut file = home.json("hooks.json");
    file.as_object_mut().unwrap().remove("Notification");
    home.put("hooks.json", &serde_json::to_string_pretty(&file).unwrap());
    let (state, place) = home.standing();
    assert_eq!(state, Hooked::Partly(DROID_EVENTS.len() - 1, DROID_EVENTS.len()));
    assert!(place.ends_with("hooks.json"));
    let (lines, problem) = home.run("status", false);
    assert!(problem.is_none());
    assert!(lines.len() == 1 && lines[0].contains("only some hooks") && !lines[0].contains("Notification") && lines[0].contains("cursio hooks install droid"), "{lines:?}");
    home.install();
    let after = home.json("hooks.json");
    for event in DROID_EVENTS {
        assert_eq!(commands(&after[event]).len(), 1, "{event}: one hook of Cursio's, and no second");
    }
    assert_eq!(home.standing().0, Hooked::Yes);
    let (lines, _) = home.run("status", false);
    assert!(lines.len() == 1 && lines[0].starts_with("installed in"), "{lines:?}");
}

#[test]
fn a_file_that_is_no_json_is_left_as_it_is_and_the_two_files_are_read_before_either_is_written() {
    let home = Home::new("droid-hooks-bad-json");
    home.put("hooks.json", "{ not json");
    let (state, _) = home.standing();
    assert!(matches!(&state, Hooked::Unreadable(why) if why.contains("hooks.json") && why.contains("not valid JSON")), "{state:?}");
    let (lines, problem) = home.run("install", false);
    assert!(lines.is_empty() && problem.as_deref().is_some_and(|why| why.contains("hooks.json")), "{lines:?} {problem:?}");
    assert_eq!(home.text("hooks.json").unwrap(), "{ not json", "the person's file is untouched");
    assert!(!crate::install::backup_path(&home.folder().join("hooks.json")).exists(), "and no copy was made of what was not changed");

    // A `settings.json` that is JSON and no object stops an install that would have written only `hooks.json`: where ours go depends on both.
    let other = Home::new("droid-hooks-bad-settings");
    other.put("hooks.json", "{}");
    other.put("settings.json", "[1, 2]");
    let (lines, problem) = other.run("install", false);
    assert!(lines.is_empty() && problem.as_deref().is_some_and(|why| why.contains("settings.json") && why.contains("not a JSON object")), "{lines:?} {problem:?}");
    assert_eq!(other.text("hooks.json").unwrap(), "{}", "nothing was written before the second file was read");
    assert!(matches!(other.standing().0, Hooked::Unreadable(_)));
    // An uninstall refuses in the same way and leaves both.
    let (_, problem) = other.run("uninstall", false);
    assert!(problem.is_some());
    assert_eq!(other.text("settings.json").unwrap(), "[1, 2]");
}

// A Unix test only: `testkit::links` is the window build's, and this file is compiled in the headless build too (`own_files_tests.rs` does the same).
#[cfg(unix)]
#[test]
fn a_hooks_json_that_is_a_link_is_written_through_and_stays_a_link() {
    let home = Home::new("droid-hooks-link");
    let elsewhere = home.scratch.path().join("dotfiles");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("droid-hooks.json"), "{}\n").unwrap();
    std::fs::create_dir_all(home.folder()).unwrap();
    crate::os_fs::symlink(elsewhere.join("droid-hooks.json"), home.folder().join("hooks.json")).unwrap();
    home.install();
    assert!(std::fs::symlink_metadata(home.folder().join("hooks.json")).unwrap().file_type().is_symlink(), "a file that a person keeps as a link stays a link");
    let target = json_of(&std::fs::read_to_string(elsewhere.join("droid-hooks.json")).unwrap());
    assert_eq!(target.as_object().unwrap().len(), DROID_EVENTS.len(), "the file that it points to has the hooks");
    assert_eq!(home.standing().0, Hooked::Yes);
}

#[test]
fn the_card_hands_the_same_writer_to_the_window_the_command_and_the_first_screen() {
    let spec = by_key("droid").expect("Droid has a card").spec();
    let hooks = spec.hooks.expect("its hooks are the card's");
    assert_eq!(hooks, &HOOKS as &'static dyn VendorHooks, "the card says the one writer that these tests ran");
    assert!(spec.hook_words.runs_hook_command && !spec.hook_words.wants_object && spec.hook_words.session_start_event.is_none());
    // Where it writes in a home that a test made: the card's folder below it, and the folder is not made by a look.
    let home = Home::new("droid-hooks-card");
    let (state, _) = hooks.is_installed_in(&home.folder());
    assert_eq!(state, Hooked::NotHere);
    let (notes, problem) = hooks.install_or_remove_in(&home.folder(), "install", false, true);
    assert!(problem.is_none() && !notes.is_empty(), "{notes:?} {problem:?}");
    assert_eq!(hooks.is_installed_in(&home.folder()).0, Hooked::Yes);
    let (_, problem) = hooks.install_or_remove_in(&home.folder(), "uninstall", false, true);
    assert!(problem.is_none());
    assert_eq!(hooks.is_installed_in(&home.folder()).0, Hooked::No, "after an uninstall the folder is there and has none of Cursio's");
}
