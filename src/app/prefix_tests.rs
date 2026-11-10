//! The prefix and the key after it, through a real window (k5 of `build83_keys_layer`). The window has the app's own keys bound as the app binds them
//! (`bind_keys_with`, which puts the one interceptor on), a pane that is told every key that reaches the program in it, and a workspace that is told
//! every command that ran. The clock is stepped by hand: the wait of a second and a half is `advance_clock`, never a sleep.
//!
//! The claim is the user's: with a prefix set, a prefix and the key after it run the command and the program in the pane hears neither; a key that is
//! none of the choices, Esc, and a key that came too late are told apart; and with no prefix every key is the program's as it was.

use super::*;
use crate::keymap::listen;
use gpui_kit::{AnyWindowHandle, Context, FocusHandle, IntoElement, KeyDownEvent, Render, TestAppContext, Window};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Log = Rc<RefCell<Vec<String>>>;

/// A pane in a window: what reaches the program in it, and what commands the window ran.
struct Pane {
    ran: Log,
    program: Log,
    focus: FocusHandle,
    context: &'static str,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::{InteractiveElement as _, ParentElement as _, Styled as _, div};
        let pane = div()
            .key_context(self.context)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(|this: &mut Pane, event: &KeyDownEvent, _, _| this.program.borrow_mut().push(event.keystroke.unparse(crate::testkit::keys::MAC))));
        div()
            .key_context("Workspace")
            .size_full()
            .on_action(cx.listener(|this: &mut Pane, _: &NewTab, _, _| this.ran.borrow_mut().push("new tab".into())))
            .on_action(cx.listener(|this: &mut Pane, _: &SplitRight, _, _| this.ran.borrow_mut().push("split right".into())))
            .on_action(cx.listener(|this: &mut Pane, _: &SplitDown, _, _| this.ran.borrow_mut().push("split down".into())))
            .on_action(cx.listener(|this: &mut Pane, _: &NextTab, _, _| this.ran.borrow_mut().push("next tab".into())))
            .on_action(cx.listener(|this: &mut Pane, _: &FocusPaneLeft, _, _| this.ran.borrow_mut().push("focus left".into())))
            .on_action(cx.listener(|this: &mut Pane, _: &ZoomPane, _, _| this.ran.borrow_mut().push("zoom pane".into())))
            .child(pane)
    }
}

/// A window, and the two logs it fills.
pub(super) struct Opened {
    pub(super) handle: AnyWindowHandle,
    ran: Log,
    program: Log,
}

impl Opened {
    pub(super) fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }

    pub(super) fn program(&self) -> Vec<String> {
        self.program.borrow().clone()
    }

    pub(super) fn press(&self, cx: &mut TestAppContext, keys: &str) {
        cx.simulate_keystrokes(self.handle, keys);
    }
}

pub(super) fn keys_with(prefix: Option<&str>, rows: &[(&str, &[&str])]) -> config::KeysConfig {
    config::KeysConfig {
        prefix: prefix.map(str::to_string),
        rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
        ..config::KeysConfig::default()
    }
}

/// Opens a window whose focused element has `context` (a terminal pane is `Terminal`), with the keys of `keys` bound.
pub(super) fn open(cx: &mut TestAppContext, keys: &config::KeysConfig, context: &'static str) -> Opened {
    listen::reset();
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys_with(cx, keys);
    });
    let (ran, program): (Log, Log) = Default::default();
    let (log_ran, log_program) = (ran.clone(), program.clone());
    let (handle, _pane) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                Pane { ran: log_ran, program: log_program, focus, context }
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .expect("the window is open");
    Opened { handle, ran, program }
}

fn tmux() -> config::KeysConfig {
    keys_with(Some("ctrl-b"), &[])
}

#[gpui_kit::test]
fn the_prefix_and_the_key_after_it_run_the_command_and_the_program_hears_neither(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Terminal");
    one.press(cx, "ctrl-b");
    let hint = listen::hint(one.handle).expect("the hint is up while the second key is waited for");
    assert_eq!(hint.prefix.glyphs(), "\u{2303}B");
    assert!(hint.choices.iter().any(|choice| choice.words == "New tab" && choice.keys == "C"), "{:?}", hint.choices);
    assert!(one.ran().is_empty() && one.program().is_empty(), "the prefix alone runs nothing and is not typed");
    one.press(cx, "c");
    assert_eq!(one.ran(), ["new tab"]);
    assert!(one.program().is_empty(), "neither key reached the program: {:?}", one.program());
    assert!(listen::hint(one.handle).is_none(), "the hint is gone once a command ran");
}

