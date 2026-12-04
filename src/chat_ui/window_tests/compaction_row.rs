//! The row of a compaction as a window draws it (b2066): a compaction that was done is one line of words with a hairline across what is left of the line, and one
//! that failed is one warm line with `Try again` where the agent has a `/compact` to try it with. The words of the engine's notes and the rules of what stands on
//! them are in `notes/compaction.rs`; this is what is drawn, and what a press says. No agent runs: the Thread is told what an agent would tell.

use super::*;
use crate::chat::{Command, Event};
use std::collections::BTreeMap;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

const FAILED: &str = "Context compaction failed: the summary was too long for the model";

fn note(text: &str, bad: bool) -> Event {
    Event::Note { text: text.into(), bad }
}

/// A turn of the conversation with `told` as the second thing in it (the note is the row `chat-note-1`) and an answer after it.
fn turn_with(told: Event) -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        told,
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// What an agent tells when it has a `/compact` of its own.
fn has_compact() -> Event {
    Event::Commands { items: vec![Command { name: "compact".into(), about: "Compact the context".into(), hint: None }] }
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

/// A compaction that was done is ONE line: its words and, after them, a hairline that fills what is left of the line, in a pane of 860 points and in one of 360; the
/// words are not a note with `Details`, and nothing offers to try again.
#[gpui_kit::test]
fn a_compaction_that_was_done_is_one_line_of_words_and_a_hairline_in_a_wide_pane_and_a_narrow_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn_with(note("compacted: 84k -> 22k", false)));
    cx.update_window(handle, |_, window, cx| {
        for width in [860.0_f32, 360.0] {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let (words, rule) = (boxes["chat-note-1"], boxes["chat-compaction-rule-1"]);
            assert!(words.3 <= 20.0, "{width}: the words are one line high: {words:?}");
            assert!((0.5..=1.5).contains(&rule.3), "{width}: the rule is a hairline: {rule:?}");
            assert!(rule.0 >= words.0 + words.2 - 0.5, "{width}: it begins where the words end: {words:?} {rule:?}");
            assert!(rule.0 + rule.2 <= width + 0.5, "{width}: and ends inside the pane: {rule:?}");
            assert!(rule.2 >= 24.0, "{width}: a rule that is a rule has its room (the words give up their time first): {rule:?}");
            assert!((rule.1 - (words.1 + words.3 / 2.0)).abs() <= 3.0, "{width}: it stands at the middle of the line: {words:?} {rule:?}");
            assert!(!boxes.contains_key("chat-note-more-1"), "{width}: no `Details`: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(!boxes.contains_key("chat-compaction-retry"), "{width}: nothing to try again on what was done");
        }
        let wide = {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
            frames_of(window, cx)
        };
        assert!(wide["chat-compaction-rule-1"].2 > 100.0, "a wide pane has a line that is long: {:?}", wide["chat-compaction-rule-1"]);
    })
    .unwrap();
}

/// The divider says when the window saw the compaction come (the time of day, as the buttons of a message say it): the note of a compaction that was done is stamped. A Thread
/// that was told its past before the window had it is no such Thread (what came with a session is not said to have come now), so the note comes after the window is up.
#[gpui_kit::test]
fn the_divider_has_the_time_that_the_window_saw_the_compaction_come(cx: &mut TestAppContext) {
    let _noon = crate::testkit::sessions::pin_wall_in_test(crate::testkit::sessions::test_noon());
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    hear(cx, &terminal, &view, turn_with(note("compacted: 84k -> 22k", false)));
    cx.update_window(handle, |_, _, cx| {
        let view = view.read(cx);
        assert!(view.stamps.contains_key(&1), "a compaction that was done is stamped: {:?}", view.stamps.keys().collect::<Vec<_>>());
        assert_eq!(view.compaction_time(1, cx).as_deref(), Some("12:00"), "the time of the pinned clock, as a message's corner says it");
    })
    .unwrap();
}

