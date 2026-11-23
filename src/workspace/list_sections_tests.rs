//! The sections of the list of tabs at the side (`list_sections`): the menu of a tab has a line for each section and `New section`, a new section is named in the place of its heading,
//! two presses on a heading rename it and the menu of a heading moves it up or down and takes it away, a tab let go on a heading or among the rows of a section is in that section, a heading let go
//! on another takes its place, and the sections and their tabs come back after a restart. A window of GPUI's test platform with five tabs of two projects.

use super::door_tests::{quiet_workspace, tab_of};
use super::eye_group_tests::key_order;
use super::list_sort_tests::{saved_tab, two_columns};
use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::config::{ListTab, State, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9660;
const TITLES: [&str; 5] = ["alpha", "bravo", "charlie", "delta", "echo"];

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the five tabs down the side, in two projects that they stand in turn (0, 2 and 4 in one, 1 and 3 in the other), and `sections` made in the order given.
fn open(cx: &mut TestAppContext, sections: &[&str]) -> Opened {
    let sections: Vec<String> = sections.iter().map(|name| name.to_string()).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        for (n, title) in TITLES.iter().enumerate() {
            tab_of(&mut ws, &[FIRST + n as PaneId], title, window, cx);
            ws.tabs[n].kept_with = Some(PathBuf::from(format!("/tmp/sections-project-{}", n % 2)));
        }
        ws.active = 0;
        for name in &sections {
            ws.list.add(name).expect("a new section");
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// Lets the arrivals of the frame end, then draws the frame that has what they came to.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The id of the tab at `place`.
fn id_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, place: usize) -> u64 {
    workspace.read_with(cx, |ws, _| ws.tabs[place].id)
}

/// The sections, in their order.
fn names(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    workspace.read_with(cx, |ws, _| ws.list.names().to_vec())
}

/// The section that the tab at `place` is in.
fn section_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, place: usize) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.list.section_of(ws.tabs[place].id).map(str::to_string))
}

/// Puts the tab at `place` in the section, as the window does when a tab is let go on its heading.
fn put(cx: &mut TestAppContext, workspace: &Entity<Workspace>, place: usize, section: &str) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let tab = ws.tabs[place].id;
            ws.section_put(tab, Some(section), cx);
        })
    });
}

/// What the list says of itself as text, the headings and rows from the top.
fn described(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |ws, cx| ws.describe_sidebar(cx))
}

/// The middle of the control of this name, as the last frame drew it.
fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> gpui_kit::Point<gpui_kit::Pixels> {
    let spot = spots(cx, handle, prefix).get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"));
    gpui_kit::point(gpui_kit::px(spot[0] + spot[2] * 0.5), gpui_kit::px(spot[1] + spot[3] * 0.5))
}

/// A press and its release at `position`, the second of a double press when `count` is 2.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, position: gpui_kit::Point<gpui_kit::Pixels>, count: usize) {
    cx.update_window(handle, |_, window, cx| {
        let down = MouseDownEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: count, first_mouse: false };
        window.dispatch_event(down.to_platform_input(), cx);
        let up = MouseUpEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: count };
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Two presses on the heading, as a hand makes them, and the frame that has the field.
fn press_twice(cx: &mut TestAppContext, handle: AnyWindowHandle, heading: &str) {
    let at = middle_of(cx, handle, "side-section-", heading);
    press_at(cx, handle, at, 1);
    press_at(cx, handle, at, 2);
    settle(cx, handle);
}

