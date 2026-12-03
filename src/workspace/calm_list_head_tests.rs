//! The head of the list at the side for a person who never opened Customize View (`build149_one_row_chrome`, his A570 «пока не понимаю удобства этих
//! иконок. у рекса вообще ничего такого нет»): the head draws the buttons that no set hides, the one that puts the list away and the Sessions clock that the bar has after it (it was no button of the
//! head from `build297_sessions_in_the_list`, his A857, until his A1212a, `pack_tab_list_one_rule_1202`: «часы ... в вертикальном виде её нет там, где я ожидаю»; the group `Earlier` of the list is the other door). The layout button is no button
//! of the chrome since fix417 (his A852, rule 8: "the tab layout is not needed at all"): the head of every list, calm or not, is that one, and the way to the tabs along the
//! top is the palette, the View menu and the `tabs` setting. The filter's funnel is no choice and is not in the head at all since design36 (his A735 and A762: the filter
//! button into the sidebar, at the foot, as Rex has it): it stands at the left of the foot row in every list, calm or not; the funnel has its palette command. The windows are GPUI's test platform. The calm set is written here
//! as the saved list it is (`chrome_buttons::calm_ids`), because the variable that asks for it in a test window (`CURSIO_CHROME=calm`) is a flag of the whole process
//! that another test reads.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::chrome_buttons::{self, Place};
use crate::config::TabsLayout;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::steps::{settle_clock as settle};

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

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn calm() -> Option<Vec<String>> {
    Some(chrome_buttons::calm_ids(Place::Bar))
}

/// Which of the buttons that a list's head can have are drawn in its first row, in the order they stand from the left. The funnel of the filter is asked for too, and
/// is found only if it stands in that row, which it does not since design36 (it is the foot's: `foot_of`).
fn of_the_head(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&'static str> {
    let mut found: Vec<(&'static str, f32)> = ["side-hide", "sessions", "tabs-layout", "side-eye"]
        .into_iter()
        .filter_map(|name| seen.get(name).filter(|at| at[1] + at[3] <= BAR_HEIGHT).map(|at| (name, at[0])))
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.into_iter().map(|(name, _)| name).collect()
}

/// Whether the funnel of the filter stands in the foot of the list, under the head's first row and at the left of the plus.
fn foot_of(seen: &BTreeMap<String, [f32; 4]>) -> bool {
    seen.get("side-eye").zip(seen.get("new-tab")).is_some_and(|(funnel, plus)| funnel[1] >= BAR_HEIGHT && funnel[0] < plus[0] && (funnel[1] - plus[1]).abs() < 0.5)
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

// Mended to the new fact by design36 (his A735 and A762, rule 8): the calm head had the two buttons that no set hides; the funnel of the filter is
// no choice, and is in the foot of the list, at the left of the plus, in the calm list as in every other. Mended again by `build297_sessions_in_the_list` (his A857, rule 8): Sessions
// open inside the list, so the head is the button that puts the list away alone.
#[gpui_kit::test]
fn the_head_of_a_calm_list_has_the_button_that_puts_the_list_away_and_the_funnel_is_in_the_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, calm());
    let seen = boxes(cx, handle);
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the calm head has the Sessions clock after the button that puts the list away, as the bar has it.
    assert_eq!(of_the_head(&seen), ["side-hide", "sessions"], "the calm head: the one that puts the list away, and the Sessions clock after it: {:?}", seen.keys().collect::<Vec<_>>());
    let at = seen["side-hide"];
    assert!(at[1] >= 0.0 && at[1] + at[3] <= BAR_HEIGHT, "side-hide stands in the head's first row: {at:?}");
    assert!(foot_of(&seen), "the funnel is in the foot, at the left of the plus: {:?} {:?}", seen.get("side-eye"), seen.get("new-tab"));
}

// Mended to the new fact by design36: the eye stood at the far end of the head, and the funnel after the layout button; the head of a person who turned everything on
// was the three buttons, and the funnel in the foot. Mended again by fix417 (his A852, rule 8): the layout button is gone, so it is the two; and by `build297_sessions_in_the_list`
// (his A857): Sessions open inside the list, so it is the one.
#[gpui_kit::test]
fn the_head_of_a_person_who_turned_everything_on_has_the_one_button_and_the_funnel_is_in_the_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, Some(Vec::new()));
    let seen = boxes(cx, handle);
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the clock is the list's own door, as the hide button is, and no set hides it.
    assert_eq!(of_the_head(&seen), ["side-hide", "sessions"], "a written empty list is a choice, and the layout button is no button of the head: the hide button and the Sessions clock are");
    assert!(!seen.contains_key("tabs-layout"), "no layout button anywhere: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(foot_of(&seen), "the funnel is in the foot: {:?}", seen.get("side-eye"));
}

