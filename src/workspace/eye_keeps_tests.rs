//! The menu of the eye says what the list keeps (`build131_tab_list_computers_and_eye`, t2, b755). A right press on the eye opens `Keep in the list` over
//! `Programs that ended` and `Each busy pane` (the two filters that the list of what goes on had only as commands and as keys of the file: `activity_idle`,
//! `activity_each_process`) and, under them, `Group by` as it was; a line writes its key through the setter its command has, and the menu goes. A window of
//! GPUI's test platform with two tabs; what the window is told as the file now says it is put by hand, as the shell hands the config back.

use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::{right_press, top_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::config::{EyeGroup, TabsLayout};
use crate::config_edit::Pick;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9960;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs down the side, two tabs and the eye on, the two filters and the order as the file says them.
fn open(cx: &mut TestAppContext, idle: bool, each: bool, group: EyeGroup) -> Opened {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.eye_group = group;
        ws.config.activity_idle = idle;
        ws.config.activity_each_process = each;
        for n in 0..2 as PaneId {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.sidebar.activity = true;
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

/// What the window asks the shell to write, in order.
type Writes = Rc<RefCell<Vec<Pick>>>;

fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Writes, gpui_kit::Subscription) {
    let writes: Writes = Rc::default();
    let seen = writes.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    (writes, listening)
}

/// The window takes the keys as the file now says them, as the shell hands the config back.
fn as_the_file_says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, idle: bool, each: bool) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.activity_idle = idle;
            ws.config.activity_each_process = each;
            cx.notify();
        })
    });
}

/// What the shell does with the picks that the window said, on a file that has none of the keys: each is written as the file is edited and the file is
/// read back as the window reads it (`config/rex_rail_tests.rs` pins the writing of each key on its own).
fn the_file_after(picks: &[Pick]) -> crate::config::Config {
    let text = picks.iter().fold(String::new(), |text, pick| crate::config_edit::apply(&text, &pick.changes()).expect("the pick is written"));
    crate::config::Config::parse(&text).expect("and the file reads")
}

// Mended to the new fact (his A858, R6, rule 8): the Board's line stands over the two blocks. Mended again to the new fact: `Sort by` is a third block under `Group by`, a caption and four lines.
// Mended once more (his A1089a, rule 8): the one switch of the past sessions is the third line of the first block.
const MENU: [&str; 14] = [
    "eye-menu",
    "eye-menu-board",
    "eye-menu-each",
    "eye-menu-heading",
    "eye-menu-idle",
    "eye-menu-keep-heading",
    "eye-menu-needs-you",
    "eye-menu-past",
    "eye-menu-session",
    "eye-menu-sort-created",
    "eye-menu-sort-heading",
    "eye-menu-sort-tabs",
    "eye-menu-sort-title",
    "eye-menu-sort-updated",
];

#[gpui_kit::test]
fn the_menu_has_keep_in_the_list_over_its_three_lines_and_group_by_under_them_in_that_order(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false, false, EyeGroup::Session);
    right_press(cx, handle, "side-eye");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "eye-menu")), "the right press opens the menu of the eye");
    assert_eq!(drawn(cx, handle, "eye-menu"), MENU, "the menu, the Board's line, the three headings and the nine lines");
    let order = ["eye-menu-board", "eye-menu-keep-heading", "eye-menu-idle", "eye-menu-each", "eye-menu-past", "eye-menu-heading", "eye-menu-session", "eye-menu-needs-you"];
    for pair in order.windows(2) {
        assert!(top_of(pair[0]) < top_of(pair[1]), "{} stands over {}", pair[0], pair[1]);
    }
    // The first block is the two filters and the switch of the past sessions, and `Group by` keeps its two lines as they were.
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.activity), "the right press did not turn the eye, which was on");
}