/// Types into the name that is being typed.
fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, text: &'static str) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.type_text(text, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// A key that goes to what has the keyboard.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_section_made_from_the_menu_of_a_tab_is_named_in_its_place_and_gathers_the_tabs_of_every_project(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[]);
    assert_eq!(key_order(cx, handle, &workspace), [0, 2, 4, 1, 3], "the list is by project as it always was");
    assert!(!described(cx, &workspace).contains("    section "), "and says nothing of sections");

    right_press(cx, handle, "side-tab-3");
    assert_eq!(drawn(cx, handle, "tab-menu-section"), ["tab-menu-section-new"], "with no section made, the menu of a tab has the one line that makes it");
    click(cx, handle, "tab-menu-section-", "tab-menu-section-new");
    settle(cx, handle);

    assert_eq!(names(cx, &workspace), ["Section"]);
    assert_eq!(section_of(cx, &workspace, 3), Some("Section".to_string()), "the tab is in the section that was made for it");
    let said = described(cx, &workspace);
    assert!(said.contains("    section Section\n"), "{said}");
    let full = workspace.read_with(cx, |ws, cx| ws.describe(cx));
    assert!(full.contains("naming: section \"Section\" as \"Section\""), "the name is asked at once, in the place of its heading:\n{full}");

    type_name(cx, handle, &workspace, "Review");
    key(cx, handle, "enter");
    assert_eq!(names(cx, &workspace), ["Review"], "Enter keeps the name that was typed over the one that was given");
    assert_eq!(section_of(cx, &workspace, 3), Some("Review".to_string()), "the tab goes with the name");
    assert!(workspace.read_with(cx, |ws, _| ws.renaming.is_none()));
    assert_eq!(key_order(cx, handle, &workspace), [3, 0, 2, 4, 1], "the section is the first group and holds the tab of the other project; the projects are what is left");
    let said = described(cx, &workspace);
    let head = said.find("    section Review\n").expect("the heading of the section");
    let rest = &said[head + 1..];
    let under = &rest[..rest.find("\n    heading").into_iter().chain(rest.find("\n    section")).min().unwrap_or(rest.len())];
    assert!(under.contains(": delta |"), "the tab stands under its heading:\n{said}");
}

#[gpui_kit::test]
fn the_menu_of_a_tab_ticks_its_section_and_a_press_on_the_ticked_line_takes_the_tab_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &["Review", "Later"]);
    put(cx, &workspace, 1, "Review");
    right_press(cx, handle, "side-tab-1");
    assert_eq!(
        drawn(cx, handle, "tab-menu-section"),
        ["tab-menu-section-0", "tab-menu-section-1", "tab-menu-section-heading", "tab-menu-section-new"],
        "a caption, a line for each section and the line that makes one"
    );
    click(cx, handle, "tab-menu-section-", "tab-menu-section-1");
    settle(cx, handle);
    assert_eq!(section_of(cx, &workspace, 1), Some("Later".to_string()), "a press on another section moves the tab there");
    right_press(cx, handle, "side-tab-1");
    click(cx, handle, "tab-menu-section-", "tab-menu-section-1");
    settle(cx, handle);
    assert_eq!(section_of(cx, &workspace, 1), None, "a press on the line of the section it is in takes it out again");
    assert_eq!(names(cx, &workspace), ["Review", "Later"], "a section stays when its tab leaves");
}

#[gpui_kit::test]
fn a_pinned_tab_and_a_tab_of_the_strip_are_not_offered_sections(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &["Review"]);
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.tabs[2].pinned = true;
        cx.notify();
    }));
    right_press(cx, handle, "side-tab-2");
    assert!(!drawn(cx, handle, "tab-menu-close").is_empty(), "the menu of the pinned tab is open");
    assert!(drawn(cx, handle, "tab-menu-section").is_empty(), "a pinned tab stays in the pinned group: no section for it");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");
    // With the tabs along the top there is no list for a section to be in.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.tabs = TabsLayout::Horizontal;
        cx.notify();
    }));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        workspace.update(cx, |ws, cx| {
            let tab = ws.tabs[1].id;
            ws.open_tab_menu(tab, gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(40.0)), window, cx);
        });
    })
    .expect("the window is open");
    assert!(!drawn(cx, handle, "tab-menu-close").is_empty(), "the menu of the tab in the strip is open");
    assert!(drawn(cx, handle, "tab-menu-section").is_empty(), "a strip has no sections");
}

