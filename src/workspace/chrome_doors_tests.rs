//! The doors that moved into the list of tabs have no button in the vertical layout (`build297_sessions_in_the_list`, his A857, the study `research95`, R5): the Sessions are the
//! list's own group `Earlier` and a project is its heading, so while the list stands in the layout, at either edge, neither the bar nor the list's head has the Sessions button
//! or the project's chip. The strip (the tabs along the top, or a window under 480 points), a list that is put away (the window in one row, whose first head wears the Sessions
//! button) and the drawer of a list that hides itself keep both doors where they were, and a button that a person hid is still a line of the one menu there and none where the
//! list holds the door. The keys, the commands and the palette's lines are the
//! same everywhere. The plan itself is data (`chrome_buttons::plan`, its own tests); these are the windows that draw it. GPUI's test platform; nothing is saved anywhere.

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

/// Whether the bar holds the door `id`: its button is drawn, or it is a line of the one menu because the room or the person's choice took it (the chip is the first thing a
/// narrow bar gives up).
fn bar_holds(seen: &BTreeMap<String, [f32; 4]>, away: &[&'static str], id: &str) -> bool {
    seen.contains_key(id) || away.contains(&id)
}

#[gpui_kit::test]
fn a_wide_list_has_neither_the_sessions_button_nor_the_projects_chip_in_its_head_or_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |_| {});
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Shown);
    for door in ["sessions", "projects-chip"] {
        assert!(!seen.contains_key(door), "{door} is no button while the list stands in the layout: {:?}", names(&seen));
    }
    assert!(away(cx, &workspace).iter().all(|id| !["sessions", "projects-chip"].contains(id)), "and neither is a line of the one menu: {:?}", away(cx, &workspace));
    // What stays where it was: the list's head and foot hold the search, the one menu and the buttons that put the list away and add a tab; the bar keeps the files.
    for door in ["side-hide", "side-search", "side-more", "new-tab", "files"] {
        assert!(seen.contains_key(door), "{door} stays: {:?}", names(&seen));
    }
}

#[gpui_kit::test]
fn the_tabs_along_the_top_keep_both_doors_in_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, |_| {});
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Strip);
    assert!(seen.contains_key("sessions") && seen.contains_key("projects-chip"), "the strip's bar holds both: {:?}", names(&seen));
    assert!(away(cx, &workspace).iter().all(|id| !["sessions", "projects-chip"].contains(id)), "and has no line for what it draws: {:?}", away(cx, &workspace));
}

#[gpui_kit::test]
fn a_vertical_window_under_480_points_has_the_strip_and_keeps_both_doors(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 410.0, TabsLayout::Vertical, |_| {});
    let seen = boxes(cx, handle, &workspace);
    let lines = away(cx, &workspace);
    assert_eq!(column(cx, &workspace, 410.0), Column::Strip, "no room for the list: the tabs go along the top, whatever the setting says");
    assert!(seen.contains_key("sessions"), "the Sessions button stays: {:?}", names(&seen));
    assert!(bar_holds(&seen, &lines, "projects-chip"), "and the project is the bar's (its chip is the first to give way to the room, and then it is a line of the menu): {lines:?}");
}

/// A list that is put away is the window in one row (`one_row.rs`): no bar is drawn, and the first head wears the way back for the list and the Sessions button, which is why the
/// list's own rows are no home for the Sessions then. The plan still gives both doors to the bar, and that window has no bar to draw the chip in, as it had none before the
/// Sessions moved (the folder and the branch are in the head's words).
#[gpui_kit::test]
fn a_list_that_is_put_away_leaves_the_sessions_button_to_the_first_head_and_the_chip_to_the_bar_that_is_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |ws| ws.sidebar.away = true);
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Away);
    assert!(seen.contains_key("side-show") && seen.contains_key("sessions"), "the way back for the list, and the Sessions button after it: {:?}", names(&seen));
    let plan = chrome_buttons::plan(chrome_buttons::Facts { column: Column::Away, hidden: &chrome_buttons::Hidden::default(), update: false, waits: false });
    assert_eq!((plan.sessions, plan.projects), (chrome_buttons::Home::Bar, chrome_buttons::Home::Bar), "the plan leaves both doors to the bar");
    assert!(!seen.contains_key("projects-chip"), "a window in one row has no bar, so no chip: {:?}", names(&seen));
}

#[gpui_kit::test]
fn a_list_that_hides_itself_keeps_the_sessions_button_in_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |ws| ws.config.tabs_hide = TabsHide::Auto);
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Away, "a list that is in its drawer is not in the layout");
    assert!(seen.contains_key("sessions"), "the bar has the Sessions button, the panel is at the left as it always was: {:?}", names(&seen));
}

#[gpui_kit::test]
fn a_list_at_the_right_has_neither_door_either(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, |ws| ws.config.tabs_side = TabsSide::Right);
    let seen = boxes(cx, handle, &workspace);
    assert_eq!(column(cx, &workspace, 1000.0), Column::Shown, "the list at the right is the column of the layout as the one at the left is");
    for door in ["sessions", "projects-chip"] {
        assert!(!seen.contains_key(door), "{door}: {:?}", names(&seen));
    }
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
    cx.update(|cx| crate::app::bind_keys(cx));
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
    let lines = away(cx, &workspace);
    assert!(lines.contains(&"sessions") && lines.contains(&"projects-chip"), "each is a line of the one menu in the strip: {lines:?}");
    // The same file in the vertical layout: the list holds both doors, and the words stay in the file and do nothing.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = TabsLayout::Vertical;
            cx.notify();
        })
    });
    let seen = boxes(cx, handle, &workspace);
    assert!(!seen.contains_key("sessions") && !seen.contains_key("projects-chip"), "{:?}", names(&seen));
    let lines = away(cx, &workspace);
    assert!(!lines.contains(&"sessions") && !lines.contains(&"projects-chip"), "no line where there is no button to bring back: {lines:?}");
    assert_eq!(
        cx.update(|cx| workspace.read(cx).config.bar_buttons().written().to_vec()),
        ["sessions", "projects-chip"],
        "and the saved words are not touched: they hide what they hid when the person goes back to the strip"
    );
    assert!(chrome_buttons::can_hide("sessions") && chrome_buttons::can_hide("projects-chip"));
}
