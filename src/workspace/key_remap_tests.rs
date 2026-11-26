//! A key set on a command in the palette (b2510), with the real keys in a window: `⌘↵` on the lit row begins the recording, the next press is the key, the list goes, the window writes what
//! the palette tells it and says so at the foot with Undo, and a press on Undo writes what the file kept before. The rules of what a press can be are `keymap/edit.rs`'s and the palette's own
//! tests (`palette/key_recorder_tests.rs`); this is the window doing what it is told.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::palette::Command;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What the window asked the shell to write, in order: the `[keys]` lines of each pick of keys.
type Writes = Rc<RefCell<Vec<crate::keymap::remap::Lines>>>;

/// A window of one tab with the app's keys, and what it asks the shell to write.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Writes) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "tab", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    let writes = Rc::new(RefCell::new(Vec::new()));
    let log = writes.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(Pick::Keys(lines)) = event {
                log.borrow_mut().push(lines.clone());
            }
        })
        .detach();
    });
    settle(cx, handle);
    (guard, handle, view, writes)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

fn palette_says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

fn recording(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Command> {
    cx.update(|cx| view.read(cx).palette.as_ref().and_then(|palette| palette.read(cx).recording_key_for()))
}

fn the_line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).notice_report())
}

/// The one search, asked for `Next tab`, with that row lit.
fn light_next_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_one("next tab", window, cx))).expect("the window is open");
    settle(cx, handle);
    let said = palette_says(cx, view);
    assert!(said.contains(&format!("> {}", Command::NextTab.title())), "the row of `Next tab` is the lit one: {said}");
}

#[gpui_kit::test]
fn a_key_set_on_the_lit_row_is_written_and_said_at_the_foot_with_an_undo_that_writes_what_the_file_had(cx: &mut TestAppContext) {
    let (_guard, handle, view, writes) = open(cx);
    light_next_tab(cx, handle, &view);
    press(cx, handle, "cmd-enter");
    assert_eq!(recording(cx, &view), Some(Command::NextTab), "`⌘↵` begins the recording on the lit row");
    assert!(writes.borrow().is_empty() && the_line(cx, &view).is_empty(), "nothing is written or said until a key is pressed");
    press(cx, handle, "ctrl-alt-j");
    assert_eq!(*writes.borrow(), vec![vec![("next-tab", Some(vec!["ctrl-alt-j".to_string()]))]], "the key is written as the Keyboard page writes one");
    assert_eq!(palette_says(cx, &view), "no palette", "the list goes: its scrim would cover the line");
    let line = the_line(cx, &view);
    assert!(line.contains(&format!("Remapped {} to", Command::NextTab.title())) && line.contains("button \"Undo\""), "the line says what was done, with Undo: {line}");
    click(cx, handle, "key-remap-undo", "key-remap-undo");
    assert_eq!(writes.borrow().last(), Some(&vec![("next-tab", None)]), "Undo writes what the file kept before: no line for the command");
    assert_eq!(writes.borrow().len(), 2, "one write for the key and one for the way back");
    assert!(drawn(cx, handle, "key-remap-undo").is_empty(), "the line is over after its button is pressed");
}

#[gpui_kit::test]
fn escape_while_a_key_is_recorded_leaves_it_and_the_list_stays_open_with_nothing_written(cx: &mut TestAppContext) {
    let (_guard, handle, view, writes) = open(cx);
    light_next_tab(cx, handle, &view);
    press(cx, handle, "cmd-enter");
    assert_eq!(recording(cx, &view), Some(Command::NextTab));
    press(cx, handle, "escape");
    assert_ne!(palette_says(cx, &view), "no palette", "the first Escape is the recorder's, and the list is still there");
    assert_eq!(recording(cx, &view), None);
    assert!(writes.borrow().is_empty() && the_line(cx, &view).is_empty(), "nothing was written or said");
    press(cx, handle, "escape");
    assert_eq!(palette_says(cx, &view), "no palette", "the second Escape is the list's");
}
