//! The turn that Grok's `/loop` runs for each fire of its schedule is no helper of the person's. The frames are typed from the real wire (Grok Build 1.0.89, `traces/grok/grok_loop.jsonl`, which
//! `acp::trace_tests` replays whole): the notice `_x.ai/scheduled_task_fired`, and right after it `subagent_spawned` for a helper whose description begins `loop: `, then its progress and its end.
//! Until the card said so, the Thread drew a helper row for every fire and counted it among the helpers, and a row of the person's own helper looks the same. A helper that has the loop's words
//! and no fire before it is the person's own; here are the shapes that look like a fire and are not. No real agent runs here.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;
use crate::vendors::cursor::kind::{ProgramKind, forced};

/// What the real helper was called: `loop: `, the first words of the task as far as the program cut them, and how often it runs.
const LOOP_WORDS: &str = "loop: Say ok. Report exactly one line: ok. Do no checks, run no co\u{2026} (every 1 minute)";

fn hello(name: &str, version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": true, "embeddedContext": true}, "loadSession": true},
        "agentInfo": {"name": name, "version": version},
        "authMethods": [],
    })
}

/// A Thread of Grok that is up in its session `s1` and has nothing to do.
fn grok() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello("grok", "1.0.89")}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// The notice of a fire of the schedule, on `session`, whose helper is `child`.
fn fire(session: &str, child: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/scheduled_task_fired", "params": {
        "sessionId": session,
        "update": {
            "sessionUpdate": "scheduled_task_fired", "task_id": "task-1", "prompt": "Say ok. Report exactly one line: ok.", "human_schedule": "every 1 minute",
            "next_fire_at": "2026-12-06T00:48:50.822305+00:00", "subagent_id": child,
        },
    }})
}

/// What the program tells of a helper in a notice of its own, on `session`.
fn told(session: &str, update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/session_notification", "params": {"sessionId": session, "update": update}})
}

fn spawn(session: &str, child: &str, description: &str) -> Value {
    told(
        session,
        json!({
            "sessionUpdate": "subagent_spawned", "subagent_id": child, "attempt_id": "at1.attempt-1", "parent_session_id": session, "child_session_id": child,
            "subagent_type": "general-purpose", "description": description, "effective_context_source": "new", "model": "glm-5.3-flash", "agentAddress": "aa1.agent-1",
        }),
    )
}

fn progress(session: &str, child: &str) -> Value {
    told(
        session,
        json!({
            "sessionUpdate": "subagent_progress", "subagent_id": child, "attempt_id": "at1.attempt-1", "parent_session_id": session, "child_session_id": child,
            "duration_ms": 2208, "turn_count": 1, "tool_call_count": 0, "tokens_used": 1221, "tools_used": [], "error_count": 0,
        }),
    )
}

fn end(session: &str, child: &str) -> Value {
    told(
        session,
        json!({
            "sessionUpdate": "subagent_finished", "subagent_id": child, "attempt_id": "at1.attempt-1", "child_session_id": child, "status": "completed",
            "tool_calls": 0, "turns": 1, "duration_ms": 6033, "tokens_used": 8971, "output": "ok", "will_wake": true,
        }),
    )
}

/// The ids of the helpers in the last roster that the window was given, in the order of the roster: none where it was given no roster.
fn roster(told: &[chat::Event]) -> Option<Vec<String>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => Some(items.iter().map(|item| item.id.clone()).collect()),
        _ => None,
    })
}

/// How many notes of a helper the Thread has told the pane (what it counts the helpers by).
fn counted(talk: &Talk) -> usize {
    talk.told.iter().filter(|told| told.subagent.is_some()).count()
}

#[test]
fn the_helper_of_a_fire_has_no_row_and_no_count_and_what_comes_after_it_comes_to_nothing() {
    let mut talk = grok();
    talk.hears(fire("s1", "s2"));
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    talk.hears(progress("s1", "s2"));
    talk.hears(end("s1", "s2"));
    let heard = talk.heard();
    assert_eq!(roster(&heard), None, "no row for it, running or over: {heard:?}");
    assert_eq!(counted(&talk), 0, "and it is none of the helpers that the pane counts");
}

#[test]
fn the_same_words_with_no_fire_before_them_are_the_words_of_an_ordinary_helper() {
    let mut talk = grok();
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    let heard = talk.heard();
    assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "{heard:?}");
    assert_eq!(counted(&talk), 1);
    talk.hears(end("s1", "s2"));
    let heard = talk.heard();
    assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "the helper is over, in its row: {heard:?}");
    assert_eq!(counted(&talk), 2, "and its end is counted as a helper's is");
}

#[test]
fn a_fire_that_was_told_on_another_session_is_no_fire_of_this_helper() {
    let mut talk = grok();
    talk.hears(fire("some-other-session", "s2"));
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    let heard = talk.heard();
    assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "{heard:?}");
}

#[test]
fn a_fire_is_the_turn_of_one_helper_only() {
    let mut talk = grok();
    talk.hears(fire("s1", "s2"));
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    talk.hears(spawn("s1", "s3", LOOP_WORDS));
    let heard = talk.heard();
    assert_eq!(roster(&heard), Some(vec!["s3".to_string()]), "the second has no fire of its own: {heard:?}");
}

