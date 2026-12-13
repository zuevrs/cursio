//! The tabs that `activity_idle` keeps in the list of what goes on (`build117`, t1): what the switch changes and what it leaves, the
//! hostile cases (a program that ends while its tab is looked at, ten tabs ending at once, a window that is not in front, a pane that is
//! gone), and that a window that opens again has seen nothing. The first half is `IdleTabs` as data and a clock; the second is a window of
//! GPUI's test platform with stand-in panes, whose programs are set as the terminal hears them from the system.

use super::door_tests::{quiet_workspace, tab_of};
use super::idle_tabs::{IdleTabs, RUNNING_AFTER, SEEN_AFTER};
use super::popover_kit::window;
use super::*;
use crate::sidebar::{self as model, Idle};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

fn at(secs: f32, base: Instant) -> Instant {
    base + Duration::from_secs_f32(secs)
}

/// A pane with `cargo` in front of its shell, found at `base`.
fn cargo_in(idle: &mut IdleTabs, pane: PaneId, base: Instant) {
    idle.front_of(pane, Some(("cargo", "cargo")), base);
}

#[test]
fn a_program_counts_as_going_on_once_it_has_run_for_a_few_seconds_and_never_before() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    cargo_in(&mut idle, 1, base);
    assert_eq!(idle.of_tab(&[1], base).0, Idle::Nothing, "a program that has just come is the person typing");
    assert_eq!(idle.of_tab(&[1], at(2.9, base)).0, Idle::Nothing);
    let (what, held) = idle.of_tab(&[1], base + RUNNING_AFTER);
    assert_eq!((what, held), (Idle::Running("cargo".to_string()), Some(3)));
    // It is asked again each second: the same program keeps the time it was found at, and another one begins it again.
    idle.front_of(1, Some(("cargo", "cargo")), at(10.0, base));
    assert_eq!(idle.of_tab(&[1], at(10.0, base)).1, Some(10), "the same program keeps its time");
    idle.front_of(1, Some(("make", "make")), at(10.0, base));
    assert_eq!(idle.of_tab(&[1], at(10.0, base)).0, Idle::Nothing, "another program begins it again");
    assert_eq!(idle.of_tab(&[1], at(13.0, base)).0, Idle::Running("make".to_string()));
    // Nothing in front (the shell is back) is no program.
    idle.front_of(1, None, at(14.0, base));
    assert_eq!(idle.of_tab(&[1], at(14.0, base)).0, Idle::Nothing);
}

#[test]
fn a_program_that_ended_after_it_counted_leaves_a_mark_until_it_is_seen_and_one_that_came_and_went_leaves_none() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    cargo_in(&mut idle, 1, base);
    idle.finished(1, false, at(1.0, base));
    assert_eq!(idle.of_tab(&[1], at(2.0, base)).0, Idle::Nothing, "it ran for one second: the person typed `ls`, nothing was going on");
    cargo_in(&mut idle, 2, base);
    idle.finished(2, false, at(5.0, base));
    let (what, held) = idle.of_tab(&[2], at(65.0, base));
    assert_eq!((what, held), (Idle::Ended("cargo".to_string()), Some(60)), "the mark says how long ago it ended");
    // Seen, it is gone, and the next tab is not touched.
    cargo_in(&mut idle, 3, base);
    idle.finished(3, false, at(5.0, base));
    assert!(idle.seen(&[2]));
    assert_eq!(idle.of_tab(&[2], at(66.0, base)).0, Idle::Nothing);
    assert_eq!(idle.of_tab(&[3], at(66.0, base)).0, Idle::Ended("cargo".to_string()));
    assert!(!idle.seen(&[2]), "seeing a tab that has nothing marked changes nothing");
}

#[test]
fn a_program_that_ends_while_its_tab_is_looked_at_is_seen_already() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    cargo_in(&mut idle, 1, base);
    idle.finished(1, true, at(20.0, base));
    assert_eq!(idle.of_tab(&[1], at(21.0, base)).0, Idle::Nothing);
    assert!(!idle.look(Some((7, &[1])), at(22.0, base)), "and there is nothing for a look to take off");
}

