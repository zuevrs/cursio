//! The window with no tab (`empty_window.rs`, t4 of `build65_tabs_park_splits_dnd`): the last tab is closed and the window stays with one button;
//! the button, Cmd-T and the palette each open a tab again; the saved state of such a window has no tab, and the frames that are drawn on the
//! way (a window with nothing in front used to be a frame that was asked for only a moment before the app ended) do not panic.

use super::door_tests::{quiet_workspace, tab_of};
use super::empty_window::{empty_keys, ripple_pace, RIPPLE, RIPPLE_REACH};
use super::popover_kit::{click, drawn, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab of one pane (id 1), drawn once. The key map is the app's own.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The last tab is closed the way the window closes it, and the window is told that it is empty, as the shell tells it.
fn close_the_last_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

#[gpui_kit::test]
fn the_last_tab_closed_leaves_a_window_that_says_there_is_no_terminal_and_has_one_button(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert!(drawn(cx, handle, "empty-").is_empty(), "a window with a tab has none of it");
    close_the_last_tab(cx, handle, &view);
    assert_eq!(tabs(cx, &view), 0);
    assert!(cx.update(|cx| view.read(cx).is_empty_window()));
    let seen = drawn(cx, handle, "empty-");
    assert!(seen.contains(&"empty-window".to_string()) && seen.contains(&"empty-new-tab".to_string()), "drawn: {seen:?}");
    // Several more frames, as a window that stays open draws them: nothing indexes a tab that is not there.
    for _ in 0..4 {
        settle(cx, handle);
    }
}

#[gpui_kit::test]
fn the_button_opens_a_tab_and_the_usual_window_is_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    click(cx, handle, "empty-", "empty-new-tab");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1);
    assert!(drawn(cx, handle, "empty-").is_empty(), "with a tab in front the empty window is gone");
    assert!(drawn(cx, handle, "tab-").iter().any(|name| name == "tab-0"), "and the strip has the tab");
}

#[gpui_kit::test]
fn cmd_t_opens_a_tab_in_the_empty_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    cx.simulate_keystrokes(handle, "cmd-t");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "the keyboard is on the window itself, and Cmd-T is heard there");
}

#[gpui_kit::test]
fn the_palette_opens_in_the_empty_window_and_its_new_tab_opens_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    cx.simulate_keystrokes(handle, "cmd-shift-p");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "the key of the palette is heard in the empty window");
    cx.simulate_keystrokes(handle, "n e w space t a b");
    settle(cx, handle);
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "the first row for `new tab` is the command");
}

#[gpui_kit::test]
fn the_empty_window_has_a_quiet_third_thing_that_asks_for_a_repository_and_the_two_buttons_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    let seen = drawn(cx, handle, "empty-");
    for name in ["empty-new-tab", "empty-open-repository"] {
        assert!(seen.contains(&name.to_string()), "{name} is drawn: {seen:?}");
    }
    // The second of the two buttons is named by its kind, and which kind it is follows the setting that says what Cmd-T opens.
    let second = ["empty-new-terminal", "empty-new-thread"].iter().filter(|name| seen.contains(&name.to_string())).count();
    assert_eq!(second, 1, "the second button stays, one of them: {seen:?}");
    click(cx, handle, "empty-", "empty-open-repository");
    settle(cx, handle);
    let asked = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).expect("the press opens the question");
    assert!(asked.starts_with("palette: question") && asked.contains("Which git repository?"), "{asked}");
    assert_eq!(tabs(cx, &view), 0, "nothing is opened until there is a repository");
}

#[gpui_kit::test]
fn the_saved_state_of_a_window_with_no_tab_has_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    let state = cx.update(|cx| view.read(cx).state(cx));
    assert!(state.tabs.is_empty(), "nothing is saved for a tab that is not open, so the next start makes a fresh shell (`restore`)");
    assert_eq!(state.active, 0);
}

