//! The capsule of Back and Forward in a window (`nav_buttons.rs`, b4145): it is drawn only while the switch `nav_buttons` is on, in the bar of the tabs along the top and in the head of the list of
//! the vertical tabs; a press on a half goes one place, as the keys do; a half with no place that way is dim and takes no press; a run of presses shows a badge for two seconds after the last; a
//! press that is held lists the places. The window is GPUI's test platform with the clock pinned, so a test moves the time itself. How the capsule LOOKS and how a press FEELS are not read here.

use super::popover_kit::{click, drawn, spots};
use super::sidebar_hide_tests::{Scene, listen, offered, open_with, run};
use super::*;
use crate::config::{TabsHide, TabsLayout};
use crate::config_edit::Pick;
use crate::palette::{Choice, Command};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::time::Duration;

/// A window a thousand points wide with three tabs, the tabs in the strip or in the list as `layout` says, and the switch of the capsule as `on` says.
fn open(cx: &mut TestAppContext, layout: TabsLayout, on: bool) -> Scene {
    open_with(cx, 1000.0, 3, |config| {
        config.tabs = layout;
        config.tabs_hide = TabsHide::Never;
        config.nav_buttons = on;
    })
}

/// The switch of the capsule is turned as the shell turns it once it has saved the pick.
fn turn(cx: &mut TestAppContext, view: &Entity<Workspace>, on: bool) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.nav_buttons = on;
            cx.notify();
        })
    });
}

/// The tab at `ix` is chosen by hand, which is a place.
fn visit(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Which tab is in front.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).active)
}

/// The names that the window draws that start with `nav-`: the two halves, the badge of a run, the rows of a list of places.
fn nav(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "nav-")
}

/// What the two halves were told to draw their pictures in by the last frames, `(back, forward)`: it tells a half that is dim from one that is not, and no colour is named.
fn inks(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (Hsla, Hsla) {
    crate::controls::forget_pictures();
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    let told = crate::controls::pictures_drawn();
    let of = |name: &str| told.get(name).map(|(ink, _)| *ink).unwrap_or_else(|| panic!("{name} told no ink; the buttons that did: {:?}", told.keys().collect::<Vec<_>>()));
    (of("nav-back"), of("nav-forward"))
}

/// The pointer goes down on the middle of the control of this name and stays there; where it went down is given back.
fn go_down(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    spots(cx, handle, "nav-");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
    })
    .expect("the window is open");
    cx.run_until_parked();
    (x, y)
}

/// The pointer is let go at this point.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Time passes for the window's own clock and for the executor, which is what a timer of the window waits on.
fn pass(cx: &mut TestAppContext, time: Duration) {
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn with_the_switch_off_neither_half_is_drawn_and_turned_on_both_are_in_the_bar_and_in_the_head_of_the_list(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_held, handle, view) = open(cx, layout, false);
        assert!(nav(cx, handle).is_empty(), "{layout:?}: a window at rest draws no capsule: {:?}", nav(cx, handle));
        turn(cx, &view, true);
        assert_eq!(nav(cx, handle), ["nav-back", "nav-forward"], "{layout:?}: the switch brings both halves");
        turn(cx, &view, false);
        assert!(nav(cx, handle).is_empty(), "{layout:?}: and takes both away");
    }
}

#[gpui_kit::test]
fn a_press_on_a_half_goes_one_place_as_the_keys_do_and_a_half_with_no_place_that_way_takes_no_press(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    click(cx, handle, "nav-", "nav-back");
    click(cx, handle, "nav-", "nav-forward");
    assert_eq!(front(cx, &view), 0, "a window that has been nowhere has no place either way, and a press on a half goes nowhere");
    visit(cx, handle, &view, 1);
    visit(cx, handle, &view, 2);
    assert_eq!(front(cx, &view), 2);
    click(cx, handle, "nav-", "nav-back");
    assert_eq!(front(cx, &view), 1, "one press, one place back");
    click(cx, handle, "nav-", "nav-back");
    assert_eq!(front(cx, &view), 0);
    click(cx, handle, "nav-", "nav-back");
    assert_eq!(front(cx, &view), 0, "there is nothing before the first place");
    click(cx, handle, "nav-", "nav-forward");
    assert_eq!(front(cx, &view), 1, "forward again");
    // The key's own command goes the same list: it takes the second place, where the press of the half left it.
    run(cx, handle, &view, Command::GoForward);
    assert_eq!(front(cx, &view), 2, "the keys and the halves walk one list");
    click(cx, handle, "nav-", "nav-forward");
    assert_eq!(front(cx, &view), 2, "and nothing is after the last");
}

#[gpui_kit::test]
fn the_halves_are_dim_at_the_ends_of_the_history_and_not_between(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    let (back, forward) = inks(cx, handle);
    assert_eq!(back, forward, "a window that has been nowhere has both halves dim: they are alike");
    let dim = back;
    visit(cx, handle, &view, 1);
    let (back, forward) = inks(cx, handle);
    assert_ne!(back, dim, "at the end of the history Back has a place and is lit");
    assert_eq!(forward, dim, "and Forward has none and stays dim");
    visit(cx, handle, &view, 2);
    click(cx, handle, "nav-", "nav-back");
    let (back, forward) = inks(cx, handle);
    assert!(back != dim && forward != dim, "between the ends both halves are lit");
    click(cx, handle, "nav-", "nav-back");
    let (back, forward) = inks(cx, handle);
    assert_eq!(back, dim, "at the start of the history Back is dim");
    assert_ne!(forward, dim, "and Forward is lit");
    assert!(nav(cx, handle).contains(&"nav-back".to_string()) && nav(cx, handle).contains(&"nav-forward".to_string()), "a dim half is still drawn: it is the place of the button, not its absence");
}