#[gpui_kit::test]
fn the_signs_that_need_shift_and_the_arrows_run_their_commands_too(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Terminal");
    for keys in ["ctrl-b %", "ctrl-b \"", "ctrl-b n", "ctrl-b left", "ctrl-b z"] {
        one.press(cx, keys);
    }
    assert_eq!(one.ran(), ["split right", "split down", "next tab", "focus left", "zoom pane"]);
    assert!(one.program().is_empty(), "{:?}", one.program());
}

#[gpui_kit::test]
fn the_prefix_twice_sends_the_prefix_key_itself_to_the_program_once(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Terminal");
    one.press(cx, "ctrl-b ctrl-b");
    assert_eq!(one.program(), ["ctrl-b"], "the second press is the program's, the first was the prefix");
    assert!(one.ran().is_empty());
    assert!(listen::hint(one.handle).is_none());
}

#[gpui_kit::test]
fn a_key_that_is_none_of_the_choices_and_escape_end_the_wait_and_are_not_typed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Terminal");
    one.press(cx, "ctrl-b q");
    assert!(one.program().is_empty() && one.ran().is_empty(), "q was no choice: it is not typed and nothing runs");
    assert!(listen::hint(one.handle).is_none());
    one.press(cx, "q");
    assert_eq!(one.program(), ["q"], "and the next q is the program's again");
    one.press(cx, "ctrl-b escape");
    assert_eq!(one.program(), ["q"], "Esc after the prefix is not typed either");
    assert!(listen::hint(one.handle).is_none());
    one.press(cx, "escape");
    assert_eq!(one.program(), ["q", "escape"], "Esc with no wait on is the program's");
}

#[gpui_kit::test]
fn a_key_that_comes_after_a_second_and_a_half_is_the_programs(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Terminal");
    one.press(cx, "ctrl-b");
    widgets::advance_clock(Duration::from_millis(1499));
    assert!(listen::hint(one.handle).is_some(), "still waiting at 1.499 s");
    widgets::advance_clock(Duration::from_millis(1));
    assert!(listen::hint(one.handle).is_none(), "over at 1.5 s: the hint goes without a key");
    one.press(cx, "c");
    assert_eq!(one.program(), ["c"]);
    assert!(one.ran().is_empty());
}

#[gpui_kit::test]
fn the_prefix_is_heard_in_a_terminal_pane_only(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Elsewhere");
    one.press(cx, "ctrl-b c");
    assert_eq!(one.program(), ["ctrl-b", "c"], "outside a terminal pane the keys are as they were");
    assert!(one.ran().is_empty() && listen::hint(one.handle).is_none());
}

#[gpui_kit::test]
fn with_no_prefix_set_every_key_is_the_programs(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &keys_with(None, &[]), "Terminal");
    one.press(cx, "ctrl-b c escape");
    assert_eq!(one.program(), ["ctrl-b", "c", "escape"]);
    assert!(one.ran().is_empty());
}

#[gpui_kit::test]
fn the_keys_bound_again_do_not_make_the_prefix_run_twice(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &tmux(), "Terminal");
    cx.update(|cx| {
        bind_keys_with(cx, &tmux());
        bind_keys_with(cx, &tmux());
    });
    one.press(cx, "ctrl-b c");
    assert_eq!(one.ran(), ["new tab"], "one interceptor, however often the keys were bound");
    // Another prefix is heard at once, and the old one is the program's.
    cx.update(|cx| bind_keys_with(cx, &keys_with(Some("ctrl-a"), &[])));
    one.press(cx, "ctrl-b");
    assert_eq!(one.program(), ["ctrl-b"]);
    one.press(cx, "ctrl-a x");
    assert_eq!(one.program(), ["ctrl-b"], "ctrl-a x is a prefix and a key that has no command in this window: it is not typed");
}

#[gpui_kit::test]
fn the_key_a_person_gave_a_command_after_the_prefix_is_the_one_that_runs_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &keys_with(Some("ctrl-b"), &[("new-tab", &["cmd-t", "prefix t"])]), "Terminal");
    one.press(cx, "ctrl-b t");
    assert_eq!(one.ran(), ["new tab"]);
    one.press(cx, "ctrl-b c");
    assert_eq!(one.ran(), ["new tab"], "c is no longer New tab's: the file gave it t");
    assert!(one.program().is_empty(), "{:?}", one.program());
}
