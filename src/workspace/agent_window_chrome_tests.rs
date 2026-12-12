//! The window that `Move to window` makes is a window like the first one (`agent_window.rs`; his A1223b: no list of tabs, a broken panel at the right, and a window that only the traffic lights
//! could move): the strip along its top is the one that takes the first window by a press, it has a list of its own tabs and the panel of files where the window has room for it, it opens as
//! big as the window it came from, and it has a way back. The windows are the stand-ins of `agent_window_tests`; nothing is spawned, and no press is made on a place that takes a window by a
//! press, which the test platform cannot move: the places are read by where they stand.

use super::agent_window::{fit_on_display, opening_bounds, open_agent_window};
use super::agent_window_move_tests::{move_it, seat_of, tab_panes, three_tabs};
use super::agent_window_tests::{a_first_window, a_pane_to_carry, draw, give_a_tab};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::spots;
use super::*;
use crate::config::TabsLayout;
use crate::palette::{Choice, Command};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, TestAppContext, WindowBounds};
use std::collections::BTreeMap;

/// The places along the top of a window that take it by a press (`caption::drags_the_window`): the free end of the strip, the room of the traffic lights and the gutter over the heads of
/// the bar, the free part of the bar, and the lights of the pill and the corner of a window in one row.
const DRAGS: [&str; 6] = ["strip-free", "bar-drag-lights", "bar-drag-gutter", "bar-drag-free", "chrome-pill-lights", "one-row-drag"];

/// What a window draws of the places that take it by a press, by name, with where each stands.
fn drag_places(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "").into_iter().filter(|(name, _)| DRAGS.contains(&name.as_str())).collect()
}

/// How many rows of the list of tabs a window draws.
fn list_rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> usize {
    spots(cx, handle, "side-tab-").keys().filter(|name| name.strip_prefix("side-tab-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|letter| letter.is_ascii_digit()))).count()
}

/// The first window with its three tabs and the tabs in a list at its left.
fn with_a_list(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, first) = three_tabs(cx);
    cx.update(|cx| first.update(cx, |ws, _| ws.config.tabs = TabsLayout::Vertical));
    (guard, handle, first)
}

#[gpui_kit::test]
fn the_window_of_an_agent_has_the_places_that_take_the_window_by_a_press_that_the_first_window_has(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let in_first = drag_places(cx, handle);
    assert!(!in_first.is_empty(), "the first window has a place along its top that takes it by a press: {:?}", spots(cx, handle, "").keys().collect::<Vec<_>>());
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, _agent) = seat_of(cx, &first, 2);
    let in_agent = drag_places(cx, agent_handle);
    for (name, at) in &in_first {
        let there = in_agent.get(name).unwrap_or_else(|| panic!("{name} takes the first window by a press and the window of an agent has no place of that name: {in_agent:?}"));
        assert!(there[2] > 0.0 && there[3] > 0.0, "{name} has room in the window of an agent: {there:?}");
        assert!((there[1] - at[1]).abs() < 1.0 && (there[3] - at[3]).abs() < 1.0, "{name} stands as high and is as deep as in the first window: {at:?} against {there:?}");
    }
}

#[gpui_kit::test]
fn the_window_of_an_agent_has_a_list_of_its_own_tabs_and_the_first_window_does_not_list_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, first) = with_a_list(cx);
    assert_eq!(list_rows(cx, handle), 3, "the first window lists its three tabs");
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    assert_eq!(list_rows(cx, handle), 2, "the agent is out of the list of the window it left");
    assert_eq!(list_rows(cx, agent_handle), 1, "the window of the agent has a list, and its one tab is in it");
    // A tab that is made in that window is in its list and in no other.
    give_a_tab(cx, agent_handle, &agent, 50);
    assert_eq!(list_rows(cx, agent_handle), 2, "the tab made there is listed there");
    assert_eq!(list_rows(cx, handle), 2, "and the first window does not list it");
    assert_eq!(tab_panes(cx, &agent), vec![vec![2], vec![50]]);
}

