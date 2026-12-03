//! The doors that moved into the list of tabs have no button in the vertical layout (`build297_sessions_in_the_list`, his A857, the study `research95`, R5): the Sessions are the
//! list's own group `Earlier` and a project is its heading, so while the list stands in the layout, at either edge, neither the bar nor the list's head has the Sessions button
//! or the project's chip. Since `build311_horizontal_project_chip` (his A912a and A914c) the strip (the tabs along the top, or a window under 480 points) has the chip of the scope in
//! the place of the bar's project chip, and a list that is put away (the window in one row, whose first head wears the new tab's plus) and the drawer of a list that hides itself have
//! a line of the one menu for the Sessions and no clock; since `build_horizontal_sessions_door` (his A983c) the strip has the clock again, first after the lights, and a button that a
//! person hid is still a line of the one menu there and none where the list holds the door. The keys, the commands and the palette's lines are the
//! same everywhere. The plan itself is data (`chrome_buttons::plan`, its own tests); these are the windows that draw it. GPUI's test platform; nothing is saved anywhere.
//!
//! Changed by `pack_tab_list_one_rule_1202` (his A1212a, «часы ... в вертикальном виде её нет там, где я ожидаю»): the HEAD of a list that stands in the layout has the Sessions clock the bar has, after its first
//! button, and the bar has none beside it; the plan still says `Rows` for the Sessions, which is no word about the head's own clock (it is the list's door, as its hide button is, and Customize View has no row for it).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::chrome_buttons::{self, Column};
use crate::config::{TabsHide, TabsLayout, TabsSide};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs laid out as `layout` says, and `tweak` for whatever else a test wants said before the first frame.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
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
                crate::app::bind_keys(cx);
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                for n in 0..2 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                tweak(&mut ws);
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

/// The boxes of the window with the pane in front in a project (the chip is drawn only for a pane that is in one). The window reads the folder of each pane in the background and
/// the folder of a stand-in pane is no project, so the project is given AFTER the executor has run, and the frames are drawn with nothing run between (the way
/// `tab_list_chip_tests::boxes_in` does it).
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let front = ws.tabs[ws.active].focused;
            ws.panes.get_mut(&front).expect("the pane in front").project = Some(projects::Found::new(PathBuf::from("/work/alpha"), Some("main".to_string())));
            cx.notify();
        })
    });
    spots(cx, handle, "")
}

/// The buttons that the bar's one menu has a line for, as the last frame left them.
fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<&'static str> {
    cx.update(|cx| workspace.read(cx).bar_away.borrow().clone())
}

/// The column that a window this wide has in this frame.
fn column(cx: &mut TestAppContext, workspace: &Entity<Workspace>, width: f32) -> Column {
    cx.update(|cx| workspace.read(cx).door_column(width))
}

fn names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

// MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the Sessions clock was no button while the list stood in the layout (`build297_sessions_in_the_list`, his A857); the head of the list
// has the clock the bar has now, after its first button, and the bar has none beside it. The projects chip is still no button of either.
#[gpui_kit::test]
fn a_wide_list_has_the_sessions_clock_in_its_head_and_no_projects_chip_in_its_head_or_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |_| {});
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Shown);
    assert!(!seen.contains_key("projects-chip"), "projects-chip is no button while the list stands in the layout: {:?}", names(&seen));
    let (clock, list) = (*seen.get("sessions").unwrap_or_else(|| panic!("the head of the list has the clock: {:?}", names(&seen))), seen["sidebar"]);
    assert!(clock[0] >= list[0] && clock[0] + clock[2] <= list[0] + list[2], "and it stands in the list's column, not in the bar: {clock:?} {list:?}");
    assert!(away(cx, &workspace).iter().all(|id| !["sessions", "projects-chip"].contains(id)), "and neither is a line of the one menu: {:?}", away(cx, &workspace));
    // What stays where it was: the list's head and foot hold the search, the one menu and the buttons that put the list away and add a tab; the bar keeps the files.
    for door in ["side-hide", "side-search", "side-more", "new-tab", "files"] {
        assert!(seen.contains_key(door), "{door} stays: {:?}", names(&seen));
    }
}

