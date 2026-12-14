//! ⌘V with a picture and no words in a Terminal pane whose program is no agent that Cursio knows (b907, `fix204` t5). An agent that a card or the table
//! names reads the picture when Ctrl+V is typed (`paste_picture_window_tests`), a shell is typed nothing, and a program that could be an agent that Cursio
//! does not know by name (`unknown_program`, the one that gets the suggestion to follow it) got nothing at all: no key, and no word to say why. It now gets one
//! quiet line in the corner of its pane, once for the pane, that says the picture was not pasted and where a picture goes into such a program (a dropped
//! file types its path, as it does in any pane). Nothing is typed for the picture: no route of its own is made. No shell, no agent and no real clipboard is used.

use super::float_window_tests::{open, run};
use super::paste_picture::PICTURE_NOT_PASTED;
use super::*;
use crate::reasons::{Reason, Spot};
use gpui_kit::{AnyWindowHandle, ClipboardItem, Image, ImageFormat, TestAppContext};

fn screenshot() -> Image {
    Image::from_bytes(ImageFormat::Png, vec![0x89, b'P', b'N', b'G', 1, 2, 3])
}

/// A window of the tab `[1, 2]` with the keyboard in pane 1, whose program is `process`.
fn window_running(cx: &mut TestAppContext, process: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = open(cx, &[&[1, 2]]);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some(process.to_string()));
    });
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    (guard, handle, workspace)
}

fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes.get(&id).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

/// What the pane's corner says is let go of, as it is when its time is up: the next thing it says is not blocked by the last.
fn let_go_of_the_note(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&id).expect("the pane").note = None));
}

fn copy_picture(cx: &mut TestAppContext) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&screenshot())));
}

#[gpui_kit::test]
fn a_picture_pasted_twice_into_a_program_that_no_card_knows_is_told_once_and_nothing_is_typed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "zq-agent");
    copy_picture(cx);
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(note_of(cx, &workspace, 1), Some((PICTURE_NOT_PASTED.to_string(), false)), "one quiet line, not the red of a refusal");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "nothing is typed for the picture: no route of its own is made");
    // The line goes when its time is up, and a second paste does not bring it back: the pane was told.
    let_go_of_the_note(cx, &workspace, 1);
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(note_of(cx, &workspace, 1), None, "said once for the pane");
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

#[gpui_kit::test]
fn each_pane_is_told_once_for_itself(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "zq-agent");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some("another-agent".to_string()));
    });
    copy_picture(cx);
    cx.simulate_keystrokes(handle, "cmd-v");
    assert!(note_of(cx, &workspace, 1).is_some(), "the first pane is told");
    assert_eq!(note_of(cx, &workspace, 2), None, "and only the pane that the paste was for");
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(2, window, cx));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(note_of(cx, &workspace, 2).map(|note| note.0), Some(PICTURE_NOT_PASTED.to_string()), "the second pane has not been told, and is");
}

#[gpui_kit::test]
fn an_agent_whose_card_or_table_knows_a_way_is_told_nothing_and_is_typed_ctrl_v(cx: &mut TestAppContext) {
    for process in ["claude", "codex", "opencode"] {
        let (_guard, handle, workspace) = window_running(cx, process);
        copy_picture(cx);
        cx.simulate_keystrokes(handle, "cmd-v");
        assert_eq!(sent_to(cx, &workspace, 1), [b"\x16".to_vec()], "{process}: the key is typed for the agent to read the picture");
        assert_eq!(note_of(cx, &workspace, 1), None, "{process}: nothing is said where the way is known");
    }
}

#[gpui_kit::test]
fn a_shell_is_told_nothing_it_is_no_agent_that_is_not_known_it_only_has_no_picture_to_read(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "zsh");
    copy_picture(cx);
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(note_of(cx, &workspace, 1), None);
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

#[gpui_kit::test]
fn a_pane_with_no_program_is_a_plain_shell_and_is_told_nothing_either(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    copy_picture(cx);
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(note_of(cx, &workspace, 1), None);
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

// Mended to the NEW fact: a window of another Computer used to say nothing of the picture on this Mac's clipboard, since the line about a program that
// takes no picture would have been about the wrong thing. It now says its own line, the reason none goes there, and still types nothing.
#[gpui_kit::test]
fn a_window_of_another_computer_says_why_a_picture_from_this_macs_clipboard_goes_nowhere_and_types_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "zq-agent");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("build-box".to_string())));
    copy_picture(cx);
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(
        note_of(cx, &workspace, 1),
        Some((Reason::NoFilesToAnotherComputer.at(Spot::Notice).to_string(), false)),
        "the agent there reads its own computer's clipboard: the pane says so, quietly, and not with the line of a program that takes no picture"
    );
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

#[gpui_kit::test]
fn words_on_the_clipboard_are_pasted_as_words_and_the_pane_says_nothing_of_pictures(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "zq-agent");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("echo hello".to_string())));
    cx.simulate_keystrokes(handle, "cmd-v");
    let sent = sent_to(cx, &workspace, 1);
    assert!(sent.concat().windows(10).any(|bytes| bytes == b"echo hello"), "{sent:?}");
    assert_eq!(note_of(cx, &workspace, 1), None);
}
