//! Grok's hook command against what a real Grok Build 1.0.89 sent it.
//!
//! The payloads are the ones that fired for real, on the agent's own screen and over `grok agent stdio` (the file `fixtures/grok_hooks_1_0_89.json`, one object for
//! each, with the folders made over to `/tmp/work` and the home to `/Users/user/.grok`). A hook of a file in `~/.grok/hooks/` was set on fifteen events of the hooks
//! page and each wrote what it was given. The card was written from the page before any of this was seen, and these tests say what it makes of each event that did
//! fire: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` (the turn's, and the one that comes as the session ends) and `SessionEnd`.
//!
//! What was NOT seen on a real run (`Notification`, `StopFailure`, `StopCancelled`, `SubagentStart`, `SubagentStop`, `PostToolUseFailure`, `PermissionDenied`, the two
//! compaction events) stays as the page words it, in the tests beside the card.
//!
//! Every payload carries both spellings of its keys (`sessionId` and `session_id`, `toolName` and `tool_name`, `hookEventName` = `pre_tool_use` and `hook_event_name` =
//! `PreToolUse`): the card reads the event by the second, which is Claude Code's word for it, and by the first made over (`pascal`) when the second is not there.

use super::grok::{GROK_EVENTS, GROK_TIMEOUT, grok, grok_settings};
use crate::activity::{Act, Note, Verb};
use crate::hooks::{Told, Verdict};
use crate::wire::AgentState;
use serde_json::{Value, json};

/// The recorded payloads by name: `screen_*` fired on the agent's own screen, `acp_*` over `grok agent stdio`.
fn payloads() -> Value {
    serde_json::from_str(include_str!("fixtures/grok_hooks_1_0_89.json")).expect("the fixture is JSON")
}

fn payload(name: &str) -> Value {
    payloads().get(name).cloned().unwrap_or_else(|| panic!("no payload named {name} in the fixture"))
}

fn names() -> Vec<String> {
    payloads().as_object().expect("an object").keys().cloned().collect()
}

fn working_at(step: Option<&str>) -> Verdict {
    Verdict::Say(Told { state: Some(AgentState::Working), activity: step.map(str::to_string), ..Told::default() })
}

#[test]
fn a_session_that_begins_clears_the_pane_whether_it_began_on_the_screen_or_over_acp() {
    // SEEN: the `source` of both is `new`. The card read Claude Code's words (`startup`, `resume`, `clear`) and so said nothing for either; mended to what the
    // page says Grok sends (`new` for a fresh session, also one from `/new` or `/clear`, and `load` for a saved one that was opened again).
    for name in ["screen_session_start", "acp_session_start"] {
        let report = payload(name);
        assert_eq!(report["source"], "new", "{name}");
        assert_eq!(grok(&report), Verdict::Clear, "{name}");
    }
    let mut again = payload("screen_session_start");
    again["source"] = json!("load");
    assert_eq!(grok(&again), Verdict::Clear, "a saved session opened again");
    // No word at all is a start too, as it was.
    again.as_object_mut().expect("an object").remove("source");
    assert_eq!(grok(&again), Verdict::Clear);
    // The words of Claude Code are not Grok's: the page says they never match, and a report that carries one is nothing to tell of.
    for word in ["startup", "resume", "clear", "compact"] {
        let mut other = payload("screen_session_start");
        other["source"] = json!(word);
        assert_eq!(grok(&other), Verdict::Nothing, "{word}");
    }
}

#[test]
fn a_prompt_that_is_sent_is_work_with_the_prompt_as_its_task_on_the_screen_and_over_acp() {
    for name in ["screen_user_prompt_submit", "acp_user_prompt_submit"] {
        let report = payload(name);
        let prompt = report["prompt"].as_str().expect("the prompt").to_string();
        assert!(prompt.starts_with("Read the file notes.txt"), "{name}: {prompt}");
        assert_eq!(
            grok(&report),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some(prompt), ..Told::default() }),
            "{name}"
        );
    }
}

#[test]
fn a_tool_that_is_about_to_run_is_work_with_no_step_and_one_that_ran_says_what_it_did() {
    for name in ["screen_pre_tool_use", "acp_pre_tool_use"] {
        assert_eq!(grok(&payload(name)), working_at(None), "{name}");
    }
    // `read_file` with `target_file` is Grok's own read: a Read of the file, said as Claude Code's is.
    for name in ["screen_post_tool_use", "acp_post_tool_use"] {
        assert_eq!(grok(&payload(name)), working_at(Some("Read notes.txt")), "{name}");
    }
}

#[test]
fn the_calls_of_a_real_grok_are_typed_as_reads_of_the_file_they_were_given() {
    // What the tracker of the pane keeps (`hooks::note_of`): a call that began and one that ended, with the folder of the work taken off the path.
    for name in ["screen_pre_tool_use", "acp_pre_tool_use"] {
        assert_eq!(crate::hooks::note_of(&payload(name)), Some(Note::Begin(Act::new(Verb::Read, "notes.txt"))), "{name}");
    }
    for name in ["screen_post_tool_use", "acp_post_tool_use"] {
        assert_eq!(crate::hooks::note_of(&payload(name)), Some(Note::End { act: Act::new(Verb::Read, "notes.txt"), size: None }), "{name}");
    }
    // The other events are no call.
    for name in ["screen_session_start", "screen_user_prompt_submit", "screen_stop_end_turn", "acp_session_end"] {
        assert_eq!(crate::hooks::note_of(&payload(name)), None, "{name}");
    }
}

