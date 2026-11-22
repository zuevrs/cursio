//! The line that ends a turn which a Stop cut short while a shell command ran (`fix192_real_sweep_faults`, t4, b816). The first real sweep (row 20,
//! 2026-11-04) pressed Stop 15 s into a 30 s loop: Codex and dsh ended the turn in 0.1 s, and the Thread said `Stopped` (`footer stopped: cancelled`)
//! while the command went on for 15 s more; Claude Code, OpenCode, omp and Cursor Agent end the command at the Stop. Cursio cannot end the command,
//! and ends nothing: it stops saying that the command stopped. A card whose agent leaves the command (`stop_leaves_commands`: Codex, dsh and, since the
//! real run of November 2026 saw its Stop keep the process, Droid) has the line of such a Stop say `Stopped, may still be running`; every other card, and
//! every Stop that met no running command, keeps the old word.

use super::*;
use crate::vendors::VendorId;

/// The program of an agent as a Thread starts it (what its card says, split into words).
fn command_of(id: VendorId) -> Vec<String> {
    id.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

/// A Thread of `id` at work in its first turn, with `call` told as it stands when the person presses Stop (none: the agent only thinks).
pub(super) fn at_work(id: VendorId, call: Option<Value>) -> Talk {
    let mut talk = Talk::new(Options { command: command_of(id), prompt: Some("wait for it".into()), ..chatty() });
    talk.up();
    if let Some(call) = call {
        talk.update(call);
    }
    talk.heard();
    talk
}

/// How the turn ended and in what words, as the window is told.
pub(super) fn ended_with(told: &[chat::Event]) -> Option<(chat::How, String)> {
    told.iter().find_map(|event| match event {
        chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
        _ => None,
    })
}

/// Stop is pressed and the agent ends the turn as cancelled with the call still open, as Codex and dsh do (the stand-in of the real sweep's row).
pub(super) fn stopped(talk: &mut Talk, turn: u64) -> Vec<chat::Event> {
    talk.says(chat::Input::Cancel);
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "cancelled"}}));
    talk.heard()
}

fn running(id: &str) -> Value {
    let mut call = call(id, "for i in 1 2 3; do echo line $i; sleep 3; done", "execute", "in_progress");
    call["rawInput"] = json!({"command": "for i in 1 2 3; do echo line $i; sleep 3; done"});
    call
}

pub(super) fn is_stopped_with(told: &[chat::Event], words: &str) -> bool {
    matches!(ended_with(told), Some((chat::How::Stopped, said)) if said == words)
}

#[test]
fn a_stop_while_codex_dsh_or_droid_runs_a_command_says_that_it_may_still_be_running() {
    for id in [VendorId::Codex, VendorId::Dsh, VendorId::Droid] {
        let mut talk = at_work(id, Some(running("c1")));
        let told = stopped(&mut talk, 3);
        assert!(is_stopped_with(&told, "Stopped, may still be running"), "{}: {:?}", id.spec().key, ended_with(&told));
        // The Stop was sent as it always was, once, and nothing else was asked of the agent: Cursio ends no command.
        let asked: Vec<String> = talk.sent_methods().into_iter().filter(|method| method != "initialize" && method != "session/new").collect();
        assert_eq!(asked, ["session/prompt", "session/cancel"], "{}: the Stop is the one thing sent", id.spec().key);
        // The plain screen says it too, in the line that ends the turn.
        let screen = talk.plain();
        assert!(screen.contains("Stopped, may still be running"), "{}: {screen}", id.spec().key);
    }
}

#[test]
fn only_codex_dsh_and_droid_say_that_their_stop_leaves_commands_running() {
    let saying: Vec<&str> = crate::vendors::all().iter().filter(|id| id.spec().acp_quirks.stop_leaves_commands()).map(|id| id.spec().key).collect();
    // Mended to the new fact (b3433, 2026-11-22): Droid joined Codex and dsh, the pin said two. A real run of November 2026 saw its Stop end the turn as `cancelled`
    // and keep the process that the command had started.
    assert_eq!(saying, ["codex", "dsh", "droid"], "the agents that were seen to go on with a command after the Stop (row 20 of the first real sweep, and Droid's process); the others end it");
}

#[test]
fn an_agent_whose_card_does_not_say_it_keeps_the_old_word_with_a_command_running() {
    for id in crate::vendors::all().iter().copied().filter(|id| !id.spec().acp_quirks.stop_leaves_commands() && id.spec().default_acp_command.is_some()) {
        let mut talk = at_work(id, Some(running("c1")));
        let told = stopped(&mut talk, 3);
        assert!(is_stopped_with(&told, "cancelled"), "{}: {:?}", id.spec().key, ended_with(&told));
        assert!(!talk.plain().contains("may still be running"), "{}: {}", id.spec().key, talk.plain());
    }
}

#[test]
fn a_stop_that_met_no_running_command_keeps_the_old_word_for_codex_and_dsh_too() {
    for id in [VendorId::Codex, VendorId::Dsh] {
        // Only thinking: no call at all.
        let mut talk = at_work(id, None);
        assert!(is_stopped_with(&stopped(&mut talk, 3), "cancelled"), "{}: no call", id.spec().key);
        // A call of another kind.
        let mut talk = at_work(id, Some(call("r1", "Read src/main.rs", "read", "in_progress")));
        assert!(is_stopped_with(&stopped(&mut talk, 3), "cancelled"), "{}: a read", id.spec().key);
        // A command that has run and ended.
        let mut talk = at_work(id, Some(running("c1")));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}));
        talk.heard();
        assert!(is_stopped_with(&stopped(&mut talk, 3), "cancelled"), "{}: ended", id.spec().key);
        // A command that waits to be allowed has not run: the Stop gives its question up, and there is nothing to go on.
        let mut talk = at_work(id, Some(call("c2", "rm -rf build", "execute", "pending")));
        assert!(is_stopped_with(&stopped(&mut talk, 3), "cancelled"), "{}: not allowed yet", id.spec().key);
    }
}

#[test]
fn a_stop_for_a_message_sent_now_keeps_its_own_words() {
    // The turn that is stopped so that a message can go first says so, and the card's note says that the command goes on: one line does not
    // take the place of the other.
    // dsh: Codex takes a message into the turn that runs (`turn/steer`) and queues none, so there is nothing there to send now.
    let mut talk = at_work(VendorId::Dsh, Some(running("c1")));
    talk.says(chat::Input::Say { text: "second".into(), files: Vec::new() });
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(is_stopped_with(&told, "Stopped to send your message"), "{:?}", ended_with(&told));
}

#[test]
fn the_words_belong_to_the_stop_that_left_a_command_and_not_to_the_turn_after_it() {
    let mut talk = at_work(VendorId::Codex, Some(running("c1")));
    assert!(is_stopped_with(&stopped(&mut talk, 3), "Stopped, may still be running"));
    // The person writes again, and this turn is stopped while the agent only thinks: nothing is left running by THIS Stop.
    talk.says(chat::Input::Say { text: "and now think".into(), files: Vec::new() });
    talk.heard();
    assert!(is_stopped_with(&stopped(&mut talk, 4), "cancelled"));
}

#[test]
fn a_turn_that_ends_by_itself_after_a_stop_met_a_command_is_not_called_stopped() {
    // The agent finished in the moment between the Stop and its word: the turn is done, whatever the Stop was.
    let mut talk = at_work(VendorId::Codex, Some(running("c1")));
    talk.says(chat::Input::Cancel);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert!(matches!(ended_with(&told), Some((chat::How::Fine, _))), "{:?}", ended_with(&told));
}
