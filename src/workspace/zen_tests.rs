//! Zen mode in a window (`zen.rs`): one view over the whole window, the chrome put away and put back as it was, and the ways out. The window is GPUI's test platform and the panes are
//! stand-ins, as in the other window tests of the workspace; the keys go through the app's own key map.

use super::float_window_tests::{open, run};
use super::tab_select_tests::{keyboard_in_the_thread, thread_at_work};
use super::zen::{Zen, ESCAPE_TWICE};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

/// The panes that the tab in front drew in the last frame, in order of their numbers.
fn drawn(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    let mut ids: Vec<PaneId> = cx.update(|cx| workspace.read(cx).layout.panes.iter().map(|(id, _)| *id).collect());
    ids.sort_unstable();
    ids
}

fn in_zen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).zen_on())
}

fn toggle(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.run_command(Command::ZenMode, window, cx));
}

/// The room the window gives what is not the panes, in a window this wide.
#[derive(Debug, PartialEq)]
struct Room {
    list: f32,
    files: f32,
    one_row: bool,
}

fn room_of(ws: &Workspace, width: f32) -> Room {
    Room { list: ws.side_width(width), files: ws.files_dock(width), one_row: ws.one_row(width) }
}

/// The keyboard is in pane `id`, as it is in use, so that a key goes by the pane's path to the window's keys.
fn keyboard_in(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    run(cx, handle, workspace, move |ws, window, cx| ws.focus_pane(id, window, cx));
}

#[gpui_kit::test]
fn zen_keeps_the_pane_that_has_the_keyboard_and_the_view_follows_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2, 3]]);
    assert_eq!(drawn(cx, &workspace), [1, 2, 3], "the tab shows all its panes before Zen");
    toggle(cx, handle, &workspace);
    assert!(in_zen(cx, &workspace));
    assert_eq!(drawn(cx, &workspace), [1], "Zen shows the pane that has the keyboard and no other");
    keyboard_in(cx, handle, &workspace, 2);
    assert_eq!(drawn(cx, &workspace), [2], "the keyboard went to pane 2, and the one view went with it");
    toggle(cx, handle, &workspace);
    assert!(!in_zen(cx, &workspace));
    assert_eq!(drawn(cx, &workspace), [1, 2, 3], "leaving Zen gives the panes back");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[0].zoomed), None, "and the tab is not left zoomed");
}

#[gpui_kit::test]
fn a_tab_of_one_pane_has_nothing_to_hold_and_zen_still_goes_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1]]);
    toggle(cx, handle, &workspace);
    assert!(in_zen(cx, &workspace));
    assert_eq!(drawn(cx, &workspace), [1]);
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[0].zoomed), None, "a lone pane is not zoomed: there is nothing to put away");
    toggle(cx, handle, &workspace);
    assert!(!in_zen(cx, &workspace));
}

#[gpui_kit::test]
fn zen_puts_away_the_list_and_the_panels_and_brings_them_back_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    run(cx, handle, &workspace, |ws, _, cx| {
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.files.open = true;
        cx.notify();
    });
    let width = 1400.0;
    let room = |cx: &mut TestAppContext| cx.update(|cx| room_of(workspace.read(cx), width));
    let before = room(cx);
    assert!(before.list > 0.0 && before.files > 0.0, "the list and the Files panel have room before Zen: {before:?}");
    toggle(cx, handle, &workspace);
    let inside = room(cx);
    assert_eq!((inside.list, inside.files), (0.0, 0.0), "Zen leaves none of them any room");
    #[cfg(not(windows))]
    assert!(inside.one_row, "a window of a Mac is drawn in one row in Zen, so the bar is not drawn");
    toggle(cx, handle, &workspace);
    assert_eq!(room(cx), before, "and leaving Zen gives each back what it had");
}

