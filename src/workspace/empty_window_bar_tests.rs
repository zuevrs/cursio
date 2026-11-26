//! What the window with no tab says and keeps (`build156_when_things_go_away`, D1 to D3, the owner's A574 «и когда табов нет - есть страница с предложением создать»,
//! after Tern's `Every tab closed.` and its bar that stays): the sentence, one quiet button that brings the closed tab back, and the bar with the buttons that have
//! a door in a window with no tab (Sessions, the plus, the search). A button whose door is not drawn here (the Board, a new task, the files, the one menu) is not in
//! it, so none of them is a click that does nothing. The windows are GPUI's test platform.

use super::door_tests::{quiet_workspace, tab_of};
use super::empty_window_bar::{EVERY_TAB_CLOSED, REOPEN};
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of the width `width` with one tab of one pane (id 1), drawn once, the tabs laid out as `layout` says, and `tweak` for what else a test says first.
fn open(cx: &mut TestAppContext, layout: TabsLayout, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        tweak(&mut ws);
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The last tab is closed the way the window closes it, and the window is told that it is empty, as the shell tells it.
fn close_the_last_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            // The pane of a test has a folder that is not on this disk, and a tab of a folder that is gone is not made again (`reopen_closed_tab`): the tab that
            // comes back here is made in no folder.
            for closed in &mut ws.closed {
                closed.cwd = None;
            }
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "").into_keys().collect()
}

/// A right press on the control of this name, as the mouse makes it.
fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// The buttons of the bar that have no door in a window with no tab: the Board and a new task open sheets that are made from a tab's folder, the files are the panel of a
/// pane's folder, the one menu's lines are the browser, the automations and the like, which this window does not draw, and the strip and the list are of tabs.
const NO_DOOR: [&str; 9] = ["bar-new-task", "bar-board", "files", "bar-more", "tab-strip", "tabs-layout", "side-show", "projects-chip", "strip-scope-chip"];

#[test]
fn the_words_of_the_window_with_no_tab_are_the_sentence_and_the_button_of_tern() {
    assert_eq!(EVERY_TAB_CLOSED, "Every tab closed.");
    assert_eq!(REOPEN, "Reopen closed tab");
}

#[gpui_kit::test]
fn the_window_with_no_tab_has_a_quiet_button_that_brings_the_closed_tab_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |_| {});
    assert!(drawn(cx, handle, "empty-").is_empty(), "a window with a tab has none of it");
    close_the_last_tab(cx, handle, &view);
    assert_eq!(cx.update(|cx| view.read(cx).closed.len()), 1, "the tab that was closed is kept, as it is for the key that gives it back");
    let seen = drawn(cx, handle, "empty-");
    assert!(seen.contains(&"empty-reopen".to_string()), "the button is there beside the two that make a tab: {seen:?}");
    assert!(seen.contains(&"empty-new-tab".to_string()), "and the first button of the window is where it was: {seen:?}");
    click(cx, handle, "empty-", "empty-reopen");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "the tab is back");
    assert!(cx.update(|cx| view.read(cx).closed.is_empty()), "and it is no longer one that was closed");
    assert!(drawn(cx, handle, "empty-").is_empty(), "with a tab in front the empty window is gone");
}

#[gpui_kit::test]
fn with_no_tab_that_was_closed_there_is_no_button_to_bring_one_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |_| {});
    close_the_last_tab(cx, handle, &view);
    cx.update(|cx| view.update(cx, |ws, cx| {
        ws.closed.clear();
        cx.notify();
    }));
    settle(cx, handle);
    let seen = drawn(cx, handle, "empty-");
    assert!(seen.contains(&"empty-window".to_string()) && !seen.contains(&"empty-reopen".to_string()), "a button that has nothing to give back is not drawn: {seen:?}");
}

#[gpui_kit::test]
fn the_bar_stays_with_the_buttons_that_have_a_door_and_the_ones_that_have_none_are_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |_| {});
    close_the_last_tab(cx, handle, &view);
    let seen = spots(cx, handle, "");
    for name in ["sessions", "new-tab", "palette"] {
        let at = seen.get(name).unwrap_or_else(|| panic!("{name} is the bar's and the bar stays: {:?}", names(cx, handle)));
        assert!(at[1] + at[3] <= BAR_HEIGHT + 0.5, "{name} stands in the bar's row: {at:?}");
    }
    for name in NO_DOOR {
        assert!(!seen.contains_key(name), "{name} opens what this window does not draw: {:?}", seen.keys().collect::<Vec<_>>());
    }
    // The window's own buttons have their room first, and the plus is where a person who has tabs finds it: the last button of the right capsule, after the search.
    // MENDED to the new fact (b3931, his A1099c, rule 8): the plus stood after Sessions, with the free part of the bar between it and the search; it is the last button of the right capsule now, as
    // his picture of Rex Beta's bar has it (the eye, the command, the plus), so the search stands before it and the free part of the bar is between Sessions and the search.
    let (sessions, plus, search) = (seen["sessions"], seen["new-tab"], seen["palette"]);
    assert!(sessions[0] >= left_room(false, 1.0), "clear of the traffic lights where the window has them, a margin from the edge where it has none: {sessions:?}");
    assert!(sessions[0] + sessions[2] <= search[0], "Sessions, then the search: {sessions:?} {search:?}");
    assert!(search[0] + search[2] < plus[0], "and the plus is at the far side, after the search, with the free part of the bar to take the window by before them: {search:?} {plus:?}");
    let width = f32::from(cx.update_window(handle, |_, window, _| window.viewport_size().width).expect("the window is open"));
    assert!(plus[0] + plus[2] <= width - INSET + 0.5, "inside the window's right margin: {plus:?}");
}