#[test]
fn the_stop_that_ends_a_turn_is_done_with_the_last_message_and_the_stop_of_the_end_of_the_session_is_nothing() {
    let done = |message: &str| Verdict::state(AgentState::Done, Some(message.to_string()));
    assert_eq!(
        grok(&payload("screen_stop_end_turn")),
        done("The first word of `notes.txt` is **alpha**. The file contains one line: \"alpha beta gamma\".")
    );
    assert_eq!(grok(&payload("acp_stop_end_turn")), done("The first word in `notes.txt` is **alpha**."));
    // SEEN: as the program ends it tells `Stop` once more, with the reason `shutdown` and no message, in the same instant as `SessionEnd`: a turn that was done must not
    // be told over again as one that has nothing to say. The page's other reason, `channel_closed`, is the same.
    for name in ["screen_stop_shutdown", "acp_stop_shutdown"] {
        assert_eq!(payload(name)["reason"], "shutdown", "{name}");
        assert_eq!(grok(&payload(name)), Verdict::Nothing, "{name}");
    }
    let mut closed = payload("acp_stop_shutdown");
    closed["reason"] = json!("channel_closed");
    assert_eq!(grok(&closed), Verdict::Nothing);
}

#[test]
fn the_end_of_a_session_clears_the_pane_and_the_payload_that_a_race_of_two_hooks_wrote_is_read_as_the_first_of_the_two() {
    // `acp_session_end_raced` is the first object of a file that two hooks that ended together wrote at once (a fault of the program that kept the payloads, not of
    // Grok): the second, a `Stop` with the reason `shutdown`, is `acp_stop_shutdown`'s sibling and is not in the fixture.
    for name in ["acp_session_end", "acp_session_end_raced"] {
        assert_eq!(payload(name)["reason"], "shutdown", "{name}");
        assert_eq!(grok(&payload(name)), Verdict::Clear, "{name}");
    }
}

#[test]
fn a_report_that_has_only_one_spelling_of_the_event_or_of_its_keys_says_the_same() {
    // The event is read by `hook_event_name`, and by `hookEventName` made over when that is not there; the tool and the last message by either spelling.
    for name in names() {
        let report = payload(&name);
        let said = grok(&report);
        let mut no_pascal = report.clone();
        no_pascal.as_object_mut().expect("an object").remove("hook_event_name");
        assert_eq!(grok(&no_pascal), said, "{name}: only `hookEventName`");
        let mut snake_only = report.clone();
        for key in ["toolName", "toolInput", "lastAssistantMessage", "hookEventName"] {
            snake_only.as_object_mut().expect("an object").remove(key);
        }
        assert_eq!(grok(&snake_only), said, "{name}: only the snake_case keys");
    }
}

#[test]
fn the_file_of_cursios_own_lists_the_events_that_fired_and_the_page_has_them_all() {
    // The names of the events of the hooks page (fifteen), as they stand in the `hook_event_name` that every real payload had.
    let page = [
        "SessionStart", "UserPromptSubmit", "PreToolUse", "PermissionDenied", "PostToolUse", "PostToolUseFailure", "Notification", "Stop", "StopFailure",
        "StopCancelled", "SubagentStart", "SubagentStop", "PreCompact", "PostCompact", "SessionEnd",
    ];
    for event in GROK_EVENTS {
        assert!(page.contains(&event), "{event} is not an event of the page");
    }
    // The ones that were seen to fire and are of use to a pane are in the file: a session begins and ends, a turn begins and ends, a tool is done. `PreToolUse` is not:
    // the page says it is the one that can BLOCK a call, and Cursio asks nothing of it (the card still reads it, for a person who set it up).
    for event in ["SessionStart", "UserPromptSubmit", "PostToolUse", "Stop", "SessionEnd"] {
        assert!(GROK_EVENTS.contains(&event), "{event}");
    }
    assert!(!GROK_EVENTS.contains(&"PreToolUse"));
    let file: Value = serde_json::from_str(&grok_settings()).expect("JSON");
    for event in GROK_EVENTS {
        // The shape that the real run was given and wrote its payloads with: one group, one command hook with the timeout in seconds.
        let hook = &file["hooks"][event][0]["hooks"][0];
        assert_eq!(hook["type"], "command", "{event}");
        assert_eq!(hook["timeout"], GROK_TIMEOUT, "{event}");
        assert!(hook["command"].as_str().is_some_and(|line| line.contains("hook grok")), "{event}");
    }
}

#[test]
fn the_hint_at_a_session_start_is_not_taken_by_grok_for_its_page_says_that_nothing_but_a_system_message_is_read_there() {
    // The hooks page: `SessionStart` is an observe-only event and reads a top-level `systemMessage` of the reply and nothing else (`additionalContext` never reaches the
    // model from it), and a `UserPromptSubmit` that allows has its output dropped. So the hint of Cursio's tools has no way in by this event, and the card says so.
    let card = crate::vendors::VendorId::Grok.spec();
    assert!(!card.can_take_session_start_hint);
    assert!(card.hook_words.session_start.is_empty());
    // And the real payload is not one that the hint is taken from: it carries `hookEventName`, which is how a report of another agent's own is told from Claude's.
    assert!(!crate::hooks::is_session_start_for_hint("grok", &payload("screen_session_start")));
    assert_eq!(crate::hooks::session_start_reply("grok", Some(&payload("screen_session_start")), true, || true), None);
}
