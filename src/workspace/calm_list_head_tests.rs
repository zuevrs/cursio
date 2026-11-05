//! The head of the list at the side for a person who never opened Customize View (`build149_one_row_chrome`, his A570 «пока не понимаю удобства этих
//! иконок. у рекса вообще ничего такого нет»): the layout button and the eye are in the calm set, so the head draws the two buttons that no set hides, the one
//! that puts the list away and Sessions. What is not drawn loses nothing: each has a line in the bar's one menu, a door in the palette (the eye's is new), and a
//! line of Customize View. The windows are GPUI's test platform. The calm set is written here as the saved list it is (`chrome_buttons::calm_ids`), because
//! the variable that asks for it in a test window (`CURSIO_CHROME=calm`) is a flag of the whole process that another test reads.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::chrome_buttons::{self, Place};
use crate::config::TabsLayout;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs laid out as `layout` says, and `hidden` as the saved list of the bar's hidden buttons (`None` is a
/// file that says nothing, which a test window reads as nothing hidden).
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, hidden: Option<Vec<String>>) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                ws.config.bar_buttons_hidden = hidden;
                for n in 0..2 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    settle(cx);
    (guard, handle, view)
}

/// Time passes for what eases in, and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn calm() -> Option<Vec<String>> {
    Some(chrome_buttons::calm_ids(Place::Bar))
}

/// Which of the four buttons that a list's head can have are drawn, in the order they stand from the left.
fn of_the_head(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&'static str> {
    let mut found: Vec<(&'static str, f32)> =
        ["side-hide", "sessions", "tabs-layout", "side-eye"].into_iter().filter_map(|name| seen.get(name).map(|at| (name, at[0]))).collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.into_iter().map(|(name, _)| name).collect()
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
}

/// What the palette says it offers now, by title.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().map(|entry| entry.title.clone()).collect())
}

/// The buttons that the bar's one menu has a line for, as the last frame left them.
fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<&'static str> {
    cx.update(|cx| workspace.read(cx).bar_away.borrow().clone())
}

#[gpui_kit::test]
fn the_head_of_a_calm_list_has_the_two_buttons_that_no_set_hides(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, calm());
    let seen = boxes(cx, handle);
    assert_eq!(of_the_head(&seen), ["side-hide", "sessions"], "the calm head: the one that puts the list away, and Sessions: {:?}", seen.keys().collect::<Vec<_>>());
    for name in ["side-hide", "sessions"] {
        let at = seen[name];
        assert!(at[1] >= 0.0 && at[1] + at[3] <= BAR_HEIGHT, "{name} stands in the head's first row: {at:?}");
    }
}

#[gpui_kit::test]
fn the_head_of_a_person_who_turned_everything_on_has_all_four_with_the_eye_at_the_far_end(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, Some(Vec::new()));
    assert_eq!(of_the_head(&boxes(cx, handle)), ["side-hide", "sessions", "tabs-layout", "side-eye"], "a written empty list is a choice");
}

#[gpui_kit::test]
fn a_person_who_hid_only_the_eye_has_the_layout_button(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, Some(vec!["side-eye".to_string()]));
    assert_eq!(of_the_head(&boxes(cx, handle)), ["side-hide", "sessions", "tabs-layout"]);
}

#[gpui_kit::test]
fn a_person_who_hid_only_the_layout_button_has_the_eye(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, Some(vec!["tabs-layout".to_string()]));
    assert_eq!(of_the_head(&boxes(cx, handle)), ["side-hide", "sessions", "side-eye"]);
}

#[gpui_kit::test]
fn the_calm_bar_over_the_strip_has_no_layout_button_either_and_the_one_menu_has_its_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, calm());
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("tabs-layout") && !seen.contains_key("side-eye"), "the strip's bar draws neither: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("sessions") && seen.contains_key("new-tab"), "and keeps Sessions and the plus");
    let lines = away(cx, &workspace);
    assert!(lines.contains(&"tabs-layout"), "the layout button is a line of the one menu: {lines:?}");
    assert!(!lines.contains(&"side-eye"), "the strip has no list, so the eye has no line: {lines:?}");
}

#[gpui_kit::test]
fn the_two_hidden_buttons_keep_a_door_each_in_a_calm_window(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, calm());
    boxes(cx, handle);
    // The bar's one menu: a line for each while the list stands.
    let lines = away(cx, &workspace);
    assert!(lines.contains(&"tabs-layout") && lines.contains(&"side-eye"), "{lines:?}");
    assert!(!lines.contains(&"sessions"), "Sessions is never hidden by the calm set: {lines:?}");
    // The palette: the layout is offered as the other one, and the eye has its command, which says where it goes and does what the button does.
    let titles = offered(cx, &workspace);
    assert!(titles.iter().any(|title| title == "Switch to horizontal tabs"), "the layout's door: {titles:?}");
    assert!(titles.iter().any(|title| title == "Show only what the agents do in the tab list"), "the eye's door: {titles:?}");
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.activity));
    run(cx, handle, &workspace, Command::ToggleActivity);
    assert!(cx.update(|cx| workspace.read(cx).sidebar.activity), "the command lights the eye");
    let titles = offered(cx, &workspace);
    assert!(titles.iter().any(|title| title == "Show every tab in the tab list") && !titles.iter().any(|title| title == "Show only what the agents do in the tab list"), "{titles:?}");
    run(cx, handle, &workspace, Command::ToggleActivity);
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.activity), "and the second one puts it out");
    // Customize View: both are lines of the list of the bar's buttons, so a person can bring them back.
    for id in ["tabs-layout", "side-eye"] {
        assert!(chrome_buttons::can_hide(id) && chrome_buttons::button(id).is_some_and(|button| button.calm_hidden && button.place == Place::Bar), "{id}");
    }
}

#[gpui_kit::test]
fn a_list_that_is_put_away_has_neither_button_to_say_a_line_for_and_the_eye_command_goes_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, calm());
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"tabs-layout") && !lines.contains(&"side-eye"), "no list is drawn, so neither button is missing from it: {lines:?}");
    assert!(offered(cx, &workspace).iter().any(|title| title == "Show only what the agents do in the tab list"), "the eye's command is the window's memory and stays offered");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = TabsLayout::Horizontal;
            cx.notify();
        })
    });
    assert!(!offered(cx, &workspace).iter().any(|title| title == "Show only what the agents do in the tab list"), "tabs along the top have no eye: the command is not offered");
}