#[gpui_kit::test]
fn the_window_of_an_agent_begins_with_the_widths_and_the_panel_that_the_first_window_has_and_writes_no_layout(cx: &mut TestAppContext) {
    let (_guard, handle, first) = with_a_list(cx);
    cx.update(|cx| {
        first.update(cx, |ws, _| {
            ws.sidebar.width = Some(300.0);
            ws.files.open = true;
            ws.files.tree_width = Some(333.0);
        })
    });
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, agent_handle);
    cx.update(|cx| {
        let agent = agent.read(cx);
        assert_eq!(agent.sidebar.width, Some(300.0), "the list is as wide as the first window's");
        assert!(agent.files.open, "the panel of files and changes is open as it was");
        assert_eq!(agent.files.tree_width, Some(333.0), "with the tree as wide");
        assert!(!agent.persist, "and the window still writes no layout");
        assert!(!agent.can_tear(agent.tabs[0].id), "and does not tear tabs out, which only the first window does");
        assert!(!agent.zen_on());
    });
}

#[gpui_kit::test]
fn the_window_of_an_agent_opens_as_wide_as_the_window_it_came_from_and_wide_enough_for_the_panel_that_was_open(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(600.0), gpui_kit::px(600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let setup = |cx: &mut TestAppContext| handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.agent_setup(window, cx))).expect("the first window is open");
    let shut = setup(cx);
    assert_eq!(f32::from(shut.bounds.size.width), 600.0, "with no panel open the window is as wide as the one it came from");
    cx.update(|cx| first.update(cx, |ws, _| ws.files.open = true));
    assert_eq!(cx.update(|cx| first.read(cx).files_dock(600.0)), 0.0, "a panel that is open in a window as narrow as that one has no room in it");
    let open = setup(cx);
    let width = f32::from(open.bounds.size.width);
    assert!(width > 600.0, "where the panel is open the new window is wider, for the panel to have room: {width}");
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let Ok((agent_handle, agent)) = cx.update(|cx| open_agent_window(open, carried, cx)) else { panic!("the system made no window") };
    cx.run_until_parked();
    draw(cx, agent_handle);
    assert!(cx.update(|cx| agent.read(cx).files_dock(width)) > 0.0, "the panel that was open has room at the width the window opens at");
}

#[test]
fn a_window_that_fills_the_screen_is_measured_as_it_is_and_not_as_it_goes_back_to() {
    let px = gpui_kit::px;
    let goes_back_to = Bounds::new(gpui_kit::point(px(100.0), px(80.0)), gpui_kit::size(px(455.0), px(751.0)));
    let screen = Bounds::new(gpui_kit::point(px(0.0), px(25.0)), gpui_kit::size(px(1800.0), px(1100.0)));
    let windowed = opening_bounds(WindowBounds::Windowed(goes_back_to), screen, 0);
    assert_eq!(windowed, Bounds::new(gpui_kit::point(px(128.0), px(108.0)), gpui_kit::size(px(455.0), px(751.0))), "a window with a size of its own: the same size, a step down and to the right");
    for full in [WindowBounds::Maximized(goes_back_to), WindowBounds::Fullscreen(goes_back_to)] {
        let opened = opening_bounds(full, screen, 0);
        assert_eq!(opened.size, gpui_kit::size(px(1772.0), px(1072.0)), "the size it has, a step less: not the size it would go back to");
        assert_eq!(opened.origin, gpui_kit::point(px(28.0), px(53.0)));
        assert!(
            opened.origin.x + opened.size.width <= screen.origin.x + screen.size.width && opened.origin.y + opened.size.height <= screen.origin.y + screen.size.height,
            "and it stays on the screen: {opened:?}"
        );
    }
}