#[gpui_kit::test]
fn the_search_the_plus_and_sessions_of_the_bar_open_what_they_open_with_a_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |_| {});
    close_the_last_tab(cx, handle, &view);
    click(cx, handle, "", "palette");
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "the search opens the palette in a window with no tab");
    cx.simulate_keystrokes(handle, "escape");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).palette.is_none()));
    click(cx, handle, "", "sessions");
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "Sessions lists them in the search: the panel of them is not drawn here, and a button that toggles it would show nothing");
    cx.simulate_keystrokes(handle, "escape");
    settle(cx, handle);
    click(cx, handle, "", "new-tab");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "the plus opens a tab, and the usual window is back");
    let after = names(cx, handle);
    assert!(after.iter().any(|name| name == "tab-0") && !after.iter().any(|name| name.starts_with("empty-")), "{after:?}");
}

#[gpui_kit::test]
fn a_right_press_on_the_plus_lists_the_closed_tabs_and_a_line_of_it_brings_one_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |_| {});
    close_the_last_tab(cx, handle, &view);
    right_press(cx, handle, "new-tab");
    let menu = drawn(cx, handle, "closed-menu-");
    assert!(menu.contains(&"closed-menu-0".to_string()), "the list of the tabs that were closed is the plus's own menu, as with tabs: {menu:?}");
    click(cx, handle, "closed-menu-", "closed-menu-0");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "a line of it brings the tab back");
}

#[gpui_kit::test]
fn a_button_that_a_person_hid_stays_hidden_in_the_window_with_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |ws| ws.config.bar_buttons_hidden = Some(vec!["palette".to_string(), "sessions".to_string()]));
    close_the_last_tab(cx, handle, &view);
    let seen = names(cx, handle);
    assert!(seen.iter().any(|name| name == "new-tab"), "the plus is not hidden: {seen:?}");
    assert!(!seen.iter().any(|name| name == "palette" || name == "sessions"), "the search and Sessions were hidden, and the window with no tab keeps what was hidden: {seen:?}");
}

#[gpui_kit::test]
fn a_right_press_on_the_free_part_of_the_bar_opens_customize_view_as_it_does_with_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, |_| {});
    close_the_last_tab(cx, handle, &view);
    assert!(drawn(cx, handle, "customize-").is_empty(), "no menu until it is asked for");
    right_press(cx, handle, "empty-bar-free");
    let menu = drawn(cx, handle, "customize-");
    for list in ["customize-color-scheme", "customize-tab-buttons"] {
        assert!(menu.contains(&list.to_string()), "the window with no tab is dressed from its bar too: {list} in {menu:?}");
    }
}

#[gpui_kit::test]
fn a_list_that_was_put_away_has_no_bar_with_a_tab_and_the_bar_is_back_when_the_window_has_none(cx: &mut TestAppContext) {
    // build149: a list that is put away leaves one row, and the first head of the panes carries the way back and the plus (Sessions until `build311_horizontal_project_chip`, his
    // A914c, rule 8: the clock is drawn nowhere and the plus takes its place in the capsule; it is the one plus on the screen). A window with no tab has no head: it has the bar.
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical, |ws| ws.sidebar.away = true);
    let with_a_tab = names(cx, handle);
    assert!(with_a_tab.iter().any(|name| name == "side-show") && with_a_tab.iter().filter(|name| *name == "new-tab").count() == 1 && !with_a_tab.iter().any(|name| name == "palette"), "one row: {with_a_tab:?}");
    close_the_last_tab(cx, handle, &view);
    let empty = names(cx, handle);
    for name in ["sessions", "new-tab", "palette"] {
        assert!(empty.iter().any(|seen| seen == name), "{name} is in the bar of the window with no tab: {empty:?}");
    }
    assert!(!empty.iter().any(|name| name == "side-show" || name.starts_with("pane-head")), "no head and no way back for a list that this window does not draw: {empty:?}");
    assert!(cx.update(|cx| view.read(cx).sidebar.one_row.frame.borrow().is_none()), "no frame of the one row stays for a window with no panes to make it of");
    // A tab again: the row is one again, and what the bar drew is gone with its names.
    click(cx, handle, "", "new-tab");
    settle(cx, handle);
    let again = names(cx, handle);
    assert!(
        again.iter().any(|name| name == "side-show") && again.iter().filter(|name| *name == "new-tab").count() == 1 && !again.iter().any(|name| name == "palette" || name.starts_with("empty-")),
        "{again:?}"
    );
}
