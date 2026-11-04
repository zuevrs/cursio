//! `Send Key` in a window (`build132`, b648): an entry `send-ctrl-u = "cmd-shift-u"` of `[keys]` makes its chord type Ctrl-U into the Terminal pane
//! that has the keyboard, through the app's own key map and the pane's own path to it. GPUI's test platform: the session of a pane is a closed
//! stand-in that keeps nothing, so what a pane was asked to send is read from the pane's `Terminal` (`written_bytes`); no shell, no agent and no
//! real keyboard is used. What the bytes are for each key is pinned in `keys/word_tests.rs`.

use super::float_window_tests::{open, run, settle};
use super::*;
use crate::config::KeysConfig;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The file's `[keys]`: each entry with the one chord that presses it.
fn file(entries: &[(&str, &str)]) -> KeysConfig {
    KeysConfig { rows: entries.iter().map(|(id, chord)| (id.to_string(), vec![chord.to_string()])).collect(), ..KeysConfig::default() }
}

/// A window of the tab `[1, 2]` whose keys are the app's with these entries added, and the keyboard in pane 1.
fn window_with(cx: &mut TestAppContext, entries: &[(&str, &str)]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = open(cx, &[&[1, 2]]);
    let keys = file(entries);
    cx.update(|cx| crate::app::bind_keys_with(cx, &keys));
    give_the_keyboard(cx, handle, &workspace, 1);
    (guard, handle, workspace)
}

/// The keyboard is in the pane `id`, as it is in use, so that a key goes by the pane's path to the window's keys.
fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    run(cx, handle, workspace, move |ws, window, cx| ws.focus_pane(id, window, cx));
}

/// What the pane `id` was asked to send since the window opened.
fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

/// Makes the pane `id` a Thread: it has said who it is (the way the tests of the Thread's pane do it).
fn make_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("sess".into()) },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn an_entry_types_its_key_into_the_terminal_pane_that_has_the_keyboard_and_into_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_with(cx, &[("send-ctrl-u", "cmd-shift-u"), ("send-f5", "ctrl-alt-5"), ("send-alt-b", "ctrl-alt-b")]);
    assert!(sent_to(cx, &workspace, 1).is_empty() && sent_to(cx, &workspace, 2).is_empty(), "nothing is sent before a chord is pressed");
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x15".to_vec()], "Ctrl-U reached the pane that has the keyboard");
    cx.simulate_keystrokes(handle, "ctrl-alt-5");
    cx.simulate_keystrokes(handle, "ctrl-alt-b");
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x15".to_vec(), b"\x1b[15~".to_vec(), b"\x1bb".to_vec()], "then F5 and Alt-B, each once and in order");
    assert!(sent_to(cx, &workspace, 2).is_empty(), "the other pane was sent nothing");
    // The keyboard moves with the person: the next chord goes to the other pane.
    give_the_keyboard(cx, handle, &workspace, 2);
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    assert_eq!(sent_to(cx, &workspace, 2), [b"\x15".to_vec()]);
    assert_eq!(sent_to(cx, &workspace, 1).len(), 3, "and the first pane heard no more");
}

#[gpui_kit::test]
fn a_window_whose_file_has_no_entry_types_nothing_for_the_chord(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_with(cx, &[]);
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "the chord is nothing without the entry");
}

#[gpui_kit::test]
fn a_program_that_asked_for_the_kitty_protocol_is_typed_the_key_in_the_protocols_words(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_with(cx, &[("send-ctrl-u", "cmd-shift-u")]);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"\x1b[>1u"));
    });
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x1b[117;5u".to_vec()], "the pane asked to have the escape codes told apart");
}

#[gpui_kit::test]
fn a_thread_pane_is_sent_nothing_and_its_terminal_neither(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_with(cx, &[("send-ctrl-u", "cmd-shift-u")]);
    make_thread(cx, &workspace, 2);
    // The pane draws its Thread in the frames after it was told who it is.
    settle(cx, handle);
    settle(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).panes[&2].chat.is_some()), "pane 2 shows a Thread now");
    give_the_keyboard(cx, handle, &workspace, 2);
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    assert!(sent_to(cx, &workspace, 2).is_empty(), "the field of a Thread is not a terminal: the chord types nothing");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "and it did not go to the pane beside");
    // The same chord in the Terminal pane beside still types, so the silence above is the Thread's and not a dead key.
    give_the_keyboard(cx, handle, &workspace, 1);
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x15".to_vec()]);
}