#[test]
fn a_second_window_of_an_agent_steps_down_from_the_first_and_never_stands_exactly_over_it() {
    let px = gpui_kit::px;
    let here = Bounds::new(gpui_kit::point(px(100.0), px(80.0)), gpui_kit::size(px(900.0), px(700.0)));
    let origins: Vec<_> = (0..4).map(|others| opening_bounds(WindowBounds::Windowed(here), here, others).origin).collect();
    assert!(origins[0].x > here.origin.x && origins[0].y > here.origin.y, "the first window of an agent is down and to the right of the window it comes from");
    for (before, after) in origins.iter().zip(origins.iter().skip(1)) {
        assert!(after.x > before.x && after.y > before.y, "each window that is open already moves the next one further down and to the right: {origins:?}");
    }
}

#[test]
fn a_window_that_would_open_off_the_display_is_brought_onto_it() {
    let px = gpui_kit::px;
    let room = Bounds::new(gpui_kit::point(px(0.0), px(25.0)), gpui_kit::size(px(1440.0), px(800.0)));
    let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(gpui_kit::point(px(x), px(y)), gpui_kit::size(px(w), px(h)));
    assert_eq!(fit_on_display(at(300.0, 100.0, 900.0, 600.0), room), at(300.0, 100.0, 900.0, 600.0), "a window that is inside stays where it is");
    assert_eq!(fit_on_display(at(1000.0, 100.0, 900.0, 600.0), room), at(540.0, 100.0, 900.0, 600.0), "one that reaches past the right edge is moved left until its right edge is the display's");
    assert_eq!(fit_on_display(at(300.0, 500.0, 900.0, 600.0), room), at(300.0, 225.0, 900.0, 600.0), "one that reaches past the foot is moved up");
    assert_eq!(fit_on_display(at(-40.0, 10.0, 900.0, 600.0), room), at(0.0, 25.0, 900.0, 600.0), "one that begins before the display or under its menu bar is moved to its edge");
    assert_eq!(fit_on_display(at(200.0, 100.0, 2000.0, 1000.0), room), at(0.0, 25.0, 1440.0, 800.0), "one that is larger than the display is made as large as it and no larger");
    let beside = Bounds::new(gpui_kit::point(px(1440.0), px(0.0)), gpui_kit::size(px(1920.0), px(1080.0)));
    assert_eq!(fit_on_display(at(1500.0, 100.0, 1000.0, 600.0), beside), at(1500.0, 100.0, 1000.0, 600.0), "a display that stands at the right of another is measured where it stands");
}

#[gpui_kit::test]
fn the_window_of_an_agent_is_asked_for_inside_the_display_that_the_window_it_comes_from_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    // A window nearly as wide as the display: a step down and to the right of it would reach past the display's right edge.
    let (room, now, unfitted) = handle
        .update(cx, |_, window, cx| {
            let room = window.display(cx).map(|display| display.visible_bounds()).expect("the window of the test is on a display");
            window.resize(gpui_kit::size(room.size.width - gpui_kit::px(10.0), room.size.height - gpui_kit::px(100.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            (room, window.bounds(), opening_bounds(window.window_bounds(), window.bounds(), 0))
        })
        .expect("the first window is open");
    assert!(unfitted.origin.x + unfitted.size.width > room.origin.x + room.size.width, "the step would take it off the display: {unfitted:?} in {room:?}");
    let setup = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.agent_setup(window, cx))).expect("the first window is open");
    let (left, top, right, foot) = (setup.bounds.origin.x, setup.bounds.origin.y, setup.bounds.origin.x + setup.bounds.size.width, setup.bounds.origin.y + setup.bounds.size.height);
    assert!(
        left >= room.origin.x && top >= room.origin.y && right <= room.origin.x + room.size.width && foot <= room.origin.y + room.size.height,
        "the window of the agent is all on the display: {:?} in {room:?}",
        setup.bounds
    );
    assert_eq!(setup.bounds.size, now.size, "and as big as the one it came from");
}

