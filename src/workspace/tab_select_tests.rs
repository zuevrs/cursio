//! Choosing several tabs at once (`build96`, t3; the study's Q2, way A), through the real input path: a Cmd-click and a Shift-click on the
//! chips of the strip and on the rows of the vertical list, the x of a chosen tab and Cmd-W, Escape and a click with no key held. What is
//! chosen is read from what the frame draws (a chosen tab has a marker named `tab-select-N`, N its place), not from the window's fields.
//! The windows are of GPUI's test platform with stand-in panes (a closed session, nothing starts), one tab for each pane.

use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::right_press;
use super::popover_kit as kit;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, Modifiers, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of `count` tabs of one pane each (tab N, counting from 1, holds the pane numbered N), the first in front, drawn once, with
/// the app's keys. `projects` says which project each tab is kept with, by the place of its first tab: it decides the order of the list.
fn open(cx: &mut TestAppContext, count: u32, vertical: bool, projects: &[usize]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let projects = projects.to_vec();
    let (guard, handle, view) = kit::window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 1..=count {
            tab_of(&mut ws, &[n], &format!("tab {n}"), window, cx);
        }
        for (ix, project) in projects.iter().enumerate() {
            ws.tabs[ix].kept_with = Some(PathBuf::from(format!("/tmp/select-project-{project}")));
        }
        ws.active = 0;
        if vertical {
            ws.config.tabs = crate::config::TabsLayout::Vertical;
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        // Wide enough for the chips of the six tabs of a test to stand in the strip, whole and with room around: a chip that is cut by the
        // strip's end, or lies under the buttons at its right, is a place that a click does not reach.
        window.resize(gpui_kit::size(gpui_kit::px(1800.0), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// A click with the left button on the middle of the control of this name, with these keys held, as the mouse makes it.
fn click_with(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str, modifiers: Modifiers) {
    let mut at = None;
    for _ in 0..6 {
        kit::spots(cx, handle, prefix);
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", kit::drawn(cx, handle, prefix)));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false };
        window.dispatch_event(down.to_platform_input(), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1 };
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The tab at `ix` of the strip or the list, with `modifiers` held.
fn tab_click(cx: &mut TestAppContext, handle: AnyWindowHandle, vertical: bool, ix: usize, modifiers: Modifiers) {
    let (prefix, name) = if vertical { ("side-tab-", format!("side-tab-{ix}")) } else { ("tab-", format!("tab-{ix}")) };
    click_with(cx, handle, prefix, &name, modifiers);
}

/// The x of the tab at `ix`.
fn x_click(cx: &mut TestAppContext, handle: AnyWindowHandle, vertical: bool, ix: usize) {
    let (prefix, name) = if vertical { ("side-close-", format!("side-close-{ix}")) } else { ("tab-close-", format!("tab-close-{ix}")) };
    // The x of a row of the list is built under the pointer (`build130_tab_list_one_list`): the pointer goes onto the row first.
    if vertical {
        let (x, y) = super::tab_list_rows_tests::middle_of(cx, handle, &format!("side-tab-{ix}"));
        super::tab_list_rows_tests::point_at(cx, handle, x, y);
    }
    click_with(cx, handle, prefix, &name, Modifiers::none());
}

/// The places of the tabs that the frame draws as chosen, in order.
fn chosen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut places: Vec<usize> =
        kit::drawn(cx, handle, "tab-select-").iter().filter_map(|name| name.strip_prefix("tab-select-")?.parse().ok()).collect();
    places.sort();
    places
}

fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).active)
}

/// The panes of the tabs, in the order of the strip: what is left of the window when tabs are closed.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What the window said last on the pane of the tab in front, where an ask is put.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let id = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
    })
}

/// The ask has been read: the same press again, after this, is the answer.
fn read(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, _| ws.closing_pinned.age_for_test(Duration::from_secs(1))));
}

const NONE: Vec<usize> = Vec::new();

#[gpui_kit::test]
fn a_cmd_click_on_a_chip_chooses_it_with_the_tab_in_front_and_goes_nowhere(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, false, &[]);
    assert_eq!(chosen(cx, handle), NONE, "nothing is chosen at first");
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2], "the chip clicked, and the one in front, which wears the same fill");
    assert_eq!(front(cx, &view), 0, "no tab was gone to: the one in front is in front still");
    tab_click(cx, handle, false, 4, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2, 4], "another Cmd-click adds one more");
    assert_eq!(front(cx, &view), 0);
}

