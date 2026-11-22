//! What a Stop says when the agent's own Stop does not end the shell command it was running (`stop_leaves_commands_note` of its card):
//! Codex ends the turn and the command goes on as a background terminal. The note is for the agent whose card says so, and for a Stop that
//! came while a command ran; any other agent, and any other Stop, say nothing more. Claude Code's Stop ends the turn and its foreground
//! command, and not a command that Send now moved to the background: its card says the note when a command of the turn ended with the
//! adapter's words for that (`fix143`, b426), and for nothing else.

use super::*;
use crate::vendors::{StoppedTurn, VendorId};

/// The words of the card of `id` for a Stop that came while a command ran and in a turn whose commands gave back nothing that a card knows.
fn card_note(id: VendorId) -> Option<&'static str> {
    id.spec().acp_quirks.stop_leaves_commands_note(&StoppedTurn { command_ran: true, command_results: Vec::new() })
}

/// What the adapter of Claude Code says when it moved a command to the background (line 33 of the recorded session, the folder of its output
/// shortened; the same words as `steer_claude.rs` has).
const MOVED_WORDS: &str = "Command was moved to the background (ID: b5x7dnp52) so that a message that arrived while it was running can reach you; it was not interrupted. Output is being written to: /tmp/work/tasks/b5x7dnp52.output. You will be notified when it completes. If it is still running after 30m in the background, it will be stopped and you will be notified. It is running now: do not start a second copy while it runs. If it is no longer needed, stop it with TaskStop. To check interim output, use Read on that file path.";

/// The words that Claude Code's card says under a Stop.
const CLAUDE_WORDS: &str = "The command goes on. It was moved to the background. Ask Claude Code to end it, or close this Thread.";

/// The end of a command's row as the adapter tells it when it moved the command to the background: `completed`, with its words in `rawOutput` and in
/// the fence of a console in `content`.
fn moved_to_the_background(call: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "rawOutput": MOVED_WORDS,
           "content": [{"type": "content", "content": {"type": "text", "text": format!("```console\n{MOVED_WORDS}\n```")}}]})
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