#[test]
fn ten_tabs_ending_at_once_are_ten_marks_and_the_one_that_is_looked_at_takes_only_its_own() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    for pane in 1..=10 {
        cargo_in(&mut idle, pane, base);
    }
    for pane in 1..=10 {
        idle.finished(pane, false, at(30.0, base));
    }
    let ended = |idle: &IdleTabs| (1..=10).filter(|pane| matches!(idle.of_tab(&[*pane], at(31.0, base)).0, Idle::Ended(_))).count();
    assert_eq!(ended(&idle), 10);
    // Tab 4 (panes 4 and 5) is in front: the first look begins the moment, the one a second later has seen it.
    assert!(!idle.look(Some((4, &[4, 5])), at(31.0, base)));
    assert!(!idle.look(Some((4, &[4, 5])), at(31.5, base)), "half a second is not a moment");
    assert!(idle.look(Some((4, &[4, 5])), at(31.0, base) + SEEN_AFTER), "a second is");
    assert_eq!(ended(&idle), 8, "panes 4 and 5 are seen and the other eight are not");
    // A click on the others takes them one at a time.
    for pane in [1, 2, 3, 6, 7, 8, 9, 10] {
        assert!(idle.seen(&[pane]));
    }
    assert_eq!(ended(&idle), 0);
}

#[test]
fn a_tab_that_is_looked_at_for_a_moment_needs_the_same_tab_in_front_all_the_moment_and_the_window_with_it() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    for pane in [1, 2] {
        cargo_in(&mut idle, pane, base);
        idle.finished(pane, false, at(10.0, base));
    }
    let marked = |idle: &IdleTabs, pane| idle.of_tab(&[pane], at(11.0, base)).0 != Idle::Nothing;
    // Tab 1 is in front; then tab 2 comes and the moment begins again for it.
    assert!(!idle.look(Some((1, &[1])), at(20.0, base)));
    assert!(!idle.look(Some((2, &[2])), at(20.9, base)), "the other tab begins its own moment");
    assert!(marked(&idle, 1) && marked(&idle, 2));
    // The window goes away in the middle of it: the moment is gone, and begins again with the window.
    assert!(!idle.look(None, at(21.2, base)));
    assert!(!idle.look(Some((2, &[2])), at(21.5, base)));
    assert!(marked(&idle, 2), "the time before the window left counts for nothing");
    assert!(idle.look(Some((2, &[2])), at(21.5, base) + SEEN_AFTER));
    assert!(!marked(&idle, 2) && marked(&idle, 1));
}

#[test]
fn a_new_program_in_a_pane_leaves_what_ended_there_marked_until_the_tab_is_seen() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    cargo_in(&mut idle, 1, base);
    idle.finished(1, false, at(10.0, base));
    idle.front_of(1, Some(("make", "make")), at(11.0, base));
    assert_eq!(idle.of_tab(&[1], at(12.0, base)).0, Idle::Ended("cargo".to_string()), "the new program has not run long enough to count");
    assert_eq!(idle.of_tab(&[1], at(14.0, base)).0, Idle::Running("make".to_string()), "and once it has, it is what the row says");
    idle.finished(1, false, at(20.0, base));
    assert_eq!(idle.of_tab(&[1], at(21.0, base)).0, Idle::Ended("make".to_string()), "its end is the mark now");
}

#[test]
fn what_runs_is_said_before_what_ended_and_the_longest_runner_is_the_one_a_tab_names() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    idle.front_of(1, Some(("npm", "npm")), base);
    idle.front_of(2, Some(("cargo", "cargo")), at(1.0, base));
    idle.front_of(3, Some(("make", "make")), base);
    idle.finished(3, false, at(10.0, base));
    let (what, held) = idle.of_tab(&[1, 2, 3], at(12.0, base));
    assert_eq!((what, held), (Idle::Running("npm".to_string()), Some(12)), "npm has run the longest, and what ended in pane 3 waits");
    idle.finished(1, false, at(12.0, base));
    idle.finished(2, false, at(13.0, base));
    assert_eq!(idle.of_tab(&[1, 2, 3], at(14.0, base)).0, Idle::Ended("cargo".to_string()), "the last to end is the one named");
}