#[gpui_kit::test]
fn a_second_cmd_click_lets_a_tab_go_and_one_that_is_left_alone_is_no_choice(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = open(cx, 5, false, &[]);
    for ix in [2, 4] {
        tab_click(cx, handle, false, ix, Modifiers::command());
    }
    assert_eq!(chosen(cx, handle), vec![0, 2, 4]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 4], "the tab clicked again is let go of");
    tab_click(cx, handle, false, 4, Modifiers::command());
    assert_eq!(chosen(cx, handle), NONE, "the tab in front alone is not a choice: nothing is drawn as chosen");
}

#[gpui_kit::test]
fn a_shift_click_chooses_the_tabs_from_the_last_one_clicked_to_this_one(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 6, false, &[]);
    tab_click(cx, handle, false, 1, Modifiers::none());
    assert_eq!(front(cx, &view), 1, "a click with no key held goes to the tab");
    tab_click(cx, handle, false, 3, Modifiers::shift());
    assert_eq!(chosen(cx, handle), vec![1, 2, 3], "from the one in front, which was clicked last, to this one");
    assert_eq!(front(cx, &view), 1, "and the tab in front stays");
    tab_click(cx, handle, false, 0, Modifiers::shift());
    assert_eq!(chosen(cx, handle), vec![0, 1], "a range turns about the tab it began at: the ones beyond it go");
    tab_click(cx, handle, false, 5, Modifiers::shift());
    assert_eq!(chosen(cx, handle), vec![1, 2, 3, 4, 5]);
    // A Cmd-click then sets the place the next range turns about.
    tab_click(cx, handle, false, 3, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![1, 2, 4, 5], "the tab clicked is let go of");
}

#[gpui_kit::test]
fn a_click_with_no_key_held_lets_them_go_and_goes_to_the_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, false, &[]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2]);
    tab_click(cx, handle, false, 3, Modifiers::none());
    assert_eq!(chosen(cx, handle), NONE, "a plain click lets them all go");
    assert_eq!(front(cx, &view), 3, "and does what it always did");
}

#[gpui_kit::test]
fn escape_lets_them_go(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, false, &[]);
    press(cx, handle, "escape");
    assert_eq!(front(cx, &view), 0, "Escape with nothing chosen does nothing here");
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2]);
    press(cx, handle, "escape");
    assert_eq!(chosen(cx, handle), NONE, "Escape lets the chosen tabs go");
    assert_eq!(row(cx, &view), vec![1, 2, 3, 4, 5], "and closes nothing");
}

#[gpui_kit::test]
fn escape_puts_the_search_away_first_and_the_next_one_lets_the_chosen_tabs_go(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, false, &[]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2]);
    press(cx, handle, "cmd-shift-p");
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "the key opens the search");
    press(cx, handle, "escape");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the first Escape puts the search away");
    assert_eq!(chosen(cx, handle), vec![0, 2], "and the tabs stay chosen: the search stood over them, and one Escape does one thing");
    press(cx, handle, "escape");
    assert_eq!(chosen(cx, handle), NONE, "the next one lets them go");
}

/// Whether the window's root says that Escape is the window's first, as the field of a Thread reads it (`escape_is_the_windows`).
fn escape_is_the_windows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().any(|context| context.contains(crate::chat_ui::WINDOW_ESCAPE)))
        .expect("the window is open")
}

#[gpui_kit::test]
fn the_root_says_that_escape_is_the_windows_while_tabs_are_chosen_and_not_after_they_are_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = open(cx, 3, false, &[]);
    assert!(!escape_is_the_windows(cx, handle), "nothing is chosen: Escape is the pane's");
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert!(escape_is_the_windows(cx, handle), "with tabs chosen Escape is the window's first");
    press(cx, handle, "escape");
    assert!(!escape_is_the_windows(cx, handle), "and the pane's again once they are let go");
}