#[gpui_kit::test]
fn two_presses_on_a_heading_rename_it_where_it_stands_and_a_name_that_is_taken_is_said_and_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &["Review", "Later"]);
    put(cx, &workspace, 1, "Review");
    let told = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(text) = event {
                seen.borrow_mut().push(text.clone());
            }
        })
    });
    settle(cx, handle);

    press_twice(cx, handle, "side-section-0");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.renaming.as_ref().and_then(|renaming| renaming.section.clone())), Some("Review".to_string()), "two presses open the name of that section");
    type_name(cx, handle, &workspace, "Review again");
    key(cx, handle, "escape");
    assert_eq!(names(cx, &workspace), ["Review", "Later"], "Escape leaves the name as it was");
    assert!(workspace.read_with(cx, |ws, _| ws.renaming.is_none()));

    press_twice(cx, handle, "side-section-0");
    type_name(cx, handle, &workspace, "later");
    key(cx, handle, "enter");
    assert_eq!(names(cx, &workspace), ["Review", "Later"], "the list does not tell two names of one word apart: a name that is taken is not kept");
    assert_eq!(*told.borrow(), ["A section named later is there already"], "and it is said");

    press_twice(cx, handle, "side-section-0");
    type_name(cx, handle, &workspace, "  Plan  ");
    key(cx, handle, "enter");
    assert_eq!(names(cx, &workspace), ["Plan", "Later"], "the section stands where it stood, called what was typed");
    assert_eq!(section_of(cx, &workspace, 1), Some("Plan".to_string()), "and its tab is in it");

    // A name with nothing in it is no name.
    press_twice(cx, handle, "side-section-1");
    type_name(cx, handle, &workspace, "   ");
    key(cx, handle, "enter");
    assert_eq!(names(cx, &workspace), ["Plan", "Later"]);
}

#[gpui_kit::test]
fn the_menu_of_a_heading_moves_the_section_up_and_down_and_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &["One", "Two", "Three"]);
    for (place, section) in [(0, "One"), (1, "Two"), (4, "Two"), (2, "Three")] {
        put(cx, &workspace, place, section);
    }
    assert_eq!(key_order(cx, handle, &workspace), [0, 1, 4, 2, 3], "the sections in their order, then the projects: the one tab left is in the project it was in");

    right_press(cx, handle, "side-section-1");
    assert_eq!(
        drawn(cx, handle, "section-menu"),
        ["section-menu", "section-menu-delete", "section-menu-move-down", "section-menu-move-up", "section-menu-rename"],
        "Rename, the two moves and Delete"
    );
    click(cx, handle, "section-menu-", "section-menu-move-up");
    settle(cx, handle);
    assert_eq!(names(cx, &workspace), ["Two", "One", "Three"], "Two went up");
    assert_eq!(key_order(cx, handle, &workspace), [1, 4, 0, 2, 3], "and its tabs went with it");

    // The first section has no place above: the line is shown and does nothing.
    right_press(cx, handle, "side-section-0");
    click(cx, handle, "section-menu-", "section-menu-move-up");
    settle(cx, handle);
    assert_eq!(names(cx, &workspace), ["Two", "One", "Three"], "a line with nowhere to go does not move anything");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");

    right_press(cx, handle, "side-section-1");
    click(cx, handle, "section-menu-", "section-menu-delete");
    settle(cx, handle);
    assert_eq!(names(cx, &workspace), ["Two", "Three"], "One is taken away");
    assert_eq!(section_of(cx, &workspace, 0), None, "its tab is back in its project");
    assert_eq!(key_order(cx, handle, &workspace), [1, 4, 2, 0, 3]);

    // A name that is being typed goes with its section.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_section_rename("Three", window, cx))).expect("the window is open");
    assert!(workspace.read_with(cx, |ws, _| ws.renaming.is_some()));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.section_delete("Three", cx)));
    assert!(workspace.read_with(cx, |ws, _| ws.renaming.is_none()), "a section that is gone is not named any more");
}

/// A drag from `from` to `to`, with the mouse held between, and what it sets going settled.
fn drag(cx: &mut TestAppContext, handle: AnyWindowHandle, from: gpui_kit::Point<gpui_kit::Pixels>, to: gpui_kit::Point<gpui_kit::Pixels>) {
    cx.update_window(handle, |_, window, cx| window.drag(from, to, cx)).expect("the window is open");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_tab_let_go_on_a_heading_goes_into_its_section_and_a_heading_let_go_on_another_takes_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &["One", "Two"]);
    settle(cx, handle);
    assert_eq!(key_order(cx, handle, &workspace), [0, 2, 4, 1, 3], "both sections are empty: the list shows them as places to let a tab go on");
    let (tab, heading) = (middle_of(cx, handle, "side-tab-", "side-tab-3"), middle_of(cx, handle, "side-section-", "side-section-1"));
    drag(cx, handle, tab, heading);
    assert_eq!(section_of(cx, &workspace, 3), Some("Two".to_string()), "the tab that was let go on the heading of Two is in it");
    assert_eq!(key_order(cx, handle, &workspace), [3, 0, 2, 4, 1]);

    let (second, first) = (middle_of(cx, handle, "side-section-", "side-section-1"), middle_of(cx, handle, "side-section-", "side-section-0"));
    drag(cx, handle, second, first);
    assert_eq!(names(cx, &workspace), ["Two", "One"], "a heading let go on another takes its place");
    assert_eq!(section_of(cx, &workspace, 3), Some("Two".to_string()), "and holds what it held");

    let own = middle_of(cx, handle, "side-section-", "side-section-0");
    drag(cx, handle, own, own);
    assert_eq!(names(cx, &workspace), ["Two", "One"], "a heading let go on itself changes nothing");
}