#[gpui_kit::test]
fn what_a_tab_had_zoomed_is_what_is_saved_while_zen_holds_it_and_what_it_gets_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2, 3]]);
    let held = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).tabs[0].zoomed);
    let saved = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).state(cx).tabs[0].zoomed);
    // A tab that has nothing zoomed: what Zen holds is not what the file keeps.
    keyboard_in(cx, handle, &workspace, 1);
    toggle(cx, handle, &workspace);
    assert_eq!(held(cx), Some(1), "Zen holds the pane that has the keyboard");
    assert_eq!(saved(cx), None, "a window that is closed in Zen opens with all its panes, as the tab had them");
    toggle(cx, handle, &workspace);
    assert_eq!(held(cx), None);
    // A tab with a pane zoomed, and the keyboard in it.
    run(cx, handle, &workspace, |ws, _, _| ws.tabs[0].zoomed = Some(2));
    keyboard_in(cx, handle, &workspace, 2);
    toggle(cx, handle, &workspace);
    assert_eq!(saved(cx), Some(2), "a window that is closed in Zen is saved with the zoom the tab had, and opens as it was");
    toggle(cx, handle, &workspace);
    assert_eq!(held(cx), Some(2), "the tab has its own zoom back");
    // The keyboard goes to another pane while Zen holds the view: the zoom on the first one is let go of, as it is outside Zen.
    toggle(cx, handle, &workspace);
    keyboard_in(cx, handle, &workspace, 3);
    assert_eq!(held(cx), Some(3), "the one view went with the keyboard");
    assert_eq!(saved(cx), None, "and the zoom on pane 2 is not saved over a keyboard that is in pane 3");
    toggle(cx, handle, &workspace);
    assert_eq!(held(cx), None, "leaving Zen shows all the panes, with the keyboard in the one it went to");
}

#[gpui_kit::test]
fn the_key_of_the_command_goes_in_and_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    keyboard_in(cx, handle, &workspace, 1);
    cx.simulate_keystrokes(handle, ZEN_KEY);
    assert!(in_zen(cx, &workspace), "the key began Zen");
    cx.simulate_keystrokes(handle, ZEN_KEY);
    assert!(!in_zen(cx, &workspace), "and the same key ended it");
}

/// The chord of the command in the keys that the window of a test binds: the table's own on every system, for a window of a test has the Mac's keys whatever system runs it
/// (`keymap::windows::windows_keys`); the key that Windows gives the command, `alt-shift-z`, is the one of `keymap/windows.rs`.
const ZEN_KEY: &str = "ctrl-cmd-z";

#[gpui_kit::test]
fn two_escapes_in_a_row_leave_and_one_alone_does_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    keyboard_in(cx, handle, &workspace, 1);
    toggle(cx, handle, &workspace);
    cx.simulate_keystrokes(handle, "escape");
    assert!(in_zen(cx, &workspace), "one Escape is the pane's own");
    cx.simulate_keystrokes(handle, "escape");
    assert!(!in_zen(cx, &workspace), "the second one, close behind the first, left Zen");
    toggle(cx, handle, &workspace);
    cx.simulate_keystrokes(handle, "escape");
    crate::widgets::advance_clock(ESCAPE_TWICE + Duration::from_millis(50));
    cx.simulate_keystrokes(handle, "escape");
    assert!(in_zen(cx, &workspace), "an Escape that comes late is a new first one, not the second");
    cx.simulate_keystrokes(handle, "a");
    cx.simulate_keystrokes(handle, "escape");
    assert!(in_zen(cx, &workspace), "a key between the two Escapes makes the next one a first again");
}

/// The first Escape of the pair is the field's own where the keyboard is in a Thread whose agent is at work: it stops the agent. It is the first of the two all the same, and the second
/// leaves Zen and is not given to the field (which would stop the agent again, or open the box that edits the last message).
#[gpui_kit::test]
fn the_escape_that_stops_an_agent_at_work_is_the_first_of_two_and_the_second_leaves_zen(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    let chat = thread_at_work(cx, handle, &workspace, 1);
    toggle(cx, handle, &workspace);
    keyboard_in_the_thread(cx, handle, &workspace, 1);
    assert!(in_zen(cx, &workspace));
    cx.simulate_keystrokes(handle, "escape");
    assert!(in_zen(cx, &workspace), "one Escape is the pane's own");
    assert_eq!(cx.update(|cx| chat.read(cx).stops_pressed()), 1, "and the field used it to stop the agent, as it does outside Zen");
    cx.simulate_keystrokes(handle, "escape");
    assert!(!in_zen(cx, &workspace), "the second, close behind the first, left Zen");
    assert_eq!(cx.update(|cx| chat.read(cx).stops_pressed()), 1, "and the field was not given it");
}

