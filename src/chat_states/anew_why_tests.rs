//! The line of a Thread that began anew says the reason that the switch found (his A1137e, «я хочу по всем агентам рабочее»).
//!
//! `Terminal::says_why_anew` is where the window puts the reason, `Terminal::why_anew` is what the Thread reads, and the line is in the room of the Thread (`chat-state-anew`, and `describe`, which
//! a script reads). No word is pinned: the line is compared with what `anew_because` says for the reason, and that function has its own tests (`workspace::switch_anew_words_tests`).

use super::window_tests::{room, spots};
use super::*;
use crate::switch_timeline::Why as Cause;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_thread_that_began_anew_says_the_reason_the_switch_found_and_one_with_no_reason_says_the_line_it_always_had(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    // A reason that was said of a Thread that did not begin anew is no reason: nothing is told of it.
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.says_why_anew(Cause::Rival));
        assert_eq!(room.terminal.read(cx).why_anew(), None);
    });
    cx.update(|cx| room.terminal.update(cx, |terminal, _| terminal.begins_anew()));
    for why in [Cause::AgentSaidNone, Cause::Rival, Cause::FileMissing, Cause::Other] {
        cx.update(|cx| {
            room.terminal.update(cx, |terminal, _| terminal.says_why_anew(why));
            room.states.update(cx, |_, cx| cx.notify());
        });
        let seen = spots(cx, room.handle);
        assert!(seen.contains_key("chat-state-anew"), "{why:?}: {seen:?}");
        let words = anew_because("Claude Code", why).expect("a sentence");
        cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), format!("new: {words}"), "{why:?}"));
    }
    // An agent that did not say at all has said nothing of the screen: that is the reason, whatever was said before.
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.lookup_unanswered());
        room.states.update(cx, |_, cx| cx.notify());
        assert_eq!(room.terminal.read(cx).why_anew(), Some(Cause::NoAnswerInTime));
        assert_eq!(room.states.read(cx).line(cx), format!("new: {}", anew_words("Claude Code", true)));
    });
}

#[gpui_kit::test]
fn a_thread_that_began_anew_with_no_reason_said_reads_none(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.begins_anew());
        assert_eq!(room.terminal.read(cx).why_anew(), None, "no road said one: the Thread says the line that was always there");
        room.states.update(cx, |_, cx| cx.notify());
        assert_eq!(room.states.read(cx).line(cx), format!("new: {}", anew_line("Claude Code")));
    });
}
