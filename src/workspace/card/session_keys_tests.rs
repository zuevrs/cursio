//! The keyboard in the Sessions list, through the real input path (the third audit's S3-2, S3-4 and S3-5): the walk goes on from the last
//! session to the rows under it that are a press (`More sessions`, the agents that are loaded, the fold of the archived ones) and Enter
//! presses them; a search that only an archived session answers says so and its line lists it; and the ring is for a key and not for a click.

use super::session_archive_tests::{described, key, panel, past};
use super::*;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A key pressed where the keyboard is, and the frames after it.
pub(super) fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The keyboard given to the rows of the group: the key that opens the Sessions puts it in the filter (`focus_sessions_panel`), and a Down from there goes on to the rows
/// (`focus_session_rows`).
pub(super) fn focus_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.focus_sessions_panel(window, cx);
            ws.focus_session_rows(window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Where the row that has the ring is (left, top, width, height), when one has.
pub(super) fn ringed(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<[f32; 4]> {
    spots(cx, handle, "session-").get("session-ringed").copied()
}

#[gpui_kit::test]
fn a_search_that_only_an_archived_session_answers_says_so_and_the_line_lists_it(cx: &mut TestAppContext) {
    let list = vec![past("only-1", "Rename the parser", 30), past("only-2", "Tune the build", 40)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[0]), session_marks::Edit::Archive(true), cx)));
    // The field of the filter is made with the first frame of the panel.
    spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset("rename", window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    let boxes = spots(cx, handle, "session-");
    assert!(boxes.contains_key("session-only-archived"), "the one match is archived, and the list says that and not that nothing goes with it: {boxes:?}");
    assert!(!boxes.contains_key("session-earlier-0"), "no session is listed yet");
    let said = described(cx, &view);
    assert!(said.contains("sessions search: Only in Archived (1)"), "{said}");

    click(cx, handle, "session-", "session-only-archived");
    let boxes = spots(cx, handle, "session-");
    assert!(boxes.contains_key("session-earlier-0"), "a press of the line lists the archived session: {boxes:?}");
    assert!(!boxes.contains_key("session-only-archived"), "and the line is not needed any more");
    let said = described(cx, &view);
    assert!(said.contains("sessions listed: 1 (0 pinned, 1 more archived)"), "{said}");
    assert!(!said.contains("sessions search:"), "{said}");
}
