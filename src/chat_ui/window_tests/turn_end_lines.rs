//! The line that ends a turn that did not go well (b2035): it carries the time that the turn ran, in its quiet tone after
//! the sentence (`after 3m 12s`). The words of the time are in `tests/end_words.rs`.

use super::*;
use crate::chat::{Event, How};

pub(super) fn failed_after(secs: u64) -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        Event::Note { text: "529 overloaded_error: Overloaded".into(), bad: true },
        Event::Done { how: How::Failed, words: "Failed".into(), secs },
    ]
}

fn the_times_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with("chat-error-after-")).cloned().collect()
}

#[gpui_kit::test]
fn the_line_of_a_failed_turn_says_after_how_long_it_ran_and_the_time_is_the_turns_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed_after(192));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        // Mended to the new fact (his A942, b3988): the way out of the newest failure is the card over the field, which says the failure and how long the turn ran, and the line does not say it again while
        // the card stands.
        assert!(boxes.contains_key("chat-retry") && boxes.contains_key("chat-error-card"), "the card over the field offers Try again");
        assert!(the_times_of(&boxes).is_empty(), "and the line does not say the time that the card says: {:?}", the_times_of(&boxes));
        // The card put away, the line has the time of the turn.
        click_on(window, cx, "chat-error-card-dismiss");
        let boxes = frames_of(window, cx);
        let times = the_times_of(&boxes);
        assert_eq!(times.len(), 1, "one line ends the turn, and it has the time of the turn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        let after = boxes[&times[0]];
        assert!(after.2 > 20.0 && after.3 <= 24.0, "it is a few quiet words on the line, not a row of its own: {after:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_failed_turn_with_no_time_of_its_own_says_what_it_said_before(cx: &mut TestAppContext) {
    // A turn that was told again from a history has no time (0); the window reads what it is told, except in a golden picture, which reads one second.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed_after(0));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        // Mended to the new fact (b3988): the card over the field says the time while it stands, so the card is put away and the line is read.
        frames_of(window, cx);
        click_on(window, cx, "chat-error-card-dismiss");
        let boxes = frames_of(window, cx);
        let read = crate::chat_ui::list_slots::footer_secs(0);
        assert_eq!(!the_times_of(&boxes).is_empty(), read > 0, "the time is told where the window reads one ({read} s): {:?}", the_times_of(&boxes));
    })
    .unwrap();
}