// Mended to the new fact by design36: a saved list that names `side-eye` (the calm set and Customize View wrote it until then) hid the eye; the funnel is no choice
// now, so such a list hides nothing, and the file is not rewritten for it.
#[gpui_kit::test]
fn a_saved_list_that_names_the_funnel_does_not_hide_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, Some(vec!["side-eye".to_string()]));
    let seen = boxes(cx, handle);
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the head has the Sessions clock after the hide button.
    assert_eq!(of_the_head(&seen), ["side-hide", "sessions"]);
    assert!(foot_of(&seen), "the funnel is drawn in the foot: {:?}", seen.get("side-eye"));
}

#[gpui_kit::test]
fn a_saved_list_that_names_the_layout_button_changes_nothing_and_the_funnel_is_in_the_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, Some(vec!["tabs-layout".to_string()]));
    let seen = boxes(cx, handle);
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the head has the Sessions clock after the hide button.
    assert_eq!(of_the_head(&seen), ["side-hide", "sessions"]);
    assert!(foot_of(&seen), "the funnel is in the foot: {:?}", seen.get("side-eye"));
}

#[gpui_kit::test]
fn the_calm_bar_over_the_strip_has_no_layout_button_and_the_one_menu_has_no_line_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, calm());
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("tabs-layout") && !seen.contains_key("side-eye"), "the strip's bar draws neither: {:?}", seen.keys().collect::<Vec<_>>());
    // Mended to the new fact by build311_horizontal_project_chip (his A912a, rule 8): the clock was drawn nowhere, so the bar kept the plus only. MENDED again to the new fact
    // (`build_horizontal_sessions_door`, his A983c, rule 8): the calm set never hid the clock, and the strip draws it again, so the bar keeps Sessions and the plus.
    assert!(seen.contains_key("sessions") && seen.contains_key("new-tab"), "and keeps Sessions and the plus: {:?}", seen.keys().collect::<Vec<_>>());
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"tabs-layout"), "the layout button is no button, so it has no line of the one menu: {lines:?}");
    assert!(!lines.contains(&"side-eye"), "the strip has no list, so the eye has no line: {lines:?}");
}

// Mended to the new fact by design36 (his A735 and A762, rule 8): the calm set hid two buttons and each kept a door; it hid the layout button only. The funnel is
// drawn in the foot, so the bar's one menu has no line for it while the list stands, and it keeps its palette command; nothing of it is a choice in Customize View.
// Mended again by fix417 (his A852, rule 8): the layout button is no button, so the calm set does not hide it and no line, here or in Customize View, is its; its doors
// are the palette, the View menu and the setting.
#[gpui_kit::test]
fn the_layout_keeps_its_doors_in_a_calm_window_and_the_funnel_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, calm());
    boxes(cx, handle);
    // The bar's one menu: no line for the layout, and none for the funnel, which is in the foot.
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"tabs-layout") && !lines.contains(&"side-eye"), "{lines:?}");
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
    // Customize View: the layout is no button of the list of the bar's buttons; the funnel is no choice and has no line there either.
    assert!(!chrome_buttons::can_hide("tabs-layout") && chrome_buttons::button("tabs-layout").is_none());
    assert!(
        !chrome_buttons::can_hide("side-eye") && chrome_buttons::button("side-eye").is_some_and(|button| !button.calm_hidden && button.place == Place::Bar),
        "the funnel is drawn whenever the list is"
    );
}

// Mended to the new fact by design36 (his A762, rule 8): a list that is put away had no line for either button, as neither was missing from a list that is not drawn; the
// funnel's foot is not on the screen then, so the funnel has its line (and the layout, which is no button since fix417, has none).
#[gpui_kit::test]
fn a_list_that_is_put_away_has_a_line_for_the_funnel_and_none_for_the_layout_button_and_the_eye_command_goes_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, calm());
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"tabs-layout"), "no list is drawn, so its layout button is not missing from it: {lines:?}");
    assert!(lines.contains(&"side-eye"), "and its foot is not drawn, so the filter has its line: {lines:?}");
    assert!(offered(cx, &workspace).iter().any(|title| title == "Show only what the agents do in the tab list"), "the eye's command is the window's memory and stays offered");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = TabsLayout::Horizontal;
            cx.notify();
        })
    });
    assert!(!offered(cx, &workspace).iter().any(|title| title == "Show only what the agents do in the tab list"), "tabs along the top have no eye: the command is not offered");
}