#[gpui_kit::test]
fn a_command_that_brings_the_chrome_back_ends_zen_first_so_that_it_is_seen(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    toggle(cx, handle, &workspace);
    run(cx, handle, &workspace, |ws, window, cx| ws.run_command(Command::Files, window, cx));
    assert!(!in_zen(cx, &workspace), "the Files panel cannot be shown over a window that puts it away: Zen ended");
    assert!(cx.update(|cx| workspace.read(cx).files.open), "and the panel was opened");
    // A panel that is reached another way (the key that puts the keyboard in one, a notification) is seen too.
    toggle(cx, handle, &workspace);
    assert!(in_zen(cx, &workspace));
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_sessions_panel(window, cx));
    assert!(!in_zen(cx, &workspace), "a panel that is opened is not opened behind the window's back");
    assert!(cx.update(|cx| workspace.read(cx).files.sessions.open));
}

#[gpui_kit::test]
fn the_key_of_the_list_of_tabs_is_a_way_out_of_zen_and_does_not_put_the_list_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    run(cx, handle, &workspace, |ws, _, cx| {
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        cx.notify();
    });
    toggle(cx, handle, &workspace);
    run(cx, handle, &workspace, |ws, window, cx| ws.on_toggle_tab_list(&ToggleTabList, window, cx));
    assert!(!in_zen(cx, &workspace), "the key that shows the list is a way out");
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.away), "and it does not put the list away on the way");
}

#[gpui_kit::test]
fn the_palette_offers_the_way_in_and_then_the_way_out_in_the_one_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    let row = |cx: &mut TestAppContext| {
        cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ZenMode)).map(|entry| entry.title))
    };
    let way_in = row(cx).expect("a row of the palette");
    toggle(cx, handle, &workspace);
    let way_out = row(cx).expect("the row stays while Zen is on");
    assert_ne!(way_in, way_out, "each says what a press does now");
    toggle(cx, handle, &workspace);
    assert_eq!(row(cx), Some(way_in));
}

#[test]
fn two_escapes_close_together_are_a_pair_and_a_third_begins_again() {
    let mut zen = Zen::default();
    let first = Instant::now();
    assert!(!zen.escape_at(first), "the first of a pair");
    assert!(zen.escape_at(first + ESCAPE_TWICE / 2), "the second, soon after");
    assert!(!zen.escape_at(first + ESCAPE_TWICE / 2), "a third is a new first: the pair was used up");
    assert!(!zen.escape_at(first + ESCAPE_TWICE / 2 + ESCAPE_TWICE * 2), "too late to go with the one before");
    assert!(zen.escape_at(first + ESCAPE_TWICE / 2 + ESCAPE_TWICE * 2 + Duration::from_millis(10)), "but it was a first, and the next one pairs with it");
}

#[test]
fn another_key_between_two_escapes_makes_them_two_firsts() {
    let mut zen = Zen::default();
    let at = Instant::now();
    assert!(!zen.escape_at(at));
    zen.other_key();
    assert!(!zen.escape_at(at + Duration::from_millis(10)), "the key between them broke the pair");
}

#[test]
fn what_a_tab_had_zoomed_is_kept_the_first_time_zen_holds_it_and_never_again() {
    let mut zen = Zen::default();
    assert_eq!(zen.zoom_before(7), None, "Zen has not held tab 7");
    zen.keep(7, Some(3));
    zen.keep(7, Some(9));
    zen.keep(8, None);
    assert_eq!(zen.zoom_before(7), Some(Some(3)), "what Zen holds later is not taken for what the tab had");
    assert_eq!(zen.zoom_before(8), Some(None), "a tab that showed all its panes is remembered as that");
}
