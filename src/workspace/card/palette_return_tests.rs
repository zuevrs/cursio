//! The search (the palette) that is put away with no pick (Escape, the key that opened it) gives the keyboard back to the place that it took it from, when that place is no pane: the filter of the
//! Sessions. Opened from a pane, it is the pane that has the keyboard again. Each test puts the keyboard in a place, opens the search with its key, puts it away as a person does and reads where the
//! keyboard is.

use super::keyboard_kit::{in_the_filter, palette_has_the_keyboard};
use super::scene_tests::{keyboard, press, scene, Scene};
use super::*;
use gpui_kit::TestAppContext;

/// Whether the search is open.
fn is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette.is_some())
}

/// The window of `scene`, with the keyboard in the filter of the Sessions and the search opened from it by its key.
fn opened_from_the_filter(cx: &mut TestAppContext) -> Scene {
    let scene = scene(cx);
    let (_, handle, workspace, _) = &scene;
    press(cx, *handle, "cmd-alt-s");
    assert!(in_the_filter(cx, *handle, workspace), "the key does not put the keyboard in the filter of the sessions: {:?}", keyboard(cx, *handle, workspace));
    press(cx, *handle, "cmd-shift-p");
    assert!(palette_has_the_keyboard(cx, *handle, workspace), "the key does not open the search with the keyboard in its field: {:?}", keyboard(cx, *handle, workspace));
    scene
}

#[gpui_kit::test]
fn a_search_put_away_with_escape_gives_the_keyboard_back_to_the_filter_of_the_sessions(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = opened_from_the_filter(cx);
    press(cx, handle, "escape");
    assert!(!is_open(cx, &workspace), "Escape did not put the search away");
    assert!(in_the_filter(cx, handle, &workspace), "the keyboard did not go back to the filter of the sessions: {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn a_search_that_its_own_command_puts_away_gives_the_keyboard_back_to_the_filter_of_the_sessions(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = opened_from_the_filter(cx);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_palette(window, cx))).expect("the window is open");
    assert!(!is_open(cx, &workspace), "the command that opens the search did not put it away");
    assert!(in_the_filter(cx, handle, &workspace), "the keyboard did not go back to the filter of the sessions: {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn a_search_put_away_with_escape_gives_the_keyboard_to_the_pane_that_it_was_opened_from(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    press(cx, handle, "cmd-shift-p");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the key does not open the search with the keyboard in its field: {:?}", keyboard(cx, handle, &workspace));
    press(cx, handle, "escape");
    assert!(!is_open(cx, &workspace), "Escape did not put the search away");
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard did not go back to the pane that the search was opened from: {at:?}");
}