#[test]
fn a_pane_that_is_gone_is_forgotten_and_the_set_that_counts_says_when_it_changes() {
    let (mut idle, base) = (IdleTabs::default(), Instant::now());
    cargo_in(&mut idle, 1, base);
    cargo_in(&mut idle, 2, base);
    assert!(!idle.counted_changed(base), "nothing counts yet, and nothing counted before");
    assert!(idle.counted_changed(base + RUNNING_AFTER), "two panes crossed the line");
    assert!(!idle.counted_changed(at(4.0, base)), "and the next look finds the same two");
    idle.forget_gone(|pane| pane != 2);
    assert!(idle.counted_changed(at(5.0, base)), "a pane that is closed leaves the set");
    assert_eq!(idle.of_tab(&[2], at(5.0, base)).0, Idle::Nothing);
    idle.clear();
    assert!(idle.is_empty(), "the switch turned off lets go of everything");
}

// ---- the window --------------------------------------------------------------------------------------------------------------------------

const FRONT: PaneId = 71;
const BEHIND: PaneId = 72;

/// A window with the vertical list's eye on, `activity_idle` as asked, and one tab for each of these panes (the first is in front).
fn tabs_with(cx: &mut TestAppContext, idle_on: bool, panes: &'static [PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for pane in panes {
            tab_of(&mut ws, &[*pane], &format!("tab {pane}"), window, cx);
        }
        ws.config.activity_idle = idle_on;
        ws.sidebar.activity = true;
        ws.active = 0;
        ws
    })
}

fn run_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, program: &str) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
    });
}

fn tick(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.idle_tick(window, cx))).expect("the window is open");
}

fn finished(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.idle_finished(pane, window, cx))).expect("the window is open");
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.click_tab(ix, gpui_kit::Modifiers::default(), false, window, cx))
    })
    .expect("the window is open");
}

fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<model::Row> {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx))
}

/// What the list of what goes on has: the places of the rows it lists.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<usize> {
    let rows = rows(cx, workspace);
    let sections = model::sections(&rows, true, &[]);
    model::top_to_bottom(&rows, &sections)
}

/// A program runs in `pane` for `secs`, as the once-a-second look finds it.
fn runs_for(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, program: &str, secs: u64) {
    run_in(cx, workspace, pane, program);
    tick(cx, handle, workspace);
    widgets::advance_clock(Duration::from_secs(secs));
    tick(cx, handle, workspace);
}