/// The pane `pane` is the Thread of an agent that is at work, and its field has the keyboard.
pub(super) fn thread_at_work(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> Entity<crate::chat_ui::ChatView> {
    use crate::chat::Event;
    let terminal = cx.update(|cx| view.read(cx).panes[&pane].terminal.clone());
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w/escape".into(), ready: true, session: Some("escape-test".into()) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ];
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    let chat = cx.update(|cx| view.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"));
    keyboard_in_the_thread(cx, handle, view, pane);
    chat
}

/// The keyboard goes to the field of the Thread in `pane`, where a pane in front has it.
pub(super) fn keyboard_in_the_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
        assert!(view.read(cx).panes[&pane].holds_keyboard(window, cx), "the keyboard is in the Thread");
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn escape_lets_the_chosen_tabs_go_and_it_is_the_next_one_that_stops_the_agent_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 3, false, &[]);
    let chat = thread_at_work(cx, handle, &view, 1);
    tab_click(cx, handle, false, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2]);
    keyboard_in_the_thread(cx, handle, &view, 1);
    assert_eq!(cx.update(|cx| chat.read(cx).stops_pressed()), 0, "nothing has stopped it yet");
    press(cx, handle, "escape");
    assert_eq!(chosen(cx, handle), NONE, "Escape lets the chosen tabs go");
    assert_eq!(cx.update(|cx| chat.read(cx).stops_pressed()), 0, "and a press that meant that does not stop the agent that works in the field that has the keyboard");
    press(cx, handle, "escape");
    assert_eq!(cx.update(|cx| chat.read(cx).stops_pressed()), 1, "the next one is the agent's");
}

/// What is up that Escape puts away, as the test reads it: the search, the line that waits for an answer, whether tabs are chosen, and how many times the agent was stopped.
fn what_stands(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, chat: &Entity<crate::chat_ui::ChatView>) -> (bool, bool, bool, u32) {
    let (search, line) = cx.update(|cx| (view.read(cx).palette.is_some(), view.read(cx).notices.waits()));
    (search, line, !chosen(cx, handle).is_empty(), cx.update(|cx| chat.read(cx).stops_pressed()))
}

/// One Escape puts away one thing, the top one first, and the agent at work is stopped by the one that no other thing wanted: the search, then the line that waits for an answer, then the
/// tabs that are chosen, then the agent.
#[gpui_kit::test]
fn escape_walks_what_is_up_one_press_for_one_thing_and_stops_the_agent_last(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 3, false, &[]);
    let chat = thread_at_work(cx, handle, &view, 1);
    tab_click(cx, handle, false, 2, Modifiers::command());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.notice_asking("Cloning example", crate::workspace::notice::Action::CancelClone(crate::gitops::clone::Cancel::default()), window, cx))
    })
    .expect("the window is open");
    press(cx, handle, "cmd-shift-p");
    assert_eq!(what_stands(cx, handle, &view, &chat), (true, true, true, 0), "the search, the line and two chosen tabs are up over an agent at work");
    let walk = [
        ((false, true, true, 0), "the first Escape put the search away and nothing under it"),
        ((false, false, true, 0), "the second put the line away and the tabs stay chosen"),
        ((false, false, false, 0), "the third let the tabs go, and the agent at work was not stopped by a press that meant that"),
        ((false, false, false, 1), "the fourth is the agent's"),
    ];
    for (n, (stands, said)) in walk.into_iter().enumerate() {
        if n == 3 {
            keyboard_in_the_thread(cx, handle, &view, 1);
        }
        press(cx, handle, "escape");
        assert_eq!(what_stands(cx, handle, &view, &chat), stands, "{said}");
    }
}

#[gpui_kit::test]
fn the_x_of_a_chosen_tab_closes_all_the_chosen_and_the_x_of_another_closes_that_one_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 6, false, &[]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    tab_click(cx, handle, false, 4, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2, 4]);
    // The x of a tab that is not among them closes it alone, and the choice stays.
    x_click(cx, handle, false, 5);
    assert_eq!(row(cx, &view), vec![1, 2, 3, 4, 5], "tab 6 went alone");
    assert_eq!(chosen(cx, handle), vec![0, 2, 4]);
    // The x of one that is, closes the lot.
    x_click(cx, handle, false, 2);
    assert_eq!(row(cx, &view), vec![2, 4], "the tabs 1, 3 and 5 are gone");
    assert_eq!(chosen(cx, handle), NONE);
}

