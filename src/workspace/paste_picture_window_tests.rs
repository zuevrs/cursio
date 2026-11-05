//! ⌘V with a picture and no words on the clipboard, in a Terminal pane (b858). A terminal pastes words, so a screenshot gave nothing at all; an agent's own
//! screen reads the clipboard's picture itself when it is pressed Ctrl+V (Claude Code, Codex and OpenCode say so in their own help). The pane's view says it
//! found a picture and no words (`TerminalViewEvent::PictureOnly`), and the window, which knows what runs in each pane, types the key where an agent does and
//! types nothing where a shell does. GPUI's test platform: the session of a pane is a closed stand-in that keeps nothing, so what a pane was asked to send is
//! read from its `Terminal` (`written_bytes`); no shell, no agent and no real clipboard is used.

use super::float_window_tests::{open, run};
use super::*;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, ClipboardEntry, ClipboardItem, Image, ImageFormat, TestAppContext};

/// A picture that has bytes: what a screenshot is, to the clipboard.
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

/// What the pane `id` was asked to send since the window opened.
fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

fn copy(cx: &mut TestAppContext, item: ClipboardItem) {
    cx.update(|cx| cx.write_to_clipboard(item));
}

#[gpui_kit::test]
fn a_picture_and_no_words_in_a_pane_that_runs_an_agent_types_ctrl_v_so_that_the_agent_reads_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "claude");
    copy(cx, ClipboardItem::new_image(&screenshot()));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x16".to_vec()], "the one byte of Ctrl+V, and nothing of the picture");
    assert!(sent_to(cx, &workspace, 2).is_empty(), "the pane beside was sent nothing");
}

#[gpui_kit::test]
fn the_same_in_a_plain_shell_types_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "zsh");
    copy(cx, ClipboardItem::new_image(&screenshot()));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "a shell takes Ctrl+V for `quote the next key`: nothing is typed for a picture");
}

#[gpui_kit::test]
fn a_pane_whose_program_is_none_is_a_plain_shell_as_well(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    copy(cx, ClipboardItem::new_image(&screenshot()));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

#[gpui_kit::test]
fn the_menus_paste_is_the_same_as_the_key(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "codex");
    copy(cx, ClipboardItem::new_image(&screenshot()));
    // What the pane's menu does for `Paste` (`PaneDo::Paste`): the view's own paste, not a key of the keymap.
    run(cx, handle, &workspace, |ws, _, cx| {
        let view = ws.panes[&1].view.clone();
        view.update(cx, |view, cx| view.paste_text(cx));
    });
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x16".to_vec()]);
}

#[gpui_kit::test]
fn words_are_pasted_as_words_in_a_pane_that_runs_an_agent_and_no_key_is_typed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "claude");
    copy(cx, ClipboardItem::new_string("echo hello".to_string()));
    cx.simulate_keystrokes(handle, "cmd-v");
    let sent = sent_to(cx, &workspace, 1);
    assert!(sent.concat().windows(10).any(|bytes| bytes == b"echo hello"), "the words were pasted: {sent:?}");
    assert!(!sent.iter().any(|bytes| bytes == b"\x16"), "and Ctrl+V was not typed: {sent:?}");
}

#[gpui_kit::test]
fn a_picture_with_words_is_a_paste_of_the_words_as_what_a_page_copies_has_both(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "claude");
    copy(cx, ClipboardItem { entries: vec![ClipboardEntry::from("a caption".to_string()), ClipboardEntry::Image(screenshot())] });
    cx.simulate_keystrokes(handle, "cmd-v");
    let sent = sent_to(cx, &workspace, 1);
    assert!(sent.concat().windows(9).any(|bytes| bytes == b"a caption"), "the words were pasted: {sent:?}");
    assert!(!sent.iter().any(|bytes| bytes == b"\x16"), "{sent:?}");
}

#[gpui_kit::test]
fn a_picture_of_no_bytes_and_an_empty_clipboard_are_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "claude");
    copy(cx, ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, Vec::new())));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "a picture of no bytes is not one");
    copy(cx, ClipboardItem { entries: Vec::new() });
    cx.simulate_keystrokes(handle, "cmd-v");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "nothing on the clipboard, nothing typed");
}

#[gpui_kit::test]
fn an_agent_that_asked_for_the_kitty_protocol_is_typed_the_key_in_the_protocols_words(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "claude");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"\x1b[>1u"));
    });
    copy(cx, ClipboardItem::new_image(&screenshot()));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert_eq!(sent_to(cx, &workspace, 1), [b"\x1b[118;5u".to_vec()], "the pane asked to have the escape codes told apart, as for any key the window types");
}

#[gpui_kit::test]
fn a_window_of_another_computer_types_nothing_for_a_picture_as_its_agent_would_read_that_computers_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_running(cx, "claude");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("build-box".to_string())));
    copy(cx, ClipboardItem::new_image(&screenshot()));
    cx.simulate_keystrokes(handle, "cmd-v");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "the picture is on this Mac's clipboard, and the agent there reads its own computer's");
}
