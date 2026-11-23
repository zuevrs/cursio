//! Escape puts away ONE layer of the window at a time, the one on top first (b1850, D6). The one search that is opened while a menu stands (the menu of a pane or of a tab) takes the menu away as it
//! opens, as a click beside the menu would: a menu left under the search got no keyboard back when the search went, so the second Escape was heard by the pane and never by the menu, and the menu waited
//! for a click. After the search is opened over a menu one layer stands, and one Escape puts it away. Real keys through GPUI's input path with the app's own keys, in a window of two tabs, the first with three panes.

use super::float_window_tests::{open, run};
use super::popover_dismiss_tests::settled;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn escape(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.simulate_keystrokes(handle, "escape");
    settled(cx, handle);
}

/// What stands over the window: the menu of a pane or of a tab, and the one search.
fn layers(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (bool, bool) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.pane_menu.is_some() || ws.sidebar.menu.is_some(), ws.palette.is_some())
    })
}

/// The point of the window that a menu is asked to open at.
fn there() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0))
}

/// The one search is opened over the menu that stands: the menu goes with it, and the first Escape leaves nothing over the window, with no second one owed.
fn the_search_takes_the_menu_away_and_one_escape_leaves_nothing(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, what: &str) {
    run(cx, handle, view, |ws, window, cx| ws.open_one("", window, cx));
    assert_eq!(layers(cx, view), (false, true), "{what}: the one search is open and the menu does not stand under it");
    escape(cx, handle);
    assert_eq!(layers(cx, view), (false, false), "{what}: the first Escape puts the search away and nothing is left over without a keyboard");
}

#[gpui_kit::test]
fn the_search_opened_over_the_menu_of_a_pane_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, window, cx| ws.open_head_menu(1, there(), window, cx));
    assert_eq!(layers(cx, &view), (true, false), "the menu of the pane is open");
    the_search_takes_the_menu_away_and_one_escape_leaves_nothing(cx, handle, &view, "menu of a pane");
}

#[gpui_kit::test]
fn the_search_opened_over_the_menu_of_a_tab_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, _, _| ws.config.tabs = crate::config::TabsLayout::Vertical);
    let id = cx.update(|cx| view.read(cx).tabs[1].id);
    run(cx, handle, &view, |ws, window, cx| ws.open_tab_menu(id, there(), window, cx));
    assert_eq!(layers(cx, &view), (true, false), "the menu of the tab is open");
    the_search_takes_the_menu_away_and_one_escape_leaves_nothing(cx, handle, &view, "menu of a tab");
}
