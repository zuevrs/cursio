//! The head of the card of a side says that the side may not have the newest words while the Thread works (b2430, ledger row 43 (b)): a side is a fork of the session as the agent holds it,
//! and what the agent is writing at that moment may not be in it. The line is there while a turn is at work and goes when the turn ends.

use super::*;

/// The Thread's agent begins another turn, and the window draws it.
fn begin_a_turn(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and the lexer?"), Event::Working { doing: Some("thinking".into()), secs: 0 }], cx);
            cx.notify();
        })
    });
}

/// The turn ends.
fn end_the_turn(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }], cx);
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn the_head_says_the_side_may_lack_the_newest_words_while_the_thread_works_and_not_when_it_rests(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    let at_rest = drawn(cx, handle, &view, 900.0, 700.0);
    assert!(at_rest.contains_key("chat-side-uses"), "the head says what the side uses: {:?}", at_rest.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>());
    assert!(!at_rest.contains_key("chat-side-stale"), "the Thread rests: nothing is being written that the side could lack");

    begin_a_turn(cx, &terminal);
    let working = drawn(cx, handle, &view, 900.0, 700.0);
    let line = *working.get("chat-side-stale").unwrap_or_else(|| panic!("the head says it while the Thread works: {:?}", working.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>()));
    let head = working["chat-side-head"];
    assert!(line.0 >= head.0 - 0.5 && line.1 >= head.1 - 0.5 && line.1 + line.3 <= head.1 + head.3 + 0.5, "the line stands in the head of the card: {line:?} in {head:?}");

    end_the_turn(cx, &terminal);
    let rested = drawn(cx, handle, &view, 900.0, 700.0);
    assert!(!rested.contains_key("chat-side-stale"), "the turn ended: the line goes with it: {:?}", rested.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>());
}
