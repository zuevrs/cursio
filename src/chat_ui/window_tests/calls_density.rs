//! The two ways of setting the work of a turn that Cursor has beside `Grouped` and `Every call` (b3269), as a window draws them: with `Diff focus` an edit is open to its diff at rest and a command is a line,
//! with `Detailed` a command is open to what it printed too, and `Grouped` and `Every call` have neither open once the turn is over, as they had not. No agent runs: the Thread is told by hand.

use super::follow_and_line::began;
use super::well_rule::{drawn_at, lines};
use super::*;
use crate::chat::{Detail, How};

fn said() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the app and run the tests".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit src/app.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "e1".into(),
            title: "Edit src/app.rs".into(),
            ok: true,
            details: vec![Detail::File("src/app.rs".into()), Detail::At(41), Detail::Same("a41".into()), Detail::Removed("old42".into()), Detail::Added("new42".into())],
            stopped: false,
        },
        began("t1", "cargo test", "execute"),
        Event::ToolEnded { id: "t1".into(), title: "cargo test".into(), ok: true, details: lines(3), stopped: false },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// Whether the diff of the edit and the output of the command are drawn, in a Thread of the finished turn set the way `calls` says.
fn open_in(cx: &mut TestAppContext, calls: Calls) -> (bool, bool) {
    let (_guard, handle, _terminal, view) = with_test_calls(calls, || chat_window(cx, true, said()));
    super::effort_card_frames::bring_to_front(cx, handle);
    let boxes = drawn_at(cx, handle, &view, 860.0);
    let has = |start: &str| boxes.keys().any(|name| name.starts_with(start));
    (has("chat-hunk-"), has("chat-tool-out-"))
}

#[gpui_kit::test]
fn diff_focus_has_the_diff_of_an_edit_open_at_rest_and_a_command_that_is_a_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    assert_eq!(open_in(cx, Calls::DiffFocus), (true, false), "the diff is drawn, what the command printed is not");
}

#[gpui_kit::test]
fn detailed_has_the_diff_and_what_the_command_printed_open_at_rest(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    assert_eq!(open_in(cx, Calls::Detailed), (true, true), "both are drawn");
}

#[gpui_kit::test]
fn every_call_and_grouped_have_neither_open_once_the_turn_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    assert_eq!(open_in(cx, Calls::Every), (false, false), "every call folds the rows of a turn that is over");
    assert_eq!(open_in(cx, Calls::Grouped), (false, false), "grouped has them in one shut line");
}