/// The end of what a Stop left (`engine/command_end.rs`, build230) finds nothing: the clock goes past the wait and the engine asks, and the program says
/// that it asked for none. What the window was told by it. The cards that end commands (Codex, Claude Code) say their note under the Stop only then.
fn the_end_finds_nothing(talk: &mut Talk) -> Vec<chat::Event> {
    talk.later(Duration::from_millis(1600));
    talk.ev(Ev::Tick);
    talk.ev(Ev::CommandsEnded { found: 0 });
    talk.heard()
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
fn only_codexs_and_droids_cards_say_that_their_stop_leaves_a_command_running() {
    // A command that ran as the Stop came and nothing moved: Claude Code's Stop ends that command, and its card says nothing for it.
    let saying: Vec<&str> = crate::vendors::all().iter().filter(|id| card_note(**id).is_some()).map(|id| id.spec().key).collect();
    // Mended to the new fact (b3433, 2026-11-22): Droid's card says it too, the pin said Codex alone. A real run of November 2026 saw Droid's Stop end the turn as
    // `cancelled` and keep the process that the command had started.
    assert_eq!(saying, ["codex", "droid"], "the agents whose Stop does not end their commands: the others end them, or are not known to leave them");
    let words = card_note(VendorId::Codex).expect("Codex's card says it");
    // The two ways that a real Codex's Thread was seen to end the command (2026-10-22): asked to, and closed. Not a `/stop` in a Terminal,
    // which is another Codex's.
    assert!(words.contains("Ask Codex") && words.contains("close this Thread") && !words.contains("/stop"), "{words}");
    assert!(card_note(VendorId::Droid).is_some(), "Droid's card says it");
}

#[test]
fn a_stop_while_codex_runs_a_command_says_that_the_command_goes_on_and_the_thread_keeps_it() {
    let (mut talk, mut log, told) = stopped_with(VendorId::Codex, call("c1", "sleep 90", "execute", "in_progress"));
    let words = card_note(VendorId::Codex).unwrap();
    // Codex's card ends the commands of a stopped turn since build230, so what it says of the command waits for the end to look: not said when the Stop
    // came (it said it then until build230), and said when the end has found nothing to end.
    assert!(notes_of(&told).is_empty(), "the note waits for the end: {told:?}");
    let cancels = talk.sent_methods().iter().filter(|method| *method == "session/cancel").count();
    assert_eq!(cancels, 1, "the Stop is still sent: the note is the only thing added");
    // The turn ends as cancelled and the end finds nothing; the note is said then and stays where it was said (the agent is up: only what was said
    // while it started is dropped).
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(notes_in(&log).is_empty(), "not yet: {:?}", log.items);
    let said = the_end_finds_nothing(&mut talk);
    assert_eq!(notes_of(&said), [(words.to_string(), false)], "one plain note, said when the end found nothing: {said:?}");
    for event in said {
        log.apply(event);
    }
    let screen = talk.plain();
    assert!(screen.contains("cancelling") && screen.contains(words), "the screen says it under the Stop: {screen}");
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

/// Claude Code's card on what a turn's commands gave back, alone.
fn claude_says(results: &[&str], command_ran: bool) -> Option<&'static str> {
    VendorId::Claude.spec().acp_quirks.stop_leaves_commands_note(&StoppedTurn { command_ran, command_results: results.to_vec() })
}

#[test]
fn claude_codes_card_says_it_for_the_adapters_words_of_a_command_that_it_moved_to_the_background_and_for_nothing_else() {
    // The words as the row's `rawOutput` has them, and as its `content` has them inside the fence of a console.
    assert_eq!(claude_says(&[MOVED_WORDS], false), Some(CLAUDE_WORDS));
    let fenced = format!("```console\n{MOVED_WORDS}\n```");
    assert_eq!(claude_says(&[fenced.as_str()], false), Some(CLAUDE_WORDS));
    assert_eq!(claude_says(&["done", format!("\n  {MOVED_WORDS}").as_str()], true), Some(CLAUDE_WORDS), "one of the turn's results is enough, whatever came before it");
    // A command that ran as the Stop came is the foreground command, and Claude Code's Stop ends that one: nothing to say for it.
    assert_eq!(claude_says(&[], true), None);
    assert_eq!(claude_says(&["done"], true), None);
    // The result must BEGIN with the words: a command that prints them (rg over a file that holds them) is not a command that was moved.
    assert_eq!(claude_says(&[format!("src/acp/tests/steer_claude.rs:221: {MOVED_WORDS}").as_str()], false), None);
    assert_eq!(claude_says(&[format!("I read that {MOVED_WORDS}").as_str()], false), None);
    // The words of another way of saying it are not the adapter's recorded words, and are not guessed at.
    assert_eq!(claude_says(&["Command running in background with ID: b1x2y3z4"], false), None);
    assert_eq!(claude_says(&["Command was moved to the background"], false), None, "the number of the task is part of what was recorded");
}

#[test]
fn a_stop_after_a_command_was_moved_to_the_background_says_that_it_goes_on_and_the_thread_keeps_it() {
    let mut talk = Talk::new(Options { command: command_of(VendorId::Claude), prompt: Some("run it".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    // The first command was moved by a Send now, and the agent went on with another that the turn is waiting for as the Stop comes.
    talk.update(call("c1", "sleep 90", "execute", "in_progress"));
    talk.update(moved_to_the_background("c1"));
    talk.update(call("c2", "sleep 47", "execute", "in_progress"));
    for event in talk.heard() {
        log.apply(event);
    }
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    for event in told.clone() {
        log.apply(event);
    }
    // Claude Code's card ends the commands of a stopped turn since build230: the note waits for the end to look, and is said when it found nothing.
    assert!(notes_of(&told).is_empty(), "the note waits for the end: {told:?}");
    let cancels = talk.sent_methods().iter().filter(|method| *method == "session/cancel").count();
    assert_eq!(cancels, 1, "the Stop is still sent: the note is the only thing added, and the background task is not ended by us");
    // The turn ends as cancelled and the end finds nothing (a task that Claude Code keeps in the background is no shell of ours to end); the note is
    // said then and stays, and a window that comes later is told it again.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    for event in talk.heard() {
        log.apply(event);
    }
    let said = the_end_finds_nothing(&mut talk);
    assert_eq!(notes_of(&said), [(CLAUDE_WORDS.to_string(), false)], "one plain note, said when the end found nothing: {said:?}");
    for event in said {
        log.apply(event);
    }
    let screen = talk.plain();
    assert!(screen.contains("cancelling") && screen.contains(CLAUDE_WORDS), "the screen says it under the Stop: {screen}");
    assert_eq!(notes_in(&log), [(CLAUDE_WORDS.to_string(), false)], "{:?}", log.items);
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    for event in talk.heard() {
        later.apply(event);
    }
    assert_eq!(notes_in(&later), [(CLAUDE_WORDS.to_string(), false)], "{:?}", later.items);
}

#[test]
fn a_stop_in_a_turn_where_nothing_was_moved_says_nothing_for_claude_code_even_when_an_earlier_turn_moved_a_command() {
    let mut talk = Talk::new(Options { command: command_of(VendorId::Claude), prompt: Some("run it".into()), ..chatty() });
    talk.up();
    talk.update(call("c1", "sleep 90", "execute", "in_progress"));
    talk.update(moved_to_the_background("c1"));
    // The turn ends by itself (the one `session/prompt` is answered once); the person's next message is another turn.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "and now another".into(), files: vec![] });
    talk.update(call("c2", "cargo test", "execute", "in_progress"));
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(notes_of(&told).is_empty(), "what an earlier turn moved is not this turn's: {told:?}");
}

#[test]
fn the_words_of_a_command_that_was_moved_to_the_background_are_only_claude_codes_to_know() {
    // The same results given to every card, with no command running as the Stop comes: only the card that knows the adapter's words says a thing.
    let saying: Vec<&str> = crate::vendors::all()
        .iter()
        .filter(|id| id.spec().acp_quirks.stop_leaves_commands_note(&StoppedTurn { command_ran: false, command_results: vec![MOVED_WORDS] }).is_some())
        .map(|id| id.spec().key)
        .collect();
    assert_eq!(saying, ["claude"]);
}
