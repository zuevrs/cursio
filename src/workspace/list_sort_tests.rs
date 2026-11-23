//! The list of tabs at the side put in order by the person's choice (`list_sort`): the menu of the funnel has `Sort by` with four lines and a line writes the key; with a sort the rows
//! are drawn in its order, the keys step along them, and the tabs keep the order that they have; the order is held while the pointer is on the list (`hold_still`) and settles when it leaves;
//! the list of what goes on in the order of need is not sorted; the times that `created` goes by are kept in the layout file by the numbers of the panes. A window of GPUI's test platform
//! with five tabs.

use super::door_tests::{quiet_workspace, tab_of};
use super::eye_group_tests::{drawn_order, key_order, open};
use super::plus_door_tests::{right_press, top_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::config::{AxisState, EyeGroup, ListSort, ListTab, NodeState, State, TabState, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseMoveEvent, PlatformInput, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9560;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs down the side: five tabs of the `titles` whose panes have been quiet for `quiet` seconds, in the order of the tabs, and `sort` as the file says it.
fn open_five(cx: &mut TestAppContext, titles: [&str; 5], quiet: [u64; 5], sort: ListSort) -> Opened {
    let titles = titles.map(str::to_string);
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.list_sort = sort;
        for (n, title) in titles.iter().enumerate() {
            tab_of(&mut ws, &[FIRST + n as PaneId], title, window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        for (n, secs) in quiet.iter().enumerate() {
            let terminal = workspace.read(cx).panes[&(FIRST + n as PaneId)].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.age(Duration::from_secs(*secs)));
        }
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

const TITLES: [&str; 5] = ["delta", "alpha", "echo", "bravo", "charlie"];

/// The file says another sort: the window takes it as the shell hands the config back.
fn set_sort(cx: &mut TestAppContext, workspace: &Entity<Workspace>, sort: ListSort) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.list_sort = sort;
            cx.notify();
        })
    });
}

/// The names of the tabs, in the order of the tabs.
fn tab_names(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.name.clone().unwrap_or_default()).collect())
}

#[gpui_kit::test]
fn each_sort_puts_the_rows_in_its_order_and_the_tabs_keep_theirs(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_five(cx, TITLES, [300, 0, 3600, 120, 60], ListSort::Tabs);
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "by the tabs: the list as it always was");

    set_sort(cx, &workspace, ListSort::Title);
    assert_eq!(drawn_order(cx, handle), [1, 3, 4, 0, 2], "by title: alpha, bravo, charlie, delta, echo");
    assert_eq!(key_order(cx, handle, &workspace), [1, 3, 4, 0, 2], "the keys step along the list as it is drawn");

    // Quiet for 0 s, 60 s (one minute), 120 s, 300 s and an hour: the tab that changed last is the first.
    set_sort(cx, &workspace, ListSort::Updated);
    assert_eq!(drawn_order(cx, handle), [1, 4, 3, 0, 2], "by update: the tab that changed last first");
    assert_eq!(key_order(cx, handle, &workspace), [1, 4, 3, 0, 2]);

    set_sort(cx, &workspace, ListSort::Created);
    assert_eq!(drawn_order(cx, handle), [4, 3, 2, 1, 0], "by creation: the tab that was opened last first");

    set_sort(cx, &workspace, ListSort::Tabs);
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "and back: the key is all that changed");
    assert_eq!(tab_names(cx, &workspace), TITLES, "the tabs have kept the order they have through all of it");
}

#[gpui_kit::test]
fn the_list_of_what_goes_on_in_the_order_of_need_is_not_sorted_and_the_list_of_all_the_tabs_is(cx: &mut TestAppContext) {
    // Five tabs whose agents say: at work, finished, asking, at work, failed. With the eye on and `Needs you` first the list has its own order.
    let (_guard, handle, workspace) = open(cx, EyeGroup::NeedsYou, true);
    set_sort(cx, &workspace, ListSort::Created);
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "what the agents ask of the person is the order, whatever sort the file says");
    // The eye off: the list is every tab again, and the sort is its own.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_activity(cx)));
    assert_eq!(drawn_order(cx, handle), [4, 3, 2, 1, 0], "the list of every tab is put in the order of the sort");
    // The eye on with the order of the session: the sort is the list's, so it applies to what the eye lists.
    set_group_session(cx, &workspace);
    assert_eq!(drawn_order(cx, handle), [4, 3, 2, 1, 0], "by session with the eye on, the sort is the order");
}