/// Where the tab with this id is among the tabs.
fn place_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, tab: u64) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|each| each.id == tab)).expect("the tab is there")
}

/// The tab `carried` is carried to the top edge of the row of the tab `target` and let go there, where a drop only moves it.
fn drop_on_edge(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, carried: u64, target: u64) {
    let (from, to) = (place_of(cx, workspace, carried), place_of(cx, workspace, target));
    let rows = spots(cx, handle, "side-tab-");
    let (from, to) = (rows[&format!("side-tab-{from}")], rows[&format!("side-tab-{to}")]);
    let start = gpui_kit::point(gpui_kit::px(from[0] + from[2] * 0.5), gpui_kit::px(from[1] + from[3] * 0.5));
    let end = gpui_kit::point(gpui_kit::px(to[0] + to[2] * 0.5), gpui_kit::px(to[1] + to[3] * 0.05));
    drag(cx, handle, start, end);
}

#[gpui_kit::test]
fn a_tab_let_go_among_the_rows_of_a_section_is_in_that_section_and_one_let_go_among_the_others_is_in_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &["Two"]);
    put(cx, &workspace, 0, "Two");
    settle(cx, handle);
    let (alpha, charlie, echo) = (id_of(cx, &workspace, 0), id_of(cx, &workspace, 2), id_of(cx, &workspace, 4));
    let in_section = |cx: &mut TestAppContext, tab: u64| workspace.read_with(cx, |ws, _| ws.list.section_of(tab).map(str::to_string));

    // Charlie is of the project of Alpha, which is in the section: it is let go at the top edge of that row.
    drop_on_edge(cx, handle, &workspace, charlie, alpha);
    assert_eq!(in_section(cx, charlie), Some("Two".to_string()), "the tab that landed among the rows of the section is in it");
    assert_eq!(in_section(cx, alpha), Some("Two".to_string()), "and the one that was there stays");

    // And one let go among the rows of no section leaves the section it was in.
    drop_on_edge(cx, handle, &workspace, charlie, echo);
    assert_eq!(in_section(cx, charlie), None, "a tab let go among the others is in none");
    assert_eq!(in_section(cx, alpha), Some("Two".to_string()), "and the section keeps the rest");
    assert_eq!(in_section(cx, echo), None);
}

const LONG_AGO: u64 = 1_700_000_000;

#[gpui_kit::test]
fn the_sections_and_the_tabs_in_them_come_back_after_a_restart(cx: &mut TestAppContext) {
    let state = State {
        server_id: 999_999,
        active: 0,
        tabs: vec![saved_tab(1), two_columns(2, 3), saved_tab(4)],
        list_tabs: vec![
            ListTab { panes: vec![3], section: Some("Review".to_string()), opened: Some(LONG_AGO) },
            ListTab { panes: vec![40], section: Some("Later".to_string()), opened: None },
            ListTab { panes: vec![4], section: Some("Gone".to_string()), opened: None },
        ],
        list_sections: vec!["Later".to_string(), "Review".to_string(), "later".to_string()],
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
    assert_eq!(names(cx, &workspace), ["Later", "Review"], "the sections come back in their order, and one that is written twice is one");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 3);
    assert_eq!(section_of(cx, &workspace, 1), Some("Review".to_string()), "the tab that has pane 3 is in its section again");
    assert_eq!(section_of(cx, &workspace, 0), None, "a tab that the file does not name is in none");
    assert_eq!(section_of(cx, &workspace, 2), None, "and a tab that names a section the file does not list is in none");
    let (leaves, written) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs[1].root.leaves(), ws.state(cx))
    });
    assert_eq!(written.list_sections, ["Later", "Review"], "the next save keeps them");
    let mark = written.list_tabs.iter().find(|mark| mark.section.as_deref() == Some("Review")).expect("and the tab in its section");
    assert_eq!(mark.panes, leaves, "by the numbers the panes have now, as the server numbered them");
}
