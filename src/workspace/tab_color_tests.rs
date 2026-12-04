//! The menu of a tab in t4 (`build65_tabs_park_splits_dnd`): the row of Color after Mark agent (eight swatches and none) and what a swatch does to
//! the mark of the tab's pane; and the key of Rename tab (Shift-Cmd-R), which the menu line of the tab says. GPUI's test window, real clicks and keys.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::settle;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with two tabs of one pane each (ids 1 and 2), the first in front, drawn once. The key map is the app's own.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "alpha", window, cx);
        tab_of(&mut ws, &[2], "beta", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).panes[&1].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// The menu of the tab at `ix`, opened where a right click would open it.
fn open_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let tab = ws.tabs[ix].id;
            ws.open_tab_menu(tab, gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(50.0)), window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn tint_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    cx.update(|cx| view.read(cx).panes[&pane].mark.tint)
}

#[gpui_kit::test]
fn the_menu_of_a_tab_has_a_row_of_eight_colours_and_none_after_mark_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    open_menu(cx, handle, &view, 0);
    let seen = spots(cx, handle, "tab-menu-");
    for (name, _) in crate::mark::TINTS {
        assert!(seen.contains_key(&format!("tab-menu-color-{name}")), "{name} is a swatch of the row; drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert!(seen.contains_key("tab-menu-color-none"), "the ninth swatch is none");
    let (mark, row, pin) = (seen["tab-menu-mark"], seen["tab-menu-color-coral"], seen["tab-menu-pin"]);
    assert!(mark[1] < row[1] && row[1] < pin[1], "the row of colours is between Mark agent ({mark:?}) and Pin ({pin:?}): {row:?}");
    // The nine swatches stand in one row, in the order of the mark menu, and fit the menu (236 points wide).
    let xs: Vec<f32> = crate::mark::TINTS.iter().map(|(name, _)| seen[&format!("tab-menu-color-{name}")][0]).collect();
    assert!(xs.windows(2).all(|pair| pair[0] < pair[1]), "left to right in the order of the list: {xs:?}");
    let none = seen["tab-menu-color-none"];
    assert!(xs[7] < none[0] && (none[0] + none[2]) - xs[0] < 236.0, "the row fits the menu: {xs:?} {none:?}");
}

#[gpui_kit::test]
fn a_swatch_marks_the_agent_of_the_tab_and_closes_the_menu(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert_eq!(tint_of(cx, &view, 1), None);
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-sky");
    settle(cx, handle);
    let sky = crate::mark::TINTS.iter().position(|(name, _)| *name == "sky").expect("sky is one of the colours");
    assert_eq!(tint_of(cx, &view, 1), Some(sky), "the pane in front of the tab was marked with the colour");
    assert_eq!(tint_of(cx, &view, 2), None, "the other tab is as it was");
    assert!(cx.update(|cx| view.read(cx).sidebar.menu.is_none()), "a swatch closes the menu");
}

#[gpui_kit::test]
fn the_colour_that_is_picked_again_and_the_swatch_of_none_give_back_the_agents_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let coral = 0;
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-coral");
    settle(cx, handle);
    assert_eq!(tint_of(cx, &view, 1), Some(coral));
    // The same colour again is none.
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-coral");
    settle(cx, handle);
    assert_eq!(tint_of(cx, &view, 1), None, "the colour that is picked again is the agent's own");
    // And the swatch of none does it from any colour.
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-amber");
    settle(cx, handle);
    assert_eq!(tint_of(cx, &view, 1), Some(1));
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-none");
    settle(cx, handle);
    assert_eq!(tint_of(cx, &view, 1), None);
}

/// The wash of each row of the list, as the window tells it.
fn washes(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Option<u32>> {
    cx.update(|cx| view.read(cx).sidebar_rows(cx).iter().map(|row| row.wash).collect())
}

#[gpui_kit::test]
fn the_colour_of_a_tab_is_the_wash_of_its_row_and_only_of_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert_eq!(washes(cx, &view), [None, None], "a tab nobody coloured has no wash");
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-sky");
    settle(cx, handle);
    let sky = crate::mark::TINTS.iter().find(|(name, _)| *name == "sky").map(|(_, rgb)| *rgb).expect("sky is one of the colours");
    assert_eq!(washes(cx, &view), [Some(sky), None], "the row of the tab that was coloured has its colour, the other is as it was");
    open_menu(cx, handle, &view, 0);
    click(cx, handle, "tab-menu-", "tab-menu-color-none");
    settle(cx, handle);
    assert_eq!(washes(cx, &view), [None, None], "none takes the wash off");
}

#[gpui_kit::test]
fn a_picture_alone_gives_the_tab_no_wash(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx);
    cx.update(|cx| view.update(cx, |ws, _| ws.panes.get_mut(&1).expect("pane 1").mark = crate::mark::Mark::default().with_glyph(Some(1))));
    assert_eq!(washes(cx, &view), [None, None], "a picture is the tile's; only a colour lies over the tab");
}

#[gpui_kit::test]
fn shift_cmd_r_starts_renaming_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert!(cx.update(|cx| view.read(cx).renaming.is_none()));
    cx.simulate_keystrokes(handle, "cmd-shift-r");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).renaming.is_some()), "the key that the menu line says renames the tab in front");
}
