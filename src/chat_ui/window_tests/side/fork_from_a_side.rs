//! `Fork from here` under the answers of a side (b2676): a press on it is `ChatEvent::ForkFrom` of the view that draws the rows, and the window listens to the view of a pane's Thread
//! only (`forms.rs`), never to the view of a side's rows (`SideCard::view`), so a button under a side's answer would have done nothing. The side's answers have Copy and `Add to the
//! Thread`, and the Thread's own answers keep their fork. No agent runs: the Thread and the side are told by hand.

use super::asking_states::{QUESTION, ask, names, works};
use super::*;

const ANSWER: &str = "src/main.rs starts it.";
const SECOND: &str = "And where does it read its settings?";
const SECOND_ANSWER: &str = "src/config.rs reads them.";

/// The names of what is drawn that begin with `start`.
fn named(boxes: &Boxes, start: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(start)).cloned().collect()
}

/// A side that can fork, asked twice and finished both times: its second answer is the row at `4` (the Thread's own rows end at `2`, so a name with a `4` is the side's alone).
fn answered_twice(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    let mut told = hello("s2");
    told.push(Event::Forkable { can: true });
    side_hears(cx, &standing, told);
    drawn(cx, handle, &view, 860.0, 700.0);
    for (question, answer) in [(QUESTION, ANSWER), (SECOND, SECOND_ANSWER)] {
        ask(cx, handle, &view, question);
        side_hears(cx, &standing, works(question));
        side_hears(cx, &standing, vec![Event::Said { text: answer.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
        drawn(cx, handle, &view, 860.0, 700.0);
    }
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_answers_of_a_side_have_copy_and_add_to_the_thread_and_no_fork_that_nothing_would_hear(cx: &mut TestAppContext) {
    let (_guard, handle, view) = answered_twice(cx);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    // The side's strip is there: the Thread's own rows end at 2, so the answer at 4 is the side's.
    assert!(boxes.contains_key("chat-copy-4"), "Copy under the side's second answer: {:?}", names(&boxes));
    assert!(boxes.contains_key("msg-add-to-thread-4"), "Add to the Thread under it: {:?}", names(&boxes));
    // Nothing hears a fork from the side's rows, so none is drawn under them.
    assert!(!boxes.contains_key("msg-fork-4"), "no Fork from here under the side's answer, whose press nothing hears: {:?}", named(&boxes, "msg-fork-"));
    // The Thread's own answer is forked from as it was: its one is the row at 1, in the strip of the Thread's own view.
    assert!(boxes.contains_key("msg-fork-1"), "the Thread's own answer keeps its fork: {:?}", named(&boxes, "msg-fork-"));
}