#[gpui_kit::test]
fn with_the_switch_off_a_program_that_runs_changes_nothing_in_the_list(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, false, &[FRONT, BEHIND]);
    runs_for(cx, handle, &workspace, BEHIND, "cargo", 30);
    finished(cx, handle, &workspace, BEHIND);
    run_in(cx, &workspace, BEHIND, "zsh");
    tick(cx, handle, &workspace);
    assert!(rows(cx, &workspace).iter().all(|row| row.idle == Idle::Nothing), "no row says anything of a program");
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new(), "no agent and nothing rang: the eye lists nothing, as it always did");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn with_the_switch_on_a_program_that_runs_keeps_its_tab_in_the_list_and_says_what_it_is(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    run_in(cx, &workspace, BEHIND, "cargo");
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new(), "it has only just begun");
    widgets::advance_clock(RUNNING_AFTER + Duration::from_secs(1));
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace), [1], "after a few seconds the tab goes on");
    let row = rows(cx, &workspace).remove(1);
    assert_eq!((row.idle.clone(), row.second.as_str(), row.agents), (Idle::Running("cargo".to_string()), "Running cargo", 0));
    assert_eq!(row.held, Some(4), "and how long it has run is what the age at the right has");
    assert_eq!(row.idle.status(), None, "a program that runs has no dot: nobody has told what it is at");
    // The shell comes back: the program is not in front any more and nobody looked, so the tab stays as what ended.
    finished(cx, handle, &workspace, BEHIND);
    run_in(cx, &workspace, BEHIND, "zsh");
    tick(cx, handle, &workspace);
    let row = rows(cx, &workspace).remove(1);
    assert_eq!((row.idle.clone(), row.second.as_str()), (Idle::Ended("cargo".to_string()), "Ended cargo"));
    assert_eq!(row.idle.status(), Some(mark::Status::Unseen), "it has the quiet dot of what finished unseen");
    assert_eq!(listed(cx, &workspace), [1]);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_switch_does_nothing_while_the_eye_is_off_because_every_tab_is_listed_then(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.sidebar.activity = false));
    runs_for(cx, handle, &workspace, BEHIND, "cargo", 10);
    assert!(rows(cx, &workspace).iter().all(|row| row.idle == Idle::Nothing), "the rows of the list of every tab say nothing of it");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn what_ended_in_a_tab_that_nobody_looks_at_stays_until_its_row_is_clicked(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    runs_for(cx, handle, &workspace, BEHIND, "npm", 5);
    finished(cx, handle, &workspace, BEHIND);
    run_in(cx, &workspace, BEHIND, "zsh");
    // The tab in front is another one, and a minute of looks at it do not see the tab that ended.
    for _ in 0..60 {
        widgets::advance_clock(Duration::from_secs(1));
        tick(cx, handle, &workspace);
    }
    assert_eq!(listed(cx, &workspace), [1], "it is still listed after a minute");
    assert_eq!(rows(cx, &workspace).remove(1).held, Some(60), "and the row says how long ago it ended");
    // The click sees it, takes the mark off and brings the tab to the front: it is no longer listed (nothing goes on in it).
    click(cx, handle, &workspace, 1);
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new());
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn what_ended_in_a_tab_is_seen_when_the_tab_has_been_in_front_for_a_moment(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    runs_for(cx, handle, &workspace, BEHIND, "make", 5);
    finished(cx, handle, &workspace, BEHIND);
    run_in(cx, &workspace, BEHIND, "zsh");
    assert_eq!(listed(cx, &workspace), [1]);
    // The tab comes to the front by a key: not seen at once, for a moment of looking is what sees it.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).unwrap();
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace), [1], "the moment has begun and is not over");
    widgets::advance_clock(SEEN_AFTER + Duration::from_millis(100));
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new(), "seen: nothing goes on there any more");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_program_that_ends_while_its_tab_is_in_front_leaves_nothing_but_with_the_window_away_it_does(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    runs_for(cx, handle, &workspace, FRONT, "cargo", 10);
    assert_eq!(listed(cx, &workspace), [0], "the tab in front goes on while its program runs, as any other");
    finished(cx, handle, &workspace, FRONT);
    run_in(cx, &workspace, FRONT, "zsh");
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new(), "it ended under the person's eyes: it was seen");
    // The same with the window not in front: nobody looked.
    crate::notify::pretend_active(Some(false));
    runs_for(cx, handle, &workspace, FRONT, "cargo", 10);
    finished(cx, handle, &workspace, FRONT);
    run_in(cx, &workspace, FRONT, "zsh");
    assert_eq!(listed(cx, &workspace), [0], "the window was away, so the tab in front is marked too");
    // Away, no length of time sees it; in front again, a moment does.
    for _ in 0..5 {
        widgets::advance_clock(Duration::from_secs(1));
        tick(cx, handle, &workspace);
    }
    assert_eq!(listed(cx, &workspace), [0]);
    crate::notify::pretend_active(Some(true));
    tick(cx, handle, &workspace);
    widgets::advance_clock(SEEN_AFTER + Duration::from_millis(100));
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new());
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_shell_at_its_prompt_an_agent_and_a_program_that_ended_the_pane_are_no_program_that_runs(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    run_in(cx, &workspace, BEHIND, "zsh");
    tick(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_secs(60));
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new(), "a shell at its prompt is no program");
    // An agent says how it is itself: the tab is listed for that, and its words are the agent's.
    run_in(cx, &workspace, BEHIND, "claude");
    tick(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_secs(60));
    tick(cx, handle, &workspace);
    assert!(rows(cx, &workspace).iter().all(|row| row.idle == Idle::Nothing), "a program that is an agent is no process of this switch");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn ten_tabs_that_end_together_are_ten_rows_and_a_closed_tab_leaves_no_mark_behind(cx: &mut TestAppContext) {
    const PANES: &[PaneId] = &[81, 82, 83, 84, 85, 86, 87, 88, 89, 90];
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, PANES);
    for pane in &PANES[1..] {
        run_in(cx, &workspace, *pane, "cargo");
    }
    tick(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_secs(10));
    tick(cx, handle, &workspace);
    assert_eq!(listed(cx, &workspace).len(), 9, "nine tabs run a program; the first is the one in front and has none");
    for pane in &PANES[1..] {
        finished(cx, handle, &workspace, *pane);
        run_in(cx, &workspace, *pane, "zsh");
    }
    tick(cx, handle, &workspace);
    let ended = rows(cx, &workspace).iter().filter(|row| matches!(row.idle, Idle::Ended(_))).count();
    assert_eq!(ended, 9, "nine tabs have a program that ended unseen");
    // One of them is closed: its mark goes with it at the next look, and the others are as they were.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(PANES[3], window, cx))).unwrap();
    tick(cx, handle, &workspace);
    let ended = rows(cx, &workspace).iter().filter(|row| matches!(row.idle, Idle::Ended(_))).count();
    assert_eq!(ended, 8);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_window_of_another_computer_lists_its_tabs_the_same_way(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("devbox".to_string())));
    runs_for(cx, handle, &workspace, BEHIND, "cargo", 10);
    let rows = rows(cx, &workspace);
    assert_eq!(rows[1].machine.as_deref(), Some("devbox"));
    let sections = model::sections(&rows, true, &[]);
    assert_eq!((sections.len(), sections[0].name.as_str(), model::top_to_bottom(&rows, &sections)), (1, "devbox", vec![1]));
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn turning_the_switch_off_lets_go_of_what_was_kept_and_a_new_window_has_seen_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    crate::notify::pretend_active(Some(true));
    let (guard, handle, workspace) = tabs_with(cx, true, &[FRONT, BEHIND]);
    runs_for(cx, handle, &workspace, BEHIND, "cargo", 10);
    finished(cx, handle, &workspace, BEHIND);
    assert_eq!(listed(cx, &workspace), [1]);
    let off = Config { activity_idle: false, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&off, cx)));
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new());
    assert!(cx.update(|cx| workspace.read(cx).sidebar.idle.is_empty()), "nothing is kept with the switch off");
    // A window that is made new knows nothing of what ended before (the mark is in memory only). The lock of the windows is let go first: a
    // second window asks for it again.
    drop(guard);
    let (_guard2, handle2, fresh) = tabs_with(cx, true, &[FRONT, BEHIND]);
    run_in(cx, &fresh, BEHIND, "zsh");
    tick(cx, handle2, &fresh);
    assert_eq!(listed(cx, &fresh), Vec::<usize>::new());
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_palette_command_writes_the_other_of_the_two_and_is_listed_as_on_when_it_is(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, _handle, workspace) = tabs_with(cx, false, &[FRONT]);
    let says = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Pick>::new()));
    let seen = says.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_activity_idle(cx)));
    assert_eq!(*says.borrow(), [Pick::ActivityIdle(true)], "off is turned on");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.activity_idle = true));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_activity_idle(cx)));
    assert_eq!(says.borrow().last(), Some(&Pick::ActivityIdle(false)), "on is turned off");
    // Mended to the new fact (r149): no title starts with `Toggle` (build104 t2, `palette/state_titles_tests.rs`); the row says the state a press goes to.
    // Mended again: the row is named as the Settings row and the eye menu name it (`Programs in list`).
    assert_eq!(Command::ToggleActivityIdle.title(), "Show programs in list");
    assert_eq!(Command::ToggleActivityIdle.title_while_on(), Some("Hide programs in list"));
    assert!(Command::ALL.contains(&Command::ToggleActivityIdle));
    assert_eq!(Command::ToggleActivityIdle.shortcut(), None, "a command of the palette alone has no key");
}
