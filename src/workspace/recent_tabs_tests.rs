//! The tabs by when they were in front (b3647, b3648) in a window: the list with the one in front first, the row that is lit when it opens, and a key that is held over it (the modifiers
//! of the keyboard come as the system says them, `ModifiersChanged`) that walks it and takes the lit tab when it is let go of. The order as data is in `recent_tabs.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::recent_tabs::Order;
use super::*;
use crate::palette::Command;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Capslock, Modifiers, ModifiersChangedEvent, PlatformInput, TestAppContext};

const ROW: &str = "Recently used tabs, newest first";

/// A window with four tabs, `recent 1` to `recent 4` from the left, and the person has been in the first, then the third, then the second, and the fourth is in front now:
/// the tabs by when they were in front are `recent 4`, `recent 2`, `recent 3`, `recent 1`.
fn four(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=4_u32 {
            tab_of(&mut ws, &[id], &format!("recent {id}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).unwrap();
    for at in [2, 1, 3] {
        handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(at, window, cx))).unwrap();
    }
    handle.update(cx, |_, window, cx| window.render_frame(cx)).unwrap();
    (guard, handle, view)
}

/// The keyboard's modifiers become these, as the system says it.
fn modifiers(cx: &mut TestAppContext, handle: AnyWindowHandle, now: Modifiers) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::ModifiersChanged(ModifiersChangedEvent { modifiers: now, capslock: Capslock::default() }), cx);
    })
    .expect("the window is open");
}

fn control() -> Modifiers {
    Modifiers { control: true, ..Modifiers::none() }
}

/// What the key of one end of the list does in the window: `recent_tabs_key`, which the action `RecentTabs` runs for the newest first.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, order: Order) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.recent_tabs_key(order, window, cx))).expect("the window is open");
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
}

/// The rows of the list that is open, as titles in the order they stand, and the place of the lit one; none while no list of tabs is open.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(Vec<String>, usize)> {
    let told = view.read_with(cx, |ws, cx| ws.palette.as_ref().map(|palette| palette.read(cx).describe(cx)))?;
    let mut titles = Vec::new();
    let mut lit = usize::MAX;
    for line in told.lines().filter(|line| line.starts_with("  > recent ") || line.starts_with("    recent ")) {
        if line.starts_with("  > ") {
            lit = titles.len();
        }
        titles.push(line[4..].split("  [").next().unwrap_or_default().trim_end().to_string());
    }
    Some((titles, lit))
}

fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.active)
}

fn open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.palette.is_some())
}

#[gpui_kit::test]
fn the_list_has_the_tabs_by_when_they_were_in_front_and_lights_the_one_before_this_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    run(cx, handle, &view, Command::RecentTabs);
    let (titles, lit) = listed(cx, &view).expect("the list is open");
    assert_eq!(titles, ["recent 4", "recent 2", "recent 3", "recent 1"], "the tab in front first, then the one in front before it, and so on");
    assert_eq!(lit, 1, "the tab that was in front before this one is lit: one key and a let go goes back to it");
    assert!(view.read_with(cx, |ws, cx| ws.palette.as_ref().is_some_and(|palette| palette.read(cx).is_switcher())));
    assert_eq!(front(cx, &view), 3, "nothing has moved yet");
}

/// A window of one tab. A test opens ONE window: the guard of a window is the process's lock, and a second window in the same test waits for the first one's guard for ever.
fn one_tab(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    (guard, handle, view)
}

/// Whether the one search lists a row of this title.
fn row_listed(cx: &mut TestAppContext, view: &Entity<Workspace>, title: &str) -> bool {
    view.read_with(cx, |ws, cx| ws.palette_entries(cx).iter().any(|entry| entry.title == title))
}

#[gpui_kit::test]
fn the_row_is_listed_with_two_tabs_or_more(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = four(cx);
    assert!(row_listed(cx, &view, ROW), "four tabs: the row is in the one search");
}

#[gpui_kit::test]
fn the_row_is_not_listed_with_one_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, one) = one_tab(cx);
    assert!(!row_listed(cx, &one, ROW), "one tab has no other to go to: no row");
}

#[gpui_kit::test]
fn with_one_tab_the_key_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, one) = one_tab(cx);
    key(cx, handle, &one, Order::Newest);
    assert!(!open(cx, &one));
}

#[gpui_kit::test]
fn a_key_held_to_open_it_takes_the_lit_tab_when_it_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    modifiers(cx, handle, control());
    key(cx, handle, &view, Order::Newest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(1), "the list is open on the tab before this one");
    assert_eq!(front(cx, &view), 3, "while Control is held the tab in front stays");
    modifiers(cx, handle, Modifiers::none());
    assert!(!open(cx, &view), "Control is let go of: the list is put away");
    assert_eq!(front(cx, &view), 1, "and the tab that was lit, `recent 2`, is in front");
}

#[gpui_kit::test]
fn the_same_key_again_goes_on_down_the_list_and_the_key_of_the_other_end_comes_back_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    modifiers(cx, handle, control());
    key(cx, handle, &view, Order::Newest);
    key(cx, handle, &view, Order::Newest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(2), "a second press lights the next older tab, `recent 3`");
    key(cx, handle, &view, Order::Newest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(3), "and a third the oldest, `recent 1`");
    key(cx, handle, &view, Order::Newest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(0), "a fourth goes round to the tab in front");
    key(cx, handle, &view, Order::Oldest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(3), "the key of the other end goes back up, round the top to the last row");
    key(cx, handle, &view, Order::Oldest);
    modifiers(cx, handle, Modifiers::none());
    assert_eq!(front(cx, &view), 2, "let go of on `recent 3`: that tab is in front, and no other");
}