/// The key `eye_group` is `session` again and the eye is on.
fn set_group_session(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.eye_group = EyeGroup::Session;
            ws.sidebar.activity = true;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn the_menu_of_the_funnel_has_sort_by_with_four_lines_and_a_line_writes_the_key(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_five(cx, TITLES, [0; 5], ListSort::Tabs);
    let says = std::rc::Rc::new(std::cell::RefCell::new(Vec::<crate::config_edit::Pick>::new()));
    let seen = says.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    right_press(cx, handle, "side-eye");
    assert_eq!(
        drawn(cx, handle, "eye-menu-sort"),
        ["eye-menu-sort-created", "eye-menu-sort-heading", "eye-menu-sort-tabs", "eye-menu-sort-title", "eye-menu-sort-updated"],
        "the caption and the four lines"
    );
    assert!(top_of("eye-menu-session") < top_of("eye-menu-sort-heading"), "Sort by stands after Group by");
    let order = ["eye-menu-sort-heading", "eye-menu-sort-tabs", "eye-menu-sort-updated", "eye-menu-sort-created", "eye-menu-sort-title"];
    assert!(order.windows(2).all(|pair| top_of(pair[0]) < top_of(pair[1])), "the caption, then the tabs' own order, then updated, created and title");
    click(cx, handle, "eye-menu", "eye-menu-sort-title");
    cx.run_until_parked();
    assert_eq!(*says.borrow(), [crate::config_edit::Pick::ListSort(ListSort::Title)], "the line says the key it writes, and nothing else is written");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "the menu goes");

    // The window takes the key as the file now says it, and the line in force writes nothing.
    set_sort(cx, &workspace, ListSort::Title);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-sort-title");
    cx.run_until_parked();
    assert_eq!(says.borrow().len(), 1, "the line that is in force writes nothing");
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-sort-tabs");
    cx.run_until_parked();
    assert_eq!(says.borrow().last(), Some(&crate::config_edit::Pick::ListSort(ListSort::Tabs)), "the first line takes the list back to the order of the tabs");
}

#[test]
fn the_lines_of_sort_by_tick_the_one_in_force_and_say_it_in_the_words_of_the_window() {
    let lines = |sort| super::sidebar::sort_menu_lines(sort).iter().map(|line| (line.key, line.sort, line.ticked)).collect::<Vec<_>>();
    assert_eq!(
        lines(ListSort::Updated),
        [
            ("eye-menu-sort-tabs", ListSort::Tabs, false),
            ("eye-menu-sort-updated", ListSort::Updated, true),
            ("eye-menu-sort-created", ListSort::Created, false),
            ("eye-menu-sort-title", ListSort::Title, false),
        ]
    );
    assert!(lines(ListSort::Tabs)[0].2 && lines(ListSort::Tabs).iter().filter(|line| line.2).count() == 1, "the default ticks the order of the tabs, and one line only");
    let words: Vec<&str> = super::sidebar::sort_menu_lines(ListSort::Tabs).iter().map(|line| line.label).collect();
    assert_eq!(words, ["Manual", "Updated", "Created", "Title"]);
}

/// The pointer is at (`x`, `y`) of the window with no button down, and two frames are drawn: the first tells the window of the news, the second is the one that has it.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let _ = window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Where the pointer is when it is over the panes and not over the list: the window is 1000 by 700 points and the list is at the left.
const OVER_THE_PANES: (f32, f32) = (900.0, 600.0);

#[gpui_kit::test]
fn the_order_that_a_sort_gives_is_held_under_the_pointer_and_settles_when_it_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_five(cx, TITLES, [0, 60, 120, 180, 240], ListSort::Updated);
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "the tab that changed last first");
    let at = crate::probe::centre("side-tab-2").expect("the row is drawn");
    point_at(cx, handle, at);
    // The first tab is quiet for an hour now: live it would be the last. Under the pointer it stays where it is.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&FIRST].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.age(Duration::from_secs(3600)));
        workspace.update(cx, |_, cx| cx.notify());
    });
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "no change of what the rows say moves a row while the pointer is on the list");
    assert_eq!(key_order(cx, handle, &workspace), [0, 1, 2, 3, 4], "the keys count the rows as they are drawn");
    point_at(cx, handle, OVER_THE_PANES);
    assert_eq!(drawn_order(cx, handle), [1, 2, 3, 4, 0], "the list settles in the first frame after the pointer left");
}

