//! The list of what goes on, in two orders (`eye_group`, `build129` t4, b677): the eye of the vertical tabs lists what the agents do, by session
//! as it always did, or with what needs the person first (`sidebar::by_need`); the order is the key's, it is the one the keys step along and the
//! one the rows are drawn in, it follows what the agents say as they say it, and the full list with the eye off is never touched by it. A right
//! press on the eye opens its menu: `Group by` over the two lines, the one in force ticked, and a line writes the key and closes the menu.
//! A window of GPUI's test platform with five tabs whose panes say how their agents are.

use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::{right_press, top_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::config::{EyeGroup, TabsLayout};
use crate::wire::{AgentState};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::small::{status as says};

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9800;

/// The five tabs, in the order of the tabs: at work, finished, asking, at work, failed. The order by need is 2 (asks), 4 (failed), 1 (finished
/// unseen), 0 and 3 (at work, in the order of the tabs).
const STATES: [AgentState; 5] = [AgentState::Working, AgentState::Done, AgentState::Waiting, AgentState::Working, AgentState::Error];

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs down the side and five tabs whose agents say `STATES`, the eye on (`activity`) and `group` as the file says it.
pub(super) fn open(cx: &mut TestAppContext, group: EyeGroup, activity: bool) -> Opened {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.eye_group = group;
        for n in 0..STATES.len() as PaneId {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.sidebar.activity = activity;
        ws
    });
    cx.update(|cx| {
        for (n, state) in STATES.iter().enumerate() {
            let terminal = workspace.read(cx).panes[&(FIRST + n as PaneId)].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(says(*state)));
            // A failure that was seen is over as far as a tab goes (`badges_as`): the tab of a failure stays a failure while nobody has looked.
            if *state == AgentState::Error {
                workspace.update(cx, |ws, _| {
                    if let Some(pane) = ws.panes.get_mut(&(FIRST + n as PaneId)) {
                        pane.attention = true;
                    }
                });
            }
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

/// The tabs, by their places, in the order the list DRAWS them from the top: read from where each row stands.
pub(super) fn drawn_order(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    drawn(cx, handle, "side-tab-");
    let mut found: Vec<(f32, usize)> = (0..STATES.len())
        .filter_map(|place| crate::probe::drawn_of(&format!("side-tab-{place}")).map(|(_, y, ..)| (y, place)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, place)| place).collect()
}

/// The order the keys count the tabs in (`listed_tabs`): down the list as it is drawn.
pub(super) fn key_order(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<usize> {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).listed_tabs(window, cx)).expect("the window is open").expect("the list is shown")
}

pub(super) fn say_now(cx: &mut TestAppContext, workspace: &Entity<Workspace>, place: usize, state: AgentState) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&(FIRST + place as PaneId)].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(says(state)));
        workspace.update(cx, |_, cx| cx.notify());
    });
}

fn set_group(cx: &mut TestAppContext, workspace: &Entity<Workspace>, group: EyeGroup) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.eye_group = group;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn five_tabs_in_mixed_states_are_listed_by_session_and_then_with_what_needs_the_person_first(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, EyeGroup::Session, true);
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "by session: the list as it always was, the tabs in order");
    assert_eq!(key_order(cx, handle, &workspace), [0, 1, 2, 3, 4]);

    set_group(cx, &workspace, EyeGroup::NeedsYou);
    let listing = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "what asks, what failed, what finished unseen, then what works in the order of the tabs; the list says:\n{listing}");
    assert_eq!(key_order(cx, handle, &workspace), [2, 4, 1, 0, 3], "the keys step along the list as it is drawn");

    set_group(cx, &workspace, EyeGroup::Session);
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "and back: the key is all that changed");
}

#[gpui_kit::test]
fn the_order_follows_what_the_agents_say_as_they_say_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, EyeGroup::NeedsYou, true);
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3]);
    // The agent of the last tab asks: it comes to the top, before the one that asked before it (the order of the tabs is the tie).
    say_now(cx, &workspace, 3, AgentState::Waiting);
    assert_eq!(drawn_order(cx, handle), [2, 3, 4, 1, 0]);
    // The first one asks: it is the first of what asks.
    say_now(cx, &workspace, 0, AgentState::Waiting);
    assert_eq!(drawn_order(cx, handle), [0, 2, 3, 4, 1]);
    // The agent that asked first is answered and works again: it goes down among what works.
    say_now(cx, &workspace, 2, AgentState::Working);
    assert_eq!(drawn_order(cx, handle), [0, 3, 4, 1, 2]);
    assert_eq!(key_order(cx, handle, &workspace), [0, 3, 4, 1, 2], "the keys follow it");
}

#[gpui_kit::test]
fn the_list_with_the_eye_off_is_the_tabs_in_order_whatever_the_key_says(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, EyeGroup::NeedsYou, false);
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "the eye is off: every tab, in the order of the tabs");
    assert_eq!(key_order(cx, handle, &workspace), [0, 1, 2, 3, 4]);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_activity(cx)));
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "with the eye on the key is what orders the list");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_activity(cx)));
    assert_eq!(drawn_order(cx, handle), [0, 1, 2, 3, 4], "and off again: the tabs in order");
}