#[gpui_kit::test]
fn cmd_w_closes_the_chosen_tabs_when_the_tab_in_front_is_among_them(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 6, false, &[]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    tab_click(cx, handle, false, 3, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2, 3]);
    press(cx, handle, "cmd-w");
    assert_eq!(row(cx, &view), vec![2, 5, 6], "the three chosen tabs are closed at once");
    assert_eq!(chosen(cx, handle), NONE);
}

/// A choice that the tab in front is not part of (it came to the front by another way than a click on the strip) is not what Cmd-W is for:
/// it closes the pane in front, as it always did, and leaves the tabs that were chosen.
#[gpui_kit::test]
fn cmd_w_closes_only_the_pane_in_front_when_that_tab_is_not_among_the_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 6, false, &[]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    tab_click(cx, handle, false, 3, Modifiers::command());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.active = 4;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    press(cx, handle, "cmd-w");
    assert_eq!(row(cx, &view), vec![1, 2, 3, 4, 6], "only the pane in front went (tab 5)");
}

#[gpui_kit::test]
fn a_locked_tab_among_the_chosen_asks_once_for_the_lot_and_the_second_press_closes_them(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, false, &[0, 1, 1, 0, 0]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.set_project_locked(PathBuf::from("/tmp/select-project-1"), true, cx)))
        .expect("the window is open");
    tab_click(cx, handle, false, 1, Modifiers::command());
    tab_click(cx, handle, false, 3, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 1, 3]);
    x_click(cx, handle, false, 3);
    assert_eq!(row(cx, &view).len(), 5, "the first press asks and closes nothing");
    assert_eq!(said(cx, &view).as_deref(), Some("Close 3 tabs, 1 of them pinned or locked? Do it again to confirm"));
    read(cx, &view);
    x_click(cx, handle, false, 3);
    assert_eq!(row(cx, &view), vec![3, 5], "the second press closes the three");
}

#[gpui_kit::test]
fn a_chosen_tab_that_ends_by_itself_leaves_the_choice_and_one_that_is_left_alone_is_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, false, &[]);
    tab_click(cx, handle, false, 2, Modifiers::command());
    tab_click(cx, handle, false, 4, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2, 4]);
    // The program of tab 3 ends: the window closes its pane, and the tab with it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_pane_by_id(3, window, cx))).expect("the window is open");
    assert_eq!(row(cx, &view), vec![1, 2, 4, 5]);
    assert_eq!(chosen(cx, handle), vec![0, 3], "the two that are left: tabs 1 and 5, now at 0 and 3");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_pane_by_id(5, window, cx))).expect("the window is open");
    assert_eq!(chosen(cx, handle), NONE, "one that is left alone is no choice");
}

#[gpui_kit::test]
fn in_the_list_a_cmd_click_and_a_shift_click_choose_rows_and_a_range_follows_the_list_and_not_the_numbers(cx: &mut TestAppContext) {
    // The tabs 0, 2 and 4 are of one project and 1 and 3 of another: the list shows 0, 2, 4, then 1, 3.
    let (_guard, handle, view, _clock) = open(cx, 5, true, &[0, 1, 0, 1, 0]);
    tab_click(cx, handle, true, 3, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 3], "a Cmd-click on a row chooses it with the tab in front");
    assert_eq!(front(cx, &view), 0);
    tab_click(cx, handle, true, 3, Modifiers::command());
    assert_eq!(chosen(cx, handle), NONE);
    tab_click(cx, handle, true, 4, Modifiers::shift());
    assert_eq!(chosen(cx, handle), vec![0, 2, 4], "from the tab in front to this one, as the list shows them: the tabs 1 and 3 are further down");
    tab_click(cx, handle, true, 2, Modifiers::none());
    assert_eq!(chosen(cx, handle), NONE);
    assert_eq!(front(cx, &view), 2);
}

#[gpui_kit::test]
fn in_the_list_the_x_of_a_chosen_row_closes_all_the_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 5, true, &[]);
    tab_click(cx, handle, true, 2, Modifiers::command());
    tab_click(cx, handle, true, 3, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2, 3]);
    x_click(cx, handle, true, 3);
    assert_eq!(row(cx, &view), vec![2, 5]);
    assert_eq!(chosen(cx, handle), NONE);
}

// ---- the menu of the chosen tabs (b4161) ----

/// The menu that is up is put away, so that the next right press is on the tabs and not on it.
fn put_menu_away(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.menu = None;
            cx.notify();
        })
    });
}

