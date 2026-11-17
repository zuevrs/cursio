//! The words of the empty field by what the Thread is doing, in a window (his A964d: the follow-up input of Cursor says how the next message goes). The first message keeps what
//! the field is for; after it the field says `Send follow-up`, and while the agent works and a message is taken into the turn, `Steer without interrupting`, cut to `Steer`
//! where the row has no room for the whole words. What the words are by the facts is in `tests/field_words.rs`. No agent runs: the Thread is told by hand, and what the field
//! says is read from the view after the frames have settled.

use super::composer_axis::drawn_in;
use super::*;

/// What an agent that is ready has said, with a turn at work: its name, whether it said that it takes a message into a turn.
fn at_work(who: &str, takes_in_turn: bool) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    if takes_in_turn {
        said.push(Event::TakesInTurn { can: true });
    }
    said.push(Event::User { text: "running turn".into(), queued: false, files: Vec::new() });
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    said
}

/// An agent that answered once and has nothing at work.
fn at_rest() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What the empty field says once the window `width` points wide has been drawn until it settled.
fn says_at(cx: &mut TestAppContext, said: Vec<Event>, width: f32) -> String {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, width);
        view.read(cx).says.clone()
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_first_message_of_a_thread_keeps_the_words_of_what_the_field_is_for(cx: &mut TestAppContext) {
    let said = vec![Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    let says = says_at(cx, said, 900.0);
    assert!(says.starts_with("Ask anything"), "a Thread with nothing said in it: {says}");
}

#[gpui_kit::test]
fn after_the_first_message_the_field_at_rest_says_send_follow_up(cx: &mut TestAppContext) {
    assert_eq!(says_at(cx, at_rest(), 900.0), "Send follow-up");
}

#[gpui_kit::test]
fn while_the_agent_works_and_a_message_steers_the_field_says_steer_without_interrupting(cx: &mut TestAppContext) {
    // Codex takes a message into the turn by what its card says: the key that steers is Command and Return, and the field says it is what the next message does.
    assert_eq!(says_at(cx, at_work("Codex", false), 900.0), "Steer without interrupting");
    // Claude Code does where its adapter said so.
    assert_eq!(says_at(cx, at_work("Claude", true), 900.0), "Steer without interrupting");
}

#[gpui_kit::test]
fn while_the_agent_works_and_a_message_would_only_wait_the_field_says_send_follow_up(cx: &mut TestAppContext) {
    // Claude Code's adapter has not said that it takes a message into a turn: the message waits for the turn to end, as every message of it did.
    assert_eq!(says_at(cx, at_work("Claude", false), 900.0), "Send follow-up");
}

/// Dictation is off in the settings for as long as this is held, whether the test ends well or not (the flag is the thread's own: `render::dictation_off_in_test`).
struct DictationOff;

impl DictationOff {
    fn held() -> Self {
        render::dictation_off_in_test(true);
        DictationOff
    }
}

impl Drop for DictationOff {
    fn drop(&mut self) {
        render::dictation_off_in_test(false);
    }
}

#[gpui_kit::test]
fn a_row_with_no_room_for_the_whole_words_says_steer_and_follow_up(cx: &mut TestAppContext) {
    // 300 points is the row with the model's mark alone. With nothing written and dictation on, the round button in Send's place is the microphone, or the Stop while the agent works,
    // and the bare microphone is not drawn (the owner's A959, P2): its room and the space after it are the words', so the whole `Steer without interrupting` does not fit and the
    // short `Steer` is whole, and the whole `Send follow-up` fits. (Mended to the new fact: the row had about 94 points of words before, and `Follow up` was said at rest here.)
    assert_eq!(says_at(cx, at_work("Codex", false), 300.0), "Steer");
    assert_eq!(says_at(cx, at_rest(), 300.0), "Send follow-up");
    // Where dictation is off the bare microphone stands beside Send as it did and keeps its room: the row has about 94 points of words, the whole `Send follow-up` does not fit, and the
    // short `Follow up` is whole.
    let _off = DictationOff::held();
    assert_eq!(says_at(cx, at_rest(), 300.0), "Follow up");
}

#[gpui_kit::test]
fn the_words_follow_the_turn_through_its_end(cx: &mut TestAppContext) {
    // A turn at work and then its end: `Steer without interrupting` while it works and `Send follow-up` when it is over, in the same window.
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work("Codex", false));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        assert_eq!(view.read(cx).says, "Steer without interrupting");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        drawn_in(window, cx, 900.0);
        assert_eq!(view.read(cx).says, "Send follow-up", "the turn is over");
    })
    .unwrap();
}