#[gpui_kit::test]
fn a_right_press_on_the_eye_opens_group_by_with_the_two_lines_and_does_not_turn_the_eye(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, EyeGroup::Session, false);
    right_press(cx, handle, "side-eye");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "eye-menu")), "the right press opens the menu of the eye");
    // b755: the menu has the block `Keep in the list` over `Group by` now (`eye_keeps_tests.rs` pins its order and its lines). Mended to the new fact (his A858, R6, rule 8): the
    // Board's line `eye-menu-board` is the first line of the menu, over the two blocks. Mended again to the new fact: `Sort by` is a third block, under `Group by`, with a caption and four lines.
    // Mended once more to the new fact (his A1089a): the block `Keep in the list` has the switch `Past sessions` after its two filters (`eye_keeps_tests.rs` pins that block), so `eye-menu-past` is drawn.
    assert_eq!(
        drawn(cx, handle, "eye-menu"),
        [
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
            "eye-menu-sort-updated"
        ]
    );
    assert!(top_of("eye-menu-needs-you") < top_of("eye-menu-sort-heading"), "Sort by is the block under Group by");
    assert!(top_of("eye-menu-board") < top_of("eye-menu-keep-heading"), "the Board is the first line of the menu");
    assert!(top_of("eye-menu-heading") < top_of("eye-menu-session"), "Group by is the caption over the lines");
    assert!(top_of("eye-menu-session") < top_of("eye-menu-needs-you"), "Session, which is what the list is, is the first line");
    assert!(!workspace.read_with(cx, |ws, _| ws.sidebar.activity), "the right press did not turn the eye");

    // Nothing is picked: the menu goes, as with Escape, and the eye was not touched. (A left press on the eye is not pressed here: the test window
    // has no way to begin a move of the window, which the bar's empty part under the eye asks for; `eye_group_gui.sh` presses it through the app.)
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("open");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()));
    assert!(!workspace.read_with(cx, |ws, _| ws.sidebar.activity), "and the eye is as it was");
}

#[gpui_kit::test]
fn a_line_writes_the_key_and_closes_the_menu_and_the_line_in_force_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, EyeGroup::Session, true);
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
    click(cx, handle, "eye-menu", "eye-menu-needs-you");
    cx.run_until_parked();
    assert_eq!(*says.borrow(), [crate::config_edit::Pick::EyeGroup(EyeGroup::NeedsYou)], "the line says the key it writes, and nothing else is written");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "the menu goes");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.activity), "and the eye is as it was");

    // The window takes the key as the file now says it (as the shell hands the config back), and the menu says the same line is in force.
    set_group(cx, &workspace, EyeGroup::NeedsYou);
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-needs-you");
    cx.run_until_parked();
    assert_eq!(says.borrow().len(), 1, "the line that is in force writes nothing");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "though the menu goes");
    right_press(cx, handle, "side-eye");
    click(cx, handle, "eye-menu", "eye-menu-session");
    cx.run_until_parked();
    assert_eq!(says.borrow().last(), Some(&crate::config_edit::Pick::EyeGroup(EyeGroup::Session)), "the first line takes the list back to the session");
}

#[gpui_kit::test]
fn each_order_has_a_row_in_the_palette_the_one_in_force_is_checked_and_writes_nothing(cx: &mut TestAppContext) {
    use crate::palette::{Choice, Command, Show};
    let (_guard, handle, workspace) = open(cx, EyeGroup::Session, true);
    let says = std::rc::Rc::new(std::cell::RefCell::new(Vec::<crate::config_edit::Pick>::new()));
    let seen = says.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    let (by_session, by_need) = (Command::GroupActivityBySession, Command::GroupActivityByNeed);
    let offered = |cx: &mut TestAppContext, command: Command| {
        cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
    };
    let checked = |cx: &mut TestAppContext, command: Command| cx.update(|cx| workspace.read(cx).command_entry(command, &[]).show == Show::On);
    let run = |cx: &mut TestAppContext, command: Command| {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
        cx.run_until_parked();
    };
    for command in [by_session, by_need] {
        assert!(Command::ALL.contains(&command), "{command:?} is a row of the palette");
        assert!(offered(cx, command), "both orders are listed, as both lines of the funnel's menu are: {command:?}");
        assert_eq!(command.shortcut(), None, "a command of the palette alone has no key");
    }
    assert!(checked(cx, by_session) && !checked(cx, by_need), "the order in force carries the check mark");
    // The order in force writes nothing; the other writes the one key and nothing else.
    run(cx, by_session);
    assert!(says.borrow().is_empty(), "{:?}", says.borrow());
    run(cx, by_need);
    assert_eq!(*says.borrow(), [crate::config_edit::Pick::EyeGroup(EyeGroup::NeedsYou)]);
    // The window takes the key as the file now says it (as the shell hands the config back), and the check mark moves with it.
    set_group(cx, &workspace, EyeGroup::NeedsYou);
    assert!(checked(cx, by_need) && !checked(cx, by_session));
    says.borrow_mut().clear();
    run(cx, by_need);
    assert!(says.borrow().is_empty(), "the order in force again writes nothing");
    run(cx, by_session);
    assert_eq!(*says.borrow(), [crate::config_edit::Pick::EyeGroup(EyeGroup::Session)]);
}

#[test]
fn the_lines_of_the_menu_tick_the_one_in_force() {
    let lines = |group| super::sidebar::eye_menu_lines(group).iter().map(|line| (line.key, line.group, line.ticked)).collect::<Vec<_>>();
    assert_eq!(lines(EyeGroup::Session), [("eye-menu-session", EyeGroup::Session, true), ("eye-menu-needs-you", EyeGroup::NeedsYou, false)]);
    assert_eq!(lines(EyeGroup::NeedsYou), [("eye-menu-session", EyeGroup::Session, false), ("eye-menu-needs-you", EyeGroup::NeedsYou, true)]);
    let words: Vec<&str> = super::sidebar::eye_menu_lines(EyeGroup::Session).iter().map(|line| line.label).collect();
    assert_eq!(words, ["Session", "Needs you first"], "the two words of the task");
}
