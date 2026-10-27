//! A short note in a window that has no tab (b341). `say_here` speaks in the corner of the pane that has the keyboard, and the window with no
//! tab has no pane, so what it was asked to say (the settings were taken up, what is wrong with them, a command that needs a tab) was dropped
//! without a word. It says it on the window's own line at the foot now (`notice`), and `render_empty` draws that line, as `render` does.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn nothing_open(cx: &mut TestAppContext) -> (probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| quiet_workspace(window, cx))
}

fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_window_with_no_tab_says_what_it_was_asked_to_say_on_the_line_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = nothing_open(cx);
    assert!(cx.update(|cx| view.read(cx).is_empty_window()), "the window has no tab");
    draw(cx, handle);
    assert!(probe::drawn_of("window-notice").is_none(), "nothing is said yet");

    cx.update(|cx| view.update(cx, |ws, cx| ws.say_here("Settings taken up".to_string(), false, cx)));
    draw(cx, handle);
    let report = cx.update(|cx| view.read(cx).notice_report());
    assert!(report.contains("Settings taken up") && !report.contains("[trouble]"), "the line holds the words: {report:?}");
    let (x, y, w, h, ..) = probe::drawn_of("window-notice").unwrap_or_else(|| panic!("the line is drawn in the empty window:\n{}", probe::all()));
    assert!(w > 0.0 && h > 0.0 && x >= 0.0 && y > 0.0, "{x} {y} {w} {h}");

    // What is wrong is said the same way, marked as trouble.
    cx.update(|cx| view.update(cx, |ws, cx| ws.say_here("The settings file has a mistake".to_string(), true, cx)));
    draw(cx, handle);
    let report = cx.update(|cx| view.read(cx).notice_report());
    assert!(report.contains("The settings file has a mistake") && report.contains("[trouble]"), "{report:?}");
}

#[gpui_kit::test]
fn a_window_with_a_tab_still_speaks_in_the_corner_of_its_pane_and_has_no_line_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| view.update(cx, |ws, cx| ws.say_here("Settings taken up".to_string(), false, cx)));
    draw(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.panes[&1].note.as_ref().map(|note| note.text.as_str()), Some("Settings taken up"), "the note is the pane's, as it was");
        assert!(ws.notice_report().is_empty(), "and the line at the foot is not used for it: {:?}", ws.notice_report());
    });
}