#[gpui_kit::test]
fn a_press_on_each_keep_line_writes_its_own_key_flips_it_and_closes_the_menu_and_writes_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false, false, EyeGroup::Session);
    let (writes, _listening) = listen(cx, &workspace);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-idle");
    cx.run_until_parked();
    assert_eq!(*writes.borrow(), [Pick::ActivityIdle(true)], "`Programs that ended` writes `activity_idle`, on, and no other key");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "the menu goes, as it does with a line of `Group by`");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.activity), "and the eye is as it was");
    let file = the_file_after(&writes.borrow());
    assert!(file.activity_idle && !file.activity_each_process, "the key `activity_idle` is on in the file, and the other is not");

    as_the_file_says(cx, &workspace, true, false);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-each");
    cx.run_until_parked();
    assert_eq!(*writes.borrow(), [Pick::ActivityIdle(true), Pick::ActivityEachProcess(true)], "`Each busy pane` writes `activity_each_process`, on");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()));
    let file = the_file_after(&writes.borrow());
    assert!(file.activity_idle && file.activity_each_process, "both keys are on in the file after the two presses");

    // With both on in the file the same lines turn them off again, and each its own.
    as_the_file_says(cx, &workspace, true, true);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-idle");
    cx.run_until_parked();
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-each");
    cx.run_until_parked();
    assert_eq!(
        writes.borrow()[2..],
        [Pick::ActivityIdle(false), Pick::ActivityEachProcess(false)],
        "a line that is ticked turns its filter off, the other is not touched"
    );
    assert!(workspace.read_with(cx, |ws, _| ws.config.eye_group == EyeGroup::Session), "the order is not touched by any of them");
    let file = the_file_after(&writes.borrow());
    assert!(!file.activity_idle && !file.activity_each_process, "and the file has both keys off again");
    assert!(file.eye_group == EyeGroup::Session, "and the order key is the default of a file that never said it");
}

#[gpui_kit::test]
fn a_group_by_line_still_writes_the_order_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, true, true, EyeGroup::Session);
    let (writes, _listening) = listen(cx, &workspace);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-needs-you");
    cx.run_until_parked();
    assert_eq!(*writes.borrow(), [Pick::EyeGroup(EyeGroup::NeedsYou)], "the two filters are on and a `Group by` line writes the order only");
    let file = the_file_after(&writes.borrow());
    assert!(file.eye_group == EyeGroup::NeedsYou && !file.activity_idle && !file.activity_each_process, "the file has the order and neither filter key");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()));
    // The line that is in force writes nothing, as it did.
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-session");
    cx.run_until_parked();
    assert_eq!(writes.borrow().len(), 1, "`Session` is in force: it writes nothing: {:?}", writes.borrow().len());
}

#[test]
fn the_keep_lines_say_their_words_by_their_probe_names_and_tick_what_is_on_and_the_archived_line_comes_only_where_it_has_a_use() {
    use super::sidebar::{keep_lines, Keep};
    let lines = |idle, each, past, archived| keep_lines(idle, each, past, archived).iter().map(|line| (line.key, line.label, line.keep, line.ticked)).collect::<Vec<_>>();
    assert_eq!(
        lines(false, false, true, None),
        [
            ("eye-menu-idle", "Programs that ended", Keep::Idle, false),
            ("eye-menu-each", "Each busy pane", Keep::Each, false),
            ("eye-menu-past", "Past sessions", Keep::Past, true),
        ],
        "the words of the task, the names of the task, the past sessions on at the defaults and nothing else ticked"
    );
    let ticks = |idle, each, past, archived| keep_lines(idle, each, past, archived).iter().map(|line| line.ticked).collect::<Vec<_>>();
    assert_eq!(ticks(true, false, true, None), [true, false, true]);
    assert_eq!(ticks(false, true, true, None), [false, true, true]);
    assert_eq!(ticks(true, true, false, None), [true, true, false]);
    // The line `Show archived` is under the others where some sessions are put away or while it is on, and it is ticked as the switch is.
    assert_eq!(lines(false, false, true, Some(false)).last(), Some(&("eye-menu-archived", "Show archived", Keep::Archived, false)));
    assert_eq!(ticks(false, false, true, Some(true)), [false, false, true, true]);
    // With the past sessions out there is nothing to list the archived ones among, and the caller gives none.
    assert_eq!(ticks(false, false, false, None).len(), 3);
}

#[test]
fn the_tip_of_the_eye_keeps_its_two_parts_and_tells_of_the_menu_under_the_one_that_has_a_second_line() {
    for on in [false, true] {
        let hint = super::sidebar::eye_tip_hint(on);
        let (first, menu) = hint.split_once(". ").expect("a line about the eye, and a line about its menu");
        assert_eq!(menu, "Right-click: what the list keeps and how it is ordered");
        assert_eq!(first, if on { "Back to all the tabs, a line each" } else { "List only the tabs with an agent in them, and how each is" }, "the tip's own line is what it was");
    }
}