#[test]
fn two_fires_are_the_turns_of_two_helpers() {
    let mut talk = grok();
    for child in ["s2", "s3"] {
        talk.hears(fire("s1", child));
        talk.hears(spawn("s1", child, LOOP_WORDS));
        talk.hears(end("s1", child));
    }
    let heard = talk.heard();
    assert_eq!(roster(&heard), None, "both are turns of the loop: {heard:?}");
    assert_eq!(counted(&talk), 0);
}

#[test]
fn a_helper_of_other_words_is_ordinary_after_a_fire_and_leaves_the_fire_for_the_helper_that_it_is_for() {
    let mut talk = grok();
    talk.hears(fire("s1", "s3"));
    talk.hears(spawn("s1", "s2", "goal planner"));
    let heard = talk.heard();
    assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "the person's own helper keeps its row: {heard:?}");
    talk.hears(spawn("s1", "s3", LOOP_WORDS));
    assert_eq!(roster(&talk.heard()), None, "the fire was still held for the helper that it is for");
}

#[test]
fn words_that_only_look_like_the_loops_are_an_ordinary_helpers_even_after_a_fire() {
    for description in ["Loop: Say ok.", "loop:Say ok.", "a loop: Say ok.", "loop; Say ok.", "Say ok. (every 1 minute)", ""] {
        let mut talk = grok();
        talk.hears(fire("s1", "s2"));
        talk.hears(spawn("s1", "s2", description));
        let heard = talk.heard();
        assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "{description:?}: {heard:?}");
    }
}

#[test]
fn a_fire_in_a_shape_that_was_not_seen_holds_nothing_for_a_helper() {
    let shapes = [
        json!({"sessionId": "s1", "update": {"sessionUpdate": "scheduled_task_created"}}),
        json!({"sessionId": "s1", "update": "scheduled_task_fired"}),
        json!({"sessionId": "s1"}),
        json!({"sessionId": "", "update": {"sessionUpdate": "scheduled_task_fired"}}),
        json!({"sessionId": 1, "update": {"sessionUpdate": "scheduled_task_fired"}}),
        json!({"update": {"sessionUpdate": "scheduled_task_fired"}}),
    ];
    for params in shapes {
        let mut talk = grok();
        talk.hears(json!({"jsonrpc": "2.0", "method": "_x.ai/scheduled_task_fired", "params": params}));
        talk.hears(spawn("s1", "s2", LOOP_WORDS));
        let heard = talk.heard();
        assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "{params}: {heard:?}");
    }
}

#[test]
fn a_request_of_the_name_of_a_fire_holds_nothing_and_is_refused_as_any_method_that_is_not_done() {
    let mut talk = grok();
    talk.hears(json!({"jsonrpc": "2.0", "id": 41, "method": "_x.ai/scheduled_task_fired", "params": fire("s1", "s2")["params"]}));
    let refused = talk.sent.last().expect("an answer");
    assert_eq!(refused["id"], 41);
    assert!(refused.get("error").is_some(), "{refused}");
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    assert_eq!(roster(&talk.heard()), Some(vec!["s2".to_string()]));
}

#[test]
fn the_end_of_a_helper_that_never_began_comes_to_nothing_and_leaves_the_fire_held() {
    let mut talk = grok();
    talk.hears(fire("s1", "s2"));
    talk.hears(end("s1", "s2"));
    assert_eq!(roster(&talk.heard()), None);
    assert_eq!(counted(&talk), 0);
    // The fire is held still: the helper that comes for it is the turn of the loop.
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    assert_eq!(roster(&talk.heard()), None);
    assert_eq!(counted(&talk), 0);
}

// Mended to the new fact: Cursor Agent's card says which helper is a fire's too, where its program is the unified one (Grok's own), so this test keeps its Cursor Agent for the programs that are not.
#[test]
fn a_thread_of_another_agent_keeps_the_row_of_every_helper_whatever_it_is_called() {
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        let mut talk = Talk::new(thread_of(VendorId::Cursor));
        talk.up();
        talk.heard();
        talk.hears(fire("s1", "s2"));
        talk.hears(spawn("s1", "s2", LOOP_WORDS));
        let heard = talk.heard();
        assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "{kind:?}: only a card that says which helper is a fire's hides it: {heard:?}");
        assert_eq!(counted(&talk), 1, "{kind:?}");
    }
}

/// A Thread of Cursor Agent that is up in its session `s1` and has nothing to do. Which program it runs is what the test says (`forced`): no real agent runs.
fn cursor() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Cursor));
    talk.up();
    talk.heard();
    talk
}

#[test]
fn under_the_updated_program_of_cursor_agent_the_helper_of_a_fire_has_no_row_and_no_count_as_under_grok() {
    let _is = forced(ProgramKind::Unified);
    let mut talk = cursor();
    talk.hears(fire("s1", "s2"));
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    talk.hears(progress("s1", "s2"));
    talk.hears(end("s1", "s2"));
    let heard = talk.heard();
    assert_eq!(roster(&heard), None, "no row for it, running or over: {heard:?}");
    assert_eq!(counted(&talk), 0, "and it is none of the helpers that the pane counts");
    // The same words with no fire before them are an ordinary helper's, as they are under Grok.
    let mut talk = cursor();
    talk.hears(spawn("s1", "s2", LOOP_WORDS));
    let heard = talk.heard();
    assert_eq!(roster(&heard), Some(vec!["s2".to_string()]), "{heard:?}");
}
