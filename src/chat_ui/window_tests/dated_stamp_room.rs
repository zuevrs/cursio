//! A stamp is made at the moment that the window reads as now, so that a message that comes after a night is of today (the test of the room that the corner of his
//! box kept for a stamp that says its day went with that room: the corner lies over the words now, `cards::Backing`). No agent runs: the Thread is told by hand.

use super::message_time::{pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::cards::strip_facts;

/// A window as tall as the Thread that is told in it, so that every message of it is drawn.
const HEIGHT: f32 = 3_000.0;

/// One turn: his words, a short answer and the end of it, which is what makes his message the one that began the last turn that is over.
fn turn(words: &str) -> Vec<Event> {
    vec![user(words), said("Done."), Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// What the corner of the message at `ix` says as its time (`StripFacts::stamp`), or none where it says none.
fn stamp_of(view: &Entity<ChatView>, terminal: &Entity<Terminal>, ix: usize, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix).cloned()).expect("the message is in the Thread");
        strip_facts(ix, &item, &view.downgrade(), cx).expect("the conversation is there").stamp
    })
}

#[gpui_kit::test]
fn a_message_that_comes_after_the_clock_was_moved_is_stamped_at_the_moment_the_window_reads_as_now(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, HEIGHT);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, turn("fix the build"));
    // Three days go by with the window open, and the user comes back.
    pass(cx, handle, &view, 3 * 86_400 * 1_000);
    tell(cx, handle, &terminal, &view, turn("and the tests"));
    pass(cx, handle, &view, 1_000);
    let (older, today) = (stamp_of(&view, &terminal, 0, cx).expect("his first message has a time"), stamp_of(&view, &terminal, 3, cx).expect("his second has one"));
    assert!(older.contains(", "), "the first was said three days ago and says its day: {older:?}");
    assert_eq!(today.len(), "00:00".len(), "the second was said just now, on the clock that the row reads: the clock alone, and not a day that the window never lived: {today:?}");
}

#[gpui_kit::test]
fn the_rows_that_are_replaced_whole_are_stamped_at_the_moment_the_window_reads_as_now(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, HEIGHT);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, turn("fix the build"));
    pass(cx, handle, &view, 3 * 86_400 * 1_000);
    // The rows are replaced (`ChatView::rebuild_after_swap`): what was said is stamped again, as of now.
    cx.update(|cx| view.update(cx, |view, cx| view.rebuild_after_swap(cx)));
    pass(cx, handle, &view, 1_000);
    let now = stamp_of(&view, &terminal, 0, cx).expect("his message has a time");
    assert_eq!(now.len(), "00:00".len(), "a swap that is made now stamps with the clock that the row reads, which three days of it were moved: {now:?}");
}
