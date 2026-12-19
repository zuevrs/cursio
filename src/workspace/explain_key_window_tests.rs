//! `Explain a shortcut` in a window (`explain_key.rs`): the next press is said in a line and run by nobody, and every end of the wait (the press, Esc, the time, the keyboard leaving the pane or the
//! window, a password) leaves the next press to go where it would have gone. The window is a stand-in of GPUI's test platform with the app's own keys bound; a key of the test's own (F9) is the
//! witness of a press that reached its action. What the keymap says of a press, in which order and on which keyboard, is `app/key_explain_tests.rs`.

use crate::keymap::chord::Chord;
use crate::keymap::listen;
use crate::keymap::table::row_of;
use crate::notify;
use crate::palette::Choice;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

gpui_kit::actions!(explain_key_tests, [Probed]);

/// The system says the window is the one in front, for as long as the test is.
struct InFront;

impl InFront {
    fn new() -> InFront {
        notify::pretend_active(Some(true));
        InFront
    }
}

impl Drop for InFront {
    fn drop(&mut self) {
        notify::pretend_active(None);
    }
}

pub(super) struct Scene {
    _guard: crate::probe::WindowGuard,
    _front: InFront,
    pub(super) handle: AnyWindowHandle,
    pub(super) ws: Entity<Workspace>,
    /// How many times a press of F9 reached its action.
    pub(super) reached: Rc<Cell<usize>>,
}

/// A window of one tab and two panes (stand-ins: nothing runs in them) with the app's keys bound, and F9 bound to an action of the test's own.
fn scene(cx: &mut TestAppContext) -> Scene {
    scene_with(cx, &crate::config::KeysConfig::default())
}

/// The same window with the keys of `keys` bound as the app binds them (a prefix, a key mode).
pub(super) fn scene_with(cx: &mut TestAppContext, keys: &crate::config::KeysConfig) -> Scene {
    listen::reset();
    let front = InFront::new();
    let (guard, handle, ws) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[100, 101], "explain", window, cx);
        ws
    });
    let reached = Rc::new(Cell::new(0));
    let seen = reached.clone();
    cx.update(|cx| {
        crate::app::bind_keys_with(cx, keys);
        cx.bind_keys([gpui_kit::KeyBinding::new("f9", Probed, None)]);
        cx.on_action(move |_: &Probed, _| seen.set(seen.get() + 1));
    });
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    let scene = Scene { _guard: guard, _front: front, handle, ws, reached };
    settle(cx, &scene);
    scene
}

/// A frame is drawn twice, as a window on the screen has drawn before a key is pressed in it: an action goes to what the last frame put under the keyboard.
pub(super) fn settle(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// `Explain a shortcut` is run, as the palette's row runs it.
pub(super) fn ask(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.run_command(Command::ExplainShortcut, window, cx))).expect("the window is open");
    settle(cx, scene);
}

/// Keys are pressed as the keyboard makes them, through the window's own input path.
pub(super) fn press(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    settle(cx, scene);
    cx.simulate_keystrokes(scene.handle, keys);
    cx.run_until_parked();
    settle(cx, scene);
}

/// A modifier tapped by itself, which the keyboard reports as a press of the modifier's own key.
pub(super) fn tap(cx: &mut TestAppContext, scene: &Scene, key: &str) {
    cx.dispatch_keystroke(scene.handle, gpui_kit::Keystroke { modifiers: gpui_kit::Modifiers::default(), key: key.to_string(), key_char: None });
    cx.run_until_parked();
}

pub(super) fn waiting(cx: &mut TestAppContext, scene: &Scene) -> bool {
    scene.ws.read_with(cx, |ws, _| ws.explaining_a_shortcut())
}

pub(super) fn line(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    scene.ws.read_with(cx, |ws, _| ws.notice_text_for_test())
}

pub(super) fn palette_is_open(cx: &mut TestAppContext, scene: &Scene) -> bool {
    scene.ws.read_with(cx, |ws, _| ws.palette.is_some())
}

#[gpui_kit::test]
fn the_next_press_is_said_in_a_line_and_run_by_nobody_and_the_press_after_it_goes_where_it_goes(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    assert!(waiting(cx, &scene), "the command waits for a press");
    let asked = line(cx, &scene).expect("the window says what it waits for");

    press(cx, &scene, "cmd-shift-p");
    assert!(!palette_is_open(cx, &scene), "the press is explained and not run: the palette it opens is not open");
    assert!(!waiting(cx, &scene), "one press ends the wait");
    let said = line(cx, &scene).expect("the window says what the press would have done");
    assert_ne!(said, asked);
    assert!(said.contains(&Chord::parse("cmd-shift-p").expect("a chord").glyphs()), "the line names the key as it arrived: {said}");
    assert!(said.contains(row_of("command-palette").expect("a command of the table").title()), "and the command that has it: {said}");

    // The next press is nobody's but the window's: it runs.
    press(cx, &scene, "cmd-shift-p");
    assert!(palette_is_open(cx, &scene), "the same press, pressed again, opens the palette");
}

