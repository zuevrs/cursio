//! Escape while the panel of files and changes fills the window (`files_fill::escape_from_the_panel`). The panel's own keys take an Escape one thing at a time (what is picked, the words of a field,
//! a menu), and the Escape that is left over puts the panel back and gives the keyboard to the pane under it. Real keys through GPUI's input path with the app's own keys, in a window of one pane
//! that stands in a folder; the pane is a stand-in. What makes an Escape the panel's own to act on is tested as a function in `files_fill.rs`.

use super::*;
use crate::testkit::steps::settle;
use crate::workspace::list_letters_tests::{press, stand, stop};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;

fn fills(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.files.fills)
}

/// Whether the pane, which is under the panel while it fills the window, has the keyboard.
fn pane_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).panes[&1].focus_handle(cx).is_focused(window)).expect("the window is open")
}

/// The panel is opened with the key that puts the keyboard on one of its lists (`open_with`), and filled with the key that fills the window.
fn fill_the_window(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, open_with: &str) {
    press(cx, handle, open_with);
    press(cx, handle, "cmd-shift-m");
    assert!(fills(cx, view), "the key makes the panel fill the window");
}

/// Text as a layout of another alphabet types it, or an input method: the field that has the keyboard takes it.
fn type_text(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.input(text, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
}

#[gpui_kit::test]
fn escape_on_the_tree_lets_go_of_what_is_picked_first_and_puts_the_panel_back_the_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "fill-escape-tree", &["a.txt", "b.txt"], false);
    fill_the_window(cx, handle, &view, "cmd-alt-f");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"), "the keyboard went with the panel, onto its tree");
    press(cx, handle, &crate::testkit::chords::secondary("a"));
    assert_eq!(view.read_with(cx, |ws, _| ws.files_chosen().len()), 2, "both files are picked");
    press(cx, handle, "escape");
    assert!(view.read_with(cx, |ws, _| ws.files_chosen().is_empty()), "the first Escape lets go of them");
    assert!(fills(cx, &view), "and the panel still fills the window");
    press(cx, handle, "escape");
    assert!(!fills(cx, &view), "the second puts the panel back");
    assert!(view.read_with(cx, |ws, _| ws.files.open), "beside the panes, where it was");
    assert!(pane_has_the_keyboard(cx, handle, &view), "and the pane has the keyboard again");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn escape_on_the_list_of_changes_puts_the_panel_back_that_fills_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "fill-escape-changes", &[], true);
    fill_the_window(cx, handle, &view, "cmd-alt-c");
    assert_eq!(stop(cx, handle).as_deref(), Some("changes-list"), "the keyboard went with the panel, onto its list");
    press(cx, handle, "escape");
    assert!(!fills(cx, &view), "Escape puts the panel back");
    assert!(pane_has_the_keyboard(cx, handle, &view), "and the pane has the keyboard again");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn escape_on_the_button_of_the_head_puts_the_panel_back_as_it_does_on_the_tree(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "fill-escape-head", &["a.txt"], false);
    fill_the_window(cx, handle, &view, "cmd-alt-f");
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).card_stop_handle("files-fill", cx);
        window.focus(&focus, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-fill"), "the keyboard is on the button of the head that puts the panel back");
    press(cx, handle, "escape");
    assert!(!fills(cx, &view), "Escape puts the panel back");
    assert!(pane_has_the_keyboard(cx, handle, &view), "and the pane has the keyboard again");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn escape_takes_the_words_out_of_the_field_first_and_puts_the_panel_back_the_next_time(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "fill-escape-field", &["apple.txt", "banana.txt", "cherry.txt"], false);
    fill_the_window(cx, handle, &view, "cmd-alt-f");
    press(cx, handle, "cmd-shift-b");
    assert_ne!(stop(cx, handle).as_deref(), Some("files-tree"), "the key to find a file takes the keyboard from the tree");
    type_text(cx, handle, "c");
    assert_eq!(cx.update(|cx| view.read(cx).files_query(cx)), "c", "the letter went into the field");
    press(cx, handle, "escape");
    assert_eq!(cx.update(|cx| view.read(cx).files_query(cx)), "", "the first Escape takes the words out");
    assert!(fills(cx, &view), "and the panel still fills the window");
    press(cx, handle, "escape");
    assert!(!fills(cx, &view), "the next puts the panel back");
    assert!(pane_has_the_keyboard(cx, handle, &view), "and the pane has the keyboard again");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_menu_of_the_panel_takes_the_escape_and_the_panel_still_fills_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "fill-escape-menu", &["a.txt"], false);
    fill_the_window(cx, handle, &view, "cmd-alt-f");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_panel_menu(crate::layout::Rect::new(200.0, 8.0, 800.0, 600.0), window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.sidebar.menu.is_some()), "the `...` of the panel is open");
    press(cx, handle, "escape");
    assert!(view.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "the Escape puts the menu away");
    assert!(fills(cx, &view), "and the panel still fills the window: the menu had the key");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn an_escape_that_the_pane_has_is_the_panes_and_the_panel_still_fills_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "fill-escape-pane", &["a.txt"], false);
    fill_the_window(cx, handle, &view, "cmd-alt-f");
    // The keyboard is put in the pane that is under the panel, as nothing in the window does by itself.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).panes[&1].focus_handle(cx);
        window.focus(&focus, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(pane_has_the_keyboard(cx, handle, &view), "the keyboard is in the pane");
    press(cx, handle, "escape");
    assert!(fills(cx, &view), "the Escape went to the pane, and the panel does not hear it");
    let _ = fs::remove_dir_all(&dir);
}
