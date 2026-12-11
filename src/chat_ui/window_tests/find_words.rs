//! The words that the find looks for are lit in the answer itself: every place that says them has a light and the place that is looked at a stronger one, the count of the bar is of places, and the
//! row of an answer that is lit word by word has no wash and no ring (a row that cannot be lit by its words keeps them). The lights are in the text state of the library and not on a box that a script
//! can see, so what is read is what each lit view was told to light (`find_lights::seen`). No agent runs: the Thread is told by hand.

use super::*;
use crate::chat_ui::find_lights;

/// A question that says the word once and the answer to it that says it twice.
fn a_thread() -> Vec<Event> {
    vec![
        Event::User { text: "Where is the needle?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The needle is in a.rs, and another needle is in b.rs.".into(), fresh: false },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What each lit view was told: how many places it lights, and which of them is the one that is looked at.
fn lit_views() -> Vec<(usize, Option<usize>)> {
    find_lights::seen().into_values().collect()
}

#[gpui_kit::test]
fn the_answer_has_every_place_lit_and_the_one_looked_at_is_the_one_that_the_walk_stands_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread());
    cx.update_window(handle, |_, window, cx| {
        find_lights::forget_seen();
        drawn_boxes(window, cx);
        view.update(cx, |view, cx| view.open_find(window, cx));
        view.update(cx, |view, cx| {
            view.find_type("needle", window, cx);
            view.find_changed(cx);
        });
        let boxes = drawn_boxes(window, cx);
        let (item, label) = (view.read(cx).find.item(), view.read(cx).find.label());
        assert_eq!((item, label.as_str()), (Some(0), "1 of 3"), "the question says it once and the answer twice, and the walk begins at the question");
        // The question is lit as a row, with the ring; the answer by its words, and the ring is not on it.
        assert!(boxes.contains_key("chat-find-hit-0") && !boxes.contains_key("chat-find-hit-1"), "{:?}", names_with(&boxes, "chat-find-hit"));
        assert_eq!(lit_views(), [(2, None)], "both places of the answer are lit and none of them is the one looked at");
        // Enter goes to the first place of the answer, and to the second.
        window.press("enter", cx);
        let boxes = drawn_boxes(window, cx);
        assert_eq!(view.read(cx).find.label(), "2 of 3");
        assert_eq!(lit_views(), [(2, Some(0))], "the first place of the answer is the one looked at");
        assert!(names_with(&boxes, "chat-find-hit").is_empty(), "no row has a ring: the question is only washed and the answer is lit by its words: {:?}", names_with(&boxes, "chat-find-hit"));
        window.press("enter", cx);
        drawn_boxes(window, cx);
        assert_eq!(view.read(cx).find.label(), "3 of 3");
        assert_eq!(lit_views(), [(2, Some(1))], "and then the second");
        // From the last place the walk goes round to the question, and the answer has none that is looked at.
        window.press("enter", cx);
        let boxes = drawn_boxes(window, cx);
        assert_eq!(view.read(cx).find.label(), "1 of 3");
        assert_eq!(lit_views(), [(2, None)]);
        assert!(boxes.contains_key("chat-find-hit-0"), "the question has its ring again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn shutting_the_bar_leaves_no_word_of_the_answer_lit(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread());
    cx.update_window(handle, |_, window, cx| {
        drawn_boxes(window, cx);
        view.update(cx, |view, cx| view.open_find(window, cx));
        view.update(cx, |view, cx| {
            view.find_type("needle", window, cx);
            view.find_changed(cx);
        });
        drawn_boxes(window, cx);
        assert!(!lit_views().is_empty(), "the answer is lit while the bar is open");
        window.press("escape", cx);
        find_lights::forget_seen();
        drawn_boxes(window, cx);
        assert!(!view.read(cx).find.is_open());
        assert!(lit_views().is_empty(), "with the bar shut the answer is drawn with no light: {:?}", lit_views());
    })
    .unwrap();
}