#[gpui_kit::test]
fn a_run_of_presses_shows_the_count_of_its_steps_until_two_seconds_after_the_last_press(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    for ix in [1, 2, 0] {
        visit(cx, handle, &view, ix);
    }
    assert!(!nav(cx, handle).contains(&"nav-steps".to_string()), "no press, no badge: the steps of the visits are no run of the capsule's");
    let count = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).nav.buttons.walk.badge(crate::widgets::now()));
    click(cx, handle, "nav-", "nav-back");
    click(cx, handle, "nav-", "nav-back");
    assert_eq!(count(cx), Some(2), "two presses, two steps");
    assert!(nav(cx, handle).contains(&"nav-steps".to_string()), "the badge is drawn while the run goes on");
    pass(cx, Duration::from_millis(1900));
    assert!(nav(cx, handle).contains(&"nav-steps".to_string()), "still there at 1.9 s after the last press");
    click(cx, handle, "nav-", "nav-forward");
    assert_eq!(count(cx), Some(3), "a press within two seconds goes on the run");
    pass(cx, Duration::from_millis(1900));
    assert!(nav(cx, handle).contains(&"nav-steps".to_string()), "and the two seconds are counted from that press");
    pass(cx, Duration::from_millis(200));
    assert!(!nav(cx, handle).contains(&"nav-steps".to_string()), "the badge is gone two seconds after the last press");
    assert_eq!(count(cx), None);
    click(cx, handle, "nav-", "nav-back");
    assert_eq!(count(cx), Some(1), "a press after that begins a run of its own");
}

#[gpui_kit::test]
fn a_press_that_is_held_lists_the_places_nearest_first_and_a_row_goes_to_its_place(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    for ix in [1, 2] {
        visit(cx, handle, &view, ix);
    }
    // A short press lists nothing: it is a step.
    let at = go_down(cx, handle, "nav-back");
    let_go(cx, handle, at);
    assert_eq!(front(cx, &view), 1, "a press that is let go at once is one step");
    assert!(!nav(cx, handle).iter().any(|name| name.starts_with("nav-menu-")), "and opens no list");
    visit(cx, handle, &view, 2);
    // Held for the time of a hold the press is no step: it opens the list, the nearest place first, and a row goes to its place.
    let at = go_down(cx, handle, "nav-back");
    pass(cx, Duration::from_millis(500));
    let rows = cx.update(|cx| view.read(cx).nav_rows(false, cx));
    assert_eq!(rows.iter().map(|(_, name, _)| name.as_str()).collect::<Vec<_>>(), ["tab 1", "tab 0"], "the places before this one, the nearest first");
    // The numbers are the places' own in the history, which begins with whatever the window noted before the test made its tabs: only that the nearer place has the greater one is the list's.
    assert!(rows[0].0 > rows[1].0, "the nearest place is the latest in the history");
    assert_eq!(nav(cx, handle).iter().filter(|name| name.starts_with("nav-menu-")).count(), rows.len(), "a row for each place, drawn");
    let_go(cx, handle, at);
    assert_eq!(front(cx, &view), 2, "the end of the press that opened the list goes nowhere");
    click(cx, handle, "nav-menu-", "nav-menu-1");
    assert_eq!(front(cx, &view), 0, "the second row is the second place back: the first tab");
    assert!(!nav(cx, handle).iter().any(|name| name.starts_with("nav-menu-")), "the list is gone once a row is picked");
    assert_eq!(cx.update(|cx| view.read(cx).nav_rows(true, cx).len()), 2, "and the places it passed are ahead now, for Forward to list");
}

#[gpui_kit::test]
fn a_half_with_no_place_that_way_lists_nothing_when_it_is_held(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    let at = go_down(cx, handle, "nav-back");
    pass(cx, Duration::from_millis(500));
    assert!(!nav(cx, handle).iter().any(|name| name.starts_with("nav-menu-")), "there are no places to list");
    let_go(cx, handle, at);
    assert_eq!(front(cx, &view), 0);
}

#[gpui_kit::test]
fn the_palette_command_flips_the_switch_and_says_the_state_it_goes_to(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, false);
    let picks = listen(cx, &view);
    let title = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::NavButtons)).map(|entry| entry.title))
    };
    assert!(offered(cx, &view, Command::NavButtons), "the command is in the palette");
    assert_eq!(title(cx).as_deref(), Some(Command::NavButtons.title()), "the buttons are away, so it offers to show them");
    run(cx, handle, &view, Command::NavButtons);
    assert_eq!(*picks.borrow(), [Pick::NavButtons(true)], "a press asks the shell to save the switch on, as the switch of Settings does");
    turn(cx, &view, true);
    assert_eq!(title(cx).as_deref(), Command::NavButtons.title_while_on(), "while they are drawn it offers to hide them");
    run(cx, handle, &view, Command::NavButtons);
    assert_eq!(*picks.borrow(), [Pick::NavButtons(true), Pick::NavButtons(false)]);
}
