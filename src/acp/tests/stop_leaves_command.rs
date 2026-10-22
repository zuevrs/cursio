//! What a Stop says when the agent's own Stop does not end the shell command it was running (`stop_leaves_commands_note` of its card):
//! Codex ends the turn and the command goes on as a background terminal. The note is for the agent whose card says so, and for a Stop that
//! came while a command ran; any other agent, and any other Stop, say nothing more.

use super::*;
use crate::vendors::VendorId;

/// The words of the card of `id`, if it has the note.
fn card_note(id: VendorId) -> Option<&'static str> {
    id.spec().acp_quirks.stop_leaves_commands_note()
}

/// The program of an agent as a Thread starts it (what its card says, split into words).
fn command_of(id: VendorId) -> Vec<String> {
    id.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

/// A conversation with `id` in which `call` was told at the point where it stands, and then the person pressed Stop: what the window was
/// told since, in a log that heard everything from the start.
fn stopped_with(id: VendorId, call: Value) -> (Talk, chat::ChatLog, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { command: command_of(id), prompt: Some("wait for it".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    talk.update(call);
    for event in talk.heard() {
        log.apply(event);
    }
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    for event in told.clone() {
        log.apply(event);
    }
    (talk, log, told)
}

fn notes_of(events: &[chat::Event]) -> Vec<(String, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

fn notes_in(log: &chat::ChatLog) -> Vec<(String, bool)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

#[test]
fn only_codexs_card_says_that_its_stop_leaves_a_command_running() {
    let saying: Vec<&str> = crate::vendors::all().iter().filter(|id| card_note(**id).is_some()).map(|id| id.spec().key).collect();
    assert_eq!(saying, ["codex"], "the agents whose Stop does not end their commands: the others end them, or are not known to leave them");
    let words = card_note(VendorId::Codex).expect("Codex's card says it");
    // The two ways that a real Codex's Thread was seen to end the command (2026-10-22): asked to, and closed. Not a `/stop` in a Terminal,
    // which is another Codex's.
    assert!(words.contains("Ask Codex") && words.contains("close this Thread") && !words.contains("/stop"), "{words}");
}

#[test]
fn a_stop_while_codex_runs_a_command_says_that_the_command_goes_on_and_the_thread_keeps_it() {
    let (mut talk, mut log, told) = stopped_with(VendorId::Codex, call("c1", "sleep 90", "execute", "in_progress"));
    let words = card_note(VendorId::Codex).unwrap();
    assert_eq!(notes_of(&told), [(words.to_string(), false)], "one plain note, said when the Stop came: {told:?}");
    let cancels = talk.sent_methods().iter().filter(|method| *method == "session/cancel").count();
    assert_eq!(cancels, 1, "the Stop is still sent: the note is the only thing added");
    let screen = talk.plain();
    assert!(screen.contains("cancelling") && screen.contains(words), "the screen says it under the Stop: {screen}");
    // The turn ends as cancelled; the note stays where it was said (the agent is up: only what was said while it started is dropped).
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(notes_in(&log), [(words.to_string(), false)], "{:?}", log.items);
    // A window that comes later is told it again, after the agent is up, and keeps it.
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    for event in talk.heard() {
        later.apply(event);
    }
    assert_eq!(notes_in(&later), [(words.to_string(), false)], "{:?}", later.items);
    // And the agent that says it is ready again (a window that was told twice) does not lose it.
    later.apply(chat::Event::Hello { who: "Codex".into(), cwd: "/work/project".into(), ready: true, session: Some("s1".into()) });
    assert_eq!(notes_in(&later).len(), 1, "{:?}", later.items);
}

#[test]
fn an_agent_whose_stop_ends_its_commands_says_nothing_when_it_is_stopped_with_one_running() {
    for id in crate::vendors::all().iter().copied().filter(|id| *id != VendorId::Codex && id.spec().default_acp_command.is_some()) {
        let (_talk, log, told) = stopped_with(id, call("c1", "sleep 90", "execute", "in_progress"));
        assert!(notes_of(&told).is_empty(), "{}: {told:?}", id.spec().key);
        assert!(notes_in(&log).is_empty(), "{}: {:?}", id.spec().key, log.items);
    }
}

#[test]
fn a_stop_that_came_when_no_command_ran_says_nothing_for_codex_either() {
    let ended = |id: &str, status: &str| call(id, "cargo test", "execute", status);
    // No call at all.
    {
        let mut talk = Talk::new(Options { command: command_of(VendorId::Codex), prompt: Some("think".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.says(chat::Input::Cancel);
        assert!(notes_of(&talk.heard()).is_empty());
    }
    // A call of another kind.
    let (_, _, told) = stopped_with(VendorId::Codex, call("r1", "Read src/main.rs", "read", "in_progress"));
    assert!(notes_of(&told).is_empty(), "{told:?}");
    // A command that was allowed to run and has run: there is nothing left to go on.
    let mut talk = Talk::new(Options { command: command_of(VendorId::Codex), prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.update(ended("c1", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}));
    talk.heard();
    talk.says(chat::Input::Cancel);
    assert!(notes_of(&talk.heard()).is_empty());
    // A command that waits to be allowed has not run: the Stop gives its question up, and it never does.
    let (_, _, told) = stopped_with(VendorId::Codex, call("c2", "rm -rf build", "execute", "pending"));
    assert!(notes_of(&told).is_empty(), "{told:?}");
}