/// The panes of the tabs that are muted, in the order of the tabs.
fn muted_panes(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs.iter().filter(|tab| ws.muted.is(tab.id)).map(|tab| tab.focused).collect()
    })
}

/// A window of six tabs (or five, with `projects`) with the tab in front and the ones at the places 2 and 3 chosen.
fn three_chosen(cx: &mut TestAppContext, vertical: bool, count: u32, projects: &[usize]) -> Opened {
    let opened = open(cx, count, vertical, projects);
    tab_click(cx, opened.1, vertical, 2, Modifiers::command());
    tab_click(cx, opened.1, vertical, 3, Modifiers::command());
    assert_eq!(chosen(cx, opened.1), vec![0, 2, 3], "three tabs are chosen: the one in front and the two clicked");
    opened
}

/// A right press on the tab at `ix` of the strip, and the lines the menu that comes up has.
fn menu_of_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, vertical: bool, ix: usize) -> Vec<String> {
    right_press(cx, handle, &if vertical { format!("side-tab-{ix}") } else { format!("tab-{ix}") });
    kit::drawn(cx, handle, "tab-menu-")
}

#[gpui_kit::test]
fn the_menu_of_a_chosen_tab_is_the_menu_of_the_group_and_the_menu_of_another_tab_is_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = three_chosen(cx, false, 6, &[]);
    let lines = menu_of_tab(cx, handle, false, 2);
    for line in ["tab-menu-mute", "tab-menu-move-left", "tab-menu-move-right", "tab-menu-into-front", "tab-menu-close"] {
        assert!(lines.contains(&line.to_string()), "the menu of the group has {line}: {lines:?}");
    }
    for line in ["tab-menu-rename", "tab-menu-pin", "tab-menu-mark", "tab-menu-close-others", "tab-menu-close-after"] {
        assert!(!lines.contains(&line.to_string()), "{line} is for one tab and the menu is for three: {lines:?}");
    }
    assert_eq!(chosen(cx, handle), vec![0, 2, 3], "opening the menu left the choice as it was");
    // The tab at 4 is not one of them: its menu is its own.
    put_menu_away(cx, &view);
    let lines = menu_of_tab(cx, handle, false, 4);
    assert!(lines.contains(&"tab-menu-rename".to_string()) && lines.contains(&"tab-menu-close-others".to_string()), "a tab that is not chosen has the usual menu: {lines:?}");
}

#[gpui_kit::test]
fn mute_in_the_menu_of_the_chosen_mutes_all_of_them_and_the_line_then_lets_them_speak_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = three_chosen(cx, false, 6, &[]);
    // One of the three is muted already: the line is still `Mute`, for the other two.
    cx.update(|cx| view.update(cx, |ws, cx| ws.set_tab_muted(ws.tabs[2].id, true, cx)));
    assert_eq!(muted_panes(cx, &view), vec![3]);
    let lines = menu_of_tab(cx, handle, false, 3);
    assert!(lines.contains(&"tab-menu-mute".to_string()) && !lines.contains(&"tab-menu-unmute".to_string()), "not all of them are muted: {lines:?}");
    kit::click(cx, handle, "tab-menu-", "tab-menu-mute");
    assert_eq!(muted_panes(cx, &view), vec![1, 3, 4], "the three chosen tabs are muted, and no other");
    assert_eq!(chosen(cx, handle), vec![0, 2, 3], "and they are still chosen");
    // All three are muted: the line is `Unmute` and lets the three speak.
    let lines = menu_of_tab(cx, handle, false, 0);
    assert!(lines.contains(&"tab-menu-unmute".to_string()) && !lines.contains(&"tab-menu-mute".to_string()), "all of them are muted: {lines:?}");
    kit::click(cx, handle, "tab-menu-", "tab-menu-unmute");
    assert!(muted_panes(cx, &view).is_empty(), "nobody is muted");
}