#[gpui_kit::test]
fn a_sorted_list_has_no_place_to_move_a_tab_to_and_says_which_sort_it_is_in(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open_five(cx, TITLES, [0; 5], ListSort::Tabs);
    let (said, moves) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.describe_sidebar(cx), ws.tab_can_move(2, true, cx))
    });
    assert_eq!(moves, (true, true), "in the order of the tabs a middle row has a place up and down");
    assert!(!said.contains("  sort: "), "the list in the order of the tabs says nothing of a sort:\n{said}");
    set_sort(cx, &workspace, ListSort::Title);
    let (said, moves, strip) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.describe_sidebar(cx), ws.tab_can_move(2, true, cx), ws.tab_can_move(2, false, cx))
    });
    assert_eq!(moves, (false, false), "under a sort each row stands where the sort puts it");
    assert_eq!(strip, (true, true), "the strip along the top has the tabs' own order, and a move there stays");
    assert!(said.contains("  sort: title\n"), "the list says its sort for a script that reads the order:\n{said}");
}

#[gpui_kit::test]
fn a_tab_is_noted_once_with_the_time_it_was_first_seen_and_let_go_of_when_it_is_closed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_five(cx, TITLES, [0; 5], ListSort::Created);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.stamp_tabs()));
    let ids: Vec<u64> = workspace.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.id).collect());
    let first = workspace.read_with(cx, |ws, _| ids.iter().map(|id| ws.list.opened_of(*id)).collect::<Vec<_>>());
    assert!(first.iter().all(Option::is_some), "every tab has its time: {first:?}");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.stamp_tabs()));
    let again = workspace.read_with(cx, |ws, _| ids.iter().map(|id| ws.list.opened_of(*id)).collect::<Vec<_>>());
    assert_eq!(first, again, "a tab that was noted keeps the time it was first seen");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(1, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.list.opened_of(ids[1])), None, "a tab that was closed is let go of");
    assert!(workspace.read_with(cx, |ws, _| ws.list.opened_of(ids[0]).is_some()), "and the others are not");
}

/// A saved tab of one pane.
pub(super) fn saved_tab(pane: u32) -> TabState {
    TabState {
        root: NodeState::Leaf { pane, cwd: None },
        focused: pane,
        name: Some(format!("tab {pane}")),
        kept_with: None,
        pinned: false,
        zoomed: None,
        marks: BTreeMap::new(),
        managers: Vec::new(),
        agents: BTreeMap::new(),
        floats: Vec::new(),
        panel: None,
    }
}

/// A saved tab of two columns.
pub(super) fn two_columns(first: u32, second: u32) -> TabState {
    TabState {
        root: NodeState::Split {
            axis: AxisState::Columns,
            ratio: 0.5,
            first: Box::new(NodeState::Leaf { pane: first, cwd: None }),
            second: Box::new(NodeState::Leaf { pane: second, cwd: None }),
        },
        ..saved_tab(first)
    }
}

const LONG_AGO: u64 = 1_700_000_000;

#[gpui_kit::test]
fn a_restart_gives_each_tab_back_the_time_the_layout_names_for_its_panes(cx: &mut TestAppContext) {
    let state = State {
        server_id: 999_999,
        active: 0,
        tabs: vec![saved_tab(1), two_columns(2, 3), saved_tab(4)],
        list_tabs: vec![ListTab { panes: vec![3], section: None, opened: Some(LONG_AGO) }, ListTab { panes: vec![40], section: None, opened: Some(5) }],
        ..State::default()
    };
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let times: Vec<Option<u64>> = workspace.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| ws.list.opened_of(tab.id)).collect());
    assert_eq!(times.len(), 3);
    assert_eq!(times[1], Some(LONG_AGO), "the tab that has pane 3 has its time again, by either of its panes");
    assert!(times[0] != Some(LONG_AGO) && times[2] != Some(LONG_AGO), "no other tab has it, and a number that no tab has gives nothing: {times:?}");
    let (leaves, written) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs[1].root.leaves(), ws.state(cx).list_tabs)
    });
    let mark = written.iter().find(|mark| mark.opened == Some(LONG_AGO)).expect("the next save keeps the time");
    assert_eq!(mark.panes, leaves, "by the numbers the panes have now, as the server numbered them");
}