#[gpui_kit::test]
fn the_head_menu_and_the_palette_of_an_agent_in_its_own_window_say_move_back_and_the_first_window_says_move_to(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let keys_of = |cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId| -> Vec<String> {
        cx.update(|cx| {
            let facts = workspace.read(cx).pane_facts(id, PaneMenuKind::Head, cx);
            let lines = pane_menu_lines(PaneMenuKind::Head, facts);
            // MENDED to the new fact: the way out and the way back are places of the list that `Move to…` opens (`move_places`), and not lines of the menu.
            let places = workspace.read(cx).move_places(id, cx);
            lines.keys().concat().into_iter().map(str::to_string).chain(places.iter().flatten().map(|line| line.key.clone())).collect()
        })
    };
    let has = |keys: &[String], key: &str| keys.iter().any(|line| line == key);
    assert!(has(&keys_of(cx, &first, 2), "move-to-window"), "the first window offers to take the agent out");
    assert!(move_it(cx, handle, &first, 2));
    let (_, agent) = seat_of(cx, &first, 2);
    let there = keys_of(cx, &agent, 2);
    assert!(has(&there, "move-back-to-window") && !has(&there, "move-to-window"), "the window of the agent offers the way back, and no second window: {there:?}");
    let on_the_screen = cx.update(|cx| agent.read(cx).pane_facts(2, PaneMenuKind::Screen, cx).window.is_some());
    assert!(on_the_screen, "the way back is a place of the list that both menus open, as the way out was");
    let title = cx.update(|cx| agent.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::MoveToWindow)).map(|entry| entry.title));
    assert_eq!(title.as_deref(), Some("Move back to window"), "the palette of the agent's window lists the command as the way back");
    assert!(cx.update(|cx| agent.read(cx).can_move_back_to_window(2, cx) && !agent.read(cx).can_move_to_window(2, cx)), "the two are twins: where one works the other does not");
    assert!(cx.update(|cx| !first.read(cx).can_move_back_to_window(1, cx)), "the first window has no way back to offer");
}

#[gpui_kit::test]
fn the_way_back_puts_the_agent_where_its_tab_stood_with_the_tabs_made_in_its_window_after_the_others(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    give_a_tab(cx, agent_handle, &agent, 50);
    let windows = cx.update(|cx| cx.windows().len());
    let _ = agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.pane_menu_do(PaneDo::MoveBackToWindow, 2, window, cx)));
    cx.run_until_parked();
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3], vec![50]], "the agent is at the place its tab stood, and the tab that was made in its window comes after the rest");
    assert_eq!(cx.update(|cx| cx.windows().len()), windows - 1, "the window of the agent closes");
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "and is gone");
    cx.update(|cx| {
        let first = first.read(cx);
        assert!(first.moved.is_empty(), "no agent is out any more");
        assert_eq!(first.tabs[first.active].focused, 2, "the agent that came home is the tab in front");
    });
    draw(cx, handle);
}

#[gpui_kit::test]
fn a_window_that_is_closed_by_its_red_button_and_one_that_is_sent_home_leave_the_same_tabs_behind(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, _agent) = seat_of(cx, &first, 2);
    assert!(gpui_kit::VisualTestContext::from_window(agent_handle, cx).simulate_close(), "the window is let close");
    let _ = cx.update_window(agent_handle, |_, window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "closed by its button the agent goes home to the same place as by the way back");
}

#[gpui_kit::test]
fn what_the_first_window_knew_of_the_agent_for_its_card_goes_with_it_and_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    draw(cx, handle);
    let said_in = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| cx.update(|cx| workspace.read(cx).facts.panes_kept().into_iter().find(|(what, _)| *what == "facts.said").map(|(_, panes)| panes).unwrap_or_default());
    assert!(said_in(cx, &first).contains(&2), "the first window has read what the Thread of pane 2 said");
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    // Before the window has drawn a frame: what its card is made of is what it was given.
    assert!(said_in(cx, &agent).contains(&2), "the window of the agent has what the Thread said before it has drawn once, so that its card opens as the first window's did");
    let _ = agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.pane_menu_do(PaneDo::MoveBackToWindow, 2, window, cx)));
    cx.run_until_parked();
    assert!(said_in(cx, &first).contains(&2), "and it goes home with the agent");
}
