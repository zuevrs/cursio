//! The list of the tabs, while it has the keyboard, hears the rest of the one keyboard rule of the lists (b1850, D5): PageDown and PageUp go ten rows and stop at the ends (`controls::walk_page`), and a
//! typed letter picks the next tab whose name begins with it, coming round (`files_view::jump_to_letter`, the rule of the Files tree and the Changes list). A pick opens nothing; Return does.
//! Real keys through GPUI's input path with the app's own keys, as `focus_areas_tests.rs` makes them.

use super::focus_areas_tests::{front_tab, keyboard, picked, press, scene, to_the_list};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The tabs are given these names, the first in front.
fn named(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, names: &[&str]) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (tab, name) in ws.tabs.iter_mut().zip(names) {
                tab.name = Some(name.to_string());
            }
            cx.notify();
        })
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn page_down_and_page_up_move_the_pick_ten_rows_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 25, true, false, false);
    to_the_list(cx, handle, &view);
    press(cx, handle, "pagedown");
    assert_eq!(picked(cx, &view), Some(10), "a page is ten rows");
    press(cx, handle, "pagedown");
    assert_eq!(picked(cx, &view), Some(20));
    press(cx, handle, "pagedown");
    assert_eq!(picked(cx, &view), Some(24), "the last page ends at the last row");
    press(cx, handle, "pagedown");
    assert_eq!(picked(cx, &view), Some(24), "and a page past it stays there: the arrows come round, a page does not");
    press(cx, handle, "pageup");
    assert_eq!(picked(cx, &view), Some(14));
    press(cx, handle, "pageup");
    press(cx, handle, "pageup");
    assert_eq!(picked(cx, &view), Some(0), "back to the first row");
    press(cx, handle, "pageup");
    assert_eq!(picked(cx, &view), Some(0), "and a page before it stays on it");
    assert_eq!(front_tab(cx, &view), 0, "a pick opens nothing");
    assert_eq!(keyboard(cx, handle, &view), "rail", "the keyboard is still on the list");
}

#[gpui_kit::test]
fn a_letter_picks_the_next_tab_whose_name_begins_with_it_and_comes_round(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 5, true, false, false);
    named(cx, handle, &view, &["alpha", "beta", "bravo", "charlie", "Delta"]);
    to_the_list(cx, handle, &view);
    press(cx, handle, "b");
    assert_eq!(picked(cx, &view), Some(1), "`b` picks the first tab after the one in front that begins with it");
    press(cx, handle, "b");
    assert_eq!(picked(cx, &view), Some(2), "and the next `b` the next");
    press(cx, handle, "b");
    assert_eq!(picked(cx, &view), Some(1), "round the end, to the first that begins with it");
    press(cx, handle, "shift-d");
    assert_eq!(picked(cx, &view), Some(4), "a capital is the same letter: it picks `Delta`");
    press(cx, handle, "z");
    assert_eq!(picked(cx, &view), Some(4), "a letter that no tab begins with leaves the pick where it is");
    assert_eq!(front_tab(cx, &view), 0, "a pick opens nothing");
    press(cx, handle, "enter");
    assert_eq!(front_tab(cx, &view), 4, "Return opens the tab that is picked");
}