#[test]
fn a_ripple_goes_out_from_the_ring_fades_as_it_goes_and_the_second_is_half_a_cycle_behind() {
    use super::empty_window::ripple;
    let (way, strength) = ripple(0.0, 0.0);
    assert_eq!((way, strength), (0.0, 0.5), "it starts at the ring, at half strength");
    let mut last = f32::MAX;
    for step in 0..100 {
        let (way, strength) = ripple(step as f32 / 100.0, 0.0);
        assert!((0.0..1.0).contains(&way));
        assert!(strength <= last + f32::EPSILON, "a ripple only fades while it goes out: {strength} after {last}");
        last = strength;
    }
    assert!(last < 0.001, "by the end there is nothing of it left to see: {last}");
    // The second ripple is half a cycle behind: where the first has gone half way, the second begins.
    assert_eq!(ripple(0.5, 0.5).0, 0.0);
    assert_eq!(ripple(0.0, 0.5).0, 0.5);
}

/// The ripples of the ring go out for as long as the window has no tab (`render_empty`). A window of 120 hertz was redrawn 120 times a second for
/// them, in a window where nothing else happens (fix104 g2): they are asked for by a timer, at the pace of the pulse, as every other loop is.
#[gpui_kit::test]
fn a_window_with_no_tab_asks_for_the_frames_of_its_ripples_by_a_timer_and_not_at_every_refresh(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, quiet_workspace);
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("empty window: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    assert!(cx.update(|cx| view.read(cx).is_empty_window()), "no tab: the window is the empty one");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    // The card rises in 400 ms when the window comes to this (`RISE`), a one-shot animation of its own that asks at every refresh while it
    // goes: it is over before the count begins, as it is for a person who looks at a window that has been empty for a while.
    settle(cx, handle);
    for hz in [60_u32, 120] {
        let asked = crate::widgets::idle_frames_tests::watch(cx, &view);
        let seen = crate::widgets::idle_frames_tests::frames_drawn(cx, handle, &asked, hz, 2);
        eprintln!("empty window: {hz:>3} Hz  {seen:>5.1} frames a second");
        assert!((15.0..=30.0).contains(&seen), "a window with no tab on a display of {hz} Hz asks for {seen} frames a second, and 24 are meant");
    }
}

#[test]
fn the_ripples_are_one_cycle_that_repeats_asked_for_by_a_timer_at_the_pace_of_the_pulse() {
    let pace = ripple_pace();
    assert_eq!(pace.duration, RIPPLE);
    assert!(!pace.oneshot, "it repeats");
    assert_eq!(pace.max_fps, Some(crate::widgets::Motion::PULSE_FPS), "a timer asks, not the display");
    // A frame of 24 a second moves the ring by less than half a point where it goes 28 in 3 seconds: the pace cannot be seen as steps.
    assert!(RIPPLE_REACH / RIPPLE.as_secs_f32() / crate::widgets::Motion::PULSE_FPS < 0.5);
}

#[test]
fn each_button_of_the_window_with_no_tab_asks_for_the_key_of_its_own_command_and_says_none_where_a_pc_has_none() {
    // A Mac's words, as they were: where the system is not a PC the key is the one given with the ask (`keymap::live::keys_or`).
    let mac = |_: &'static str, mac: &'static str| Some(mac);
    assert_eq!(empty_keys(true, mac), (Some("\u{2318}T"), Some("\u{2325}\u{2318}T")), "a new tab is a Thread: Command and T, and New Terminal beside it has Option and Command and T");
    assert_eq!(empty_keys(false, mac), (Some("\u{2318}T"), Some("\u{2325}\u{2318}N")), "`new_tab = \"terminal\"`: Command and T opens the terminal, and New Thread beside it has Option and Command and N");
    // On a PC each button says the key of the command it runs, found by the command's name in the key map: the first button's is New Tab's, the other's is the other kind's.
    let by_name = |id: &'static str, _: &'static str| Some(id);
    assert_eq!(empty_keys(true, by_name), (Some("new-tab"), Some("new-terminal")));
    assert_eq!(empty_keys(false, by_name), (Some("new-tab"), Some("new-thread")));
    // A command that has no key there shows no hint, not a Mac's.
    assert_eq!(empty_keys(true, |_, _| None), (None, None));
}