#[gpui_kit::test]
fn the_move_lines_of_the_menu_of_the_chosen_move_them_as_one_block_and_the_tab_in_front_stays_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = three_chosen(cx, false, 6, &[]);
    assert_eq!(row(cx, &view), vec![1, 2, 3, 4, 5, 6]);
    // Right: the tabs 1, 3 and 4 gather and go one place past the tab that stood after the last of them; the order they had is kept.
    menu_of_tab(cx, handle, false, 2);
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-right");
    assert_eq!(row(cx, &view), vec![2, 5, 1, 3, 4, 6], "the three went right as one block, the others kept their order");
    assert_eq!(front(cx, &view), 2, "the tab that was in front is in front still, where it stands now");
    assert_eq!(chosen(cx, handle), vec![2, 3, 4], "and the same three tabs are chosen");
    // Left: the block of three stands side by side, and goes back one place.
    menu_of_tab(cx, handle, false, 3);
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-left");
    assert_eq!(row(cx, &view), vec![2, 1, 3, 4, 5, 6]);
    assert_eq!(front(cx, &view), 1);
}

#[gpui_kit::test]
fn a_group_at_the_start_of_the_strip_has_no_place_to_go_left_and_the_line_moves_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, 6, false, &[]);
    tab_click(cx, handle, false, 1, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 1]);
    let lines = menu_of_tab(cx, handle, false, 1);
    assert!(lines.contains(&"tab-menu-move-left".to_string()), "the line is there: {lines:?}");
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-left");
    assert_eq!(row(cx, &view), vec![1, 2, 3, 4, 5, 6], "the two are the first of the row: nothing moved");
    put_menu_away(cx, &view);
    // The other way they have a place, and the one in front is the first of them still.
    menu_of_tab(cx, handle, false, 0);
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-right");
    assert_eq!(row(cx, &view), vec![3, 1, 2, 4, 5, 6]);
    assert_eq!(front(cx, &view), 1);
}

#[gpui_kit::test]
fn move_into_current_tab_in_the_menu_of_the_chosen_puts_every_other_chosen_tab_into_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = three_chosen(cx, false, 6, &[]);
    menu_of_tab(cx, handle, false, 3);
    kit::click(cx, handle, "tab-menu-", "tab-menu-into-front");
    assert_eq!(row(cx, &view), vec![1, 2, 5, 6], "the tabs 3 and 4 are one with the tab in front, the others stand as they stood");
    assert_eq!(front(cx, &view), 0);
    let panes = cx.update(|cx| {
        let mut panes = view.read(cx).tabs[0].root.leaves();
        panes.sort_unstable();
        panes
    });
    assert_eq!(panes, vec![1, 3, 4], "every pane of the three tabs is in the tab in front: none was closed and none is twice");
    assert_eq!(chosen(cx, handle), NONE, "what is left of the choice is one tab, which is no choice");
}

#[gpui_kit::test]
fn close_in_the_menu_of_the_chosen_closes_all_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = three_chosen(cx, false, 6, &[]);
    menu_of_tab(cx, handle, false, 2);
    kit::click(cx, handle, "tab-menu-", "tab-menu-close");
    assert_eq!(row(cx, &view), vec![2, 5, 6], "the three chosen tabs are closed at once, as Cmd-W does");
    assert_eq!(chosen(cx, handle), NONE);
}

#[gpui_kit::test]
fn in_the_list_the_menu_of_the_chosen_says_up_and_down_and_moves_the_rows_of_a_project_as_one_block(cx: &mut TestAppContext) {
    // The tabs 0, 2 and 4 are of one project and 1 and 3 of another: the list shows 0, 2, 4, then 1, 3.
    let (_guard, handle, view, _clock) = open(cx, 5, true, &[0, 1, 0, 1, 0]);
    tab_click(cx, handle, true, 2, Modifiers::command());
    assert_eq!(chosen(cx, handle), vec![0, 2]);
    let lines = menu_of_tab(cx, handle, true, 2);
    assert!(lines.contains(&"tab-menu-move-up".to_string()) && lines.contains(&"tab-menu-move-down".to_string()), "up and down in the list: {lines:?}");
    assert!(!lines.contains(&"tab-menu-move-left".to_string()), "and not the words of the strip: {lines:?}");
    // Up: they are the first rows of their project and have no place; nothing moves.
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-up");
    assert_eq!(row(cx, &view), vec![1, 2, 3, 4, 5]);
    put_menu_away(cx, &view);
    // Down: the two rows go below the project's last row, and the other project's rows stay where they are.
    menu_of_tab(cx, handle, true, 2);
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-down");
    assert_eq!(row(cx, &view), vec![5, 2, 1, 4, 3], "the two rows of the project went down one place, the tabs of the other project did not move");
    assert_eq!(front(cx, &view), 2, "the tab in front is in front still");
}