/// The note of a failure is not stamped and says no time, though it came while the window was looking.
#[gpui_kit::test]
fn a_failure_says_no_time(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    hear(cx, &terminal, &view, turn_with(note(FAILED, true)));
    cx.update_window(handle, |_, _, cx| {
        let view = view.read(cx);
        assert!(!view.stamps.contains_key(&1), "a failure says no time: {:?}", view.stamps.keys().collect::<Vec<_>>());
        assert_eq!(view.compaction_time(1, cx), None);
    })
    .unwrap();
}

/// A compaction that failed is ONE warm line (the words, and the agent's reason after them), with `Try again` at its end where the agent has a `/compact`; the button
/// says `/compact` to the agent once, as a message of the person's own, and the line is no higher with the button than without it.
#[gpui_kit::test]
fn a_compaction_that_failed_is_one_line_with_try_again_that_says_compact_and_the_line_is_as_high_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turn_with(note(FAILED, true)));
    let without = redrawn(cx, handle, &view);
    assert!(without.contains_key("chat-note-1") && !without.contains_key("chat-compaction-retry"), "an agent with no /compact has no button: {:?}", without.keys().collect::<Vec<_>>());
    assert!(!without.contains_key("chat-compaction-rule-1"), "a failure has no hairline");

    hear(cx, &terminal, &view, vec![has_compact()]);
    let with = redrawn(cx, handle, &view);
    let (words, button) = (with["chat-note-1"], with["chat-compaction-retry"]);
    assert!(words.3 <= 20.0, "one line high at 860 points: {words:?}");
    assert!(button.0 >= words.0 + words.2 - 0.5 && button.0 + button.2 <= 860.0 + 0.5, "the button is at the end of the line, inside the pane: {words:?} {button:?}");
    assert!(button.2 >= crate::controls::HIT && button.3 >= crate::controls::HIT, "and a thumb finds it: {button:?}");
    assert_eq!(with["chat-said-2"].1, without["chat-said-2"].1, "the answer under the line is where it was: the button hangs out of the line");

    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-compaction-retry")).unwrap();
    let said = said_so();
    assert!(matches!(said.as_slice(), [chat::Input::Say { text, files }] if text == "/compact" && files.is_empty()), "`/compact`, once: {said:?}");
}

/// `Try again` is for the failure that is the last thing said about the context: a message of the person's after it, a turn at work and an agent that has gone take
/// it away, and the line stays.
#[gpui_kit::test]
fn try_again_goes_when_a_message_is_said_or_a_turn_runs_and_the_line_stays(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turn_with(note(FAILED, true)));
    hear(cx, &terminal, &view, vec![has_compact()]);
    assert!(redrawn(cx, handle, &view).contains_key("chat-compaction-retry"));

    hear(cx, &terminal, &view, vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }]);
    let at_work = redrawn(cx, handle, &view);
    assert!(!at_work.contains_key("chat-compaction-retry"), "a turn at work: {:?}", at_work.keys().collect::<Vec<_>>());
    assert!(at_work.contains_key("chat-note-1"), "the line stays");

    hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    assert!(!redrawn(cx, handle, &view).contains_key("chat-compaction-retry"), "and a message of the person's after it has settled it, when the turn is over too");
}

/// The text of the note is what it was: the engine's words are in the conversation, in the dump that a script reads and in what is copied, and only the row is new.
#[gpui_kit::test]
fn the_conversation_still_holds_the_words_of_the_engine_and_a_note_that_is_not_a_compaction_is_a_note(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        note("compacted: 84k -> 22k", false),
        note("The earlier history was summarised by the agent.", false),
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let lines = terminal.read(cx).chat().expect("a Thread").describe();
        assert!(lines.iter().any(|line| line == "note: compacted: 84k -> 22k"), "{lines:?}");
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-compaction-rule-1"), "the compaction has its hairline");
        assert!(boxes.contains_key("chat-note-2") && !boxes.contains_key("chat-compaction-rule-2"), "and the other note is a note as it was: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}
