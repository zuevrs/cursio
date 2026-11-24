//! The scene that the window tests of the palette's typed questions, its pages of values and its page of keys share: a window of one tab with the app's keys, over the
//! settings that a text says, and what is heard of it, the picks that it hands on to be written (`WorkspaceEvent::Setting`). What the shell does with a pick, and a Settings
//! page that is open, are theirs and are walked by the scripts; here the window is heard at the moment it hands the pick on.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Subscription, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

pub(super) struct Opened {
    pub(super) _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) view: Entity<Workspace>,
    /// The picks that the window handed on to the shell.
    pub(super) heard: Rc<RefCell<Vec<Pick>>>,
    _listening: Subscription,
}

/// A window of one tab with the app's keys, over the settings that `config` says.
pub(super) fn open(cx: &mut TestAppContext, config: &str) -> Opened {
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config = config;
        tab_of(&mut ws, &[1], "tab", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                told.borrow_mut().push(pick.clone());
            }
        })
    });
    settle(cx, handle);
    Opened { _guard: guard, handle, view, heard, _listening: listening }
}

pub(super) fn press(cx: &mut TestAppContext, o: &Opened, keys: &str) {
    cx.simulate_keystrokes(o.handle, keys);
    settle(cx, o.handle);
}

/// The words are typed a letter at a time, as a hand does.
pub(super) fn type_words(cx: &mut TestAppContext, o: &Opened, words: &str) {
    let keys: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, o, &keys.join(" "));
}

/// What the open palette says it lists, as a script reads it.
pub(super) fn palette_says(cx: &mut TestAppContext, o: &Opened) -> String {
    cx.update(|cx| o.view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

pub(super) fn list_is_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    cx.update(|cx| o.view.read(cx).palette.is_some())
}

/// The line the window says for a moment, when it has one.
pub(super) fn window_says(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    cx.update(|cx| o.view.read(cx).notices.shown().map(|notice| notice.text.clone()))
}

/// The palette, and the words of a command typed into it, as a hand does it: the command is the one that is lit then.
pub(super) fn find_command(cx: &mut TestAppContext, o: &Opened, command: crate::palette::Command) {
    press(cx, o, "cmd-p");
    type_words(cx, o, command.title().trim_end_matches('.').to_lowercase().as_str());
    let said = palette_says(cx, o);
    assert!(said.contains(&format!("> {}", command.label())), "the row that is lit is the command's own: {said}");
}