#[gpui_kit::test]
fn a_key_that_a_command_with_no_row_has_is_named_by_its_action_and_is_never_dispatched(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 0, "the action of the key was not run for the explanation");
    assert!(!waiting(cx, &scene));
    let said = line(cx, &scene).expect("a line");
    assert!(said.contains("Probed"), "a command that is no row of the table is called by its action: {said}");

    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1, "the next press of it runs as it always did");
}

#[gpui_kit::test]
fn a_key_that_no_command_has_is_said_to_be_the_panes_and_is_not_typed_or_forwarded(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    press(cx, &scene, "f8");
    let said = line(cx, &scene).expect("a line");
    assert!(said.contains(&Chord::parse("f8").expect("a chord").glyphs()), "{said}");
    assert!(!waiting(cx, &scene));
    assert_eq!(scene.reached.get(), 0);
}

#[gpui_kit::test]
fn escape_ends_the_wait_and_says_nothing_and_a_modifier_alone_does_not_end_it(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    tap(cx, &scene, "shift");
    assert!(waiting(cx, &scene), "a modifier alone is no press: the wait goes on");
    press(cx, &scene, "escape");
    assert!(!waiting(cx, &scene), "Esc ends it");
    assert_eq!(line(cx, &scene), None, "and puts away the line that asked for the press, with nothing said in its place");
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1, "the next press goes where it goes");
}

#[gpui_kit::test]
fn the_wait_ends_by_itself_when_no_key_is_pressed(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    cx.executor().advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    assert!(waiting(cx, &scene), "it is still waiting after four seconds");
    cx.executor().advance_clock(std::time::Duration::from_secs(10));
    cx.run_until_parked();
    assert!(!waiting(cx, &scene), "and is over after fourteen");
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1, "a press after the time is nobody's to take");
}

#[gpui_kit::test]
fn a_press_that_finds_the_keyboard_in_another_pane_ends_the_wait_and_goes_where_it_goes(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    // The keyboard goes to the other pane as a press on it takes it there: the pane is asked for and focused. The tab's note of which pane has it follows what holds the keyboard (`sync_focus`), so a
    // note written to the tab alone is put back at the next frame and moves nothing.
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.focus_pane(101, window, cx))).expect("the window is open");
    settle(cx, &scene);
    press(cx, &scene, "f9");
    assert!(!waiting(cx, &scene));
    assert_eq!(scene.reached.get(), 1, "the press was not taken: the wait was for the pane that had the keyboard");
}

#[gpui_kit::test]
fn the_window_that_loses_the_keyboard_of_the_system_ends_the_wait(cx: &mut TestAppContext) {
    let scene = scene(cx);
    // `InFront` is the system's word that the window has the keyboard (`notify::window_active`). The test platform keeps its own note of which window is in front, and it has none until a window is asked to be:
    // a window that was never in front has nothing to lose, and the loss below would be no event at all.
    cx.update_window(scene.handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
    ask(cx, &scene);
    notify::pretend_active(Some(false));
    let mut away = gpui_kit::VisualTestContext::from_window(scene.handle, cx);
    away.deactivate_window();
    cx.run_until_parked();
    assert!(!waiting(cx, &scene), "the wait does not outlive the window's turn");
    notify::pretend_active(Some(true));
    cx.update_window(scene.handle, |_, window, _| window.activate_window()).expect("the window is open");
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1);
}

#[gpui_kit::test]
fn a_window_that_has_a_password_asked_for_does_not_listen_and_one_that_gets_it_mid_wait_stops(cx: &mut TestAppContext) {
    let scene = scene(cx);
    scene.ws.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    ask(cx, &scene);
    assert!(!waiting(cx, &scene), "no key is listened for while secure input is on");
    assert!(line(cx, &scene).is_some(), "and the window says so");
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1, "the press went where it goes");

    scene.ws.update(cx, |ws, cx| ws.set_secure_input(false, cx));
    ask(cx, &scene);
    assert!(waiting(cx, &scene));
    scene.ws.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 2, "secure input that came on during the wait ended it before the press: nothing was taken");
    assert!(!waiting(cx, &scene));
}

#[gpui_kit::test]
fn asking_again_begins_the_wait_over_and_only_one_press_is_ever_taken(cx: &mut TestAppContext) {
    let scene = scene(cx);
    ask(cx, &scene);
    ask(cx, &scene);
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 0, "one press is taken, once");
    press(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1, "and the one after it is not");
}

#[gpui_kit::test]
fn the_command_is_listed_over_a_window_that_has_a_pane_and_not_over_one_that_has_none(cx: &mut TestAppContext) {
    let scene = scene(cx);
    let listed = |cx: &mut TestAppContext, ws: &Entity<Workspace>| {
        let entries = cx.update(|cx| ws.read(cx).palette_entries(cx));
        entries.iter().any(|entry| entry.choice == Choice::Command(Command::ExplainShortcut))
    };
    assert!(listed(cx, &scene.ws), "a window with a pane lists it");
    scene.ws.update(cx, |ws, _| {
        ws.tabs.clear();
        ws.panes.clear();
    });
    assert!(!listed(cx, &scene.ws), "a window with no tab has no key to explain for");
}