/// Mended to the new fact (`build311_horizontal_project_chip`, his A912a, rule 8): the strip has no project chip of the bar's. It has the chip of the scope at the left of the tabs
/// (`strip_scope.rs`). MENDED again to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the strip has the clock of the Sessions again, before that chip, and the
/// Sessions are no line of the one menu while the clock is drawn (they are one in the chip's menu, the key and the palette, as they are everywhere).
#[gpui_kit::test]
fn the_tabs_along_the_top_have_the_clock_and_the_scopes_chip_and_no_menu_line_for_the_sessions_and_no_old_chip(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, |_| {});
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Strip);
    assert!(seen.contains_key("strip-scope-chip"), "the strip's chip is there: {:?}", names(&seen));
    assert!(seen.contains_key("sessions") && !seen.contains_key("projects-chip"), "the clock is drawn in the strip's row and the bar's project chip is not: {:?}", names(&seen));
    assert!(seen["sessions"][0] < seen["strip-scope-chip"][0], "the clock is before the chip: {:?} {:?}", seen["sessions"], seen["strip-scope-chip"]);
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"sessions"), "a button that is drawn is no line of the one menu: {lines:?}");
    assert!(!lines.contains(&"projects-chip"), "the strip's chip is the project's door, so it has no line: {lines:?}");
}

/// MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): a window under 480 points has the strip, and so the clock and the chip, with no line for the Sessions.
#[gpui_kit::test]
fn a_vertical_window_under_480_points_has_the_strip_its_clock_and_its_chip(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 410.0, TabsLayout::Vertical, |_| {});
    let seen = boxes(cx, handle, &workspace);
    let lines = away(cx, &workspace);
    assert_eq!(column(cx, &workspace, 410.0), Column::Strip, "no room for the list: the tabs go along the top, whatever the setting says");
    assert!(seen.contains_key("strip-scope-chip"), "the strip's chip stays, narrow as the window is: {:?}", names(&seen));
    assert!(seen.contains_key("sessions") && !seen.contains_key("projects-chip"), "the clock stays and the old chip is not drawn: {:?}", names(&seen));
    assert!(!lines.contains(&"sessions") && !lines.contains(&"projects-chip"), "the clock is drawn and the project is the chip's, so the menu has neither line: {lines:?}");
}

/// A list that is put away is the window in one row (`one_row.rs`): no bar is drawn, and the first head wears the way back for the list and, since `build311_horizontal_project_chip`
/// (his A914c), the new tab's plus in place of the clock. The Sessions are a line of the one menu there, and that window has no bar to draw the project's chip in, as it had none
/// before the Sessions moved (the folder and the branch are in the head's words).
#[gpui_kit::test]
fn a_list_that_is_put_away_leaves_the_plus_to_the_first_head_and_the_chip_to_the_bar_that_is_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |ws| ws.sidebar.away = true);
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Away);
    assert!(seen.contains_key("side-show") && seen.contains_key("new-tab"), "the way back for the list, and the new tab's plus after it: {:?}", names(&seen));
    assert!(!seen.contains_key("sessions"), "the clock is gone from the capsule: {:?}", names(&seen));
    let plan = chrome_buttons::plan(chrome_buttons::Facts { column: Column::Away, hidden: &chrome_buttons::Hidden::default(), update: false, waits: false });
    assert_eq!((plan.sessions, plan.projects), (chrome_buttons::Home::Menu, chrome_buttons::Home::Bar), "the Sessions are a line of the menu, the chip is the bar's");
    assert!(!seen.contains_key("projects-chip"), "a window in one row has no bar, so no chip: {:?}", names(&seen));
}

#[gpui_kit::test]
fn a_list_that_hides_itself_has_no_clock_in_the_bar_either(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |ws| ws.config.tabs_hide = TabsHide::Auto);
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Away, "a list that is in its drawer is not in the layout");
    assert!(!seen.contains_key("sessions"), "the bar has no Sessions button: {:?}", names(&seen));
    assert!(away(cx, &workspace).contains(&"sessions"), "the Sessions are a line of the one menu: {:?}", away(cx, &workspace));
}

// MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the clock is a button of the head of a list at the right edge too, in the column and not in the bar; the chip is none.
#[gpui_kit::test]
fn a_list_at_the_right_has_the_clock_in_its_head_and_no_projects_chip_either(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |ws| ws.config.tabs_side = TabsSide::Right);
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Shown, "the list at the right is the column of the layout as the one at the left is");
    assert!(!seen.contains_key("projects-chip"), "projects-chip: {:?}", names(&seen));
    let (clock, list) = (*seen.get("sessions").unwrap_or_else(|| panic!("the head of the list at the right has the clock: {:?}", names(&seen))), seen["sidebar"]);
    assert!(clock[0] >= list[0] && clock[0] + clock[2] <= list[0] + list[2], "in the column at the right, not in the bar: {clock:?} {list:?}");
    // Mended by `build297_sessions_in_the_list` (his A857, rule 8): the Sessions button of a list at the right stayed in the bar after the lights, because the panel opened at the left of
    // the window; the sessions are the list's own group now, at either edge, and the panel is not drawn beside a list.
    assert!(!cx.update(|cx| workspace.read(cx).files.sessions.open), "nothing is open");
}

#[gpui_kit::test]
fn the_key_the_command_and_the_palette_line_of_each_door_stay_where_the_buttons_went(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |_| {});
    boxes(cx, handle, &workspace);
    for row in ["focus-sessions", "go-to-project"] {
        assert!(crate::keymap::live::hint(row).is_some(), "{row} has its key");
    }
    for command in [Command::Sessions, Command::Projects] {
        let offered = cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)));
        assert!(offered, "{command:?} is a line of the palette");
    }
    // The key is heard where the keyboard is: in the pane in front, as a person's hands are while they work.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
        window.press("cmd-alt-s", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    settle(cx);
    assert!(cx.update(|cx| workspace.read(cx).files.sessions.open), "the key opens the sessions where there is no button for them");
}

#[gpui_kit::test]
fn a_button_that_was_hidden_is_a_line_of_the_menu_in_the_strip_and_none_where_the_list_holds_the_door(cx: &mut TestAppContext) {
    let hidden = || Some(vec!["sessions".to_string(), "projects-chip".to_string()]);
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, move |ws| ws.config.bar_buttons_hidden = hidden());
    let seen = boxes(cx, handle, &workspace);
    assert!(!seen.contains_key("sessions") && !seen.contains_key("projects-chip"), "the person hid both: {:?}", names(&seen));
    // Mended to the new fact (`build311_horizontal_project_chip`, rule 8): the strip's chip of the scope is nobody's to hide, so the old word `projects-chip` does nothing to it and
    // gives no line. MENDED again (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the person's to hide again, so the word `sessions` is what makes it a line of the menu.
    assert!(seen.contains_key("strip-scope-chip"), "the chip of the strip is still there: {:?}", names(&seen));
    let lines = away(cx, &workspace);
    assert!(lines.contains(&"sessions") && !lines.contains(&"projects-chip"), "the Sessions are a line of the one menu in the strip, the chip has none: {lines:?}");
    // The same file in the vertical layout: the list holds both doors, and the words stay in the file and do nothing.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = TabsLayout::Vertical;
            cx.notify();
        })
    });
    let seen = boxes(cx, handle, &workspace);
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the head of the list has its own clock whatever the strip's was told, so the word `sessions` does nothing to it.
    assert!(seen.contains_key("sessions") && !seen.contains_key("projects-chip"), "{:?}", names(&seen));
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"sessions") && !lines.contains(&"projects-chip"), "no line where there is no button to bring back: {lines:?}");
    assert_eq!(
        cx.update(|cx| workspace.read(cx).config.bar_buttons().written().to_vec()),
        ["sessions", "projects-chip"],
        "and the saved words are not touched: they hide what they hid when the person goes back to the strip"
    );
    assert!(chrome_buttons::can_hide("sessions") && chrome_buttons::can_hide("projects-chip"));
}