#[gpui_kit::test]
fn escape_leaves_the_list_and_the_tab_and_the_next_let_go_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    modifiers(cx, handle, control());
    key(cx, handle, &view, Order::Newest);
    // Escape in the palette says `Dismiss`, which the window answers by putting the list away.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_palette(window, cx))).unwrap();
    assert!(!open(cx, &view));
    modifiers(cx, handle, Modifiers::none());
    assert_eq!(front(cx, &view), 3, "the tab that was in front stays in front");
    // And the hold is over: a list opened from the palette, with Control down and let go of, waits for Return.
    modifiers(cx, handle, control());
    run(cx, handle, &view, Command::RecentTabs);
    modifiers(cx, handle, Modifiers::none());
    assert!(open(cx, &view), "a list that no key opened is not taken by a key's going up");
}

#[gpui_kit::test]
fn from_the_palette_nothing_is_held_and_the_list_waits_for_return(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    run(cx, handle, &view, Command::RecentTabs);
    modifiers(cx, handle, control());
    modifiers(cx, handle, Modifiers::none());
    assert!(open(cx, &view), "no key held it: letting go of one takes nothing");
    let palette = view.read_with(cx, |ws, _| ws.palette.clone()).expect("the list is open");
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.accept(window, cx))).unwrap();
    assert!(!open(cx, &view));
    assert_eq!(front(cx, &view), 1, "Return on the lit row is the tab before this one");
}

#[gpui_kit::test]
fn the_hold_of_a_key_with_shift_is_the_hold_of_the_key_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    modifiers(cx, handle, Modifiers { control: true, shift: true, ..Modifiers::none() });
    key(cx, handle, &view, Order::Newest);
    modifiers(cx, handle, control());
    assert!(open(cx, &view), "Shift let go of with Control down: the list stays");
    modifiers(cx, handle, Modifiers::none());
    assert!(!open(cx, &view), "Control let go of: it goes");
}

#[gpui_kit::test]
fn the_oldest_first_list_is_the_same_order_with_the_other_end_lit(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    run(cx, handle, &view, Command::RecentTabsOldest);
    let (titles, lit) = listed(cx, &view).expect("the list is open");
    assert_eq!(titles, ["recent 4", "recent 2", "recent 3", "recent 1"], "the order of the rows is the same as the list of the newest first");
    assert_eq!(lit, 3, "the tab that has been out of front the longest is lit");
    assert_eq!(front(cx, &view), 3, "nothing has moved yet");
}

#[gpui_kit::test]
fn the_key_of_the_oldest_end_held_goes_up_the_list_and_takes_the_lit_tab_when_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    modifiers(cx, handle, Modifiers { control: true, shift: true, ..Modifiers::none() });
    key(cx, handle, &view, Order::Oldest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(3), "it opens on the oldest, `recent 1`");
    key(cx, handle, &view, Order::Oldest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(2), "and the same key goes up to `recent 3`");
    modifiers(cx, handle, Modifiers::none());
    assert!(!open(cx, &view));
    assert_eq!(front(cx, &view), 2, "let go of on `recent 3`: that tab is in front");
}

#[gpui_kit::test]
fn a_list_opened_from_one_end_is_walked_by_the_key_of_the_other_end_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    modifiers(cx, handle, control());
    key(cx, handle, &view, Order::Newest);
    key(cx, handle, &view, Order::Oldest);
    assert_eq!(listed(cx, &view).map(|(_, lit)| lit), Some(0), "the key of the other end undoes the step: back on the tab in front");
    modifiers(cx, handle, Modifiers::none());
    assert_eq!(front(cx, &view), 3, "taking the tab in front changes nothing");
}

#[gpui_kit::test]
fn the_oldest_first_row_is_listed_with_two_tabs_or_more(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = four(cx);
    assert!(row_listed(cx, &view, "Recently used tabs, oldest first"));
}

#[gpui_kit::test]
fn the_oldest_first_row_is_not_listed_with_one_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, one) = one_tab(cx);
    assert!(!row_listed(cx, &one, "Recently used tabs, oldest first"));
}

/// The action that a key given to `Go to recent tab` runs: it has no key of its own (`keymap/table.rs`), so the tests send the action as the keymap would.
fn go_to_recent_tab(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::GoToRecentTab), cx)).expect("the window is open");
}

#[gpui_kit::test]
fn the_action_of_go_to_recent_tab_goes_to_the_tab_before_this_one_and_a_second_one_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = four(cx);
    assert_eq!(front(cx, &view), 3);
    go_to_recent_tab(cx, handle);
    assert_eq!(front(cx, &view), 1, "the tab that was in front before this one, `recent 2`");
    go_to_recent_tab(cx, handle);
    assert_eq!(front(cx, &view), 3, "a second one goes back: two of them toggle between the last two tabs");
    go_to_recent_tab(cx, handle);
    assert_eq!(front(cx, &view), 1);
    assert!(!open(cx, &view), "it opens no list: it goes");
}

#[gpui_kit::test]
fn the_action_of_go_to_recent_tab_does_nothing_with_one_tab(cx: &mut TestAppContext) {
    let (_guard, handle, one) = one_tab(cx);
    go_to_recent_tab(cx, handle);
    assert_eq!(front(cx, &one), 0);
}
