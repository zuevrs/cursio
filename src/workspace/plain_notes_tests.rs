//! A note that only tells (a pane that is alone has all of its tab already, a pane that is no Thread has no pictures, a Thread has no screen to read links from) is said in the pane's corner with
//! no mark: a tick would say that something was done, and a triangle that something failed, and nothing of either is true. The panes are stand-ins (`switch_back_tests`): nothing is started.

use super::*;
use super::switch_back_tests::{scene, with};
use crate::agents::Form;
use gpui_kit::TestAppContext;

/// What the corner of pane `id` says, after it was checked to be no fault and no success: no triangle and no tick.
fn told_plain(ws: &Workspace, id: PaneId) -> String {
    let note = ws.panes[&id].note.as_ref().expect("the window says it in the corner of the pane");
    assert!(!note.bad, "{}: it is no fault, so no triangle", note.text);
    assert!(note.plain, "{}: and no success either, so no tick", note.text);
    assert_eq!(note.lasts, SETTLED, "{}: and it is gone in the short time of a note", note.text);
    note.text.clone()
}

#[gpui_kit::test]
fn a_zoom_of_a_pane_that_is_alone_in_its_tab_says_so_with_no_mark(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 81, Form::Terminal, "plain-zoom", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.toggle_zoom(81, window, cx);
        assert_eq!(told_plain(ws, 81), "This tab has one pane: it has all of it already");
    });
}

#[gpui_kit::test]
fn the_pictures_of_a_pane_that_is_no_thread_are_none_and_the_window_says_so_with_no_mark(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 82, Form::Terminal, "plain-pictures", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.open_gallery(window, cx);
        assert_eq!(told_plain(ws, 82), "This pane is not a Thread, so it has no pictures to show");
    });
}

#[gpui_kit::test]
fn the_links_of_the_screen_of_a_thread_are_none_and_the_window_says_so_with_no_mark(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 83, Form::Chat, "plain-links", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.open_screen_links(window, cx);
        assert_eq!(told_plain(ws, 83), "Links are read from the screen of a Terminal");
    });
}
