//! The Thread's list keeps what is in view where it is when a row ABOVE the view changes height (b463: `list_slots.rs` gives the list no anchor of its own,
//! and `chat_ui.rs` only imports `Anchor`). A call's row that opens by more than two hundred points over the top of the list must not move the row that
//! stands first in view, in any frame of the opening or of the shutting, and must not take a reader who scrolled up to the end. The kit's list is
//! anchored by an item and a distance into it (`ListOffset`), so what changes above the item that is at the top of the view cannot move it; this says so
//! for a call's row, which the pin of a user's box above the view in `composer_and_bar.rs` does not.

use super::follow_and_line::{began, pass};
use super::follow_idle::{frames, moment};
use super::*;
use crate::chat::{Detail, Event, How};

/// His words, a call that printed fourteen lines, its answer, and then sixteen turns of a line each, so that there is a long way down from the call.
fn thread_with_a_call_at_the_top() -> Vec<Event> {
    let output = (1..=14).map(|n| format!("test line {n} ... ok")).collect::<Vec<_>>().join("\n");
    let mut said = vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        began("t1", "cargo test", "execute"),
        Event::ToolEnded { id: "t1".into(), title: "cargo test".into(), ok: true, details: vec![Detail::Output(output)], stopped: false },
        Event::Said { text: "The tests pass.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The reader is at the item `at` (it stands at the top of the list); the call, which is item 1, is opened and then shut again, and in every frame of
/// both the box `watch` stays where it was.
fn the_call_opens_and_shuts_above(cx: &mut TestAppContext, at: usize, watch: &str) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread_with_a_call_at_the_top());
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, 560.0);
    cx.update_window(handle, |_, window, cx| {
        let row = view.read(cx).list_row_of(at).expect("a row for the item");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let _ = window;
    })
    .unwrap();
    let settled = frames(cx, handle, &view, 560.0);
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the reader is not at the end");
    let list = settled["chat-transcript"];
    if let Some(call) = settled.get("chat-tool-1") {
        assert!(call.1 + call.3 <= list.1 + 0.5, "the call is above the top of the list: {call:?} over {list:?}");
    }
    let place = settled.get(watch).copied().unwrap_or_else(|| panic!("{watch} is in view: {:?}", settled.keys().collect::<Vec<_>>()));
    eprintln!("fix149 b463 item {at}: {watch} at {place:?}, the list {list:?}");
    for opening in [true, false] {
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        assert_eq!(cx.update(|cx| view.read(cx).is_open("tool-1", false)), opening, "the call is {} now", if opening { "open" } else { "shut" });
        for step in 0..8 {
            moment(cx, 60);
            let boxes = cx.update_window(handle, |_, window, cx| {
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
                boxes_drawn()
            })
            .unwrap();
            let now = boxes.get(watch).copied().unwrap_or_else(|| panic!("{watch} is in view in frame {step}: {:?}", boxes.keys().collect::<Vec<_>>()));
            assert!(
                (now.1 - place.1).abs() <= 1.0,
                "{} the call above the view, in frame {step}: {watch} was at {place:?} and is at {now:?}",
                if opening { "opening" } else { "shutting" }
            );
            assert!(cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the list did not go to the end");
        }
        pass(400);
        let after = frames(cx, handle, &view, 560.0);
        let now = after.get(watch).copied().expect("the box is still in view");
        assert!((now.1 - place.1).abs() <= 1.0, "settled: {watch} was at {place:?} and is at {now:?}");
    }
}

#[gpui_kit::test]
fn a_call_that_opens_over_the_top_of_the_list_moves_nothing_that_is_in_view_when_the_answer_after_it_is_first(cx: &mut TestAppContext) {
    the_call_opens_and_shuts_above(cx, 2, "chat-said-2");
}

#[gpui_kit::test]
fn a_call_that_opens_far_above_the_view_moves_nothing_that_is_in_view(cx: &mut TestAppContext) {
    // The user's words of the ninth turn are item 4 + 3 * 8 = 28.
    the_call_opens_and_shuts_above(cx, 28, "msg-box-28");
}
